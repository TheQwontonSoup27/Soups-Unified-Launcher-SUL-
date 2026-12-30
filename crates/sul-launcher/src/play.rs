//! Playing the games that no store starts, and knowing which of them run and for how long (D-216, D-223).
//!
//! * **Like a double-click.** The Windows shell starts the program, so Windows puts the questions it always puts: about a program
//!   from the internet, and about one that wants the rights of an administrator. SUL neither hides nor answers them.
//! * **Only the game.** It has to be an `.exe` file inside the folder of the game. It gets no arguments, and runs in its own
//!   folder, where it looks for its files.
//! * **It ends with its last program.** Some programs only start the game and end at once. So SUL then looks for another program
//!   from the folder of the game that was begun since. One that only helps the game does not count.
//! * **Also without SUL.** A game that was started elsewhere is known by the folder of a program that shows a window. The rules of
//!   what counts then are in `runs`.
//!
//! SUL never stops a game, and a game goes on when SUL is closed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use sul_core::{Error, Result, safepath};

use crate::fsys::StdFs;
use crate::registry::{GameSource, only_helps, path_key, program_name};
use crate::runs::{Runs, Seen};
use crate::service::{GameView, LibraryService};
use crate::steam::lock;

/// What came of the wish to play a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Played {
    /// With this program, a path below the folder of the game.
    Started { program: String },
    /// SUL cannot tell which of these programs starts it. The likeliest comes first.
    Unclear { programs: Vec<String> },
}

/// Returns once a program has ended.
pub type End = Box<dyn FnOnce() + Send>;

/// A program that runs now.
pub struct Running {
    /// Its file, as a path below the folder that was asked about.
    pub program: String,
    pub end: End,
}

/// A program that shows a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub program: PathBuf,
    /// Since the PC last woke up at most.
    pub runs_for: Duration,
}

/// The computer, as far as playing needs it.
pub trait Computer: Send + Sync {
    /// Starts a program as a double-click does.
    fn start(&self, program: &Path) -> Result<End>;

    /// Shows a folder in the window that Windows has for folders.
    fn show_folder(&self, folder: &Path) -> Result<()>;

    /// The programs from this folder that run now and were begun since then.
    fn running(&self, dir: &Path, since: SystemTime) -> Vec<Running>;

    /// The programs that show a window now, without SUL itself.
    fn shown(&self) -> Vec<Shown>;

    /// How long the computer has been awake since it was started. While it sleeps this stands still.
    fn awake(&self) -> Duration;
}

/// The PC that SUL runs on.
#[derive(Debug, Clone, Copy, Default)]
pub struct ThisComputer;

#[cfg(not(windows))]
impl Computer for ThisComputer {
    fn start(&self, _program: &Path) -> Result<End> {
        Err(Error::Unsupported(
            "starting a game is only implemented for Windows",
        ))
    }

    fn show_folder(&self, _folder: &Path) -> Result<()> {
        Err(Error::Unsupported(
            "showing a folder is only implemented for Windows",
        ))
    }

    fn running(&self, _dir: &Path, _since: SystemTime) -> Vec<Running> {
        Vec::new()
    }

    fn shown(&self) -> Vec<Shown> {
        Vec::new()
    }

    fn awake(&self) -> Duration {
        Duration::ZERO
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::{OsStr, c_void};
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use std::time::{Duration, SystemTime};

    use sul_core::{Error, Result, safepath};

    use super::{Computer, End, Running, Shown, ThisComputer};
    use crate::clocks;
    use crate::processes::{self, Process};
    use crate::registry::path_key;

    /// `SHELLEXECUTEINFOW`: what the shell is asked to do, and what came of it.
    #[repr(C)]
    struct Order {
        size: u32,
        how: u32,
        window: RawHandle,
        verb: *const u16,
        file: *const u16,
        arguments: *const u16,
        folder: *const u16,
        show: i32,
        instance: *mut c_void,
        item: *mut c_void,
        class: *const u16,
        class_key: RawHandle,
        hot_key: u32,
        icon: RawHandle,
        process: RawHandle,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteExW(order: *mut Order) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const c_void, how: u32) -> i32;
        fn CoUninitialize();
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> RawHandle;
        fn GetWindowThreadProcessId(window: RawHandle, process_id: *mut u32) -> u32;
    }

    /// Give back the program that was started.
    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x40;
    /// Be done when the call returns: the thread that makes it ends then.
    const SEE_MASK_NOASYNC: u32 = 0x100;
    const SW_SHOWNORMAL: i32 = 1;
    /// The owner said no to a question that Windows put.
    const ERROR_CANCELLED: i32 = 1223;

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

    /// While this lives, its thread can use the parts of Windows that the shell may hand the work to.
    struct Parts;

    impl Parts {
        fn new() -> Option<Self> {
            // SAFETY: the reserved pointer has to be null, and this thread has not chosen another way before.
            let how = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
            (unsafe { CoInitializeEx(null(), how) } >= 0).then_some(Self)
        }
    }

