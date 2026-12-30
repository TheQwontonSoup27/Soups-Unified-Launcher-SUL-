//! Why a game crashed (note 0043, idea 10).
//!
//! Windows writes down every program that ends with an error, and every one that it closes because it no longer answers. SUL reads
//! that, keeps what belongs to the owner's games, and names the likeliest reason: the file in which it happened says most, and for a
//! few errors Windows' number says more. Nothing is sent anywhere, and nothing is changed.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use sul_stats::days_from_civil;

use crate::registry::path_key;
use crate::service::GameView;

/// The crashes of one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameCrashes {
    pub game_id: String,
    /// The newest first.
    pub crashes: Vec<Crash>,
    /// How many of them happened at the same place as the newest one, which counts too.
    pub same_place: usize,
    /// They happened at another place each time, with errors that a damaged memory gives. Then the PC itself may be the reason.
    pub scattered: bool,
}

/// One time a game ended by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Crash {
    /// When, in seconds since 1970.
    pub at: u64,
    /// For how many seconds it had run.
    pub ran: Option<u64>,
    /// Its program, without the folders, and the version that Windows read from it.
    pub program: String,
    pub version: String,
    pub why: Why,
    /// What Windows wrote down about it. Nothing when the program just did not answer any more.
    pub fault: Option<Fault>,
}

/// Where a program failed, in Windows' own words, so that others can compare it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fault {
    /// The file, without its folders: a part of the game, of Windows, of a driver. `unknown` when it was in none.
    pub file: String,
    pub version: String,
    /// Windows' number for what went wrong, like `c0000005`.
    pub code: String,
    /// How far into the file.
    pub place: String,
}

/// The likeliest reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// It no longer answered, and Windows closed it.
    Stuck,
    /// The PC had no memory left for it.
    Memory,
    /// A file could not be read from its drive.
    Drive,
    /// The graphics driver, or the part of Windows that talks to it.
    Graphics,
    /// This program, which draws over games or records them.
    Overlay(&'static str),
    /// A file of a mod, or what loads mods.
    Mods,
    /// The game itself.
    Game,
    /// A file of another program, by the name of the program's folder if that says something.
    Other(Option<String>),
    /// Windows' own files, where an error is only noticed.
    Unclear,
}

/// What the errors of a damaged memory look like: a wrong address, a command that does not exist or is not allowed, broken lists.
const DAMAGED: [u32; 4] = [0xc000_0005, 0xc000_001d, 0xc000_0096, 0xc000_0374];
/// With fewer crashes than this it can be chance that they happened at different places.
const NO_CHANCE: usize = 4;

/// The numbers that speak for a mistake in the program itself, wherever they come up: it noticed that something was wrong and
/// stopped, or it called itself without an end (`c00000fd`).
const ITS_OWN: [u32; 6] = [
    0xc000_0409,
    0x8000_0003,
    0xe06d_7363,
    0xe043_4352,
    0x4000_0015,
    0xc000_00fd,
];

/// What draws over games or records them: how the name of its file begins, and whose it is.
const OVERLAYS: [(&str, &str); 19] = [
    ("gameoverlayrenderer", "Steam"),
    ("discordhook", "Discord"),
    ("discordoverlay", "Discord"),
    ("nvspcap", "NVIDIA"),
    ("nvcamera", "NVIDIA"),
    ("amdihk", "AMD"),
    ("rtsshooks", "RivaTuner"),
    ("graphics-hook", "OBS"),
    ("medal-hook", "Medal"),
    ("ow-graphics-hook", "Overwolf"),
    ("owclient", "Overwolf"),
    ("eosovh", "Epic Games"),
    ("igo32", "EA"),
    ("igo64", "EA"),
    ("reshade", "ReShade"),
    ("specialk", "Special K"),
    ("nahimicosd", "Nahimic"),
    ("bdcam", "Bandicam"),
    ("fraps", "Fraps"),
];

/// Whatever has one of these in its place below the game's folder is a mod, or loads them.
const MODS: [&str; 8] = [
    r"\mods\",
    "ue4ss",
    "bepinex",
    "doorstop",
    "melonloader",
    "0harmony",
    "scripthook",
    "reframework",
];

/// Files of Windows that mod loaders take the place of: a game uses the one beside it first.
const STAND_INS: [&str; 14] = [
    "d3d8.dll",
    "d3d9.dll",
    "d3d10.dll",
    "d3d11.dll",
    "d3d12.dll",
    "dxgi.dll",
    "opengl32.dll",
    "dinput8.dll",
    "dsound.dll",
    "dwmapi.dll",
    "version.dll",
    "winhttp.dll",
    "wininet.dll",
    "winmm.dll",
];

