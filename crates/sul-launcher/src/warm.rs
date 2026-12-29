//! Warming a game up: reading its files ahead of time, so it does not have to wait for the drive (note 0043, idea 1).
//!
//! How files are picked and read is in [`sul_core::warm`]. Here is when: one game at a time, on a thread of its own, until all of
//! it or as much as fits is in memory, someone asks it to stop, or a game starts, because that game needs the drive now.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use sul_core::drive::Kind;
use sul_core::warm::{self, Memory};

use crate::service::{GameView, unix_now};
use crate::steam::{SteamManager, lock};

/// How much is read a second time to show that it comes from memory now.
const SAMPLE: u64 = 256 * 1024 * 1024;

/// What the page shows. Sizes are bytes and speeds are bytes a second.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WarmView {
    /// No game was warmed up since SUL started.
    Idle,
    /// `total` is 0 while SUL is still looking at which files there are.
    Reading {
        game_id: String,
        read: u64,
        total: u64,
    },
    Ready {
        game_id: String,
        read: u64,
        /// What did not fit into the free memory.
        left_out: u64,
        /// Files that could not be read.
        skipped: usize,
        first_speed: u64,
        /// How fast a part of the same files came the second time.
        speed_now: u64,
        /// Windows keeps the files in memory from then on, until programs need the room.
        ended_unix: u64,
    },
    Stopped {
        game_id: String,
        read: u64,
        total: u64,
        why: Why,
    },
    Failed {
        game_id: String,
        message: String,
    },
}

/// Why a warm-up ended early.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Asked,
    GameStarted,
}

/// The games a warm-up helps: those that are there and not on a solid drive, which is fast enough by itself.
pub fn helps(games: &[GameView], kind_of: impl Fn(&Path) -> Kind) -> Vec<String> {
    games
        .iter()
        .filter(|g| g.present && kind_of(Path::new(&g.install_dir)) != Kind::Solid)
        .map(|g| g.id.clone())
        .collect()
}

/// What a warm-up has to know about the rest of the computer.
pub struct Around {
    pub memory: Box<dyn Fn() -> Option<Memory> + Send + Sync>,
    pub game_running: Box<dyn Fn() -> bool + Send + Sync>,
    /// How often it asks while it reads.
    pub every: Duration,
}

/// Warms up one game at a time. A clone is the same warmer.
#[derive(Clone)]
pub struct Warmer {
    around: Arc<Around>,
    now: Arc<Mutex<Option<Arc<Run>>>>,
}

/// One warm-up. The page and the thread that reads both look at it.
struct Run {
    game_id: String,
    read: AtomicU64,
    total: AtomicU64,
    /// Set once, by whoever comes first.
    stop: OnceLock<Why>,
    end: OnceLock<WarmView>,
}

impl Run {
    fn view(&self) -> WarmView {
        self.end
            .get()
            .cloned()
            .unwrap_or_else(|| WarmView::Reading {
                game_id: self.game_id.clone(),
                read: self.read.load(Ordering::Relaxed),
                total: self.total.load(Ordering::Relaxed),
            })
    }

    fn failed(&self, message: impl Into<String>) -> WarmView {
        WarmView::Failed {
            game_id: self.game_id.clone(),
            message: message.into(),
        }
    }

    /// Everything a warm-up does, from looking at the folder to its end.
    fn go(&self, folder: &Path, around: &Around) -> WarmView {
        let Some(memory) = (around.memory)() else {
            return self.failed("the system did not say how much memory is free");
        };
        let plan = match warm::plan(folder, warm::room(memory)) {
            Ok(plan) => plan,
            Err(error) => return self.failed(error.to_string()),
        };
        if plan.bytes + plan.left_out == 0 {
            return self.failed("there is nothing to read in this folder");
        }
        if plan.bytes == 0 {
            return self.failed("there is too little free memory for this now");
        }
        self.total.store(plan.bytes, Ordering::Relaxed);

        let start = Instant::now();
        let mut asked: Option<Instant> = None;
        let mut full = false;
        let done = warm::read(&plan, &self.read, || {
            if asked.is_none_or(|at| at.elapsed() >= around.every) {
                asked = Some(Instant::now());
                if (around.game_running)() {
                    let _ = self.stop.set(Why::GameStarted);
                }
                // Other programs can take memory meanwhile. Past the room that is left, reading would push out what it read before.
                let room = (around.memory)().map_or(0, warm::room);
                full = room <= self.read.load(Ordering::Relaxed);
            }
            !full && self.stop.get().is_none()
        });
        let took = start.elapsed();

        let read = self.read.load(Ordering::Relaxed);
        if let Some(why) = self.stop.get() {
            return WarmView::Stopped {
                game_id: self.game_id.clone(),
                read,
                total: plan.bytes,
                why: *why,
            };
        }
        WarmView::Ready {
            game_id: self.game_id.clone(),
            read,
            left_out: plan.left_out + if full { plan.bytes - read } else { 0 },
            skipped: done.skipped,
            first_speed: (u128::from(read) * 1_000_000_000 / took.as_nanos().max(1)) as u64,
            speed_now: warm::speed(&plan, SAMPLE).unwrap_or(0),
            ended_unix: unix_now(),
        }
    }
}

