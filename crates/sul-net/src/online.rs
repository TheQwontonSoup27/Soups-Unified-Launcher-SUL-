//! What IGDB says about the games of the library, kept on this PC.
//!
//! SUL asks when the owner gave it a key, and then only about games it does not know yet, about those it asked for months ago, and
//! when it is told to. It sends the number that a game has in Steam's shop, or its name, and nothing else. The owner has the last word
//! about which game it is, and can leave the games for adults out.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use sul_core::fsops::{ProtectedRoots, atomic_write};
use sul_launcher::kept::Kept;
use sul_launcher::pictures;
use sul_launcher::service::GameView;

use crate::ask::Internet;
use crate::choose::{self, Choice};
use crate::fan_art::{FanArt, Gallery};
use crate::igdb::{Hit, Igdb, OnlinePage, Shows, Size, Trouble};
use crate::key::{FanKey, Key, NotAKey};
use crate::news::{News, Post, Posts};
use crate::vault::{Locked, Vault};

/// For how long SUL takes an answer as good, in seconds: 90 days.
const FRESH_FOR: u64 = 90 * 24 * 60 * 60;
/// After this many games SUL writes down what it found.
const AT_ONCE: usize = 20;

/// What the page shows about looking games up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OnlineView {
    /// Whether SUL has a key for IGDB.
    pub key: bool,
    /// Whether SUL has one for SteamGridDB.
    pub fan_key: bool,
    /// Whether games for adults are looked up, too.
    pub adult_too: bool,
    /// Games that were found.
    pub known: usize,
    /// Games for which the owner has to say which one it is.
    pub unclear: usize,
    pub unknown: usize,
    pub progress: Progress,
    /// Why SUL cannot say whether it has a key.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Progress {
    Idle,
    /// Once all of them are done, their covers come. With none, only covers were missing.
    Looking {
        done: usize,
        of: usize,
    },
    /// In seconds since 1970.
    Ended {
        at: u64,
    },
    Failed {
        message: String,
    },
}

/// What SUL knows about one game from the internet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum OnlineGame {
    NotAsked {
        why: Why,
    },
    Known {
        page: Box<OnlinePage>,
        /// The owner said that it is this one.
        chosen: bool,
    },
    /// The owner has to say which one it is.
    Several {
        hits: Vec<Hit>,
    },
    Unknown,
    /// The owner said that it is not on IGDB.
    NoneOfThese,
}

/// A picture of a game on IGDB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OnlinePicture {
    pub id: String,
    pub shows: Shows,
}

/// What the cards of the library show, by the ids of the games.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Cards {
    /// What kind of game it is, and whether one plays alone or together.
    pub kinds: BTreeMap<String, Vec<String>>,
    /// The owner has to say which game on IGDB it is.
    pub unclear: Vec<String>,
}

/// What SUL needs from the library while it looks games up.
pub trait Library: Send {
    /// Whether this game has a picture without IGDB.
    fn has_picture(&self, id: &str) -> bool;
    /// Whether these games are for adults, as IGDB says. Gives those that the library counts among them only since then.
    fn mark(&self, said: &[(String, bool)]) -> Vec<String>;
}

/// What the makers of a game write about it on Steam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum GameNews {
    Here {
        /// The number of the game in Steam's shop.
        app: u32,
        /// What IGDB calls the game, when SUL found it there with IGDB's help. The number of a game from Steam says which one it is.
        found: Option<String>,
        /// The newest first.
        posts: Vec<Post>,
        /// Older ones come when SUL is asked with this.
        older: Option<u64>,
    },
    Nowhere {
        why: WhyNoNews,
    },
}

/// Why SUL does not know which game on Steam it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WhyNoNews {
    /// It is not from Steam, and SUL finds it there only with IGDB's help.
    NoKey,
    /// It is a game for adults, and the owner wants those left out.
    LeftOut,
    /// SUL did not look it up on IGDB yet.
    NotYet,
    /// It is not clear which game on IGDB it is.
    NotFound,
    /// IGDB knows it, but on Steam it is not.
    NotOnSteam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    NoKey,
    /// It is a game for adults, and the owner wants those left out.
    LeftOut,
    NotYet,
}

/// Somebody who gives out a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Igdb,
    SteamGridDb,
}

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Igdb => "IGDB",
            Self::SteamGridDb => "SteamGridDB",
        })
    }
}