    impl Drop for Parts {
        fn drop(&mut self) {
            // SAFETY: this ends what `new` began on the same thread; a `Parts` stays where it was made.
            unsafe { CoUninitialize() };
        }
    }

    impl Computer for ThisComputer {
        fn start(&self, program: &Path) -> Result<End> {
            let process = order(program, None).map_err(|error| {
                let name = program.file_name().unwrap_or_default().to_string_lossy();
                Error::Invalid(if error.raw_os_error() == Some(ERROR_CANCELLED) {
                    format!("{name} was not started: Windows asked, and the answer was no")
                } else {
                    format!("Windows could not start {name}: {error}")
                })
            })?;
            Ok(Box::new(move || {
                if let Some(process) = process {
                    process.wait();
                }
            }))
        }

        fn show_folder(&self, folder: &Path) -> Result<()> {
            order(folder, Some("open")).map(drop).map_err(|error| {
                Error::Invalid(format!("Windows could not show the folder: {error}"))
            })
        }

        fn running(&self, dir: &Path, since: SystemTime) -> Vec<Running> {
            // One file can be written in several ways: behind a link, or with a short name such as `PROGRA~1`.
            let one_way = |path: &Path| path_key(&safepath::resolve_lenient(path));
            let dir = one_way(dir);
            let running = processes::ids().into_iter().filter_map(|id| {
                let process = Process::open_to_wait(id)?;
                if process.began()? < since {
                    return None;
                }
                let path = one_way(Path::new(&process.path()?));
                let program = path.strip_prefix(&dir)?.strip_prefix('\\')?;
                Some(Running {
                    program: program.replace('\\', "/"),
                    end: Box::new(move || process.wait()),
                })
            });
            running.collect()
        }

        fn shown(&self) -> Vec<Shown> {
            shown_without(std::process::id())
        }

        fn awake(&self) -> Duration {
            clocks::awake()
        }
    }

    /// The programs that show a window, without the one with the number `sul`.
    pub fn shown_without(sul: u32) -> Vec<Shown> {
        let awake = clocks::since_it_woke_up();
        let others = processes::with_a_window()
            .into_iter()
            .filter(|id| *id != sul);
        let shown = others.filter_map(|id| {
            let process = Process::open(id)?;
            Some(Shown {
                program: process.path()?.into(),
                // Nothing when the clock was set back since.
                runs_for: process.began()?.elapsed().unwrap_or_default().min(awake),
            })
        });
        shown.collect()
    }

    /// Ask the shell to open a program or a folder: as a double-click does, or as `verb` says. This takes a thread of its own, because
    /// the parts of Windows that the shell uses belong to one thread.
    fn order(what: &Path, verb: Option<&'static str>) -> io::Result<Option<Process>> {
        let what = what.to_owned();
        let asked = std::thread::spawn(move || {
            let _parts = Parts::new();
            ask_the_shell(&what, verb)
        });
        let asked = asked.join();
        asked.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }

    /// The shell is not told to keep its questions to itself (`SEE_MASK_FLAG_NO_UI`): then Windows would run an unknown program from
    /// the internet without asking.
    fn ask_the_shell(what: &Path, verb: Option<&str>) -> io::Result<Option<Process>> {
        let file = wide(what.as_os_str());
        let folder = wide(what.parent().unwrap_or(what).as_os_str());
        let verb = verb.map(|verb| wide(verb.as_ref()));
        let mut order = Order {
            size: size_of::<Order>() as u32,
            how: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            window: own_window(),
            verb: verb.as_ref().map_or(null(), |verb| verb.as_ptr()),
            file: file.as_ptr(),
            arguments: null(),
            folder: folder.as_ptr(),
            show: SW_SHOWNORMAL,
            instance: null_mut(),
            item: null_mut(),
            class: null(),
            class_key: null_mut(),
            hot_key: 0,
            icon: null_mut(),
            process: null_mut(),
        };
        // SAFETY: `order` has the layout and says the size that Windows expects; its texts end with a zero and outlive the call.
        if unsafe { ShellExecuteExW(&mut order) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if order.process.is_null() {
            return Ok(None);
        }
        // SAFETY: the shell gave this handle away; it is valid, and nothing else closes it.
        let process = unsafe { OwnedHandle::from_raw_handle(order.process) };
        Ok(Some(process.into()))
    }

    /// SUL's own window, if it is in front. A question of Windows then comes in front of it, instead of only blinking in the taskbar.
    fn own_window() -> RawHandle {
        let mut owner = 0;
        // SAFETY: takes no pointers and has no preconditions.
        let window = unsafe { GetForegroundWindow() };
        // SAFETY: a window that is gone by now is allowed, and `owner` outlives the call.
        unsafe { GetWindowThreadProcessId(window, &mut owner) };
        if owner == std::process::id() {
            window
        } else {
            null_mut()
        }
    }

    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain([0]).collect()
    }
}

/// Starts games, and knows which of them run. A clone is the same player.
#[derive(Clone)]
pub struct Player {
    computer: Arc<dyn Computer>,
    /// How long it waits before each look for another program of a game.
    looks: [Duration; 2],
    runs: Arc<Mutex<Runs>>,
    /// Where the folders of the games really are, as far as that was looked up.
    folders: Arc<Mutex<BTreeMap<String, String>>>,
}