/// How the names begin of what the drivers of NVIDIA, AMD and Intel put beside Windows' own files, and of what stands between a
/// game and the driver.
const GRAPHICS: [&str; 8] = [
    "nv", "amd", "ati", "igd", "d3d", "dxgi", "vulkan-1", "opengl32",
];

/// How the names begin of what runs the code of many games, wherever it lies: .NET and Java.
const RUNTIMES: [&str; 4] = ["coreclr", "clr", "mono-2.0", "jvm"];

/// The folders in which programs have a folder of their own.
const OF_PROGRAMS: [&str; 7] = [
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "Common Files",
    "Local",
    "Roaming",
    "Programs",
];

/// What Windows wrote down about programs that crashed in the last three months, as XML, the oldest first.
#[cfg(windows)]
pub use crate::event_log::crash_notes;

/// SUL is made for Windows. Elsewhere only its developers run it, and there made-up notes can be tried: `SUL_CRASH_NOTES` names a
/// file with one on each line.
#[cfg(not(windows))]
pub fn crash_notes() -> std::io::Result<Vec<String>> {
    let Some(file) = std::env::var_os("SUL_CRASH_NOTES") else {
        return Ok(Vec::new());
    };
    let notes = std::fs::read_to_string(file)?;
    Ok(notes.lines().map(str::to_owned).collect())
}

/// What Windows' notes say about the crashes of these games. `notes` are XML, the oldest first.
pub fn of_games(notes: &[String], games: &[GameView]) -> Vec<GameCrashes> {
    // One crash can write many notes, about what fell over after it. The first one tells the reason.
    let mut ends = BTreeMap::new();
    for (process, end) in notes.iter().filter_map(|note| read(note)) {
        ends.entry(process).or_insert(end);
    }
    let crashes = |game: &GameView| {
        let folder = path_key(Path::new(&game.install_dir));
        let mut ends: Vec<_> = ends
            .values()
            .filter(|end| below(&end.exe, &folder).is_some())
            .collect();
        ends.sort_by_key(|end| Reverse(end.at));
        let newest = ends.first()?.place();
        let same = ends.iter().filter(|end| end.place() == newest);
        let damaged = || ends.iter().filter(|end| end.damaged());
        let places: BTreeSet<_> = damaged().map(|end| end.place()).collect();
        Some(GameCrashes {
            game_id: game.id.clone(),
            same_place: if newest.is_some() { same.count() } else { 1 },
            scattered: places.len() >= NO_CHANCE && places.len() == damaged().count(),
            crashes: ends.iter().map(|end| end.crash(&folder)).collect(),
        })
    };
    games.iter().filter_map(crashes).collect()
}

/// One program that ended by itself.
struct End {
    at: u64,
    started: Option<u64>,
    program: String,
    version: String,
    /// The program with its folders, as a key.
    exe: String,
    fault: Option<Failed>,
}

/// Where it failed.
struct Failed {
    /// The file with its folders.
    path: String,
    code: u32,
    /// The same for the page.
    fault: Fault,
}

impl End {
    /// As if its memory were damaged.
    fn damaged(&self) -> bool {
        self.in_a_file().is_some_and(|f| DAMAGED.contains(&f.code))
    }

    fn place(&self) -> Option<(String, &str)> {
        let failed = self.in_a_file()?;
        Some((path_key(Path::new(&failed.path)), &failed.fault.place))
    }

    /// Only a file has places that can be compared: what a game writes for itself as it runs lies somewhere else after every start.
    fn in_a_file(&self) -> Option<&Failed> {
        self.fault.as_ref().filter(|f| f.path.contains('\\'))
    }

    /// For the page. `folder` is where its game is, as a key.
    fn crash(&self, folder: &str) -> Crash {
        let failed = self.fault.as_ref();
        Crash {
            at: self.at,
            ran: self
                .started
                .and_then(|started| self.at.checked_sub(started)),
            program: self.program.clone(),
            version: self.version.clone(),
            why: failed.map_or(Why::Stuck, |f| why(f.code, &f.path, folder)),
            fault: failed.map(|f| f.fault.clone()),
        }
    }
}