/// Why something did not work, in words for the page.
#[derive(Debug, thiserror::Error)]
pub enum Problem {
    #[error("SUL has no key for {0}")]
    NoKey(Site),
    #[error("SUL leaves games for adults out")]
    LeftOut,
    #[error("{0} does not know this game")]
    Gone(Site),
    #[error("{0} does not show this picture for the game any more")]
    NoPicture(Site),
    #[error("SUL stopped looking")]
    Stopped,
    #[error(transparent)]
    NotAKey(#[from] NotAKey),
    #[error(transparent)]
    Trouble(#[from] Trouble),
    #[error(transparent)]
    Locked(#[from] Locked),
    #[error("SUL could not write down what it found: {}", without_its_file(.0))]
    Files(#[from] sul_core::Error),
}

/// What is said here also goes into SUL's log, which names no game. An error of the disk names the file, and a cover is named after
/// its game.
fn without_its_file(problem: &sul_core::Error) -> String {
    match problem {
        sul_core::Error::Io { source, .. } => source.to_string(),
        other => other.to_string(),
    }
}

pub(crate) type Result<T, E = Problem> = std::result::Result<T, E>;

/// Everything SUL knows from the internet, as it is written down.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    leave_adult_out: bool,
    /// By the id of the game.
    games: BTreeMap<String, Known>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Known {
    /// In seconds since 1970.
    asked: u64,
    #[serde(flatten)]
    found: Found,
    /// Which of IGDB's covers was fetched.
    #[serde(default)]
    cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "found", rename_all = "snake_case")]
enum Found {
    Game { page: Box<OnlinePage>, chosen: bool },
    Several { hits: Vec<Hit> },
    Nothing,
    NoneOfThese,
}

impl Book {
    fn wants(&self, game: &GameView, again: bool, now: u64) -> bool {
        match self.games.get(&game.id) {
            None => true,
            Some(known) if known.found == Found::NoneOfThese => false,
            Some(known) => again || now.saturating_sub(known.asked) > FRESH_FOR,
        }
    }

    /// The game that the owner chose for this one.
    fn chosen(&self, id: &str) -> Option<u64> {
        match &self.games.get(id)?.found {
            Found::Game { page, chosen: true } => Some(page.id),
            _ => None,
        }
    }

    fn put(&mut self, id: &str, found: Found, now: u64) {
        let cover = self.games.remove(id).and_then(|known| known.cover);
        let known = Known {
            asked: now,
            found,
            cover,
        };
        self.games.insert(id.to_owned(), known);
    }

    /// The cover on IGDB, when it is not the one that was fetched.
    fn new_cover(&self, id: &str) -> Option<String> {
        let known = self.games.get(id)?;
        match &known.found {
            Found::Game { page, .. } => page
                .cover
                .clone()
                .filter(|c| known.cover.as_ref() != Some(c)),
            _ => None,
        }
    }
}

/// One look-up. The page and the thread that asks both look at it.
struct Run {
    key: Key,
    /// All games of the library that may be looked up.
    games: Vec<GameView>,
    /// Those of them that are to be asked for.
    ask: Vec<GameView>,
    stop: AtomicBool,
    ended: AtomicBool,
    progress: Mutex<Progress>,
}

impl Run {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn go_on(&self) -> Result<()> {
        if self.stopped() {
            Err(Problem::Stopped)
        } else {
            Ok(())
        }
    }
}

/// What a look-up found out about a game before its page was read.
enum Said {
    /// It is one of these on IGDB.
    One {
        of: Vec<u64>,
        chosen: bool,
    },
    Found(Found),
}

/// Looks games up and remembers what it found. A clone is the same one.
#[derive(Clone)]
pub struct Online(Arc<Inner>);

struct Inner {
    igdb: Igdb,
    news: News,
    /// Which numbers in Steam's shop IGDB gave for its games. SUL does not write them down.
    in_steam: Mutex<BTreeMap<u64, Vec<u32>>>,
    vault: Box<dyn Vault<Key>>,
    book: Kept<Book>,
    gallery: Gallery,
    /// The folder of the covers.
    covers: PathBuf,
    /// Held while covers are written or emptied.
    files: Mutex<()>,
    run: Mutex<Option<Arc<Run>>>,
}

impl Online {
    /// `folder` is where SUL keeps the library.
    pub fn open(
        folder: &Path,
        net: Arc<dyn Internet>,
        vault: Box<dyn Vault<Key>>,
        fan_vault: Box<dyn Vault<FanKey>>,
    ) -> sul_core::Result<Self> {
        let gallery = Gallery::open(folder, net.clone(), fan_vault)?;
        Self::with(
            folder,
            Igdb::new(net.clone()),
            News::new(net),
            vault,
            gallery,
        )
    }

    fn with(
        folder: &Path,
        igdb: Igdb,
        news: News,
        vault: Box<dyn Vault<Key>>,
        gallery: Gallery,
    ) -> sul_core::Result<Self> {
        Ok(Self(Arc::new(Inner {
            igdb,
            news,
            in_steam: Mutex::default(),
            vault,
            gallery,
            book: Kept::open(folder.join("online.json"))?,
            covers: folder.join("online-covers"),
            files: Mutex::default(),
            run: Mutex::default(),
        })))
    }

    pub fn view(&self) -> OnlineView {
        let key = self.0.vault.read();
        let fan_key = self.0.gallery.key();
        let progress = lock(&self.0.run)
            .as_ref()
            .map_or(Progress::Idle, |run| lock(&run.progress).clone());
        self.0.book.read(|book| {
            let count =
                |is: fn(&Found) -> bool| book.games.values().filter(|g| is(&g.found)).count();
            OnlineView {
                key: matches!(key, Ok(Some(_))),
                fan_key: fan_key.is_ok(),
                adult_too: !book.leave_adult_out,
                known: count(|found| matches!(found, Found::Game { .. })),
                unclear: count(|found| matches!(found, Found::Several { .. })),
                unknown: count(|found| matches!(found, Found::Nothing)),
                progress,
                problem: key.err().map(|error| error.to_string()),
            }
        })
    }

    fn key(&self) -> Result<Key> {
        self.0.vault.read()?.ok_or(Problem::NoKey(Site::Igdb))
    }

    /// Keep a key, once Twitch has taken it.
    pub fn save_key(&self, id: &str, proof: &str) -> Result<()> {
        let key = Key::new(id, proof)?;
        self.0.igdb.sign_in(&key)?;
        Ok(self.0.vault.write(&key)?)
    }

    /// Remove the key, and with `forget` also everything that was found.
    pub fn remove_key(&self, forget: bool) -> Result<()> {
        self.stop();
        // The look-up has the key, too.
        *lock(&self.0.run) = None;
        self.0.vault.remove()?;
        self.0.igdb.sign_out();
        if forget {
            let left_out = self.0.book.read(|book| book.leave_adult_out);
            self.0.book.forget()?;
            // This is what the owner wants, not what was found.
            self.0
                .book
                .change(|book| book.leave_adult_out = left_out)
                .1?;
            self.empty_covers(|_| true)?;
        }
        Ok(())
    }

    /// Whether games for adults are looked up, too. When not, what SUL found out about those is gone.
    pub fn adult_too(&self, too: bool, games: &[GameView]) -> Result<()> {
        self.stop();
        self.0.book.change(|book| book.leave_adult_out = !too).1?;
        self.forget_left_out(games)
    }

    fn may_ask(&self, game: &GameView) -> bool {
        !(game.adult && self.0.book.read(|book| book.leave_adult_out))
    }

    fn forget_left_out(&self, games: &[GameView]) -> Result<()> {
        let gone: Vec<&str> = games
            .iter()
            .filter(|game| !self.may_ask(game))
            .map(|game| game.id.as_str())
            .collect();
        if !gone.is_empty() {
            let forget = |book: &mut Book| book.games.retain(|id, _| !gone.contains(&id.as_str()));
            self.0.book.change(forget).1?;
            self.0.gallery.forget(&gone)?;
            self.empty_covers(|id| gone.contains(&id))?;
        }
        Ok(())
    }

    /// Look the games of `library` up on a thread of its own: those that SUL does not know yet, or with `again` all of them. Nothing
    /// happens without a key, or while it is looking already.
    pub fn look_up(
        &self,
        library: impl Library + 'static,
        games: Vec<GameView>,
        again: bool,
        now: u64,
    ) {
        if let Some(run) = self.begin(&library, games, again, now) {
            let online = self.clone();
            std::thread::spawn(move || online.go(&run, now, &library));
        }
    }

    pub fn stop(&self) {
        if let Some(run) = lock(&self.0.run).as_ref() {
            run.stop.store(true, Ordering::SeqCst);
        }
    }

    /// None when there is nothing to do.
    fn begin(
        &self,
        library: &dyn Library,
        games: Vec<GameView>,
        again: bool,
        now: u64,
    ) -> Option<Arc<Run>> {
        let mut current = lock(&self.0.run);
        let busy = |run: &Arc<Run>| !run.ended.load(Ordering::SeqCst) && !run.stopped();
        if current.as_ref().is_some_and(busy) {
            return None;
        }
        // A game can have been marked as one for adults since the last time.
        if let Err(problem) = self.forget_left_out(&games) {
            tracing::warn!("{problem}");
        }
        let key = self.key().ok()?;
        let games: Vec<GameView> = games.into_iter().filter(|g| self.may_ask(g)).collect();
        let wanted = |book: &Book| {
            let wanted = games.iter().filter(|game| book.wants(game, again, now));
            wanted.cloned().collect::<Vec<_>>()
        };
        let ask = self.0.book.read(wanted);
        let needs_cover = |game| self.missing_cover(library, game).is_some();
        if ask.is_empty() && !games.iter().any(needs_cover) {
            *current = None;
            return None;
        }
        let progress = Progress::Looking {
            done: 0,
            of: ask.len(),
        };
        let run = Arc::new(Run {
            key,
            games,
            ask,
            stop: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            progress: Mutex::new(progress),
        });
        *current = Some(run.clone());
        Some(run)
    }

    fn go(&self, run: &Run, now: u64, library: &dyn Library) {
        let said = self
            .find(run, now, library)
            .and_then(|marked| self.fetch_covers(run, library, &marked));
        *lock(&run.progress) = match said {
            _ if run.stopped() => Progress::Idle,
            Ok(()) if run.ask.is_empty() => Progress::Idle,
            Ok(()) => Progress::Ended { at: now },
            Err(problem) => Progress::Failed {
                message: problem.to_string(),
            },
        };
        run.ended.store(true, Ordering::SeqCst);
    }

    /// Gives the games that turned out to be for adults.
    fn find(&self, run: &Run, now: u64, library: &dyn Library) -> Result<Vec<String>> {
        run.go_on()?;
        let apps: Vec<u32> = run
            .ask
            .iter()
            .filter_map(|game| game.steam_app_id)
            .collect();
        let of_steam = self.0.igdb.of_steam(&run.key, &apps)?;
        let mut marked = Vec::new();
        for games in run.ask.chunks(AT_ONCE) {
            let mut said = Vec::new();
            for game in games {
                run.go_on()?;
                said.push((game, self.which(run, game, &of_steam)?));
            }
            self.write_down(run, said, now)?;
            marked.extend(self.mark(library, games));
            if let Progress::Looking { done, .. } = &mut *lock(&run.progress) {
                *done += games.len();
            }
        }
        Ok(marked)
    }

    /// Tell the library which of these games are erotic. Gives those that it did not count among the ones for adults before.
    fn mark(&self, library: &dyn Library, games: &[GameView]) -> Vec<String> {
        let said: Vec<(String, bool)> = self.0.book.read(|book| {
            let known = |game: &GameView| match &book.games.get(&game.id)?.found {
                Found::Game { page, .. } => Some((game.id.clone(), page.adult)),
                _ => Some((game.id.clone(), false)),
            };
            games.iter().filter_map(known).collect()
        });
        library.mark(&said)
    }

    /// Which game on IGDB it is.
    fn which(&self, run: &Run, game: &GameView, of_steam: &[(u32, u64)]) -> Result<Said> {
        if let Some(id) = self.0.book.read(|book| book.chosen(&game.id)) {
            return Ok(Said::One {
                of: vec![id],
                chosen: true,
            });
        }
        let same = |(app, _): &&(u32, u64)| Some(*app) == game.steam_app_id;
        let of: Vec<u64> = of_steam.iter().filter(same).map(|(_, id)| *id).collect();
        let one = |of| Said::One { of, chosen: false };
        if !of.is_empty() {
            return Ok(one(of));
        }
        let hits = self.0.igdb.named(&run.key, &game.name)?;
        Ok(match choose::by_name(&game.name, hits) {
            Choice::One(id) => one(vec![id]),
            Choice::Several(hits) => Said::Found(Found::Several { hits }),
            Choice::Nothing => Said::Found(Found::Nothing),
        })
    }

    /// Read the pages of the games that were found, and write everything down in one go.
    fn write_down(&self, run: &Run, said: Vec<(&GameView, Said)>, now: u64) -> Result<()> {
        let of = |said: &Said| match said {
            Said::One { of, .. } => of.clone(),
            Said::Found(_) => Vec::new(),
        };
        let ids: Vec<u64> = said.iter().flat_map(|(_, said)| of(said)).collect();
        let pages = self.0.igdb.pages(&run.key, &ids)?;
        let write = |book: &mut Book| {
            for (game, said) in said {
                let decided = book.chosen(&game.id).is_some() || !book.wants(game, true, now);
                let found = match said {
                    Said::One { of, chosen } => {
                        let pages = pages.iter().filter(|page| of.contains(&page.id));
                        match choose::of_steam(&game.name, pages) {
                            Some(page) if chosen || !decided => Found::Game {
                                page: Box::new(page.clone()),
                                chosen,
                            },
                            // What the owner chose stays, even when IGDB does not know it any more.
                            _ if decided => continue,
                            _ => Found::Nothing,
                        }
                    }
                    // The owner chose one meanwhile.
                    Said::Found(_) if decided => continue,
                    Said::Found(found) => found,
                };
                book.put(&game.id, found, now);
            }
        };
        // Looked at while the book is locked, so nothing is written after it was emptied.
        self.0
            .book
            .change(|book| {
                if !run.stopped() {
                    write(book);
                }
            })
            .1?;
        Ok(())
    }

    /// The page still shows those that were `marked` just now among the others. Theirs come with the next look-up.
    fn fetch_covers(&self, run: &Run, library: &dyn Library, marked: &[String]) -> Result<()> {
        for game in run.games.iter().filter(|game| !marked.contains(&game.id)) {
            let Some(cover) = self.missing_cover(library, game) else {
                continue;
            };
            run.go_on()?;
            self.fetch_cover(&game.id, &cover, || run.stopped())?;
        }
        Ok(())
    }

    /// The cover to fetch for a game that has no picture.
    fn missing_cover(&self, library: &dyn Library, game: &GameView) -> Option<String> {
        let cover = self.0.book.read(|book| book.new_cover(&game.id))?;
        (!library.has_picture(&game.id)).then_some(cover)
    }

    /// Without its cover a game is still found, so only a line that is dead is a problem here.
    fn fetch_cover(&self, id: &str, cover: &str, stopped: impl Fn() -> bool) -> Result<()> {
        let bytes = match self.0.igdb.picture(cover, Shows::Cover, Size::Large) {
            Ok(bytes) => bytes,
            Err(trouble @ Trouble::NoAnswer(_)) => return Err(trouble.into()),
            Err(trouble) => {
                tracing::warn!("a cover did not come: {trouble}");
                Vec::new()
            }
        };
        let Some(file) = self.cover_file(id) else {
            return Ok(());
        };
        let _files = lock(&self.0.files);
        if stopped() {
            return Err(Problem::Stopped);
        }
        atomic_write(&ProtectedRoots::new(), &file, &bytes)?;
        let fetched = |book: &mut Book| {
            if let Some(known) = book.games.get_mut(id) {
                known.cover = Some(cover.to_owned());
            }
        };
        self.0.book.change(fetched).1?;
        Ok(())
    }

    /// The ids of games are letters, digits, `-` and `_`. Anything else is not one.
    fn cover_file(&self, id: &str) -> Option<PathBuf> {
        let proper = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        (!id.is_empty() && id.bytes().all(proper)).then(|| self.0.covers.join(format!("{id}.jpg")))
    }

    /// Empty these covers. The files stay: nothing of SUL deletes files outside the quarantine.
    fn empty_covers(&self, which: impl Fn(&str) -> bool) -> Result<()> {
        let _files = lock(&self.0.files);
        let Ok(inside) = std::fs::read_dir(&self.0.covers) else {
            return Ok(());
        };
        for file in inside.flatten().map(|entry| entry.path()) {
            let of_a_game = file.extension().is_some_and(|kind| kind == "jpg");
            let id = file.file_stem().unwrap_or_default().to_string_lossy();
            if of_a_game && which(&id) {
                atomic_write(&ProtectedRoots::new(), &file, &[])?;
            }
        }
        Ok(())
    }

    /// The cover that was fetched for a game.
    pub fn cover(&self, id: &str) -> Option<Vec<u8>> {
        pictures::read(&self.cover_file(id)?)
    }

    pub fn of(&self, game: &GameView) -> OnlineGame {
        let left_out = !self.may_ask(game);
        let found = self
            .0
            .book
            .read(|book| book.games.get(&game.id).map(|known| known.found.clone()));
        match found {
            _ if left_out => OnlineGame::NotAsked { why: Why::LeftOut },
            Some(Found::Game { page, chosen }) => OnlineGame::Known { page, chosen },
            Some(Found::Several { hits }) => OnlineGame::Several { hits },
            Some(Found::Nothing) => OnlineGame::Unknown,
            Some(Found::NoneOfThese) => OnlineGame::NoneOfThese,
            None if self.key().is_ok() => OnlineGame::NotAsked { why: Why::NotYet },
            None => OnlineGame::NotAsked { why: Why::NoKey },
        }
    }

    /// What IGDB finds for a name that the owner typed.
    pub fn search(&self, name: &str) -> Result<Vec<Hit>> {
        Ok(self.0.igdb.named(&self.key()?, name)?)
    }

    /// The cover of a game that IGDB found, small.
    pub fn small_cover(&self, cover: &str) -> Result<Vec<u8>> {
        self.key()?;
        Ok(self.0.igdb.picture(cover, Shows::Cover, Size::Small)?)
    }

    /// The pictures that IGDB has of a game, for the owner to choose from.
    pub fn pictures(&self, game: &GameView) -> Result<Vec<OnlinePicture>> {
        if !self.may_ask(game) {
            return Err(Problem::LeftOut);
        }
        self.key()?;
        let OnlineGame::Known { page, .. } = self.of(game) else {
            return Ok(Vec::new());
        };
        let shows = |shows| move |id| OnlinePicture { id, shows };
        let covers = page.cover.into_iter().map(shows(Shows::Cover));
        let artworks = page.artworks.into_iter().map(shows(Shows::Artwork));
        let screenshots = page.screenshots.into_iter().map(shows(Shows::Screenshot));
        Ok(covers.chain(artworks).chain(screenshots).collect())
    }

    /// One of these pictures.
    pub fn picture(&self, game: &GameView, id: &str, size: Size) -> Result<Vec<u8>> {
        let mut all = self.pictures(game)?.into_iter();
        let one = all.find(|one| one.id == id);
        let one = one.ok_or(Problem::NoPicture(Site::Igdb))?;
        Ok(self.0.igdb.picture(&one.id, one.shows, size)?)
    }

    /// What the makers of a game write about it on Steam: the newest posts, or with `until` those that are not newer than that. SUL
    /// keeps none of it.
    pub fn news(&self, game: &GameView, until: Option<u64>) -> Result<GameNews> {
        let nowhere = |why| Ok(GameNews::Nowhere { why });
        if !self.may_ask(game) {
            return nowhere(WhyNoNews::LeftOut);
        }
        let (apps, found) = match (game.steam_app_id, self.of(game)) {
            (Some(app), _) => (vec![app], None),
            (None, OnlineGame::Known { page, .. }) => match self.key() {
                Err(Problem::NoKey(_)) => return nowhere(WhyNoNews::NoKey),
                key => (self.in_steam(&key?, page.id)?, Some(page.name)),
            },
            (None, OnlineGame::NotAsked { why: Why::NotYet }) => {
                return nowhere(WhyNoNews::NotYet);
            }
            (None, OnlineGame::NotAsked { .. }) => return nowhere(WhyNoNews::NoKey),
            (None, _) => return nowhere(WhyNoNews::NotFound),
        };
        let Some(first) = apps.first().copied() else {
            return nowhere(WhyNoNews::NotOnSteam);
        };
        // It can have more than one number there, such as one for a trial version.
        for app in apps {
            let Posts { posts, older } = self.0.news.of(app, until)?;
            if !posts.is_empty() {
                return Ok(GameNews::Here {
                    app,
                    found,
                    posts,
                    older,
                });
            }
        }
        Ok(GameNews::Here {
            app: first,
            found,
            posts: Vec::new(),
            older: None,
        })
    }

    fn in_steam(&self, key: &Key, id: u64) -> Result<Vec<u32>> {
        if let Some(apps) = lock(&self.0.in_steam).get(&id) {
            return Ok(apps.clone());
        }
        let apps = self.0.igdb.in_steam(key, id)?;
        lock(&self.0.in_steam).insert(id, apps.clone());
        Ok(apps)
    }

    /// The owner says which game on IGDB a game of `library` is, or with `None` that it is not there.
    pub fn choose(
        &self,
        library: &dyn Library,
        game: &GameView,
        id: Option<u64>,
        now: u64,
    ) -> Result<OnlineGame> {
        if !self.may_ask(game) {
            return Err(Problem::LeftOut);
        }
        let found = match id {
            None => Found::NoneOfThese,
            Some(id) => {
                let page = self.0.igdb.pages(&self.key()?, &[id])?.pop();
                Found::Game {
                    page: Box::new(page.ok_or(Problem::Gone(Site::Igdb))?),
                    chosen: true,
                }
            }
        };
        self.0
            .book
            .change(|book| {
                book.put(&game.id, found, now);
                // Another game has another cover.
                if let Some(known) = book.games.get_mut(&game.id) {
                    known.cover = None;
                }
            })
            .1?;
        self.empty_covers(|id| id == game.id)?;
        let marked = self.mark(library, std::slice::from_ref(game));
        let cover = self.0.book.read(|book| book.new_cover(&game.id));
        if let Some(cover) = cover.filter(|_| marked.is_empty()) {
            // The next look-up tries again.
            if let Err(problem) = self.fetch_cover(&game.id, &cover, || false) {
                tracing::warn!("a cover did not come: {problem}");
            }
        }
        Ok(self.of(game))
    }

    /// Keep a key for SteamGridDB, once it has taken it.
    pub fn save_fan_key(&self, text: &str) -> Result<()> {
        self.0.gallery.save_key(text)
    }

    /// Remove it, and forget which games the owner chose there.
    pub fn remove_fan_key(&self) -> Result<()> {
        self.0.gallery.remove_key()
    }

    /// The fan art of a game: the first pictures, or `more` of them than were offered until now.
    pub fn fan_art(&self, game: &GameView, more: bool) -> Result<FanArt> {
        if !self.may_ask(game) {
            return Ok(FanArt::NotAsked { why: Why::LeftOut });
        }
        self.0.gallery.of(game, &self.best_name(game), more)
    }

    /// A game that is not from Steam is often only a folder. What IGDB calls it is the better name to look for.
    fn best_name(&self, game: &GameView) -> String {
        match self.of(game) {
            OnlineGame::Known { page, .. } => page.name,
            _ => game.name.clone(),
        }
    }

    /// The games that SteamGridDB finds for a name that the owner typed.
    pub fn fan_games(&self, name: &str) -> Result<Vec<Hit>> {
        self.0.gallery.named(name)
    }

    /// The owner says which game on SteamGridDB it is, or with none that SUL is to find it by itself. Gives its fan art.
    pub fn choose_fan_game(&self, game: &GameView, id: Option<u64>) -> Result<FanArt> {
        if !self.may_ask(game) {
            return Err(Problem::LeftOut);
        }
        self.0.gallery.choose(game, &self.best_name(game), id)
    }

    /// One of the pictures that were offered for a game.
    pub fn fan_picture(&self, game: &GameView, id: u64, size: Size) -> Result<Vec<u8>> {
        if !self.may_ask(game) {
            return Err(Problem::LeftOut);
        }
        self.0.gallery.picture(game, id, size)
    }

    pub fn cards(&self) -> Cards {
        let mut cards = Cards::default();
        self.0.book.read(|book| {
            for (id, known) in &book.games {
                match &known.found {
                    Found::Game { page, .. } => {
                        let kinds = [&page.kinds[..], &page.modes].concat();
                        cards.kinds.insert(id.clone(), kinds);
                    }
                    Found::Several { .. } => cards.unclear.push(id.clone()),
                    _ => {}
                }
            }
        });
        cards
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};
    use sul_launcher::capability::Status;
    use sul_launcher::registry::GameSource;

    use super::*;
    use crate::place::Place;
    use crate::testkit::{FAN_KEY, ID, MadeUp, MadeUpVault, PROOF, answer, grid, key};

    const NOW: u64 = 1_800_000_000;

    pub(crate) fn game(id: &str, name: &str) -> GameView {
        GameView {
            id: id.to_owned(),
            name: name.to_owned(),
            install_dir: String::new(),
            source: GameSource::Folder,
            store_id: None,
            publisher: None,
            steam_app_id: None,
            present: true,
            headline: Status::Experimental,
            launcher: None,
            kind: None,
            adult: false,
            adult_by_owner: false,
        }
    }

    pub(crate) fn of_steam(app: u32, name: &str) -> GameView {
        GameView {
            steam_app_id: Some(app),
            source: GameSource::Steam,
            ..game(&format!("steam-{app}"), name)
        }
    }

    fn adult(id: &str, name: &str) -> GameView {
        GameView {
            adult: true,
            ..game(id, name)
        }
    }

    fn igdb_game(id: u64, name: &str) -> Value {
        json!({
            "id": id, "name": name, "game_type": { "id": 0, "type": "Main Game" },
            "genres": [{ "id": 1, "name": "Cooking" }], "game_modes": [{ "id": 1, "name": "Single player" }],
            "cover": { "id": id, "image_id": format!("co{id}") },
        })
    }

    /// A library that counts games among those for adults as it is told. `has_picture` can also do something while SUL looks games up.
    struct Shelf<F> {
        has_picture: F,
        adults: Mutex<Vec<String>>,
    }

    fn shelf<F: Fn(&str) -> bool>(has_picture: F) -> Shelf<F> {
        Shelf {
            has_picture,
            adults: Mutex::default(),
        }
    }

    impl<F: Fn(&str) -> bool + Send> Library for Shelf<F> {
        fn has_picture(&self, id: &str) -> bool {
            (self.has_picture)(id)
        }

        fn mark(&self, said: &[(String, bool)]) -> Vec<String> {
            let mut adults = lock(&self.adults);
            let before = adults.clone();
            adults.retain(|id| !said.contains(&(id.clone(), false)));
            let now = said.iter().filter(|(_, adult)| *adult);
            let turned: Vec<String> = now
                .map(|(id, _)| id.clone())
                .filter(|id| !before.contains(id))
                .collect();
            adults.extend(turned.clone());
            turned
        }
    }

    struct Desk {
        dir: tempfile::TempDir,
        net: Arc<MadeUp>,
        vault: Arc<MadeUpVault>,
        online: Online,
    }

    impl Desk {
        fn new(net: MadeUp, vault: MadeUpVault) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let (net, vault) = (Arc::new(net), Arc::new(vault));
            let online = open(dir.path(), &net, &vault);
            Self {
                dir,
                net,
                vault,
                online,
            }
        }

        fn with_key(net: MadeUp) -> Self {
            Self::new(net, MadeUpVault::with_key())
        }

        /// SUL was closed and opened again.
        fn again(self) -> Self {
            Self {
                online: open(self.dir.path(), &self.net, &self.vault),
                ..self
            }
        }

        /// Look the games up, and wait until that is done.
        fn look_up(&self, games: &[GameView]) -> Progress {
            self.look_up_at(games, false, NOW)
        }

        fn look_up_at(&self, games: &[GameView], again: bool, now: u64) -> Progress {
            let library = shelf(|_| false);
            if let Some(run) = self.online.begin(&library, games.to_vec(), again, now) {
                self.online.go(&run, now, &library);
            }
            self.online.view().progress
        }

        /// Whether a look-up begins for these games of a library without pictures.
        fn has_work(&self, games: &[GameView], again: bool) -> bool {
            let library = shelf(|_| false);
            let run = self.online.begin(&library, games.to_vec(), again, NOW);
            run.is_some()
        }

        fn choose(&self, game: &GameView, id: Option<u64>) -> Result<OnlineGame> {
            self.online.choose(&shelf(|_| false), game, id, NOW)
        }

        fn asked(&self) -> Vec<Place> {
            self.net.heard().iter().map(|heard| heard.to).collect()
        }

        fn found(&self, game: &GameView) -> String {
            match self.online.of(game) {
                OnlineGame::Known { page, .. } => page.name,
                other => format!("{other:?}"),
            }
        }
    }

    fn open(folder: &Path, net: &Arc<MadeUp>, vault: &Arc<MadeUpVault>) -> Online {
        let igdb = Igdb::with_wait(net.clone(), |_| {});
        let news = News::new(net.clone());
        let vaults = (Box::new(vault.clone()), Box::new(vault.clone()));
        let gallery = Gallery::open(folder, net.clone(), vaults.1).unwrap();
        Online::with(folder, igdb, news, vaults.0, gallery).unwrap()
    }

    #[test]
    fn games_are_found_by_their_number_in_steam_and_else_by_their_name() {
        let net = MadeUp::new([
            igdb_game(1, "Soup Quest"),
            igdb_game(2, "Soup Quest: Spoons"),
            igdb_game(3, "Stew"),
            igdb_game(4, "Broth"),
        ])
        .in_steam(&[(100, 2), (100, 1), (300, 4)]);
        let desk = Desk::with_key(net);
        let games = [
            of_steam(100, "Soup Quest"),
            of_steam(200, "Stew"),
            of_steam(300, "Called Otherwise"),
            game("folder-broth", "broth"),
            game("folder-toast", "Toast"),
        ];
        assert_eq!(desk.look_up(&games), Progress::Ended { at: NOW });
        assert_eq!(
            games.each_ref().map(|g| desk.found(g))[..4],
            ["Soup Quest", "Stew", "Broth", "Broth"]
        );
        assert_eq!(desk.online.of(&games[4]), OnlineGame::Unknown);
        let view = desk.online.view();
        assert_eq!((view.known, view.unclear, view.unknown), (4, 0, 1));
        let kinds = desk.online.cards().kinds;
        assert_eq!(kinds.len(), 4);
        assert_eq!(kinds["folder-broth"], ["Cooking", "Singleplayer"]);
    }

    #[test]
    fn what_was_found_is_there_after_a_restart_and_is_not_asked_for_again() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let (stew, toast) = (game("a", "Stew"), game("b", "Toast"));
        desk.look_up(&[stew.clone(), toast.clone()]);
        desk.net.heard();
        let desk = desk.again();
        assert_eq!(desk.found(&stew), "Stew");
        assert_eq!(desk.look_up(&[stew.clone(), toast.clone()]), Progress::Idle);
        assert_eq!(desk.asked(), []);

        // A new game is asked for alone.
        let broth = game("c", "Broth");
        desk.look_up(&[stew.clone(), toast, broth]);
        let heard = desk.net.heard();
        let searches: Vec<&str> = heard
            .iter()
            .filter_map(|h| h.text.strip_prefix("search "))
            .collect();
        assert_eq!(searches.len(), 1);
        assert!(searches[0].starts_with("\"Broth\""));

        // After some months what IGDB says may have changed.
        desk.look_up_at(std::slice::from_ref(&stew), false, NOW + FRESH_FOR);
        assert_eq!(desk.asked(), []);
        desk.look_up_at(std::slice::from_ref(&stew), false, NOW + FRESH_FOR + 1);
        assert!(desk.asked().contains(&Place::Igdb));
        desk.look_up_at(&[stew], true, NOW + FRESH_FOR + 2);
        assert!(desk.asked().contains(&Place::Igdb));
    }

    #[test]
    fn without_a_key_nothing_is_asked() {
        let desk = Desk::new(MadeUp::new([igdb_game(3, "Stew")]), MadeUpVault::default());
        let stew = game("a", "Stew");
        assert!(!desk.has_work(std::slice::from_ref(&stew), true));
        assert_eq!(
            desk.online.of(&stew),
            OnlineGame::NotAsked { why: Why::NoKey }
        );
        assert!(!desk.online.view().key);
        assert!(matches!(desk.online.search("Stew"), Err(Problem::NoKey(_))));
        let cover = desk.online.small_cover("co3");
        assert!(matches!(cover, Err(Problem::NoKey(_))));
        assert_eq!(desk.asked(), []);
    }

    #[test]
    fn a_game_that_is_offered_shows_its_cover_small() {
        let desk = Desk::with_key(MadeUp::default());
        desk.online.small_cover("co3").unwrap();
        let path = desk.net.heard().remove(0).path;
        assert_eq!(path, "/igdb/image/upload/t_cover_small_2x/co3.jpg");
    }

    /// A game with every kind of picture that IGDB has.
    fn with_pictures(id: u64, name: &str) -> Value {
        let mut game = igdb_game(id, name);
        game["artworks"] = json!([{ "id": 1, "image_id": format!("ar{id}") }]);
        game["screenshots"] =
            json!([{ "id": 1, "image_id": "sc1" }, { "id": 2, "image_id": "sc2" }]);
        game
    }

    #[test]
    fn the_official_pictures_of_a_game_can_be_chosen_from() {
        let desk = Desk::with_key(MadeUp::new([with_pictures(3, "Stew")]));
        let stew = game("a", "Stew");
        assert_eq!(desk.online.pictures(&stew).unwrap(), []);
        desk.look_up(std::slice::from_ref(&stew));
        let offered = desk.online.pictures(&stew).unwrap();
        let offered: Vec<_> = offered.iter().map(|p| (p.id.as_str(), p.shows)).collect();
        assert_eq!(
            offered,
            [
                ("co3", Shows::Cover),
                ("ar3", Shows::Artwork),
                ("sc1", Shows::Screenshot),
                ("sc2", Shows::Screenshot),
            ]
        );
        desk.net.heard();
        for (id, small, large) in [
            ("co3", "cover_small_2x", "cover_big_2x"),
            ("ar3", "screenshot_med", "1080p"),
            ("sc2", "screenshot_med", "1080p"),
        ] {
            for (size, name) in [(Size::Small, small), (Size::Large, large)] {
                let bytes = desk.online.picture(&stew, id, size).unwrap();
                assert!(pictures::is_picture(&bytes));
                let path = desk.net.heard().remove(0).path;
                assert_eq!(path, format!("/igdb/image/upload/t_{name}/{id}.jpg"));
            }
        }
    }

    #[test]
    fn a_picture_is_asked_for_only_when_it_is_one_of_the_game() {
        let net = MadeUp::new([with_pictures(3, "Stew"), with_pictures(4, "Broth")]);
        let desk = Desk::with_key(net);
        let games = [game("a", "Stew"), adult("b", "Broth")];
        desk.look_up(&games);
        desk.net.heard();
        for id in ["co4", "", "../co3"] {
            let said = desk.online.picture(&games[0], id, Size::Small);
            assert!(matches!(said, Err(Problem::NoPicture(_))), "{id}: {said:?}");
        }
        assert_eq!(desk.online.pictures(&games[1]).unwrap().len(), 4);

        desk.online.adult_too(false, &games).unwrap();
        let said = desk.online.pictures(&games[1]);
        assert!(matches!(said, Err(Problem::LeftOut)), "{said:?}");
        let said = desk.online.picture(&games[1], "co4", Size::Large);
        assert!(matches!(said, Err(Problem::LeftOut)), "{said:?}");

        // Without a key SUL does not go there, although it still knows the game.
        desk.online.remove_key(false).unwrap();
        assert_eq!(desk.found(&games[0]), "Stew");
        let said = desk.online.pictures(&games[0]);
        assert!(matches!(said, Err(Problem::NoKey(_))), "{said:?}");
        let said = desk.online.picture(&games[0], "co3", Size::Small);
        assert!(matches!(said, Err(Problem::NoKey(_))), "{said:?}");
        assert_eq!(desk.asked(), []);
    }

    /// A game as SteamGridDB has it, with two pictures.
    fn fan_game(id: u64, name: &str) -> Value {
        let grids = [id * 10, id * 10 + 1].map(|id| grid(id, 512, 512));
        json!({ "id": id, "name": name, "types": ["steam"], "verified": true, "grids": grids })
    }

    /// The numbers of the pictures that are offered.
    fn offered(art: &FanArt) -> Vec<u64> {
        match art {
            FanArt::Known { pictures, .. } => pictures.iter().map(|one| one.id).collect(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn fan_art_needs_only_its_own_key() {
        let desk = Desk::new(MadeUp::default(), MadeUpVault::default().with_fan_key());
        desk.net.has_fan_art([fan_game(5, "Stew")]);
        let view = desk.online.view();
        assert_eq!((view.key, view.fan_key), (false, true));
        let stew = game("a", "Stew");
        assert_eq!(
            offered(&desk.online.fan_art(&stew, false).unwrap()),
            [50, 51]
        );
        let bytes = desk.online.fan_picture(&stew, 51, Size::Small).unwrap();
        assert!(pictures::is_picture(&bytes));
        assert_eq!(desk.online.fan_games("stew").unwrap()[0].id, 5);
        let chosen = desk.online.choose_fan_game(&stew, Some(5)).unwrap();
        assert!(matches!(chosen, FanArt::Known { chosen: true, .. }));

        desk.online.remove_fan_key().unwrap();
        assert!(!desk.online.view().fan_key);
        let none = FanArt::NotAsked { why: Why::NoKey };
        assert_eq!(desk.online.fan_art(&stew, false).unwrap(), none);
        desk.online.save_fan_key(FAN_KEY).unwrap();
        assert!(desk.online.view().fan_key);
    }

    #[test]
    fn each_key_goes_by_itself() {
        let vault = MadeUpVault::with_key().with_fan_key();
        let desk = Desk::new(MadeUp::new([igdb_game(3, "Stew")]), vault);
        desk.net.has_fan_art([fan_game(5, "Stew")]);
        let stew = game("a", "Stew");
        desk.look_up(std::slice::from_ref(&stew));
        desk.online.choose_fan_game(&stew, Some(5)).unwrap();
        let desk = desk.again();
        let chosen = |desk: &Desk| match desk.online.fan_art(&stew, false).unwrap() {
            FanArt::Known { chosen, .. } => chosen,
            other => panic!("{other:?}"),
        };
        desk.online.remove_key(true).unwrap();
        let view = desk.online.view();
        assert_eq!((view.key, view.fan_key, view.known), (false, true, 0));
        assert!(chosen(&desk));

        desk.online.save_key(ID, PROOF).unwrap();
        desk.look_up(std::slice::from_ref(&stew));
        desk.online.remove_fan_key().unwrap();
        let view = desk.online.view();
        assert_eq!((view.key, view.fan_key, view.known), (true, false, 1));
    }

    #[test]
    fn fan_art_is_looked_for_under_the_name_that_igdb_knows() {
        let net = MadeUp::new([igdb_game(3, "Soup Quest")]);
        let desk = Desk::new(net, MadeUpVault::with_key().with_fan_key());
        desk.net
            .has_fan_art([fan_game(5, "Soup Quest"), fan_game(6, "SQ")]);
        let soup = game("a", "SQ");
        assert_eq!(
            offered(&desk.online.fan_art(&soup, false).unwrap()),
            [60, 61]
        );
        desk.choose(&soup, Some(3)).unwrap();
        assert_eq!(
            offered(&desk.online.fan_art(&soup, false).unwrap()),
            [50, 51]
        );
        // The owner can still say that it is another one, and take that back.
        let art = desk.online.choose_fan_game(&soup, Some(6)).unwrap();
        assert_eq!(offered(&art), [60, 61]);
        let art = desk.online.choose_fan_game(&soup, None).unwrap();
        assert_eq!(offered(&art), [50, 51]);
    }

    #[test]
    fn fan_art_for_games_for_adults_is_left_out_with_them() {
        let desk = Desk::new(MadeUp::default(), MadeUpVault::default().with_fan_key());
        desk.net
            .has_fan_art([fan_game(5, "Stew"), fan_game(6, "Broth")]);
        let games = [game("a", "Stew"), adult("b", "Broth")];
        for game in &games {
            desk.online.choose_fan_game(game, Some(5)).unwrap();
        }
        desk.net.heard();

        desk.online.adult_too(false, &games).unwrap();
        let left_out = FanArt::NotAsked { why: Why::LeftOut };
        assert_eq!(desk.online.fan_art(&games[1], false).unwrap(), left_out);
        let said = desk.online.choose_fan_game(&games[1], Some(6));
        assert!(matches!(said, Err(Problem::LeftOut)), "{said:?}");
        let said = desk.online.fan_picture(&games[1], 50, Size::Large);
        assert!(matches!(said, Err(Problem::LeftOut)), "{said:?}");
        assert_eq!(desk.asked(), []);

        // What the owner chose for them is forgotten. The rest stays.
        desk.online.adult_too(true, &games).unwrap();
        assert_eq!(
            offered(&desk.online.fan_art(&games[1], false).unwrap()),
            [60, 61]
        );
        let other = desk.online.fan_art(&games[0], false).unwrap();
        assert!(matches!(other, FanArt::Known { chosen: true, .. }));
    }

    /// This many posts about a game, the newest first.
    fn posts(many: u64) -> Vec<Value> {
        let post = |n: u64| {
            json!({
                "title": format!("Patch 1.{n}"), "contents": "Soup", "date": 1_000 + n,
                "feedname": "steam_community_announcements",
            })
        };
        (0..many).rev().map(post).collect()
    }

    /// The number in Steam's shop and the title of the newest post, or why there is none.
    fn newest(desk: &Desk, game: &GameView) -> Result<(u32, Option<String>), WhyNoNews> {
        match desk.online.news(game, None).unwrap() {
            GameNews::Here { app, posts, .. } => Ok((app, posts.first().map(|p| p.title.clone()))),
            GameNews::Nowhere { why } => Err(why),
        }
    }

    /// The name of the game that SUL took this one for.
    fn taken_for(desk: &Desk, game: &GameView) -> Option<String> {
        match desk.online.news(game, None).unwrap() {
            GameNews::Here { found, .. } => found,
            GameNews::Nowhere { why } => panic!("{why:?}"),
        }
    }

    #[test]
    fn what_is_written_about_a_game_from_steam_needs_no_key() {
        let net = MadeUp::default().with_posts(100, posts(150));
        let desk = Desk::new(net, MadeUpVault::default());
        let quest = of_steam(100, "Soup Quest");
        assert_eq!(
            newest(&desk, &quest),
            Ok((100, Some("Patch 1.149".to_owned())))
        );
        assert_eq!(desk.asked(), [Place::SteamNews]);

        let GameNews::Here { posts, older, .. } = desk.online.news(&quest, None).unwrap() else {
            panic!("no posts");
        };
        let GameNews::Here {
            posts: rest,
            older: none,
            ..
        } = desk.online.news(&quest, older).unwrap()
        else {
            panic!("no older posts");
        };
        assert_eq!((posts.len() + rest.len(), none), (150, None));
        assert_eq!(rest.last().unwrap().title, "Patch 1.0");

        // Its makers wrote nothing there.
        assert_eq!(newest(&desk, &of_steam(200, "Stew")), Ok((200, None)));
        // Its number says which one it is.
        assert_eq!(taken_for(&desk, &quest), None);
    }

    #[test]
    fn a_game_from_elsewhere_is_found_on_steam_through_igdb() {
        // It has two numbers there, and nothing is written about the first one.
        let net = MadeUp::new([
            igdb_game(3, "Stew"),
            igdb_game(4, "Broth"),
            igdb_game(5, "Toast"),
        ])
        .in_steam(&[(10, 3), (20, 3), (30, 5)])
        .with_posts(20, posts(2));
        let desk = Desk::with_key(net);
        let [stew, broth, toast] =
            [("a", "Stew"), ("b", "Broth"), ("c", "Toast")].map(|(id, name)| game(id, name));
        desk.look_up(&[stew.clone(), broth.clone(), toast.clone()]);
        desk.net.heard();
        assert_eq!(newest(&desk, &stew), Ok((20, Some("Patch 1.1".to_owned()))));
        let steam = [Place::SteamNews, Place::SteamNews];
        assert_eq!(desk.asked(), [Place::Igdb, steam[0], steam[1]]);
        // Its numbers are asked for once.
        newest(&desk, &stew).unwrap();
        assert_eq!(desk.asked(), steam);
        assert_eq!(newest(&desk, &broth), Err(WhyNoNews::NotOnSteam));
        assert_eq!(newest(&desk, &toast), Ok((30, None)));

        // The owner is told which game SUL took it for.
        for (game, name) in [(&stew, "Stew"), (&toast, "Toast")] {
            assert_eq!(taken_for(&desk, game).as_deref(), Some(name));
        }
    }

    #[test]
    fn sul_says_why_it_does_not_know_which_game_on_steam_it_is() {
        let net = MadeUp::new([
            igdb_game(3, "Stew"),
            igdb_game(1, "Pie"),
            igdb_game(2, "Pie"),
        ])
        .in_steam(&[(10, 3)]);
        let desk = Desk::with_key(net);
        let [stew, pie, cake] =
            [("a", "Stew"), ("b", "Pie"), ("c", "Cake")].map(|(id, name)| game(id, name));
        assert_eq!(newest(&desk, &stew), Err(WhyNoNews::NotYet));
        desk.look_up(&[stew.clone(), pie.clone(), cake.clone()]);
        assert!(matches!(desk.online.of(&pie), OnlineGame::Several { .. }));
        desk.net.heard();
        assert_eq!(newest(&desk, &pie), Err(WhyNoNews::NotFound));
        assert_eq!(newest(&desk, &cake), Err(WhyNoNews::NotFound));
        desk.choose(&cake, None).unwrap();
        assert_eq!(newest(&desk, &cake), Err(WhyNoNews::NotFound));
        assert_eq!(desk.asked(), []);

        // What was found stays when the key goes, and is of no use without it.
        newest(&desk, &stew).unwrap();
        desk.online.remove_key(false).unwrap();
        desk.net.heard();
        assert_eq!(newest(&desk, &stew), Err(WhyNoNews::NoKey));
        assert_eq!(newest(&desk, &game("d", "Soup")), Err(WhyNoNews::NoKey));
        assert_eq!(desk.asked(), []);
    }

    #[test]
    fn nothing_is_asked_about_a_game_that_the_owner_leaves_out() {
        let desk = Desk::with_key(MadeUp::default().with_posts(100, posts(1)));
        let spicy = GameView {
            adult: true,
            ..of_steam(100, "Spicy")
        };
        assert_eq!(
            newest(&desk, &spicy),
            Ok((100, Some("Patch 1.0".to_owned())))
        );
        desk.online.adult_too(false, &[]).unwrap();
        desk.net.heard();
        assert_eq!(newest(&desk, &spicy), Err(WhyNoNews::LeftOut));
        assert_eq!(desk.asked(), []);
    }

    #[test]
    fn what_steam_cannot_say_is_a_problem() {
        let desk = Desk::with_key(MadeUp::default());
        desk.net.dies_after(0);
        let said = desk
            .online
            .news(&of_steam(100, "Soup Quest"), None)
            .unwrap_err();
        assert_eq!(
            said.to_string(),
            "api.steampowered.com cannot be reached. Is this PC online?"
        );
    }

    #[test]
    fn a_game_that_sul_found_by_itself_is_looked_for_anew() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew"), igdb_game(4, "Broth")]));
        desk.look_up(&[game("a", "Stew")]);
        // Its folder has another name now.
        let renamed = game("a", "Broth");
        desk.look_up_at(std::slice::from_ref(&renamed), true, NOW + 1);
        let found = desk.online.of(&renamed);
        assert!(matches!(found, OnlineGame::Known { page, chosen: false } if page.id == 4));
    }

    #[test]
    fn a_key_is_kept_only_when_twitch_takes_it() {
        let desk = Desk::new(MadeUp::default(), MadeUpVault::default());
        let wrong = desk
            .online
            .save_key(ID, "00000000001111111111")
            .unwrap_err();
        assert!(
            matches!(wrong, Problem::Trouble(Trouble::KeyRefused)),
            "{wrong}"
        );
        assert!(!desk.online.view().key);
        let half = desk.online.save_key(ID, "0000").unwrap_err();
        assert!(matches!(half, Problem::NotAKey(_)), "{half}");
        assert_eq!(desk.asked(), [Place::TwitchSignIn]);

        desk.online.save_key(ID, PROOF).unwrap();
        assert!(desk.online.view().key);
        // Nothing of it is written into SUL's files.
        for file in std::fs::read_dir(desk.dir.path()).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains(PROOF) && !text.contains(ID), "{text}");
        }
    }

    #[test]
    fn a_removed_key_opens_nothing_any_more() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let stew = game("a", "Stew");
        desk.look_up(std::slice::from_ref(&stew));
        desk.online.remove_key(false).unwrap();
        let kept = lock(&desk.online.0.run).is_some();
        assert!(!kept, "the last look-up had the key, too");
        desk.net.heard();
        assert!(!desk.online.view().key);
        assert!(!desk.has_work(std::slice::from_ref(&stew), true));
        // What SUL knows already stays, unless the owner wants that gone, too.
        assert_eq!(desk.found(&stew), "Stew");
        assert!(desk.online.cover("a").is_some());
        // Not even with the same key does it get in without asking Twitch.
        desk.vault.write(&key()).unwrap();
        desk.look_up_at(std::slice::from_ref(&stew), true, NOW);
        assert_eq!(desk.asked()[0], Place::TwitchSignIn);

        let desk = desk.again();
        std::fs::write(desk.dir.path().join("online-covers/notes.txt"), "mine").unwrap();
        desk.online.remove_key(true).unwrap();
        assert_eq!(
            desk.online.of(&stew),
            OnlineGame::NotAsked { why: Why::NoKey }
        );
        assert_eq!(desk.online.cover("a"), None);
        let desk = desk.again();
        assert_eq!(
            desk.online.of(&stew),
            OnlineGame::NotAsked { why: Why::NoKey }
        );
        assert_eq!(desk.online.cover("a"), None);
        assert_eq!(desk.asked(), []);
        // What SUL did not put there it does not touch.
        let notes = std::fs::read(desk.dir.path().join("online-covers/notes.txt"));
        assert_eq!(notes.unwrap(), b"mine");
    }