impl Warmer {
    /// Wired to this computer. `steam` says when a game runs.
    pub fn system(steam: SteamManager) -> Self {
        Self::new(Around {
            memory: Box::new(warm::memory),
            game_running: Box::new(move || steam.game_running()),
            every: Duration::from_secs(1),
        })
    }

    pub fn new(around: Around) -> Self {
        Self {
            around: Arc::new(around),
            now: Arc::default(),
        }
    }

    /// Begin to read the game in `folder`. A warm-up of another game stops; one of the same game just goes on.
    pub fn start(&self, game_id: &str, folder: &Path) {
        let mut now = lock(&self.now);
        if let Some(run) = &*now
            && run.end.get().is_none()
        {
            if run.game_id == game_id && run.stop.get().is_none() {
                return;
            }
            let _ = run.stop.set(Why::Asked);
        }
        let run = Arc::new(Run {
            game_id: game_id.to_owned(),
            read: AtomicU64::new(0),
            total: AtomicU64::new(0),
            stop: OnceLock::new(),
            end: OnceLock::new(),
        });
        *now = Some(run.clone());
        let (around, folder) = (self.around.clone(), folder.to_owned());
        std::thread::spawn(move || {
            let end = run.go(&folder, &around);
            tracing::info!(?end, "the warm-up ended");
            let _ = run.end.set(end);
        });
    }

    /// Stop within a moment. A warm-up that has ended stays as it ended: its files are still in memory.
    pub fn stop(&self, why: Why) {
        if let Some(run) = &*lock(&self.now) {
            let _ = run.stop.set(why);
        }
    }

    pub fn view(&self) -> WarmView {
        lock(&self.now)
            .as_ref()
            .map_or(WarmView::Idle, |run| run.view())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;
    use crate::capability::Status;
    use crate::registry::GameSource;

    const GB: u64 = 1 << 30;
    const PLENTY: Memory = Memory {
        total: 64 * GB,
        free: 40 * GB,
    };

    fn game(dir: &Path, files: usize) -> &Path {
        for i in 0..files {
            std::fs::write(dir.join(format!("{i}.bin")), vec![1u8; 1000]).unwrap();
        }
        dir
    }

    /// Waits for the end, which every warm-up reaches.
    fn end_of(warmer: &Warmer) -> WarmView {
        for _ in 0..500 {
            match warmer.view() {
                WarmView::Reading { .. } => std::thread::sleep(Duration::from_millis(10)),
                end => return end,
            }
        }
        panic!("the warm-up never ended: {:?}", warmer.view());
    }

    /// A warmer that asks "is a game running?" before every block and waits there until the test answers, so a test can look at
    /// it in the middle. The first channel says that it asks, the second one carries the answer.
    fn held() -> (Warmer, Receiver<()>, Sender<bool>) {
        let (asks, asked) = channel();
        let (answer, answers) = channel::<bool>();
        let answers = std::sync::Mutex::new(answers);
        let warmer = Warmer::new(Around {
            memory: Box::new(|| Some(PLENTY)),
            game_running: Box::new(move || {
                let _ = asks.send(());
                answers.lock().unwrap().recv().unwrap_or(false)
            }),
            every: Duration::ZERO,
        });
        (warmer, asked, answer)
    }

    fn free(memory: Option<Memory>) -> Warmer {
        Warmer::new(Around {
            memory: Box::new(move || memory),
            game_running: Box::new(|| false),
            every: Duration::ZERO,
        })
    }

    #[test]
    fn nothing_is_warm_before_anyone_asks() {
        let warmer = free(Some(PLENTY));
        assert_eq!(warmer.view(), WarmView::Idle);
        warmer.stop(Why::Asked);
        assert_eq!(warmer.view(), WarmView::Idle, "nothing to stop");
    }

    #[test]
    fn a_game_is_read_to_the_end_and_says_how_fast() {
        let dir = tempfile::tempdir().unwrap();
        let warmer = free(Some(PLENTY));
        warmer.start("steam-1", game(dir.path(), 5));
        let WarmView::Ready {
            game_id,
            read,
            left_out,
            skipped,
            first_speed,
            speed_now,
            ended_unix,
        } = end_of(&warmer)
        else {
            panic!("{:?}", warmer.view());
        };
        assert_eq!(
            (game_id.as_str(), read, left_out, skipped),
            ("steam-1", 5000, 0, 0)
        );
        assert!(first_speed > 0 && speed_now > 0);
        assert!(ended_unix.abs_diff(unix_now()) < 60);
    }

    #[test]
    fn it_says_how_far_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let (warmer, asked, answer) = held();
        warmer.start("steam-1", game(dir.path(), 3));
        asked.recv().unwrap();
        answer.send(false).unwrap();
        asked.recv().unwrap(); // One file is read now, and it asks again before the second.
        assert_eq!(
            warmer.view(),
            WarmView::Reading {
                game_id: "steam-1".into(),
                read: 1000,
                total: 3000
            }
        );
        drop(answer);
        assert!(matches!(end_of(&warmer), WarmView::Ready { .. }));
    }