/// The likeliest reason for a crash with this number in this file. `folder` is where the game is, as a key.
fn why(code: u32, path: &str, folder: &str) -> Why {
    match code {
        // No memory left, and no more of it to be had.
        0xc000_0017 | 0xc000_012d => return Why::Memory,
        // Windows reads a program from the drive as it runs. This part could not be read.
        0xc000_0006 => return Why::Drive,
        // DirectX says so when the graphics card did not answer any more, or was gone.
        0x887a_0005..=0x887a_0007 | 0x887a_0020 => return Why::Graphics,
        _ => {}
    }
    let file = path_key(Path::new(path));
    let name = file.rsplit('\\').next().unwrap_or(&file);
    let begins = |beginnings: &[&str]| beginnings.iter().any(|b| name.starts_with(b));
    if let Some((_, whose)) = OVERLAYS.iter().find(|(b, _)| name.starts_with(b)) {
        Why::Overlay(whose)
    } else if let Some(rest) = below(&file, folder) {
        if MODS.iter().any(|m| rest.contains(m)) || STAND_INS.contains(&name) {
            Why::Mods
        } else if name.starts_with("d3d12core") {
            // A part of Windows that games bring along.
            Why::Graphics
        } else {
            Why::Game
        }
    } else if file.contains(r"\driverstore\") || begins(&GRAPHICS) {
        Why::Graphics
    } else if begins(&RUNTIMES) {
        Why::Game
    } else if file.contains(r":\windows\") || !file.contains('\\') {
        match ITS_OWN.contains(&code) {
            true => Why::Game,
            false => Why::Unclear,
        }
    } else {
        Why::Other(program_of(path))
    }
}

/// The program that a file belongs to, by the name of its folder.
fn program_of(path: &str) -> Option<String> {
    let of_programs = |folder: &&str| OF_PROGRAMS.iter().any(|f| f.eq_ignore_ascii_case(folder));
    let (folders, _) = path.rsplit_once('\\')?;
    let program = folders
        .split('\\')
        .skip_while(|folder| !of_programs(folder))
        .find(|folder| !of_programs(folder))?;
    (!program.eq_ignore_ascii_case("Temp")).then(|| program.to_owned())
}

/// What follows the folder in this path, when it lies in there. Both are keys.
fn below<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(folder)?;
    rest.starts_with('\\').then_some(rest)
}

/// Reads one note: which process it is about, and how that ended. Windows 10 gives the values no names, but their order is the same.
fn read(note: &str) -> Option<([String; 3], End)> {
    let (id, _) = note
        .split_once("<EventID")?
        .1
        .split_once('>')?
        .1
        .split_once('<')?;
    let at = seconds(note.split_once("SystemTime=")?.1.get(1..)?)?;
    let values = values(note.split_once("<EventData>")?.1);
    let value = |i: usize| values.get(i).cloned();
    let (process, started, exe, fault) = match id {
        "1000" => {
            let fault = Fault {
                file: value(3)?,
                version: value(4)?,
                code: value(6)?,
                place: value(7)?,
            };
            let code = u32::from_str_radix(&fault.code, 16).ok()?;
            let path = value(11)?;
            (8, 9, 10, Some(Failed { path, code, fault }))
        }
        "1002" => (2, 3, 5, None),
        _ => return None,
    };
    let (exe, started) = (path_key(Path::new(&value(exe)?)), value(started)?);
    let end = End {
        at,
        started: from_windows_time(&started),
        program: value(0)?,
        version: value(1)?,
        exe: exe.clone(),
        fault,
    };
    Some(([exe, value(process)?, started], end))
}

/// What stands between each `<Data …>` and its end.
fn values(note: &str) -> Vec<String> {
    let value = |rest: &str| {
        let (head, rest) = rest.split_once('>')?;
        match head.ends_with('/') {
            true => Some(String::new()),
            false => rest.split_once("</Data>").map(|(text, _)| plain(text)),
        }
    };
    note.split("<Data").skip(1).filter_map(value).collect()
}

/// XML keeps some signs for itself and writes them like this. `&amp;` is last, because it can stand before the rest of another one.
fn plain(text: &str) -> String {
    let signs = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&amp;", "&"),
    ];
    let back = |text: String, (written, sign): &(&str, &str)| text.replace(written, sign);
    signs.iter().fold(text.to_owned(), back)
}

/// Seconds since 1970, from a time like `2026-12-28T20:42:10.9363067Z`.
fn seconds(time: &str) -> Option<u64> {
    let number = |from: usize, to: usize| time.get(from..to)?.parse::<u32>().ok();
    let day = days_from_civil(number(0, 4)?, number(5, 7)?, number(8, 10)?)?;
    let (hours, minutes, seconds) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    Some(u64::from(day) * 86_400 + u64::from((hours * 60 + minutes) * 60 + seconds))
}