impl Player {
    /// Plays on this PC.
    pub fn system() -> Self {
        let looks = [Duration::from_millis(300), Duration::from_secs(1)];
        Self::new(ThisComputer, looks)
    }

    pub fn new(computer: impl Computer + 'static, looks: [Duration; 2]) -> Self {
        Self {
            computer: Arc::new(computer),
            looks,
            runs: Arc::default(),
            folders: Arc::default(),
        }
    }

    /// Start a game with the program `picked`, which is remembered then, or else with the one the library knows.
    pub fn play(
        &self,
        library: &LibraryService,
        game: &GameView,
        picked: Option<&str>,
    ) -> Result<Played> {
        if game.source == GameSource::Steam {
            return Err(Error::Invalid("Steam starts this game".into()));
        }
        let program = match picked {
            Some(program) => Some(program.to_owned()),
            None => library.program(&StdFs, &game.id)?,
        };
        let Some(program) = program else {
            let programs = library.programs(&StdFs, &game.id)?.programs;
            return Ok(Played::Unclear { programs });
        };
        self.start(game, &program)?;
        if picked.is_some() {
            library
                .remember_program(&game.id, &program)
                .map_err(|error| {
                    Error::Invalid(format!(
                        "{} was started, but SUL cannot remember your choice: {error}",
                        game.name
                    ))
                })?;
        }
        Ok(Played::Started { program })
    }

    fn start(&self, game: &GameView, program: &str) -> Result<()> {
        let dir = PathBuf::from(&game.install_dir);
        let file = file_of(&dir, program)?;
        if !lock(&self.runs).begin(&game.id) {
            return Err(Error::Invalid(format!("{} is running already", game.name)));
        }
        let since = SystemTime::now();
        let mut end = match self.computer.start(&file) {
            Ok(end) => end,
            Err(error) => {
                lock(&self.runs).did_not_start(&game.id);
                return Err(error);
            }
        };
        lock(&self.runs).started(&game.id, self.computer.awake());
        let (player, game) = (self.clone(), game.clone());
        std::thread::spawn(move || {
            loop {
                end();
                match player.another(&dir, &game.name, since) {
                    Some(next) => end = next,
                    None => break,
                }
            }
            lock(&player.runs).end(&game.id, player.computer.awake());
        });
        Ok(())
    }

    /// Show a folder of SUL's own to the owner.
    pub fn show_folder(&self, folder: &Path) -> Result<()> {
        if !folder.is_dir() {
            return Err(Error::Invalid("this folder is not there".into()));
        }
        // It ends with a backslash. Without that, Windows starts `name.exe` when that lies beside the folder `name`.
        self.computer.show_folder(&folder.join(""))
    }

    /// The end of another program of the game. It may only be about to begin, so SUL looks more than once.
    fn another(&self, dir: &Path, name: &str, since: SystemTime) -> Option<End> {
        self.looks.iter().find_map(|pause| {
            std::thread::sleep(*pause);
            let running = self.computer.running(dir, since);
            let mut games = running
                .into_iter()
                .filter(|other| !only_helps(dir, name, &other.program));
            games.next().map(|other| other.end)
        })
    }

    /// The ids of the games that run. Those that Steam starts are not among them.
    pub fn now(&self) -> Vec<String> {
        lock(&self.runs).ids()
    }

    /// Find out where the folders of these games really are. Before that, a game that is known by a link is not noticed. It can wait
    /// seconds for a drive that sleeps, but does so only once for each folder.
    pub fn find_folders(&self, games: &[GameView]) {
        for GameView { install_dir, .. } in games.iter().filter(|game| game.present) {
            if !lock(&self.folders).contains_key(install_dir) {
                let folder = path_key(&real(Path::new(install_dir)));
                lock(&self.folders).insert(install_dir.clone(), folder);
            }
        }
    }

    /// Look which games run, and count their time. `counted` is how long ago the time of a game was written down last, if ever:
    /// an earlier SUL may have done it. This wakes no drive.
    pub fn look(&self, library: &LibraryService, counted: impl Fn(&str) -> Option<Duration>) {
        let games = library.games();
        let folders = self.by_folder(&games);
        let mut seen = BTreeMap::new();
        for Shown { program, runs_for } in self.computer.shown() {
            let program = real(&program);
            // The innermost folder that belongs to a game.
            let mut around = program.ancestors().skip(1);
            let game = around.find_map(|dir| Some((dir, *folders.get(&path_key(dir))?)));
            let Some((dir, game)) = game.filter(|(_, game)| game.source != GameSource::Steam)
            else {
                continue;
            };
            let program = program.strip_prefix(dir).unwrap_or(&program);
            let program = program.to_string_lossy().replace('\\', "/");
            if only_helps(Path::new(&game.install_dir), &game.name, &program) {
                continue;
            }
            let starts = library.program(&StdFs, &game.id).ok().flatten();
            let uncounted = counted(&game.id).map_or(runs_for, |ago| ago.min(runs_for));
            let game = seen.entry(game.id.clone()).or_insert(Seen {
                surely: false,
                uncounted,
            });
            game.surely |= starts.is_some_and(|starts| starts.eq_ignore_ascii_case(&program));
            game.uncounted = game.uncounted.max(uncounted);
        }
        lock(&self.runs).look(&seen, self.computer.awake());
    }