    #[test]
    fn a_game_that_starts_gets_the_drive() {
        let dir = tempfile::tempdir().unwrap();
        let (warmer, asked, answer) = held();
        warmer.start("steam-1", game(dir.path(), 3));
        asked.recv().unwrap();
        answer.send(false).unwrap();
        asked.recv().unwrap();
        answer.send(true).unwrap();
        assert_eq!(
            end_of(&warmer),
            WarmView::Stopped {
                game_id: "steam-1".into(),
                read: 1000,
                total: 3000,
                why: Why::GameStarted
            }
        );
    }

    #[test]
    fn it_stops_when_asked_and_the_first_reason_counts() {
        let dir = tempfile::tempdir().unwrap();
        let (warmer, asked, answer) = held();
        warmer.start("steam-1", game(dir.path(), 3));
        asked.recv().unwrap();
        warmer.stop(Why::Asked);
        warmer.stop(Why::GameStarted);
        answer.send(true).unwrap();
        let WarmView::Stopped { why, read, .. } = end_of(&warmer) else {
            panic!("{:?}", warmer.view());
        };
        assert_eq!((why, read), (Why::Asked, 0));
    }

    #[test]
    fn a_warm_up_that_has_ended_stays_as_it_ended() {
        let dir = tempfile::tempdir().unwrap();
        let warmer = free(Some(PLENTY));
        warmer.start("steam-1", game(dir.path(), 1));
        let ready = end_of(&warmer);
        warmer.stop(Why::GameStarted);
        assert_eq!(warmer.view(), ready, "the files are still in memory");
    }

