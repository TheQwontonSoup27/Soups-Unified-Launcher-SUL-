//! Warming games up: reading their files ahead of time, so they do not have to wait for the drive (note 0043, idea 1).
//!
//! How files are picked and read is in [`sul_core::warm`]. Here is when: only when asked, one game or a group in one go, on a
//! thread of its own, until all of it or as much as fits is in memory, someone asks it to stop, or a game starts, because that
//! game needs the drive now.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use sul_core::drive::Kind;
use sul_core::warm::{self, Memory, Part, Plan};

use crate::service::{GameView, unix_now};
use crate::steam::lock;

/// How much is read a second time to show that it comes from memory now.
const SAMPLE: u64 = 256 * 1024 * 1024;

/// How far one game of a warm-up is. Sizes are bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WarmGame {
    pub game_id: String,
    pub read: u64,
    /// How much of it is to be read. 0 while SUL is still looking at which files there are.
    pub total: u64,
    /// What does not fit into the free memory.
    pub left_out: u64,
}

/// What the page shows. Speeds are bytes a second.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WarmView {
    /// No game was warmed up since SUL started.
    Idle,
    Reading {
        games: Vec<WarmGame>,
    },
    Ready {
        games: Vec<WarmGame>,
        /// Files that could not be read.
        skipped: usize,
        first_speed: u64,
        /// How fast a part of the same files came the second time.
        speed_now: u64,
        /// Windows keeps the files in memory from then on, until programs need the room.
        ended_unix: u64,
    },
    Stopped {
        games: Vec<WarmGame>,
        why: Why,
    },
    Failed {
        games: Vec<WarmGame>,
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

/// Does one warm-up at a time. A clone is the same warmer.
#[derive(Clone)]
pub struct Warmer {
    around: Arc<Around>,
    now: Arc<Mutex<Option<Arc<Run>>>>,
}

/// One warm-up. The page and the thread that reads both look at it.
struct Run {
    /// The ids of the games.
    games: Vec<String>,
    /// Set once, by whoever comes first.
    stop: OnceLock<Why>,
    stage: Mutex<Stage>,
}

enum Stage {
    /// It looks which files there are.
    Looking,
    Reading(Arc<Plan>),
    Ended(WarmView),
}

impl Run {
    fn view(&self) -> WarmView {
        let parts = match &*lock(&self.stage) {
            Stage::Looking => Vec::new(),
            Stage::Reading(plan) => plan.games(),
            Stage::Ended(end) => return end.clone(),
        };
        WarmView::Reading {
            games: self.games(&parts),
        }
    }

    fn ended(&self) -> bool {
        matches!(*lock(&self.stage), Stage::Ended(_))
    }

    /// Every game with its part. There are no parts before SUL knows which files there are.
    fn games(&self, parts: &[Part]) -> Vec<WarmGame> {
        let game = |(n, id): (usize, &String)| {
            let part = parts.get(n).copied().unwrap_or_default();
            WarmGame {
                game_id: id.clone(),
                read: part.read,
                total: part.total,
                left_out: part.left_out,
            }
        };
        self.games.iter().enumerate().map(game).collect()
    }

    /// Everything a warm-up does, from looking at the folders to its end.
    fn go(&self, folders: &[PathBuf], around: &Around) -> WarmView {
        let failed = |message: String| WarmView::Failed {
            games: self.games(&[]),
            message,
        };
        let mut asked: Option<Instant> = None;
        let mut full = false;
        let mut go_on = |plan: Option<&Plan>| {
            if asked.is_none_or(|at| at.elapsed() >= around.every) {
                asked = Some(Instant::now());
                if (around.game_running)() {
                    let _ = self.stop.set(Why::GameStarted);
                }
                // Other programs can take memory meanwhile. Past the room that is left, reading would push out what it read before.
                full = plan.is_some_and(|plan| {
                    let room = (around.memory)().map_or(0, warm::room);
                    room <= plan.all().read
                });
            }
            !full && self.stop.get().is_none()
        };

        let mut problem = None;
        let mut found = Vec::new();
        for folder in folders {
            // A game that cannot be read has nothing to read. The others still have.
            found.push(warm::files(folder, || go_on(None)).unwrap_or_else(|error| {
                problem.get_or_insert(error.to_string());
                Vec::new()
            }));
        }
        if let Some(why) = self.stop.get() {
            return WarmView::Stopped {
                games: self.games(&[]),
                why: *why,
            };
        }
        let Some(memory) = (around.memory)() else {
            return failed("the system did not say how much memory is free".into());
        };
        let plan = Arc::new(warm::plan(found, warm::room(memory)));
        let all = plan.all();
        if all.total + all.left_out == 0 {
            return failed(problem.unwrap_or_else(|| "there is nothing to read here".into()));
        }
        if all.total == 0 {
            return failed("there is too little free memory for this now".into());
        }
        *lock(&self.stage) = Stage::Reading(plan.clone());

        let start = Instant::now();
        let skipped = warm::read(&plan, || go_on(Some(&plan)));
        let took = start.elapsed();

        let mut parts = plan.games();
        if let Some(why) = self.stop.get() {
            return WarmView::Stopped {
                games: self.games(&parts),
                why: *why,
            };
        }
        if full {
            for part in &mut parts {
                part.left_out += part.total - part.read;
                part.total = part.read;
            }
        }
        let read = u128::from(plan.all().read);
        WarmView::Ready {
            games: self.games(&parts),
            skipped,
            first_speed: (read * 1_000_000_000 / took.as_nanos().max(1)) as u64,
            speed_now: warm::speed(&plan, SAMPLE).unwrap_or(0),
            ended_unix: unix_now(),
        }
    }
}

impl Warmer {
    /// Wired to this computer.
    pub fn system(game_running: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self::new(Around {
            memory: Box::new(warm::memory),
            game_running: Box::new(game_running),
            every: Duration::from_secs(1),
        })
    }

    pub fn new(around: Around) -> Self {
        Self {
            around: Arc::new(around),
            now: Arc::default(),
        }
    }

    /// Begin to read these games, each given as its id and its folder. A warm-up of other games stops; one of the same games
    /// just goes on.
    pub fn start(&self, games: Vec<(String, PathBuf)>) {
        let (games, folders): (Vec<_>, Vec<_>) = games.into_iter().unzip();
        let mut now = lock(&self.now);
        if let Some(run) = &*now
            && !run.ended()
        {
            if run.games == games && run.stop.get().is_none() {
                return;
            }
            let _ = run.stop.set(Why::Asked);
        }
        let run = Arc::new(Run {
            games,
            stop: OnceLock::new(),
            stage: Mutex::new(Stage::Looking),
        });
        *now = Some(run.clone());
        let around = self.around.clone();
        std::thread::spawn(move || {
            let end = run.go(&folders, &around);
            tracing::info!(?end, "the warm-up ended");
            // The list of files goes with the stage before: it can be long.
            *lock(&run.stage) = Stage::Ended(end);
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

    /// Files of a thousand bytes each, in one folder. The answer is what a warmer is given for it.
    fn game(id: &str, dir: &Path, files: usize) -> (String, PathBuf) {
        for i in 0..files {
            std::fs::write(dir.join(format!("{i}.bin")), vec![1u8; 1000]).unwrap();
        }
        (id.into(), dir.into())
    }

    fn part(id: &str, read: u64, total: u64, left_out: u64) -> WarmGame {
        WarmGame {
            game_id: id.into(),
            read,
            total,
            left_out,
        }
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

    /// The games of a warm-up that came to its end, and how many files it had to skip.
    fn ready(warmer: &Warmer) -> (Vec<WarmGame>, usize) {
        match end_of(warmer) {
            WarmView::Ready { games, skipped, .. } => (games, skipped),
            other => panic!("{other:?}"),
        }
    }

    /// A warmer that asks "is a game running?" before every folder and every block and waits there until the test answers, so a
    /// test can look at it in the middle. The first channel says that it asks, the second one carries the answer.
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

    /// Lets a held warmer do so many steps. After that it waits before the next one.
    fn step(times: usize, asked: &Receiver<()>, answer: &Sender<bool>) {
        for _ in 0..times {
            answer.send(false).unwrap();
            asked.recv().unwrap();
        }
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
        warmer.start(vec![game("steam-1", dir.path(), 5)]);
        let WarmView::Ready {
            games,
            skipped,
            first_speed,
            speed_now,
            ended_unix,
        } = end_of(&warmer)
        else {
            panic!("{:?}", warmer.view());
        };
        assert_eq!((games, skipped), (vec![part("steam-1", 5000, 5000, 0)], 0));
        assert!(first_speed > 0 && speed_now > 0);
        assert!(ended_unix.abs_diff(unix_now()) < 60);
    }

    #[test]
    fn several_games_are_read_in_one_go() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let warmer = free(Some(PLENTY));
        warmer.start(vec![
            game("steam-1", one.path(), 2),
            game("gog-2", two.path(), 3),
        ]);
        let both = vec![part("steam-1", 2000, 2000, 0), part("gog-2", 3000, 3000, 0)];
        assert_eq!(ready(&warmer), (both, 0));
    }

    #[test]
    fn it_says_how_far_each_game_is() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (warmer, asked, answer) = held();
        warmer.start(vec![
            game("steam-1", one.path(), 1),
            game("gog-2", two.path(), 2),
        ]);
        let reading = |one, two| WarmView::Reading {
            games: vec![one, two],
        };
        asked.recv().unwrap();
        let nothing_yet = reading(part("steam-1", 0, 0, 0), part("gog-2", 0, 0, 0));
        assert_eq!(warmer.view(), nothing_yet);
        step(2, &asked, &answer); // It has looked into both folders.
        assert_eq!(
            warmer.view(),
            reading(part("steam-1", 0, 1000, 0), part("gog-2", 0, 2000, 0))
        );
        step(2, &asked, &answer); // It has read two of the three files.
        assert_eq!(
            warmer.view(),
            reading(part("steam-1", 1000, 1000, 0), part("gog-2", 1000, 2000, 0))
        );
        drop(answer);
        ready(&warmer);
    }

    #[test]
    fn a_game_that_starts_gets_the_drive() {
        let dir = tempfile::tempdir().unwrap();
        let (warmer, asked, answer) = held();
        warmer.start(vec![game("steam-1", dir.path(), 3)]);
        asked.recv().unwrap();
        step(2, &asked, &answer);
        answer.send(true).unwrap();
        assert_eq!(
            end_of(&warmer),
            WarmView::Stopped {
                games: vec![part("steam-1", 1000, 3000, 0)],
                why: Why::GameStarted
            }
        );
    }

    /// Listing many games takes a hard disk a while, so a stop counts there too.
    #[test]
    fn it_stops_while_it_still_looks_for_files_and_the_first_reason_counts() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (warmer, asked, answer) = held();
        warmer.start(vec![
            game("steam-1", one.path(), 3),
            game("gog-2", two.path(), 3),
        ]);
        asked.recv().unwrap();
        step(1, &asked, &answer);
        warmer.stop(Why::Asked);
        warmer.stop(Why::GameStarted);
        answer.send(true).unwrap();
        assert_eq!(
            end_of(&warmer),
            WarmView::Stopped {
                games: vec![part("steam-1", 0, 0, 0), part("gog-2", 0, 0, 0)],
                why: Why::Asked
            }
        );
    }

    #[test]
    fn a_warm_up_that_has_ended_stays_as_it_ended() {
        let dir = tempfile::tempdir().unwrap();
        let warmer = free(Some(PLENTY));
        warmer.start(vec![game("steam-1", dir.path(), 1)]);
        let ready = end_of(&warmer);
        warmer.stop(Why::GameStarted);
        assert_eq!(warmer.view(), ready, "the files are still in memory");
    }

    #[test]
    fn asking_again_for_the_same_games_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (warmer, asked, answer) = held();
        let games = vec![game("steam-1", dir.path(), 2)];
        warmer.start(games.clone());
        asked.recv().unwrap();
        step(2, &asked, &answer);
        warmer.start(games);
        let half = vec![part("steam-1", 1000, 2000, 0)];
        assert_eq!(warmer.view(), WarmView::Reading { games: half });
        drop(answer);
        assert_eq!(ready(&warmer).0, [part("steam-1", 2000, 2000, 0)]);
    }

    /// The files may be out of memory by then, or there are new ones.
    #[test]
    fn asking_again_after_the_end_reads_them_again() {
        let dir = tempfile::tempdir().unwrap();
        let warmer = free(Some(PLENTY));
        warmer.start(vec![game("steam-1", dir.path(), 1)]);
        assert_eq!(ready(&warmer).0, [part("steam-1", 1000, 1000, 0)]);
        warmer.start(vec![game("steam-1", dir.path(), 2)]);
        assert_eq!(ready(&warmer).0, [part("steam-1", 2000, 2000, 0)]);
    }

    #[test]
    fn asking_again_right_after_a_stop_begins_anew() {
        let dir = tempfile::tempdir().unwrap();
        let (warmer, asked, answer) = held();
        let games = vec![game("steam-1", dir.path(), 2)];
        warmer.start(games.clone());
        asked.recv().unwrap();
        warmer.stop(Why::Asked);
        warmer.start(games);
        drop(answer);
        assert_eq!(ready(&warmer).0, [part("steam-1", 2000, 2000, 0)]);
    }

    /// The first warm-up's thread ends later than the second one's: what it says then must not count any more.
    #[test]
    fn other_games_take_over() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (asks, asked) = channel();
        let (answer, answers) = channel::<()>();
        let answers = std::sync::Mutex::new(answers);
        let first = AtomicBool::new(true);
        let warmer = Warmer::new(Around {
            memory: Box::new(|| Some(PLENTY)),
            // Only the first question waits: the first warm-up's.
            game_running: Box::new(move || {
                if first.swap(false, SeqCst) {
                    asks.send(()).unwrap();
                    let _ = answers.lock().unwrap().recv();
                }
                false
            }),
            every: Duration::ZERO,
        });
        let one = game("steam-1", one.path(), 2);
        warmer.start(vec![one.clone()]);
        asked.recv().unwrap();
        let earlier = lock(&warmer.now).clone().unwrap();
        warmer.start(vec![one, game("steam-2", two.path(), 4)]);
        let both = vec![
            part("steam-1", 2000, 2000, 0),
            part("steam-2", 4000, 4000, 0),
        ];
        assert_eq!(ready(&warmer).0, both);
        answer.send(()).unwrap();
        while matches!(earlier.view(), WarmView::Reading { .. }) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(earlier.view(), WarmView::Stopped { .. }));
        assert_eq!(ready(&warmer).0, both);
    }

    #[test]
    fn files_that_cannot_be_read_are_counted() {
        let dir = tempfile::tempdir().unwrap();
        let one = game("steam-1", dir.path(), 3);
        let gone = dir.path().join("1.bin");
        let listed = AtomicBool::new(false);
        let warmer = Warmer::new(Around {
            memory: Box::new(|| Some(PLENTY)),
            // An update removes a file after SUL has looked which ones there are.
            game_running: Box::new(move || {
                if listed.swap(true, SeqCst) {
                    let _ = std::fs::remove_file(&gone);
                }
                false
            }),
            every: Duration::ZERO,
        });
        warmer.start(vec![one]);
        assert_eq!(ready(&warmer), (vec![part("steam-1", 2000, 3000, 0)], 1));
    }

    /// Reading on would only push what was read out of memory again.
    #[test]
    fn what_no_longer_fits_is_left_out() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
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
        warmer.start(vec![
            game("steam-1", one.path(), 2),
            game("gog-2", two.path(), 3),
        ]);
        let games = vec![part("steam-1", 1000, 1000, 1000), part("gog-2", 0, 0, 3000)];
        assert_eq!(ready(&warmer), (games, 0));
    }

    #[test]
    fn a_game_that_cannot_be_read_does_not_keep_the_others_from_it() {
        let dir = tempfile::tempdir().unwrap();
        let warmer = free(Some(PLENTY));
        warmer.start(vec![
            ("gone".into(), dir.path().join("gone")),
            game("steam-1", dir.path(), 2),
        ]);
        let games = vec![part("gone", 0, 0, 0), part("steam-1", 2000, 2000, 0)];
        assert_eq!(ready(&warmer), (games, 0));
    }

    #[test]
    fn what_goes_wrong_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let folder = |name: &str| vec![("steam-1".to_owned(), dir.path().join(name))];
        let message = |warmer: &Warmer| match end_of(warmer) {
            WarmView::Failed { games, message } if games[0] == part("steam-1", 0, 0, 0) => message,
            other => panic!("{other:?}"),
        };
        let warmer = free(Some(PLENTY));
        warmer.start(folder("gone"));
        assert!(message(&warmer).contains("gone"));
        warmer.start([folder("first"), folder("second")].concat());
        assert!(message(&warmer).contains("first"));
        warmer.start(folder(""));
        assert_eq!(message(&warmer), "there is nothing to read here");
        game("", dir.path(), 1);
        let full = Memory {
            total: 16 * GB,
            free: 4 * GB,
        };
        for (memory, why) in [
            (Some(full), "too little free memory"),
            (None, "did not say"),
        ] {
            let warmer = free(memory);
            warmer.start(folder(""));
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
            launcher: None,
            kind: None,
            adult: false,
            adult_by_owner: false,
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
                games: vec![part("g", 1, 2, 3)],
                why: Why::GameStarted
            }),
            serde_json::json!({
                "state": "stopped",
                "games": [{"game_id": "g", "read": 1, "total": 2, "left_out": 3}],
                "why": "game_started"
            })
        );
        assert_eq!(
            json(&WarmView::Ready {
                games: vec![],
                skipped: 3,
                first_speed: 4,
                speed_now: 5,
                ended_unix: 6
            }),
            serde_json::json!({"state": "ready", "games": [], "skipped": 3, "first_speed": 4, "speed_now": 5, "ended_unix": 6})
        );
    }
}