    fn by_folder<'a>(&self, games: &'a [GameView]) -> BTreeMap<String, &'a GameView> {
        let found = lock(&self.folders);
        let here = games.iter().filter(|game| game.present);
        let by_folder = here.map(|game| {
            let real = found.get(&game.install_dir).cloned();
            let folder = real.unwrap_or_else(|| path_key(Path::new(&game.install_dir)));
            (folder, game)
        });
        by_folder.collect()
    }

    /// Hands over how long the games were played since the last time: all of it, or only when it is time to write it down.
    pub fn played(&self, all: bool) -> BTreeMap<String, Duration> {
        let mut runs = lock(&self.runs);
        if all || runs.is_due() {
            runs.take()
        } else {
            BTreeMap::new()
        }
    }

    /// It could not be written down, so it is handed over again the next time.
    pub fn give_back(&self, played: BTreeMap<String, Duration>) {
        lock(&self.runs).give_back(played);
    }
}

/// Where a path leads when links are followed.
fn real(path: &Path) -> PathBuf {
    plain(&safepath::resolve_lenient(path))
}

/// A path without the `\\?\` that Windows puts in front of it when it says where a path leads. The library writes none.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let share = text.strip_prefix(r"\\?\UNC\");
    match share.map(|share| format!(r"\\{share}")) {
        Some(share) => share.into(),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).into(),
    }
}