    #[test]
    fn asking_again_for_the_same_game_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (warmer, asked, answer) = held();
        warmer.start("steam-1", game(dir.path(), 2));
        asked.recv().unwrap();
        answer.send(false).unwrap();
        asked.recv().unwrap();
        warmer.start("steam-1", dir.path());
        assert!(matches!(
            warmer.view(),
            WarmView::Reading { read: 1000, .. }
        ));
        drop(answer);
        assert!(matches!(
            end_of(&warmer),
            WarmView::Ready { read: 2000, .. }
        ));
    }

    /// The first game's thread ends later than the second game's: what it says then must not count any more.
    #[test]
    fn another_game_takes_over() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (asks, asked) = channel();
        let (answer, answers) = channel::<()>();
        let answers = std::sync::Mutex::new(answers);
        let first = AtomicBool::new(true);
        let warmer = Warmer::new(Around {
            memory: Box::new(|| Some(PLENTY)),
            // Only the first question waits: the first game's.
            game_running: Box::new(move || {
                if first.swap(false, SeqCst) {
                    asks.send(()).unwrap();
                    let _ = answers.lock().unwrap().recv();
                }
                false
            }),
            every: Duration::ZERO,
        });
        warmer.start("steam-1", game(one.path(), 2));
        asked.recv().unwrap();
        let earlier = lock(&warmer.now).clone().unwrap();
        warmer.start("steam-2", game(two.path(), 4));
        let ready = end_of(&warmer);
        assert!(
            matches!(&ready, WarmView::Ready { game_id, read: 4000, .. } if game_id == "steam-2"),
            "{ready:?}"
        );
        answer.send(()).unwrap();
        while earlier.end.get().is_none() {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(earlier.view(), WarmView::Stopped { read: 0, .. }));
        assert_eq!(warmer.view(), ready);
    }

    #[test]
    fn files_that_cannot_be_read_are_counted() {
        let dir = tempfile::tempdir().unwrap();
        let gone = game(dir.path(), 3).join("1.bin");
        let warmer = Warmer::new(Around {
            memory: Box::new(|| Some(PLENTY)),
            // An update removes a file after SUL has looked which ones there are.
            game_running: Box::new(move || {
                let _ = std::fs::remove_file(&gone);
                false
            }),
            every: Duration::ZERO,
        });
        warmer.start("steam-1", dir.path());
        let end = end_of(&warmer);
        assert!(
            matches!(
                end,
                WarmView::Ready {
                    read: 2000,
                    skipped: 1,
                    ..
                }
            ),
            "{end:?}"
        );
    }

    /// Reading on would only push what was read out of memory again.
    #[test]
    fn what_no_longer_fits_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let asked = AtomicUsize::new(0);
        let warmer = Warmer::new(Around {
            // Plenty when it plans and before the first file, then other programs leave room for just that one.
            memory: Box::new(move || {
                let first = asked.fetch_add(1, SeqCst) < 2;
                Some(Memory {
                    total: 64 * GB,
                    free: if first { 40 * GB } else { 16 * GB + 1000 },
                })
            }),
            game_running: Box::new(|| false),
            every: Duration::ZERO,
        });
        warmer.start("steam-1", game(dir.path(), 3));
        let end = end_of(&warmer);
        assert!(
            matches!(
                end,
                WarmView::Ready {
                    read: 1000,
                    left_out: 2000,
                    ..
                }
            ),
            "{end:?}"
        );
    }

    #[test]
    fn what_goes_wrong_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let message = |warmer: &Warmer| match end_of(warmer) {
            WarmView::Failed { game_id, message } if game_id == "steam-1" => message,
            other => panic!("{other:?}"),
        };
        let warmer = free(Some(PLENTY));
        warmer.start("steam-1", &dir.path().join("gone"));
        assert!(message(&warmer).contains("gone"));
        warmer.start("steam-1", dir.path());
        assert_eq!(message(&warmer), "there is nothing to read in this folder");
        game(dir.path(), 1);
        let full = Memory {
            total: 16 * GB,
            free: 4 * GB,
        };
        for (memory, why) in [
            (Some(full), "too little free memory"),
            (None, "did not say"),
        ] {
            let warmer = free(memory);
            warmer.start("steam-1", dir.path());
            let message = message(&warmer);
            assert!(message.contains(why), "{message}");
        }
    }

    #[test]
    fn it_helps_the_games_that_are_there_and_not_on_a_solid_drive() {
        let game = |id: &str, present| GameView {
            id: id.into(),
            name: id.into(),
            install_dir: format!("/{id}"),
            source: GameSource::Steam,
            store_id: None,
            publisher: None,
            steam_app_id: None,
            present,
            headline: Status::NotInvestigated,
            kind: None,
            adult: false,
        };
        let games = [
            game("disk", true),
            game("solid", true),
            game("unknown", true),
            game("gone", false),
        ];
        let helped = helps(&games, |folder| match folder.to_str().unwrap() {
            "/solid" => Kind::Solid,
            "/unknown" => Kind::Unknown,
            _ => Kind::Spinning,
        });
        assert_eq!(helped, ["disk", "unknown"]);
    }

    /// The page reads these names.
    #[test]
    fn the_names_the_page_reads() {
        let json = |view: &WarmView| serde_json::to_value(view).unwrap();
        assert_eq!(json(&WarmView::Idle), serde_json::json!({"state": "idle"}));
        assert_eq!(
            json(&WarmView::Stopped {
                game_id: "g".into(),
                read: 1,
                total: 2,
                why: Why::GameStarted
            }),
            serde_json::json!({"state": "stopped", "game_id": "g", "read": 1, "total": 2, "why": "game_started"})
        );
        assert_eq!(
            json(&WarmView::Ready {
                game_id: "g".into(),
                read: 1,
                left_out: 2,
                skipped: 3,
                first_speed: 4,
                speed_now: 5,
                ended_unix: 6
            }),
            serde_json::json!({"state": "ready", "game_id": "g", "read": 1, "left_out": 2, "skipped": 3, "first_speed": 4, "speed_now": 5, "ended_unix": 6})
        );
    }
}