    #[test]
    fn a_look_up_that_is_under_way_writes_nothing_after_the_owner_wanted_it_gone() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let stew = game("a", "Stew");
        let begin = || {
            let library = shelf(|_| false);
            let run = desk.online.begin(&library, vec![stew.clone()], false, NOW);
            run.unwrap()
        };
        let run = begin();
        desk.online.remove_key(true).unwrap();
        let said = || vec![(&stew, Said::Found(Found::Nothing))];
        desk.online.write_down(&run, said(), NOW).unwrap();
        assert_eq!(desk.online.view().unknown, 0);

        // The same while the covers come.
        desk.online.save_key(ID, PROOF).unwrap();
        let run = begin();
        let library = shelf(|_| {
            assert_eq!(desk.online.view().known, 1);
            desk.online.remove_key(true).unwrap();
            false
        });
        desk.net.heard();
        desk.online.go(&run, NOW, &library);
        assert_eq!(desk.online.view().known, 0);
        assert_eq!(desk.online.cover("a"), None);
        assert_eq!(desk.online.view().progress, Progress::Idle);
        assert!(!desk.asked().contains(&Place::IgdbPictures));

        // And while one of them is on its way.
        desk.online.save_key(ID, PROOF).unwrap();
        let run = begin();
        let owner = desk.online.clone();
        desk.net.watched(move |heard| {
            if heard.to == Place::IgdbPictures {
                owner.remove_key(true).unwrap();
            }
        });
        desk.online.go(&run, NOW, &shelf(|_| false));
        assert_eq!(desk.online.view().known, 0);
        assert_eq!(desk.online.cover("a"), None);
    }

    #[test]
    fn a_look_up_that_is_under_way_stops_when_the_owner_leaves_games_out() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(4, "Broth")]));
        let games = [adult("b", "Broth")];
        let library = shelf(|_| false);
        let run = desk.online.begin(&library, games.to_vec(), false, NOW);
        desk.online.adult_too(false, &games).unwrap();
        desk.online.go(&run.unwrap(), NOW, &library);
        assert_eq!(desk.asked(), []);
        assert_eq!(desk.online.view().known, 0);
    }

    #[test]
    fn forgetting_what_was_found_does_not_bring_the_games_for_adults_back() {
        let desk = Desk::with_key(MadeUp::default());
        desk.online.adult_too(false, &[]).unwrap();
        desk.online.remove_key(true).unwrap();
        assert!(!desk.online.view().adult_too);
        assert!(!desk.again().online.view().adult_too);
    }

    #[test]
    fn a_locked_safe_place_is_said_and_nothing_is_asked() {
        let desk = Desk::with_key(MadeUp::default());
        *desk.vault.locked.lock().unwrap() = Some(Locked::Windows(5));
        let view = desk.online.view();
        assert!(!view.key);
        assert!(view.problem.unwrap().contains('5'));
        assert!(!desk.has_work(&[game("a", "Stew")], true));
        assert!(matches!(
            desk.online.save_key(ID, PROOF),
            Err(Problem::Locked(_))
        ));
        assert!(matches!(
            desk.online.remove_key(false),
            Err(Problem::Locked(_))
        ));
    }

    #[test]
    fn games_for_adults_are_left_out_when_the_owner_wants_that() {
        let net = MadeUp::new([igdb_game(3, "Stew"), igdb_game(4, "Broth")]);
        let desk = Desk::with_key(net);
        let games = [game("a", "Stew"), adult("b", "Broth")];
        assert!(desk.online.view().adult_too);
        desk.look_up(&games);
        assert_eq!(desk.found(&games[1]), "Broth");
        assert!(desk.online.cover("b").is_some());

        desk.online.adult_too(false, &games).unwrap();
        desk.net.heard();
        assert_eq!(
            desk.online.of(&games[1]),
            OnlineGame::NotAsked { why: Why::LeftOut }
        );
        assert_eq!(desk.online.cover("b"), None);
        assert_eq!(desk.found(&games[0]), "Stew");
        assert!(desk.online.cover("a").is_some());
        assert_eq!(desk.look_up_at(&games[1..], true, NOW), Progress::Idle);
        assert!(matches!(
            desk.choose(&games[1], Some(4)),
            Err(Problem::LeftOut)
        ));
        assert_eq!(desk.asked(), []);

        // It stays so after a restart, also for a game that is marked only now.
        let desk = desk.again();
        assert!(!desk.online.view().adult_too);
        let marked = adult("a", "Stew");
        assert_eq!(
            desk.online.of(&marked),
            OnlineGame::NotAsked { why: Why::LeftOut }
        );
        desk.look_up(&[marked]);
        assert!(!desk.online.cards().kinds.contains_key("a"));
        assert_eq!(desk.asked(), []);

        desk.online.adult_too(true, &games).unwrap();
        desk.look_up(&games);
        assert_eq!(desk.found(&games[1]), "Broth");
    }

    fn erotic(id: u64, name: &str) -> Value {
        let mut game = igdb_game(id, name);
        game["themes"] = json!([{ "id": 42, "name": "Erotic" }]);
        game
    }

    #[test]
    fn a_game_that_igdb_calls_erotic_is_marked_before_its_picture_comes() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew"), erotic(5, "Grown Up")]));
        let games = [game("a", "Stew"), game("b", "Grown Up")];
        let library = shelf(|_| false);
        let look_up = |games: &[GameView]| {
            let run = desk.online.begin(&library, games.to_vec(), false, NOW);
            run.inspect(|run| desk.online.go(run, NOW, &library))
                .is_some()
        };
        assert!(look_up(&games));
        assert_eq!(*lock(&library.adults), ["b"]);
        assert!(desk.online.cover("a").is_some());
        // The page still shows it among the others. It reads its list again and asks once more.
        assert_eq!(desk.online.cover("b"), None);
        let games = [game("a", "Stew"), adult("b", "Grown Up")];
        assert!(look_up(&games));
        assert!(desk.online.cover("b").is_some());

        // Whoever wants those left out has it left out from now on, although SUL had to ask to find out.
        desk.online.adult_too(false, &games).unwrap();
        desk.net.heard();
        assert!(!look_up(&games));
        assert_eq!(desk.asked(), []);
        assert_eq!(*lock(&library.adults), ["b"]);
    }

    #[test]
    fn a_choice_marks_a_game_and_takes_the_mark_back() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew"), erotic(5, "Grown Up")]));
        let library = shelf(|_| false);
        let choose = |game: &GameView, id| {
            desk.online.choose(&library, game, id, NOW).unwrap();
            (
                lock(&library.adults).clone(),
                desk.online.cover("a").is_some(),
            )
        };
        let stew = game("a", "Something");
        assert_eq!(choose(&stew, Some(5)), (vec!["a".to_owned()], false));
        assert_eq!(
            choose(&adult("a", "Something"), Some(5)),
            (vec!["a".to_owned()], true)
        );
        assert_eq!(choose(&stew, Some(3)), (vec![], true));
        choose(&stew, Some(5));
        assert_eq!(choose(&stew, None), (vec![], false));
    }

    #[test]
    fn a_game_that_was_marked_is_forgotten_without_a_key_too() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        desk.look_up(&[game("a", "Stew")]);
        desk.online.adult_too(false, &[]).unwrap();
        desk.online.remove_key(false).unwrap();
        assert!(!desk.has_work(&[adult("a", "Stew")], false));
        assert_eq!(desk.online.view().known, 0);
        assert_eq!(desk.online.cover("a"), None);
    }

    #[test]
    fn when_there_is_doubt_the_owner_chooses_and_that_stays() {
        let net = MadeUp::new([
            igdb_game(3, "Stew"),
            igdb_game(4, "Stew"),
            igdb_game(5, "Pot"),
        ]);
        let desk = Desk::with_key(net);
        let stew = game("a", "Stew");
        desk.look_up(std::slice::from_ref(&stew));
        let OnlineGame::Several { hits } = desk.online.of(&stew) else {
            panic!("{:?}", desk.online.of(&stew));
        };
        assert_eq!(hits.iter().map(|h| h.id).collect::<Vec<_>>(), [3, 4]);
        assert_eq!(desk.online.view().unclear, 1);

        assert_eq!(desk.online.cards().unclear, ["a"]);

        let chosen = desk.choose(&stew, Some(4)).unwrap();
        assert!(matches!(chosen, OnlineGame::Known { page, chosen: true } if page.id == 4));
        assert!(desk.online.cover("a").is_some());
        assert!(desk.online.cards().unclear.is_empty());
        desk.look_up_at(std::slice::from_ref(&stew), true, NOW + 1);
        let still = desk.online.of(&stew);
        assert!(matches!(still, OnlineGame::Known { page, chosen: true } if page.id == 4));

        // What IGDB says about it is read again.
        desk.net.has([igdb_game(4, "Stew Deluxe")]);
        desk.look_up_at(std::slice::from_ref(&stew), true, NOW + 2);
        assert_eq!(desk.found(&stew), "Stew Deluxe");
        // Also when IGDB does not know it any more.
        desk.net.has([igdb_game(3, "Stew"), igdb_game(5, "Pot")]);
        desk.look_up_at(std::slice::from_ref(&stew), true, NOW + 3);
        assert_eq!(desk.found(&stew), "Stew Deluxe");

        // Found under another name.
        let hits = desk.online.search("pot").unwrap();
        assert_eq!(hits.len(), 1);
        desk.choose(&stew, Some(hits[0].id)).unwrap();
        assert_eq!(desk.found(&stew), "Pot");
        // The same once more: its cover is there again.
        desk.choose(&stew, Some(5)).unwrap();
        assert!(desk.online.cover("a").is_some());
    }

    #[test]
    fn what_the_owner_says_while_sul_is_looking_stays() {
        let games = [igdb_game(3, "Stew"), igdb_game(4, "Pot")];
        for id in [Some(4), None] {
            let desk = Desk::with_key(MadeUp::new(games.clone()));
            let stew = game("a", "Stew");
            let library = shelf(|_| false);
            let run = desk.online.begin(&library, vec![stew.clone()], false, NOW);
            let run = run.unwrap();
            let chosen = desk.choose(&stew, id).unwrap();
            for said in [
                Said::One {
                    of: vec![3],
                    chosen: false,
                },
                Said::Found(Found::Nothing),
            ] {
                let said = vec![(&stew, said)];
                desk.online.write_down(&run, said, NOW + 1).unwrap();
                assert_eq!(desk.online.of(&stew), chosen);
            }
        }
    }

    #[test]
    fn none_of_these_is_an_answer_too() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let stew = game("a", "Stew");
        desk.look_up(std::slice::from_ref(&stew));
        let said = desk.choose(&stew, None).unwrap();
        assert_eq!(said, OnlineGame::NoneOfThese);
        assert_eq!(desk.online.cover("a"), None);
        assert_eq!(desk.online.cards(), Cards::default());
        desk.net.heard();
        let desk = desk.again();
        assert_eq!(
            desk.look_up_at(std::slice::from_ref(&stew), true, NOW + FRESH_FOR + 9),
            Progress::Idle
        );
        assert_eq!(desk.asked(), []);
        assert_eq!(desk.online.of(&stew), OnlineGame::NoneOfThese);
    }

    #[test]
    fn a_choice_that_igdb_does_not_know_changes_nothing() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let stew = game("a", "Stew");
        desk.look_up(std::slice::from_ref(&stew));
        assert!(matches!(
            desk.choose(&stew, Some(99)),
            Err(Problem::Gone(_))
        ));
        assert_eq!(desk.found(&stew), "Stew");
    }

    #[test]
    fn a_cover_is_fetched_only_for_a_game_without_a_picture() {
        let net = MadeUp::new([igdb_game(3, "Stew"), igdb_game(4, "Broth")]);
        let desk = Desk::with_key(net);
        let library = shelf(|id| id == "a");
        let games = vec![game("a", "Stew"), game("b", "Broth")];
        let run = desk.online.begin(&library, games, false, NOW).unwrap();
        desk.online.go(&run, NOW, &library);
        assert_eq!(desk.online.cover("a"), None);
        assert!(desk.online.cover("b").is_some());
        let pictures = |desk: &Desk| {
            let heard = desk.net.heard().into_iter();
            let pictures = heard.filter(|h| h.to == Place::IgdbPictures);
            pictures.map(|h| h.path).collect::<Vec<_>>()
        };
        assert_eq!(
            pictures(&desk),
            ["/igdb/image/upload/t_cover_big_2x/co4.jpg"]
        );
        // The same one is not fetched twice.
        desk.look_up_at(&[game("b", "Broth")], true, NOW);
        assert_eq!(pictures(&desk), [""; 0]);
    }

    #[test]
    fn a_cover_that_is_missing_now_is_fetched_although_the_game_is_known() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let begin = |has_picture: bool| {
            let library = shelf(move |_| has_picture);
            let run = desk
                .online
                .begin(&library, vec![game("a", "Stew")], false, NOW);
            (run, library)
        };
        let (run, library) = begin(true);
        desk.online.go(&run.unwrap(), NOW, &library);
        assert!(begin(true).0.is_none());
        assert_eq!(desk.online.view().progress, Progress::Idle);

        // The picture that the game had is gone.
        let (run, library) = begin(false);
        let coming = Progress::Looking { done: 0, of: 0 };
        assert_eq!(desk.online.view().progress, coming);
        desk.online.go(&run.unwrap(), NOW, &library);
        assert_eq!(desk.online.view().progress, Progress::Idle);
        assert!(desk.online.cover("a").is_some());
    }

    #[test]
    fn a_cover_that_does_not_come_does_not_end_the_look_up() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew"), igdb_game(4, "Broth")]));
        desk.look_up(&[]);
        let games = [game("a", "Stew"), game("b", "Broth")];
        // The sign-in, two names and one question for both pages come first.
        let library = shelf(|id| {
            if id == "a" {
                desk.net.answers(Ok(answer(404, "")));
            }
            false
        });
        let run = desk.online.begin(&library, games.to_vec(), false, NOW);
        desk.online.go(&run.unwrap(), NOW, &library);
        assert_eq!(desk.online.view().progress, Progress::Ended { at: NOW });
        assert_eq!(desk.online.cover("a"), None);
        assert!(desk.online.cover("b").is_some());
    }

    #[test]
    fn a_cover_that_did_not_come_because_the_line_was_dead_comes_the_next_time() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let stew = [game("a", "Stew")];
        // The sign-in, the name and the page.
        desk.net.dies_after(3);
        let said = desk.look_up(&stew);
        assert!(matches!(said, Progress::Failed { .. }), "{said:?}");
        assert_eq!(desk.found(&stew[0]), "Stew");
        desk.net.dies_after(usize::MAX);
        desk.look_up(&stew);
        assert!(desk.online.cover("a").is_some());
        assert!(desk.dir.path().join("online-covers/a.jpg").exists());
    }

    #[test]
    fn how_far_it_is_can_be_seen() {
        let games: Vec<GameView> = (0..45)
            .map(|n| game(&format!("g{n}"), &format!("Soup {n:02}")))
            .collect();
        let desk = Desk::with_key(MadeUp::default());
        let (seen, looked) = (Arc::new(Mutex::new(Vec::new())), desk.online.clone());
        let noted = seen.clone();
        desk.net.watched(move |_| {
            let now = looked.view().progress;
            let mut seen = lock(&noted);
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        });
        desk.look_up(&games);
        let of = 45;
        let steps = [0, 20, 40].map(|done| Progress::Looking { done, of });
        assert_eq!(*lock(&seen), steps);
    }

    #[test]
    fn what_was_found_before_the_line_went_dead_stays() {
        let games: Vec<GameView> = (0..45)
            .map(|n| game(&format!("g{n}"), &format!("Soup {n:02}")))
            .collect();
        let net = MadeUp::new((0..45).map(|n| igdb_game(n + 1, &format!("Soup {n:02}"))));
        let desk = Desk::with_key(net);
        desk.net.dies_after(1 + 30);
        let said = desk.look_up(&games);
        let Progress::Failed { message } = said else {
            panic!("{said:?}");
        };
        assert!(message.contains("online"), "{message}");
        assert_eq!(desk.online.view().known, 20);

        // The next time SUL goes on with the others.
        desk.net.dies_after(usize::MAX);
        desk.net.heard();
        desk.look_up(&games);
        assert_eq!(desk.online.view().known, 45);
        let searches = desk
            .net
            .heard()
            .iter()
            .filter(|h| h.text.starts_with("search"))
            .count();
        assert_eq!(searches, 25);
    }

    #[test]
    fn a_look_up_can_be_stopped() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew"), igdb_game(4, "Broth")]));
        let games = [of_steam(100, "Stew"), game("b", "Broth")];
        let library = shelf(|_| false);
        let begin = || desk.online.begin(&library, games.to_vec(), true, NOW);
        let run = begin().unwrap();
        let looking = Progress::Looking { done: 0, of: 2 };
        assert_eq!(desk.online.view().progress, looking);
        // There is only one at a time.
        assert!(begin().is_none());
        desk.online.stop();
        // The next one does not have to wait until this one has noticed, and is not disturbed by it.
        let next = begin().unwrap();
        desk.online.go(&run, NOW, &library);
        assert_eq!(desk.asked(), []);
        assert_eq!(desk.online.view().progress, looking);
        desk.online.stop();
        desk.online.go(&next, NOW, &library);
        assert_eq!(desk.online.view().progress, Progress::Idle);

        // It stops between two names, too.
        let run = begin().unwrap();
        let owner = desk.online.clone();
        desk.net.watched(move |heard| {
            if heard.text.starts_with("search") {
                owner.stop();
            }
        });
        desk.online.go(&run, NOW, &library);
        let searches = desk.net.heard();
        let searches = searches.iter().filter(|h| h.text.starts_with("search"));
        assert_eq!(searches.count(), 1);
        assert_eq!(desk.online.view().known, 0);
    }

    #[test]
    fn it_works_on_a_thread_of_its_own() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let stew = game("a", "Stew");
        desk.online
            .look_up(shelf(|_| false), vec![stew.clone()], false, NOW);
        for _ in 0..500 {
            if matches!(desk.online.view().progress, Progress::Ended { .. }) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(desk.found(&stew), "Stew");
    }

    #[test]
    fn a_name_of_a_game_cannot_lead_out_of_the_folder() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        desk.look_up(&[game("../out", "Stew")]);
        assert_eq!(desk.online.cover("../out"), None);
        let outside: PathBuf = desk.dir.path().join("out.jpg");
        assert!(!outside.exists());
    }

    #[test]
    fn the_log_names_no_game() {
        let disk = |path: &str| {
            Problem::Files(sul_core::Error::Io {
                path: PathBuf::from(path),
                source: std::io::Error::other("the disk is full"),
            })
        };
        assert_eq!(
            disk("online-covers/epic-beef-stew-1a2b3c4d.jpg").to_string(),
            "SUL could not write down what it found: the disk is full"
        );
    }

    #[test]
    fn the_page_gets_these_shapes() {
        let desk = Desk::with_key(MadeUp::new([igdb_game(3, "Stew")]));
        let stew = game("a", "Stew");
        assert_eq!(
            serde_json::to_value(desk.online.view()).unwrap(),
            json!({ "key": true, "fan_key": false, "adult_too": true, "known": 0, "unclear": 0, "unknown": 0, "progress": { "state": "idle" }, "problem": null })
        );
        assert_eq!(
            serde_json::to_value(desk.online.of(&stew)).unwrap(),
            json!({ "state": "not_asked", "why": "not_yet" })
        );
        desk.look_up(std::slice::from_ref(&stew));
        let known = serde_json::to_value(desk.online.of(&stew)).unwrap();
        assert_eq!(
            (&known["state"], &known["chosen"], &known["page"]["id"]),
            (&json!("known"), &json!(false), &json!(3))
        );

        let shape = |art: FanArt| serde_json::to_value(art).unwrap();
        let of = |desk: &Desk| shape(desk.online.fan_art(&stew, false).unwrap());
        let no_key = json!({ "state": "not_asked", "why": "no_key" });
        assert_eq!(of(&desk), no_key);
        desk.online.save_fan_key(FAN_KEY).unwrap();
        assert_eq!(of(&desk), json!({ "state": "unknown" }));
        let pictures = [grid(1, 600, 900), grid(2, 1024, 1024)];
        let mut there = fan_game(5, "Stew");
        (there["grids"], there["release_date"]) = (json!(pictures), json!(1_600_000_000));
        desk.net.has_fan_art([there]);
        assert_eq!(
            of(&desk),
            json!({
                "state": "known", "game": { "id": 5, "name": "Stew", "out": 1_600_000_000 }, "chosen": false, "more": false,
                "pictures": [{ "id": 2, "shows": "square" }, { "id": 1, "shows": "upright" }],
            })
        );
        desk.net
            .has_fan_art([fan_game(5, "Stew"), fan_game(6, "Stew")]);
        let several = of(&desk);
        assert_eq!(
            (&several["state"], &several["hits"][1]["id"]),
            (&json!("several"), &json!(6))
        );
        let news = desk.online.news(&stew, None).unwrap();
        assert_eq!(
            serde_json::to_value(news).unwrap(),
            json!({ "state": "nowhere", "why": "not_on_steam" })
        );
        let desk = Desk::with_key(MadeUp::default().with_posts(100, posts(1)));
        let news = desk.online.news(&of_steam(100, "Stew"), None).unwrap();
        assert_eq!(
            serde_json::to_value(news).unwrap(),
            json!({
                "state": "here", "app": 100, "found": null, "older": null,
                "posts": [{
                    "at": 1000, "title": "Patch 1.0", "update": true,
                    "lines": [{ "kind": "text", "depth": 0, "spoiler": false, "text": "Soup" }],
                }],
            })
        );
    }
}