/// Seconds since 1970, from the hexadecimal number in which Windows counts time: steps of 100 nanoseconds since 1601.
fn from_windows_time(text: &str) -> Option<u64> {
    let steps = u64::from_str_radix(text.strip_prefix("0x").unwrap_or(text), 16).ok()?;
    (steps / 10_000_000).checked_sub(11_644_473_600)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::Status;
    use crate::registry::GameSource;

    const GAME: &str = r"D:\Steam\steamapps\common\Soup Quest";
    const EXE: &str = r"D:\Steam\steamapps\common\Soup Quest\bin\SoupQuest.exe";
    /// 2026-12-28 20:00:00 UTC, and the same as Windows counts it.
    const START: u64 = 1_798_488_000;
    const STARTED: &str = "0x1dd970604f8e000";

    /// One note, as Windows 11 writes it.
    fn note(id: u32, time: &str, fields: &[(&str, &str)]) -> String {
        let provider = match id {
            1002 => "Application Hang",
            _ => "Application Error",
        };
        let fields: String = fields
            .iter()
            .map(|(name, value)| format!("<Data Name='{name}'>{value}</Data>"))
            .collect();
        format!(
            "<Event xmlns='events'><System><Provider Name='{provider}' Guid='{{a0e9b465}}'/><EventID>{id}</EventID><Version>0</Version>\
             <Level>2</Level><TimeCreated SystemTime='{time}'/><EventRecordID>7</EventRecordID><Correlation/>\
             <Execution ProcessID='1936' ThreadID='4'/><Channel>Application</Channel><Computer>PC</Computer></System>\
             <EventData>{fields}</EventData></Event>"
        )
    }

    /// A crash of a program that Windows started at [`START`] under the number `process`.
    fn crash(time: &str, process: &str, exe: &str, file: &str, code: &str, place: &str) -> String {
        let name = |path: &str| path.rsplit('\\').next().unwrap().to_owned();
        note(
            1000,
            time,
            &[
                ("AppName", &name(exe)),
                ("AppVersion", "1.2.0.0"),
                ("AppTimeStamp", "65a1b2c3"),
                ("ModuleName", &name(file)),
                ("ModuleVersion", "32.0.15.6614"),
                ("ModuleTimeStamp", "65a1b2c4"),
                ("ExceptionCode", code),
                ("FaultingOffset", place),
                ("ProcessId", process),
                ("ProcessCreationTime", STARTED),
                ("AppPath", exe),
                ("ModulePath", file),
                ("IntegratorReportId", "0b0b0b0b-1111-2222-3333-444444444444"),
                ("PackageFullName", ""),
                ("PackageRelativeAppId", ""),
            ],
        )
    }

    /// A program that no longer answered.
    fn stuck(time: &str, process: &str, exe: &str) -> String {
        note(
            1002,
            time,
            &[
                ("AppName", "SoupQuest.exe"),
                ("AppVersion", "1.2.0.0"),
                ("ProcessId", process),
                ("StartTime", STARTED),
                ("TerminationTime", "436"),
                ("ExeFileName", exe),
                ("ReportId", "0b0b0b0b-1111-2222-3333-444444444444"),
                ("PackageFullName", ""),
                ("PackageRelativeAppId", ""),
                ("HangType", "Unknown"),
            ],
        )
    }

    fn game(id: &str, folder: &str) -> GameView {
        GameView {
            id: id.to_owned(),
            name: "Soup Quest".to_owned(),
            install_dir: folder.to_owned(),
            source: GameSource::Steam,
            store_id: None,
            publisher: None,
            steam_app_id: None,
            present: true,
            headline: Status::NotInvestigated,
            launcher: None,
            kind: None,
            adult: false,
            adult_by_owner: false,
        }
    }

    fn soup_quest(notes: &[String]) -> GameCrashes {
        let mut found = of_games(notes, &[game("steam-1", GAME)]);
        assert_eq!(found.len(), 1);
        found.remove(0)
    }

    const NVIDIA: &str =
        r"C:\WINDOWS\System32\DriverStore\FileRepository\nv_dispi.inf_amd64_1\nvwgf2umx.dll";
    const NTDLL: &str = r"C:\WINDOWS\SYSTEM32\ntdll.dll";

    /// As [`super::why`], for Soup Quest and the path of a file.
    fn why(code: u32, file: &str) -> Why {
        super::why(code, file, &path_key(Path::new(GAME)))
    }

    #[test]
    fn it_says_when_where_and_after_how_long_a_game_crashed() {
        let notes = [crash(
            "2026-12-28T20:42:10.9363067Z",
            "0x78c",
            EXE,
            NVIDIA,
            "c0000005",
            "00000000003b2c1e",
        )];
        let expected = GameCrashes {
            game_id: "steam-1".to_owned(),
            crashes: vec![Crash {
                at: START + 42 * 60 + 10,
                ran: Some(42 * 60 + 10),
                program: "SoupQuest.exe".to_owned(),
                version: "1.2.0.0".to_owned(),
                why: Why::Graphics,
                fault: Some(Fault {
                    file: "nvwgf2umx.dll".to_owned(),
                    version: "32.0.15.6614".to_owned(),
                    code: "c0000005".to_owned(),
                    place: "00000000003b2c1e".to_owned(),
                }),
            }],
            same_place: 1,
            scattered: false,
        };
        assert_eq!(soup_quest(&notes), expected);
    }

    #[test]
    fn an_older_windows_gives_the_same_values_without_names() {
        let named = crash(
            "2026-12-28T20:00:01Z",
            "0x78c",
            EXE,
            NTDLL,
            "c0000005",
            "1f",
        );
        let mut plain = String::new();
        for (i, part) in named.split("<Data Name='").enumerate() {
            match part.split_once("'>") {
                Some((_, value)) if i > 0 => plain.extend(["<Data>", value]),
                _ => plain.push_str(part),
            }
        }
        let plain = plain
            .replace("0x78c", "78c")
            .replace(STARTED, &STARTED[2..]);
        assert!(plain.contains("<Data>SoupQuest.exe</Data>"), "{plain}");
        assert_eq!(soup_quest(&[plain]), soup_quest(&[named]));
    }

    #[test]
    fn a_program_that_no_longer_answered_was_stuck() {
        let found = soup_quest(&[stuck("2026-12-28T20:10:00.5Z", "0x78c", EXE)]);
        assert_eq!(found.crashes.len(), 1);
        assert_eq!(found.crashes[0].why, Why::Stuck);
        assert_eq!(found.crashes[0].fault, None);
        assert_eq!(found.crashes[0].ran, Some(600));
        assert_eq!(found.crashes[0].program, "SoupQuest.exe");
    }

    #[test]
    fn one_crash_writes_many_notes_and_the_first_one_counts() {
        let after = |time| crash(time, "0x78c", EXE, NTDLL, "c0000026", "2");
        let notes = [
            crash("2026-12-28T20:00:08Z", "0x78c", EXE, EXE, "c0000409", "1"),
            after("2026-12-28T20:00:08Z"),
            after("2026-12-28T20:01:30Z"),
            // The next start has another number,
            crash("2026-12-28T20:05:00Z", "0x78d", EXE, NTDLL, "c000000d", "3"),
            after("2026-12-28T20:05:01Z").replace("0x78c", "0x78d"),
            // and later perhaps the same one again.
            crash("2026-12-29T10:00:00Z", "0x78c", EXE, NTDLL, "c0000005", "3")
                .replace(STARTED, "0x1dd977b39f34a00"),
        ];
        let found = soup_quest(&notes);
        let of = |crash: &Crash| (crash.fault.as_ref().unwrap().code.clone(), crash.ran);
        let expected = [("c0000005", 60), ("c000000d", 300), ("c0000409", 8)];
        assert_eq!(
            found.crashes.iter().map(of).collect::<Vec<_>>(),
            expected.map(|(code, ran)| (code.to_owned(), Some(ran)))
        );
    }

    #[test]
    fn without_the_time_of_their_starts_programs_are_told_apart_too() {
        let time = "2026-12-28T20:00:03Z";
        let other = r"D:\Steam\steamapps\common\Soup Quest\Other.exe";
        let notes = [
            crash(time, "0x3", EXE, NTDLL, "c0000005", "1"),
            crash(time, "0x4", EXE, NTDLL, "c0000005", "1"),
            crash(time, "0x3", other, NTDLL, "c0000005", "1"),
            stuck(time, "0x5", EXE),
            stuck(time, "0x6", EXE),
        ];
        let notes = notes.map(|note| note.replace(STARTED, "0x0"));
        assert_eq!(soup_quest(&notes).crashes.len(), 5);
    }

    #[test]
    fn the_newest_comes_first_and_the_same_place_is_counted() {
        let at = |time, process, place| crash(time, process, EXE, EXE, "c0000005", place);
        let notes = [
            at("2026-12-28T20:00:03Z", "0x3", "a1"),
            at("2026-12-28T20:00:01Z", "0x1", "a1"),
            at("2026-12-28T20:00:02Z", "0x2", "b2"),
            // Another file, and by chance as far into it.
            crash("2026-12-28T20:00:00Z", "0x4", EXE, NTDLL, "c0000005", "a1"),
        ];
        let found = soup_quest(&notes);
        let when: Vec<_> = found.crashes.iter().map(|c| c.at - START).collect();
        assert_eq!(when, [3, 2, 1, 0]);
        assert_eq!(found.same_place, 2);
    }

    /// There the number is only an address in the memory.
    #[test]
    fn outside_of_every_file_the_same_number_is_not_the_same_place() {
        let at = |process| {
            let time = "2026-12-28T20:00:03Z";
            crash(time, process, EXE, "unknown", "c0000005", "a1")
        };
        assert_eq!(soup_quest(&[at("0x1"), at("0x2")]).same_place, 1);
    }

    #[test]
    fn being_stuck_is_not_a_place() {
        let notes = [
            stuck("2026-12-28T20:00:03Z", "0x3", EXE),
            stuck("2026-12-28T20:00:02Z", "0x2", EXE),
        ];
        assert_eq!(soup_quest(&notes).same_place, 1);
    }

    #[test]
    fn only_what_lies_in_the_folder_of_a_game_is_its_crash() {
        let of = |exe: &str| crash("2026-12-28T20:00:03Z", "0x3", exe, NTDLL, "c0000005", "1");
        let games = [
            game("steam-1", GAME),
            game("steam-2", r"D:\Steam\steamapps\common\Soup"),
        ];
        let notes = [
            of(r"d:\steam\SteamApps\common\soup quest\SOUPQUEST.EXE"),
            of(r"C:\Program Files\Editor\Editor.exe"),
        ];
        let found = of_games(&notes, &games);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].game_id, "steam-1");
        assert_eq!(found[0].crashes.len(), 1);
        assert_eq!(of_games(&notes, &[]), []);
        assert_eq!(of_games(&[], &games), []);
    }

    #[test]
    fn a_name_with_signs_that_xml_keeps_for_itself_is_read_right() {
        let folder = r"D:\Games\Salt &amp; Pepper&apos;s &lt;3 &quot;Q&quot; &gt;&amp;lt;";
        let notes = [crash(
            "2026-12-28T20:00:03Z",
            "0x3",
            &format!(r"{folder}\a.exe"),
            NTDLL,
            "c0000005",
            "1",
        )];
        let games = [game("g", r#"D:\Games\Salt & Pepper's <3 "Q" >&lt;"#)];
        assert_eq!(of_games(&notes, &games).len(), 1);
    }

    #[test]
    fn an_empty_value_keeps_its_place() {
        let note = crash("2026-12-28T20:00:03Z", "0x3", EXE, NTDLL, "c0000005", "1");
        for empty in [
            "<Data Name='AppVersion'></Data>",
            "<Data Name='AppVersion'/>",
        ] {
            let version = "<Data Name='AppVersion'>1.2.0.0</Data>";
            let found = soup_quest(&[note.replace(version, empty)]);
            assert_eq!(found.crashes[0].version, "", "{empty}");
            let fault = found.crashes[0].fault.as_ref().unwrap();
            assert_eq!(fault.file, "ntdll.dll", "{empty}");
        }
    }

    /// Where the file lies matters as well as its name.
    #[test]
    fn the_file_says_who_is_to_blame() {
        let system = |name: &str| format!(r"C:\WINDOWS\System32\{name}");
        let driver =
            |name: &str| format!(r"C:\Windows\System32\DriverStore\FileRepository\x\{name}");
        let own = |name: &str| format!(r"{GAME}\{name}");
        let cases = [
            // The drivers of the three makers, and what games talk to them through.
            (driver("nvwgf2umx_cfg.dll"), Why::Graphics),
            (driver("nvoglv64.dll"), Why::Graphics),
            (driver("nvgpucomp64.dll"), Why::Graphics),
            (driver("amdxx64.dll"), Why::Graphics),
            (driver("atidxx64.dll"), Why::Graphics),
            (driver("igd10um64xe.DLL"), Why::Graphics),
            // Whatever its name is: a driver that a game loads is one for graphics.
            (driver("libmfxhw64.dll"), Why::Graphics),
            (system("nvapi64.dll"), Why::Graphics),
            (system("amdxc64.dll"), Why::Graphics),
            (system("d3d11.dll"), Why::Graphics),
            (system("DXGI.dll"), Why::Graphics),
            (system("vulkan-1.dll"), Why::Graphics),
            // Games bring this one along, and others with such names that are their own.
            (own(r"D3D12\D3D12Core.dll"), Why::Graphics),
            (own("nvngx_dlss.dll"), Why::Game),
            (own("amd_ags_x64.dll"), Why::Game),
            // What draws over games.
            (
                r"C:\Program Files (x86)\Steam\gameoverlayrenderer64.dll".to_owned(),
                Why::Overlay("Steam"),
            ),
            (
                r"C:\Users\a\AppData\Local\Discord\app-1\modules\DiscordHook64.dll".to_owned(),
                Why::Overlay("Discord"),
            ),
            (
                r"C:\Program Files (x86)\RivaTuner Statistics Server\RTSSHooks64.dll".to_owned(),
                Why::Overlay("RivaTuner"),
            ),
            (system("nvspcap64.dll"), Why::Overlay("NVIDIA")),
            (
                r"C:\ProgramData\obs-studio-hook\graphics-hook64.dll".to_owned(),
                Why::Overlay("OBS"),
            ),
            // Mods and their loaders.
            (own("UE4SS.dll"), Why::Mods),
            (own(r"BepInEx\core\anything.dll"), Why::Mods),
            (own(r"mods\better soup\soup.dll"), Why::Mods),
            // The game itself.
            (EXE.to_owned(), Why::Game),
            (own(r"SoupQuest_Data\Plugins\anything.dll"), Why::Game),
            (own("DStorageCore.dll"), Why::Game),
            // What runs the code of many games, wherever it lies.
            (
                r"C:\Program Files\dotnet\shared\Microsoft.NETCore.App\8.0.1\coreclr.dll"
                    .to_owned(),
                Why::Game,
            ),
            (
                r"C:\Program Files\Java\bin\server\jvm.dll".to_owned(),
                Why::Game,
            ),
            // Windows only notices it there.
            (NTDLL.to_owned(), Why::Unclear),
            (system("KERNELBASE.dll"), Why::Unclear),
            (r"C:\Windows\WinSxS\x\comctl32.dll".to_owned(), Why::Unclear),
            ("unknown".to_owned(), Why::Unclear),
            (String::new(), Why::Unclear),
        ];
        for (file, expected) in cases {
            assert_eq!(why(0xc000_0005, &file), expected, "{file}");
        }
    }

    /// The name of a file tells the owner little, the folder of its program more.
    #[test]
    fn a_file_of_another_program_names_the_program() {
        for file in [
            r"C:\Program Files\Voice Changer\hook.dll",
            r"c:\program files (x86)\Voice Changer\bin\hook.dll",
            r"C:\Program Files\Common Files\Voice Changer\hook.dll",
            r"C:\ProgramData\Voice Changer\hook.dll",
            r"C:\Users\a\AppData\Local\Voice Changer\app-1\hook.dll",
            r"C:\Users\a\AppData\Local\Programs\Voice Changer\hook.dll",
            r"C:\Users\a\AppData\Roaming\Voice Changer\hook.dll",
        ] {
            let whose = Some("Voice Changer".to_owned());
            assert_eq!(why(0xc000_0005, file), Why::Other(whose), "{file}");
        }
        for file in [
            r"C:\Program Files\hook.dll",
            r"C:\Program Files\Common Files\hook.dll",
            r"D:\Tools\Voice Changer\hook.dll",
            r"C:\Users\a\Desktop\hook.dll",
            r"C:\Users\a\AppData\Local\Temp\hook.dll",
        ] {
            assert_eq!(why(0xc000_0005, file), Why::Other(None), "{file}");
        }
    }

    /// A loader takes the place of a file of Windows: the game loads the one that lies beside it.
    #[test]
    fn a_file_of_windows_in_the_folder_of_the_game_is_a_loader() {
        for name in [
            "dwmapi.dll",
            "winhttp.dll",
            "Version.dll",
            "dinput8.dll",
            "dxgi.dll",
            "d3d11.dll",
        ] {
            let beside = format!(r"{GAME}\bin\{name}");
            assert_eq!(why(0xc000_0005, &beside), Why::Mods, "{name}");
            let real = format!(r"C:\Windows\System32\{name}");
            assert_ne!(why(0xc000_0005, &real), Why::Mods, "{name}");
        }
    }

    #[test]
    fn a_game_in_a_folder_named_mods_is_no_mod() {
        let folder = path_key(Path::new(r"D:\Mods\Soup Quest"));
        let exe = r"D:\Mods\Soup Quest\SoupQuest.exe";
        assert_eq!(super::why(0xc000_0005, exe, &folder), Why::Game);
    }

    #[test]
    fn some_numbers_say_more_than_the_file() {
        for code in [0xc000_0017, 0xc000_012d] {
            assert_eq!(why(code, EXE), Why::Memory);
            assert_eq!(why(code, NVIDIA), Why::Memory);
        }
        assert_eq!(why(0xc000_0006, NTDLL), Why::Drive);
        // The graphics card did not answer any more, or was gone.
        for code in [0x887a_0005, 0x887a_0006, 0x887a_0007, 0x887a_0020] {
            assert_eq!(why(code, EXE), Why::Graphics, "{code:x}");
        }
        assert_eq!(why(0x887a_0001, EXE), Why::Game, "the game asked wrongly");
        // It stopped itself: Windows' file is only where it asked for that.
        for code in [
            0xc000_0409,
            0x8000_0003,
            0xe06d_7363,
            0xe043_4352,
            0x4000_0015,
            // Or it called itself without an end.
            0xc000_00fd,
        ] {
            let kernel = r"C:\Windows\System32\KERNELBASE.dll";
            assert_eq!(why(code, kernel), Why::Game, "{code:x}");
            assert_eq!(why(code, NVIDIA), Why::Graphics, "{code:x}");
        }
    }

    #[test]
    fn another_place_each_time_may_be_the_pc() {
        let codes = ["c0000005", "c000001d", "c0000374", "c0000096"];
        let at = |places: [&str; 4], codes: [&str; 4]| {
            [0, 1, 2, 3].map(|i| {
                let process = format!("0x{i}");
                crash(
                    "2026-12-28T20:00:03Z",
                    &process,
                    EXE,
                    NTDLL,
                    codes[i],
                    places[i],
                )
            })
        };
        let elsewhere = at(["a", "b", "c", "d"], codes);
        assert!(soup_quest(&elsewhere).scattered);
        assert!(
            !soup_quest(&elsewhere[1..]).scattered,
            "three can be chance"
        );
        assert!(!soup_quest(&at(["a", "b", "c", "a"], codes)).scattered);
        let mut again = elsewhere.to_vec();
        again.push(crash(
            "2026-12-28T20:00:04Z",
            "0x9",
            EXE,
            NTDLL,
            "c0000005",
            "a",
        ));
        assert!(!soup_quest(&again).scattered, "one place came twice");
        // What it did to itself says nothing about the PC, whether it stands alone or among the others.
        let own_doing = at(
            ["a", "b", "c", "d"],
            ["c0000409", "e0434352", "80000003", "c0000005"],
        );
        assert!(!soup_quest(&own_doing).scattered);
        let mut among = elsewhere.to_vec();
        among.push(crash(
            "2026-12-28T20:00:04Z",
            "0x9",
            EXE,
            EXE,
            "c0000409",
            "a",
        ));
        among.push(stuck("2026-12-28T20:00:05Z", "0x10", EXE));
        assert!(soup_quest(&among).scattered);
    }

    /// Code that a game makes while it runs lies in no file, and somewhere else after every start.
    #[test]
    fn outside_of_every_file_another_place_says_nothing() {
        let outside = |place: &str| {
            let process = format!("0x{place}");
            crash(
                "2026-12-28T20:00:03Z",
                &process,
                EXE,
                "unknown",
                "c0000005",
                place,
            )
        };
        assert!(!soup_quest(&["a", "b", "c", "d"].map(outside)).scattered);
        // They do not hide four others either.
        let mut among = ["a", "b"].map(outside).to_vec();
        for place in ["1", "2", "3", "4"] {
            among.push(crash(
                "2026-12-28T20:00:03Z",
                place,
                EXE,
                NTDLL,
                "c0000005",
                place,
            ));
        }
        assert!(soup_quest(&among).scattered);
    }

    #[test]
    fn what_cannot_be_read_is_left_out() {
        let good = crash("2026-12-28T20:00:03Z", "0x3", EXE, NTDLL, "c0000005", "1");
        for bad in [
            String::new(),
            "<Event>".to_owned(),
            good.replace("2026-12-28T20:00:03Z", "yesterday"),
            good.replace("2026-12-28T20:00:03Z", "2026-13-41T20:00:03Z"),
            good.replace("SystemTime", "Time"),
            good.replace("<EventData>", ""),
            good.replace("<EventID>1000<", "<EventID>1001<"),
            good.replace("<Data", "<Nothing"),
            good[..good.len() / 2].to_owned(),
        ] {
            assert_eq!(
                of_games(std::slice::from_ref(&bad), &[game("steam-1", GAME)]),
                [],
                "{bad}"
            );
        }
        // Without a good time of its start, only that is missing.
        for start in [
            "",
            "soon",
            "0x0",
            "0xffffffffffffffff",
            "0x1ffffffffffffffff",
        ] {
            let found = soup_quest(&[good.replace(STARTED, start)]);
            assert_eq!(found.crashes[0].ran, None, "{start:?}");
        }
    }

    #[test]
    fn the_page_gets_these_names() {
        let notes = [
            crash("2026-12-28T20:00:03Z", "0x3", EXE, NTDLL, "c0000005", "1f"),
            stuck("2026-12-28T20:00:02Z", "0x2", EXE),
        ];
        let page = serde_json::to_value(of_games(&notes, &[game("steam-1", GAME)])).unwrap();
        let expected = serde_json::json!([
            { "game_id": "steam-1", "same_place": 1, "scattered": false, "crashes": [
                { "at": START + 3, "ran": 3, "program": "SoupQuest.exe", "version": "1.2.0.0", "why": "unclear",
                  "fault": { "file": "ntdll.dll", "version": "32.0.15.6614", "code": "c0000005", "place": "1f" } },
                { "at": START + 2, "ran": 2, "program": "SoupQuest.exe", "version": "1.2.0.0", "why": "stuck", "fault": null },
            ]}
        ]);
        assert_eq!(page, expected);
        let of = |why| serde_json::to_value(why).unwrap();
        assert_eq!(
            of(Why::Overlay("Steam")),
            serde_json::json!({ "overlay": "Steam" })
        );
        assert_eq!(of(Why::Other(None)), serde_json::json!({ "other": null }));
    }
}