/// The file of a program, if it is one and lies in the folder of the game, also where a link leads.
fn file_of(dir: &Path, program: &str) -> Result<PathBuf> {
    let real = safepath::join_within(dir, program)?;
    if program_name(program).is_none() || !real.is_file() {
        return Err(Error::Invalid(format!(
            "{program} is not a program in the folder of this game"
        )));
    }
    // Not the path that was checked: it begins with `\\?\`, and the shell opens no such path.
    Ok(dir.join(safepath::validate_relative(program)?))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;
    use crate::registry::{GameScanner, InstalledGame};

    /// What a made-up computer is told, and what it was asked. A program runs until the test lets go of its [`Sender`].
    #[derive(Default)]
    struct Script {
        /// Whether Windows refuses to start anything.
        refuses: bool,
        started: Vec<PathBuf>,
        /// The programs that are started, in this order. After them, one that ends at once.
        starts: VecDeque<Receiver<()>>,
        /// What each look finds: programs of the game with what they run on. After them, nothing.
        looks: VecDeque<Vec<(&'static str, Receiver<()>)>>,
        looked: usize,
        /// The programs that show a window, and how long they have been running.
        shows: Vec<(PathBuf, Duration)>,
        awake: Duration,
        /// How long Windows asks the owner before it starts a program.
        asks: Duration,
        /// The folders it was asked to show.
        folders: Vec<PathBuf>,
    }

    #[derive(Clone, Default)]
    struct MadeUp(Arc<Mutex<Script>>);

    fn until(let_go: Receiver<()>) -> End {
        Box::new(move || {
            let _ = let_go.recv();
        })
    }

    impl Computer for MadeUp {
        fn start(&self, program: &Path) -> Result<End> {
            let mut script = lock(&self.0);
            if script.refuses {
                return Err(Error::Invalid("Windows says no".into()));
            }
            let asks = script.asks;
            script.awake += asks;
            script.started.push(program.to_owned());
            Ok(until(
                script.starts.pop_front().unwrap_or_else(|| channel().1),
            ))
        }

        fn show_folder(&self, folder: &Path) -> Result<()> {
            lock(&self.0).folders.push(folder.to_owned());
            Ok(())
        }

        fn running(&self, _dir: &Path, since: SystemTime) -> Vec<Running> {
            assert!(since <= SystemTime::now());
            let mut script = lock(&self.0);
            script.looked += 1;
            let found = script.looks.pop_front().unwrap_or_default();
            let found = found.into_iter().map(|(program, let_go)| Running {
                program: program.to_owned(),
                end: until(let_go),
            });
            found.collect()
        }

        fn shown(&self) -> Vec<Shown> {
            let shows = lock(&self.0).shows.clone();
            let shown = |(program, runs_for)| Shown { program, runs_for };
            shows.into_iter().map(shown).collect()
        }

        fn awake(&self) -> Duration {
            lock(&self.0).awake
        }
    }

    const fn minutes(minutes: u64) -> Duration {
        Duration::from_secs(minutes * 60)
    }

    struct Fixed(Vec<InstalledGame>);

    impl GameScanner for Fixed {
        fn scan(&self) -> Result<Vec<InstalledGame>> {
            Ok(self.0.clone())
        }
    }

    fn installed(id: &str, name: &str, install_dir: &Path, source: GameSource) -> InstalledGame {
        InstalledGame {
            id: id.into(),
            name: name.into(),
            install_dir: install_dir.to_owned(),
            source,
            store_id: None,
            publisher: None,
            steam: None,
        }
    }

    /// The game "Some Game" on a real drive, on a computer that is made up.
    struct Setting {
        _temp: tempfile::TempDir,
        dir: PathBuf,
        library: LibraryService,
        computer: MadeUp,
        player: Player,
    }

    impl Setting {
        fn with(programs: &[&str]) -> Self {
            Self::from(GameSource::DriveScan, programs)
        }

        fn from(source: GameSource, programs: &[&str]) -> Self {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path().join("Some Game");
            fs::create_dir(&dir).unwrap();
            for program in programs {
                let file = dir.join(program);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, "").unwrap();
            }
            let library = LibraryService::open(temp.path().join("library.json")).unwrap();
            let game = installed("some-game", "Some Game", &dir, source);
            library.scan(&Fixed(vec![game])).unwrap();
            let computer = MadeUp::default();
            Self {
                _temp: temp,
                dir,
                library,
                player: Player::new(computer.clone(), [Duration::ZERO; 2]),
                computer,
            }
        }

        fn play(&self, picked: Option<&str>) -> Result<Played> {
            self.player
                .play(&self.library, &self.library.games()[0], picked)
        }

        /// The next program that is started runs until the answer is dropped.
        fn starts_one(&self) -> Sender<()> {
            let (hold, let_go) = channel();
            lock(&self.computer.0).starts.push_back(let_go);
            hold
        }

        /// The next look finds this program of the game, which runs until the answer is dropped.
        fn look_finds(&self, program: &'static str) -> Sender<()> {
            let (hold, let_go) = channel();
            let found = vec![(program, let_go)];
            lock(&self.computer.0).looks.push_back(found);
            hold
        }

        fn look_finds_nothing(&self) {
            lock(&self.computer.0).looks.push_back(Vec::new());
        }

        fn started(&self) -> Vec<PathBuf> {
            lock(&self.computer.0).started.clone()
        }

        /// Waits until SUL has looked so often for other programs.
        fn looked(&self, times: usize) {
            self.wait(|| lock(&self.computer.0).looked >= times);
        }

        /// Waits until SUL has noticed that the game has ended.
        fn ended(&self) {
            self.wait(|| self.player.now().is_empty());
        }

        #[track_caller]
        fn wait(&self, done: impl Fn() -> bool) {
            for _ in 0..500 {
                if done() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("it never came to that; running: {:?}", self.player.now());
        }

        #[track_caller]
        fn runs(&self) {
            assert_eq!(self.player.now(), ["some-game"]);
        }

        /// SUL looks when the computer has been awake for so many minutes. These programs, by their paths below the folder of the
        /// game, show a window then, and have been running for so many minutes.
        fn look(&self, awake: u64, shows: &[(&str, u64)]) {
            let shows = shows
                .iter()
                .map(|(program, n)| (self.dir.join(program), minutes(*n)));
            {
                let mut script = lock(&self.computer.0);
                script.awake = minutes(awake);
                script.shows = shows.collect();
            }
            self.player.find_folders(&self.library.games());
            self.player.look(&self.library, |_| None);
        }

        /// How long the games were played since this was asked last.
        fn played(&self) -> Vec<(String, Duration)> {
            self.player.played(true).into_iter().collect()
        }
    }

    fn some_game(played: u64) -> Vec<(String, Duration)> {
        vec![("some-game".to_owned(), minutes(played))]
    }

    fn with(program: &str) -> Played {
        Played::Started {
            program: program.to_owned(),
        }
    }

    #[test]
    fn a_game_runs_from_its_start_to_its_end() {
        let setting = Setting::with(&["bin/SomeGame.exe", "setup.exe"]);
        assert!(setting.player.now().is_empty());
        let program = setting.starts_one();
        assert_eq!(setting.play(None).unwrap(), with("bin/SomeGame.exe"));
        assert_eq!(
            setting.started(),
            [setting.dir.join("bin").join("SomeGame.exe")]
        );
        setting.runs();
        drop(program);
        setting.ended();
        assert_eq!(lock(&setting.computer.0).looked, 2);
    }

    #[test]
    fn a_game_goes_on_with_the_program_that_its_starter_started() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let game = setting.look_finds("bin/x64/real.exe");
        let next = setting.look_finds("bin/x64/the_next.exe");
        setting.play(None).unwrap(); // The starter ends at once.
        setting.looked(1);
        setting.runs();
        drop(game);
        setting.looked(2);
        setting.runs();
        drop(next);
        setting.ended();
        assert_eq!(
            lock(&setting.computer.0).looked,
            4,
            "twice more, and then it is over"
        );
    }

    #[test]
    fn a_program_that_comes_a_moment_later_is_found_too() {
        let setting = Setting::with(&["SomeGame.exe"]);
        setting.look_finds_nothing();
        let late = setting.look_finds("real.exe");
        setting.play(None).unwrap();
        setting.looked(2);
        setting.runs();
        drop(late);
        setting.ended();
    }

    #[test]
    fn what_only_helps_a_game_does_not_keep_it_running() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let _helper = setting.look_finds("UnityCrashHandler64.exe");
        setting.play(None).unwrap();
        setting.ended();
    }

    #[test]
    fn a_game_that_runs_is_not_started_a_second_time() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let program = setting.starts_one();
        setting.play(None).unwrap();
        let again = setting.play(None).unwrap_err().to_string();
        assert!(again.contains("Some Game is running already"), "{again}");
        assert_eq!(setting.started().len(), 1);
        setting.runs();
        drop(program);
        setting.ended();
        setting.play(None).unwrap();
        assert_eq!(setting.started().len(), 2);
    }

    #[test]
    fn the_time_of_a_game_counts_from_when_it_was_started_to_its_end() {
        let setting = Setting::with(&["SomeGame.exe"]);
        lock(&setting.computer.0).asks = minutes(2);
        let program = setting.starts_one();
        setting.play(None).unwrap();
        setting.look(12, &[("SomeGame.exe", 10)]);
        assert_eq!(setting.played(), some_game(10));
        lock(&setting.computer.0).awake = minutes(13);
        drop(program);
        setting.ended();
        let played = setting.player.played(false);
        assert_eq!(played, some_game(1).into_iter().collect());
        assert!(setting.played().is_empty());
        setting.player.give_back(played);
        assert_eq!(setting.played(), some_game(1));
    }

    #[test]
    fn it_is_not_written_down_all_the_time() {
        let setting = Setting::with(&["SomeGame.exe"]);
        setting.look(0, &[("SomeGame.exe", 0)]);
        setting.look(4, &[("SomeGame.exe", 4)]);
        assert!(setting.player.played(false).is_empty());
        setting.look(5, &[("SomeGame.exe", 5)]);
        assert_eq!(setting.player.played(false).len(), 1);
    }

    #[test]
    fn a_game_that_was_started_without_sul_runs_too() {
        let setting = Setting::with(&["SomeGame.exe", "editor.exe"]);
        setting.look(100, &[("SomeGame.exe", 40)]);
        setting.runs();
        let again = setting.play(None).unwrap_err().to_string();
        assert!(again.contains("Some Game is running already"), "{again}");
        setting.look(101, &[("SomeGame.exe", 41)]);
        setting.look(102, &[]);
        assert!(setting.player.now().is_empty());
        assert_eq!(setting.played(), some_game(41));
        assert_eq!(setting.play(None).unwrap(), with("SomeGame.exe"));
    }

    #[test]
    fn what_an_earlier_sul_counted_is_not_counted_again() {
        for (runs_for, counted_before, not_yet) in [(40, 3, 3), (2, 100, 2)] {
            let setting = Setting::with(&["SomeGame.exe"]);
            let shown = (setting.dir.join("SomeGame.exe"), minutes(runs_for));
            lock(&setting.computer.0).shows = vec![shown];
            setting.player.find_folders(&setting.library.games());
            setting.player.look(&setting.library, |game| {
                assert_eq!(game, "some-game");
                Some(minutes(counted_before))
            });
            assert_eq!(setting.played(), some_game(not_yet));
        }
    }

    #[test]
    fn a_game_and_a_tool_of_it_can_show_windows_at_the_same_time() {
        let setting = Setting::with(&["SomeGame.exe", "editor.exe"]);
        let mut both = [("SomeGame.exe", 10), ("editor.exe", 40)];
        for at in [100, 200] {
            setting.look(at, &both);
            setting.runs();
            assert_eq!(setting.played(), some_game(40));
            setting.look(at + 50, &[]);
            both.reverse();
        }
    }

    /// Windows does not tell upper from lower case in the names of files.
    #[test]
    fn a_program_is_the_same_in_capitals() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let remember = |program| setting.library.remember_program("some-game", program);
        remember("SOMEGAME.EXE").unwrap();
        setting.look(100, &[("SOMEGAME.EXE", 5)]);
        setting.runs();
    }

    #[test]
    fn a_tool_from_the_folder_of_a_game_is_not_taken_for_the_game() {
        let setting = Setting::with(&["SomeGame.exe", "editor.exe"]);
        setting.look(100, &[("editor.exe", 5)]);
        assert!(setting.player.now().is_empty());
        setting.look(101, &[("editor.exe", 6), ("SomeGame.exe", 1)]);
        setting.runs();
        setting.look(102, &[("editor.exe", 7)]);
        assert!(setting.player.now().is_empty());
        let _program = setting.starts_one();
        assert_eq!(setting.play(None).unwrap(), with("SomeGame.exe"));
        setting.runs();
    }

    #[test]
    fn a_program_belongs_to_the_game_in_whose_folder_it_lies() {
        let setting = Setting::with(&["SomeGame.exe", "bin/x64/real.exe", "Inner/x.exe"]);
        let (dir, inner) = (&setting.dir, setting.dir.join("Inner"));
        let games = vec![
            installed("some-game", "Some Game", dir, GameSource::DriveScan),
            installed("inner", "Inner", &inner, GameSource::DriveScan),
        ];
        setting.library.scan(&Fixed(games)).unwrap();
        let whose = [
            ("SomeGame.exe", Some("some-game")),
            ("bin/x64/real.exe", Some("some-game")),
            ("Inner/x.exe", Some("inner")),
            ("UnityCrashHandler64.exe", None),
            ("../outside.exe", None),
            ("../Some Game 2/SomeGame.exe", None),
        ];
        for ((program, game), at) in whose.into_iter().zip((100..).step_by(100)) {
            setting.look(at, &[(program, 5)]);
            let played = setting.played();
            let played = played.first().map(|(game, _)| game.as_str());
            assert_eq!(played, game, "{program}");
            setting.look(at + 50, &[]);
        }
    }

    #[test]
    fn steam_counts_its_own_games() {
        let setting = Setting::from(GameSource::Steam, &["SomeGame.exe"]);
        setting.look(100, &[("SomeGame.exe", 40)]);
        assert!(setting.player.now().is_empty() && setting.played().is_empty());
    }

    #[test]
    fn a_game_that_windows_did_not_start_does_not_run() {
        let setting = Setting::with(&["SomeGame.exe"]);
        lock(&setting.computer.0).refuses = true;
        let why = setting.play(None).unwrap_err().to_string();
        assert!(why.contains("Windows says no"), "{why}");
        assert!(setting.player.now().is_empty() && setting.played().is_empty());
        lock(&setting.computer.0).refuses = false;
        assert_eq!(setting.play(None).unwrap(), with("SomeGame.exe"));
    }

    #[test]
    fn the_owner_is_asked_once_which_program_it_is() {
        let setting = Setting::with(&["one.exe", "two.exe"]);
        let unclear = Played::Unclear {
            programs: vec!["one.exe".into(), "two.exe".into()],
        };
        assert_eq!(setting.play(None).unwrap(), unclear);
        assert!(setting.started().is_empty() && setting.player.now().is_empty());

        // A choice that did not work is not remembered.
        lock(&setting.computer.0).refuses = true;
        setting.play(Some("two.exe")).unwrap_err();
        assert_eq!(setting.play(None).unwrap(), unclear);

        lock(&setting.computer.0).refuses = false;
        assert_eq!(setting.play(Some("two.exe")).unwrap(), with("two.exe"));
        setting.ended();
        assert_eq!(setting.play(None).unwrap(), with("two.exe"));
        let two = setting.dir.join("two.exe");
        assert_eq!(setting.started(), [two.clone(), two]);
    }

    #[test]
    fn what_sul_picks_itself_is_picked_anew_each_time() {
        let setting = Setting::with(&["old.exe"]);
        assert_eq!(setting.play(None).unwrap(), with("old.exe"));
        setting.ended();
        fs::write(setting.dir.join("SomeGame.exe"), "").unwrap(); // It came with an update.
        assert_eq!(setting.play(None).unwrap(), with("SomeGame.exe"));
    }

    #[test]
    fn only_a_program_in_the_folder_of_the_game_is_started() {
        let setting = Setting::with(&["SomeGame.exe", "readme.txt", "folder.exe/data.pak"]);
        let outside = setting.dir.parent().unwrap().join("outside.exe");
        fs::write(&outside, "").unwrap();
        for not_a_game in [
            "",
            ".",
            "../outside.exe",
            "..\\outside.exe",
            "bin/../../outside.exe",
            &outside.to_string_lossy(),
            "readme.txt",
            "gone.exe",
            "folder.exe",
        ] {
            assert!(setting.play(Some(not_a_game)).is_err(), "{not_a_game:?}");
        }
        assert!(setting.started().is_empty() && setting.player.now().is_empty());
    }

    /// A junction: the kind of folder link that Windows lets anyone create.
    #[cfg(windows)]
    fn link(from: &Path, to: &Path) {
        use std::os::windows::process::CommandExt;

        let (from, to) = (from.display(), to.display());
        let made = std::process::Command::new("cmd")
            .raw_arg(format!(r#"/C mklink /J "{from}" "{to}""#))
            .output()
            .unwrap();
        assert!(made.status.success(), "mklink failed");
    }

    #[cfg(windows)]
    #[test]
    fn a_game_is_found_behind_a_link() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let linked = setting.dir.with_file_name("Linked");
        link(&linked, &setting.dir);
        setting.look(100, &[("../Linked/SomeGame.exe", 5)]);
        setting.runs();
        setting.look(200, &[]);

        let game = installed("some-game", "Some Game", &linked, GameSource::DriveScan);
        setting.library.scan(&Fixed(vec![game])).unwrap();
        lock(&setting.computer.0).shows = vec![(setting.dir.join("SomeGame.exe"), minutes(5))];
        setting.player.look(&setting.library, |_| None);
        let now = setting.player.now();
        assert!(now.is_empty(), "a look never waits for the drive of a game");
        setting.look(300, &[("SomeGame.exe", 5)]);
        setting.runs();
        assert_eq!(setting.played(), some_game(10));
    }

    #[test]
    fn a_path_is_written_as_the_library_writes_it() {
        for (path, written) in [
            (r"\\?\D:\Games\Foo", r"D:\Games\Foo"),
            (r"\\?\UNC\NAS\Games\Foo", r"\\NAS\Games\Foo"),
            (r"D:\Games\Foo", r"D:\Games\Foo"),
            (r"\\NAS\Games\Foo", r"\\NAS\Games\Foo"),
        ] {
            assert_eq!(plain(Path::new(path)), Path::new(written));
        }
    }

    #[test]
    fn a_game_that_is_not_behind_a_link_is_known_at_once() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let dir = setting.dir.canonicalize().unwrap();
        let program = dir.join("SomeGame.exe");
        let game = installed(
            "some-game",
            "Some Game",
            &plain(&dir),
            GameSource::DriveScan,
        );
        setting.library.scan(&Fixed(vec![game])).unwrap();
        lock(&setting.computer.0).shows = vec![(program, minutes(5))];
        setting.player.look(&setting.library, |_| None);
        setting.runs();
    }

    #[cfg(windows)]
    #[test]
    fn a_link_that_leads_out_of_the_folder_is_not_followed() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let elsewhere = tempfile::tempdir().unwrap();
        fs::write(elsewhere.path().join("other.exe"), "").unwrap();
        link(&setting.dir.join("bin"), elsewhere.path());
        assert!(setting.dir.join("bin").join("other.exe").is_file());
        assert!(setting.play(Some("bin/other.exe")).is_err());
        assert!(setting.started().is_empty());
    }

    /// This very test is a program that runs from a folder.
    #[cfg(windows)]
    #[test]
    fn a_program_runs_from_its_own_folder_and_since_it_began() {
        let me = std::env::current_exe().unwrap();
        let folder = me.parent().unwrap();
        let name = me.file_name().unwrap().to_str().unwrap().to_lowercase();
        let runs = |dir: &Path, since| {
            let mut found = ThisComputer.running(dir, since).into_iter();
            found.any(|other| other.program.ends_with(&name))
        };
        let long_ago = SystemTime::UNIX_EPOCH;
        assert!(runs(folder, long_ago));
        assert!(runs(folder.parent().unwrap(), long_ago));
        assert!(!runs(folder, SystemTime::now()));
        let mut shorter = folder.to_str().unwrap().to_owned();
        shorter.pop();
        assert!(!runs(Path::new(&shorter), long_ago), "{shorter}");
    }

    /// It can show a window, too, but SUL's own do not count.
    #[cfg(windows)]
    #[test]
    fn the_programs_that_show_a_window_are_found_but_not_sul_itself() {
        use crate::processes::window::{Window, alone};

        let _alone = alone();
        let _window = Window::new(true);
        let me = std::env::current_exe().unwrap();
        let mine = |shown: Vec<Shown>| shown.into_iter().find(|other| other.program == me);
        let runs_for = mine(windows_impl::shown_without(0)).unwrap().runs_for;
        assert!(
            Duration::ZERO < runs_for && runs_for < minutes(60),
            "{runs_for:?}"
        );
        assert!(mine(ThisComputer.shown()).is_none());
        assert!(ThisComputer.awake() > Duration::ZERO);
    }

    #[test]
    fn a_folder_is_shown_and_can_be_taken_for_nothing_else() {
        let setting = Setting::with(&["SomeGame.exe"]);
        let shown = || std::mem::take(&mut lock(&setting.computer.0).folders);
        setting.player.show_folder(&setting.dir).unwrap();
        // Without the last sign, Windows would start `Some Game.exe` if that lay beside the folder.
        let expected = format!("{}{}", setting.dir.display(), std::path::MAIN_SEPARATOR);
        assert_eq!(shown()[0].to_str(), Some(expected.as_str()));
        for no_folder in ["gone", "SomeGame.exe"] {
            let no_folder = setting.dir.join(no_folder);
            assert!(setting.player.show_folder(&no_folder).is_err());
        }
        assert!(shown().is_empty() && setting.started().is_empty());
    }

    #[test]
    fn it_says_why_there_is_nothing_to_start() {
        let nothing = Setting::with(&["readme.txt"]);
        let why = nothing.play(None).unwrap_err().to_string();
        assert!(why.contains("no program"), "{why}");

        let gone = Setting::with(&["SomeGame.exe"]);
        fs::remove_dir_all(&gone.dir).unwrap();
        let why = gone.play(None).unwrap_err().to_string();
        assert!(why.contains("the folder of Some Game"), "{why}");

        let steam = Setting::from(GameSource::Steam, &["SomeGame.exe"]);
        let why = steam.play(None).unwrap_err().to_string();
        assert!(why.contains("Steam"), "{why}");
        assert!(steam.started().is_empty());
    }

    #[test]
    fn the_page_is_told_in_these_words() {
        let json = |played| serde_json::to_value(played).unwrap();
        assert_eq!(
            json(with("a.exe")),
            serde_json::json!({"state": "started", "program": "a.exe"})
        );
        assert_eq!(
            json(Played::Unclear {
                programs: vec!["a.exe".into()]
            }),
            serde_json::json!({"state": "unclear", "programs": ["a.exe"]})
        );
    }
}
