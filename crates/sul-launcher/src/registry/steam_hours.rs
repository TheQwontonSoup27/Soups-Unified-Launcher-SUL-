//! The hours that Steam counted for the account that is signed in, from Steam's own files on this PC.
//!
//! No key, no internet, and nothing is written. Steam keeps a folder for every account that was ever signed in here; only the one
//! that is signed in is read. While Steam runs it writes this file again every now and then, so a game played a minute ago may be
//! missing.

use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::steam_achievements::SteamAchievements;
use super::steam_apps::SteamApps;
use super::steam_library::{SteamLibrary, list_of, start_folders};
use super::steam_store::SteamStore;
use super::vdf::{self, Value};
use super::{Hive, KeyPath, RegistryAccess, View};
use crate::fsys::{FileSystem, StdFs};
use crate::pictures::SteamPictures;
use sul_stats::LocalGame;

/// Steam's first day, the twelfth of September 2003, in Unix seconds.
const STEAM_BEGAN: u64 = 1_063_324_800;
/// What comes before the account's number in the long number Steam gives a person.
const PERSON: u64 = 0x0110_0001;
const FILE: &str = "localconfig.vdf";

/// What Steam's files say about one account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamHours {
    /// Steam's number for the account on this PC, which is the name of its folder.
    pub account: u32,
    /// The name that the account shows to others, if Steam's list of accounts has it.
    pub name: Option<String>,
    /// Every game with play time or a day on which it was last played, by its Steam number.
    pub games: Vec<LocalGame>,
    /// Where Steam keeps what the games are called.
    pub apps: SteamApps,
}

/// Why there are no hours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoHours {
    NoSteam,
    WhichAccount,
    NothingYet,
    Unreadable(String),
}

impl fmt::Display for NoHours {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSteam => f.write_str("Steam was not found on this PC."),
            Self::WhichAccount => f.write_str(
                "Several Steam accounts were used on this PC, and SUL cannot tell which one is yours. Open Steam and sign in.",
            ),
            Self::NothingYet => f.write_str(
                "Steam has not written any hours on this PC yet. It does that some time after a game was played.",
            ),
            Self::Unreadable(why) => write!(f, "Steam's file with your hours cannot be read: {why}."),
        }
    }
}

/// The hours on this PC.
pub fn system_hours() -> Result<SteamHours, NoHours> {
    steam_hours(&Settings, &StdFs)
}

/// Steam's lists on this PC. None without Steam.
#[cfg(windows)]
pub(super) fn system_apps() -> Option<SteamApps> {
    let steam = steam_folder(&Settings, &StdFs).ok()?;
    Some(SteamApps::new(&steam))
}

/// The pictures on this PC. None without Steam.
pub fn system_pictures() -> Option<SteamPictures> {
    steam_pictures(&Settings, &StdFs)
}

/// The achievements on this PC, of the account that is signed in. None without Steam or when that account is not known.
pub fn system_achievements() -> Option<SteamAchievements> {
    steam_achievements(&Settings, &StdFs)
}

/// What Steam's store says about the games, as far as Steam keeps it on this PC. None without Steam.
pub fn system_store() -> Option<SteamStore> {
    steam_store(&Settings, &StdFs)
}

/// Steam's libraries on this PC, as Steam lists them. None without Steam.
pub fn system_libraries() -> Vec<SteamLibrary> {
    steam_libraries(&Settings, &StdFs)
}

#[cfg(windows)]
use super::WindowsRegistry as Settings;

/// SUL is made for Windows. Elsewhere only its developers run it, and there a made-up Steam folder can be tried.
#[cfg(not(windows))]
struct Settings;

#[cfg(not(windows))]
impl RegistryAccess for Settings {
    fn subkeys(&self, _: &KeyPath) -> sul_core::Result<Vec<super::RawKey>> {
        Ok(Vec::new())
    }

    fn key(&self, _: &KeyPath) -> sul_core::Result<Option<super::RawKey>> {
        Ok(None)
    }
}

/// The hours of the account that is signed in.
fn steam_hours<R, F>(registry: &R, fs: &F) -> Result<SteamHours, NoHours>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    let steam = steam_folder(registry, fs)?;
    let accounts = accounts(fs, &steam);
    let account = signed_in(registry, fs, &steam, &accounts)?;
    let config = steam
        .join("userdata")
        .join(account.to_string())
        .join("config");
    let text = fs
        .read_to_string(&config.join(FILE))
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => NoHours::NothingYet,
            _ => NoHours::Unreadable(e.to_string()),
        })?;
    let mut games = games(&text)
        .ok_or_else(|| NoHours::Unreadable("SUL found no list of games in it".into()))?;
    games.sort_by_key(|g| g.appid);
    let name = accounts.into_iter().find(|a| a.number == account);
    Ok(SteamHours {
        account,
        name: name.and_then(|a| a.name),
        games,
        apps: SteamApps::new(&steam),
    })
}

/// Steam's pictures, with those that the account that is signed in chose itself.
fn steam_pictures<R, F>(registry: &R, fs: &F) -> Option<SteamPictures>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    let steam = steam_folder(registry, fs).ok()?;
    let account = signed_in(registry, fs, &steam, &accounts(fs, &steam)).ok();
    Some(SteamPictures::new(&steam, account))
}

/// The store, with the sentences that Steam loaded for the account that is signed in.
fn steam_store<R, F>(registry: &R, fs: &F) -> Option<SteamStore>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    let steam = steam_folder(registry, fs).ok()?;
    let account = signed_in(registry, fs, &steam, &accounts(fs, &steam)).ok();
    Some(SteamStore::new(&steam, account))
}

fn steam_achievements<R, F>(registry: &R, fs: &F) -> Option<SteamAchievements>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    let steam = steam_folder(registry, fs).ok()?;
    let account = signed_in(registry, fs, &steam, &accounts(fs, &steam)).ok()?;
    Some(SteamAchievements::new(&steam, account))
}

fn steam_libraries<R, F>(registry: &R, fs: &F) -> Vec<SteamLibrary>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    let steam = steam_folder(registry, fs).ok();
    let list = steam.and_then(|steam| list_of(fs, &steam).ok());
    list.unwrap_or_default()
}

/// The folder Steam is installed in.
fn steam_folder<R, F>(registry: &R, fs: &F) -> Result<PathBuf, NoHours>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    let folders = start_folders(registry, fs).map_err(|e| NoHours::Unreadable(e.to_string()))?;
    let there = folders.into_iter().find(|dir| fs.is_dir(dir));
    there.ok_or(NoHours::NoSteam)
}

/// The account that is signed in: what Steam's own list says, then Windows' settings, then the only one there is.
fn signed_in<R, F>(registry: &R, fs: &F, steam: &Path, accounts: &[Account]) -> Result<u32, NoHours>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    match last_signed_in(accounts).or_else(|| active_user(registry)) {
        Some(account) => Ok(account),
        None => the_only_one(fs, &steam.join("userdata")),
    }
}

struct Account {
    number: u32,
    name: Option<String>,
    /// Some versions of Steam mark the account that signed in last, all write when each did.
    marked: bool,
    time: u64,
}

/// Steam's list of the accounts that signed in here. None when there is no such list.
fn accounts<F: FileSystem + ?Sized>(fs: &F, steam: &Path) -> Vec<Account> {
    let list = steam.join("config").join("loginusers.vdf");
    let document = fs.read_to_string(&list).ok().and_then(|t| vdf::parse(&t));
    let users = document.as_ref().and_then(|d| d.get("users"));
    users
        .map_or(&[][..], Value::entries)
        .iter()
        .filter_map(|(id, user)| {
            let id: u64 = id.parse().ok()?;
            let text = |key| user.get(key).and_then(Value::as_str);
            (id >> 32 == PERSON).then(|| Account {
                number: id as u32,
                name: text("PersonaName").map(str::to_owned),
                marked: text("MostRecent") == Some("1"),
                time: text("timestamp").and_then(|t| t.parse().ok()).unwrap_or(0),
            })
        })
        .collect()
}

fn last_signed_in(accounts: &[Account]) -> Option<u32> {
    let when = |a: &Account| (a.marked, a.time);
    let last = accounts.iter().max_by_key(|a| when(a))?;
    let as_late = accounts.iter().filter(|a| when(a) == when(last)).count();
    (as_late == 1).then_some(last.number)
}

/// The account that Windows' settings call signed in while Steam runs.
fn active_user<R: RegistryAccess + ?Sized>(registry: &R) -> Option<u32> {
    let path = KeyPath::new(
        Hive::CurrentUser,
        View::Registry64,
        r"SOFTWARE\Valve\Steam\ActiveProcess",
    );
    let key = registry.key(&path).ok().flatten()?;
    key.dword("ActiveUser").filter(|user| *user != 0)
}

/// Steam makes folders in `userdata` for more than the accounts that play here, so only one with hours counts.
fn the_only_one<F: FileSystem + ?Sized>(fs: &F, userdata: &Path) -> Result<u32, NoHours> {
    let has_hours = |account: &u32| {
        let config = userdata.join(account.to_string()).join("config");
        fs.list_dir(&config)
            .is_ok_and(|inside| inside.iter().any(|f| f.name.eq_ignore_ascii_case(FILE)))
    };
    let folders = fs.list_dir(userdata).unwrap_or_default();
    let mut found = folders
        .iter()
        .filter_map(|folder| folder.name.parse().ok())
        .filter(|account| *account != 0 && has_hours(account));
    match (found.next(), found.next()) {
        (Some(account), None) => Ok(account),
        (Some(_), Some(_)) => Err(NoHours::WhichAccount),
        (None, _) => Err(NoHours::NothingYet),
    }
}

/// `None` when this is not the file it should be.
fn games(text: &str) -> Option<Vec<LocalGame>> {
    let document = vdf::parse(text)?;
    let apps = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]
        .iter()
        .try_fold(&document, |value, key| value.get(key))?;
    Some(apps.entries().iter().filter_map(game).collect())
}

fn game((name, app): &(String, Value)) -> Option<LocalGame> {
    let number = |key| app.get(key)?.as_str()?.parse::<u64>().ok();
    let minutes = |key| {
        number(key)
            .filter(|n| *n > 0)
            .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
    };
    let game = LocalGame {
        appid: name.parse().ok()?,
        minutes_total: minutes("Playtime"),
        minutes_2w: minutes("Playtime2wks"),
        last_played: number("LastPlayed").filter(|time| *time >= STEAM_BEGAN),
    };
    (game.minutes_total.is_some() || game.last_played.is_some()).then_some(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsys::fake::FakeFs;
    use crate::registry::access::{MemoryRegistry, s};
    use crate::registry::{Hive, RegValue, View};

    const FIRST: u32 = 1001;
    const SECOND: u32 = 2002;

    fn steam() -> PathBuf {
        PathBuf::from(r"C:\Steam")
    }

    /// `active` is the account that Windows' settings call signed in.
    fn registry(active: Option<u32>) -> MemoryRegistry {
        let mut reg = MemoryRegistry::default();
        reg.add(
            Hive::CurrentUser,
            View::Registry64,
            r"SOFTWARE\Valve\Steam",
            &[("SteamPath", s("C:/Steam"))],
        );
        if let Some(user) = active {
            reg.add(
                Hive::CurrentUser,
                View::Registry64,
                r"SOFTWARE\Valve\Steam\ActiveProcess",
                &[("ActiveUser", RegValue::Dword(user))],
            );
        }
        reg
    }

    /// Steam's list of accounts: number, name, and what else it says about each.
    fn accounts(list: &[(u32, &str, &str)]) -> String {
        let one = |(account, name, more): &(u32, &str, &str)| {
            let long = 0x0110_0001_0000_0000 + u64::from(*account);
            format!(
                r#""{long}" {{ "AccountName" "login{account}" "PersonaName" "{name}" {more} }}"#
            )
        };
        let all: Vec<_> = list.iter().map(one).collect();
        format!(r#""users" {{ {} }}"#, all.join("\n"))
    }

    fn hours(apps: &str) -> String {
        format!(
            r#""UserLocalConfigStore"
            {{
                "friends" {{ "note" "{{\"a\":[1]}}" }}
                "Software" {{ "Valve" {{ "steam" {{ "SmallMode" "0" "apps" {{ {apps} }} }} }} }}
            }}"#
        )
    }

    fn file_of(account: u32) -> PathBuf {
        steam()
            .join("userdata")
            .join(account.to_string())
            .join("config")
            .join("localconfig.vdf")
    }

    fn list() -> PathBuf {
        steam().join("config").join("loginusers.vdf")
    }

    fn game(
        appid: u32,
        minutes: Option<u32>,
        two_weeks: Option<u32>,
        last: Option<u64>,
    ) -> LocalGame {
        LocalGame {
            appid,
            minutes_total: minutes,
            minutes_2w: two_weeks,
            last_played: last,
        }
    }

    const ONE_GAME: &str = r#"
        "553850"
        {
            "LastPlayed"     "1760000000"
            "Playtime2wks"   "120"
            "Playtime"       "6000"
            "cloud" { "last_sync_state" "synchronized" }
        }"#;

    /// Two accounts with hours, and Steam's list of accounts as given.
    fn two(list_of: &[(u32, &str, &str)]) -> FakeFs {
        FakeFs::new()
            .file(list(), &accounts(list_of))
            .file(file_of(FIRST), &hours(ONE_GAME))
            .file(file_of(SECOND), &hours(ONE_GAME))
    }

    fn account_in(fs: &FakeFs, active: Option<u32>) -> Result<(u32, Option<String>), NoHours> {
        steam_hours(&registry(active), fs).map(|found| (found.account, found.name))
    }

    #[test]
    fn the_hours_of_an_account_are_read() {
        let fs = FakeFs::new()
            .file(list(), &accounts(&[(FIRST, "One", "")]))
            .file(file_of(FIRST), &hours(ONE_GAME));
        assert_eq!(
            steam_hours(&registry(None), &fs).unwrap(),
            SteamHours {
                account: FIRST,
                name: Some("One".into()),
                games: vec![game(553_850, Some(6000), Some(120), Some(1_760_000_000))],
                apps: SteamApps::new(&steam()),
            }
        );
    }

    #[test]
    fn games_come_by_number_and_what_has_no_play_or_no_number_is_left_out() {
        let fs = FakeFs::new().file(
            file_of(FIRST),
            &hours(
                r#"
                "900" { "playtime" "15" }
                "7" { "cloud" { "last_sync_state" "synchronized" } }
                "440" { "LastPlayed" "1500000000" }
                "441" { "LastPlayed" "0" "Playtime" "0" }
                "442" { "Playtime" "many" }
                "443" "30"
                "soup" { "Playtime" "30" }
                "99999999999" { "Playtime" "30" }"#,
            ),
        );
        assert_eq!(
            steam_hours(&registry(None), &fs).unwrap().games,
            [
                game(440, None, None, Some(1_500_000_000)),
                game(900, Some(15), None, None),
            ]
        );
    }

    /// Steam is said to write the second of January 1970 for a game that was played before it kept the day.
    #[test]
    fn a_last_day_before_steam_existed_is_no_day() {
        let fs = FakeFs::new().file(
            file_of(FIRST),
            &hours(r#""10" { "Playtime" "50" "LastPlayed" "86400" }"#),
        );
        assert_eq!(
            steam_hours(&registry(None), &fs).unwrap().games,
            [game(10, Some(50), None, None)]
        );
    }

    #[test]
    fn of_several_accounts_the_one_that_signed_in_last_counts() {
        let second = Ok((SECOND, Some("Two".to_owned())));
        for marks in [
            [r#""MostRecent" "0""#, r#""MostRecent" "1""#],
            [r#""timestamp" "1700000000""#, r#""timestamp" "1700000001""#],
            // The mark says more than the time.
            [
                r#""mostrecent" "0" "timestamp" "2""#,
                r#""mostrecent" "1" "timestamp" "1""#,
            ],
        ] {
            let fs = two(&[(FIRST, "One", marks[0]), (SECOND, "Two", marks[1])]);
            assert_eq!(account_in(&fs, Some(FIRST)), second, "{marks:?}");
        }
    }

    #[test]
    fn when_the_list_does_not_tell_windows_settings_do() {
        let same = &[(FIRST, "One", ""), (SECOND, "Two", "")];
        assert_eq!(
            account_in(&two(same), Some(SECOND)),
            Ok((SECOND, Some("Two".into())))
        );
        assert_eq!(account_in(&two(&[]), Some(SECOND)), Ok((SECOND, None)));
        // Steam writes 0 while nobody is signed in.
        for nobody in [Some(0), None] {
            assert_eq!(account_in(&two(same), nobody), Err(NoHours::WhichAccount));
        }
    }

    #[test]
    fn the_only_account_with_hours_needs_no_mark() {
        let fs = FakeFs::new()
            .file(file_of(FIRST), &hours(ONE_GAME))
            // Steam makes folders for others too, and one for things without an account.
            .dir(
                steam()
                    .join("userdata")
                    .join("3003")
                    .join("7")
                    .join("remote"),
            )
            .dir(steam().join("userdata").join("4004").join("config"))
            .file(file_of(0), &hours(ONE_GAME))
            .dir(steam().join("userdata").join("anonymous").join("config"));
        assert_eq!(account_in(&fs, None), Ok((FIRST, None)));
        // A list that makes no sense changes nothing.
        assert_eq!(account_in(&fs.file(list(), "{{{"), None), Ok((FIRST, None)));
    }

    #[test]
    fn the_pictures_are_those_of_the_same_account() {
        let of = |account| Some(SteamPictures::new(&steam(), account));
        let pictures = |fs: &FakeFs, active| steam_pictures(&registry(active), fs);
        let fs = two(&[(FIRST, "One", ""), (SECOND, "Two", "")]);
        assert_eq!(pictures(&fs, Some(SECOND)), of(Some(SECOND)));
        // Steam's own pictures do not need an account.
        assert_eq!(pictures(&fs, None), of(None));
        assert_eq!(pictures(&FakeFs::new(), Some(SECOND)), None, "no Steam");
    }

    #[test]
    fn the_store_speaks_to_the_same_account() {
        let of = |account| Some(SteamStore::new(&steam(), account));
        let store = |fs: &FakeFs, active| steam_store(&registry(active), fs);
        let fs = two(&[(FIRST, "One", ""), (SECOND, "Two", "")]);
        assert_eq!(store(&fs, Some(SECOND)), of(Some(SECOND)));
        assert_eq!(store(&fs, None), of(None), "most of it needs no account");
        assert_eq!(store(&FakeFs::new(), Some(SECOND)), None, "no Steam");
    }

    #[test]
    fn the_achievements_are_those_of_the_same_account() {
        let achievements = |fs: &FakeFs, active| steam_achievements(&registry(active), fs);
        let fs = two(&[(FIRST, "One", ""), (SECOND, "Two", "")]);
        let second = SteamAchievements::new(&steam(), SECOND);
        assert_eq!(achievements(&fs, Some(SECOND)), Some(second));
        assert_eq!(achievements(&fs, None), None, "nobody knows whose");
        assert_eq!(achievements(&FakeFs::new(), Some(SECOND)), None, "no Steam");
    }

    #[test]
    fn the_libraries_are_those_that_steam_lists() {
        let libraries = |fs: &FakeFs| steam_libraries(&registry(None), fs);
        let list = steam().join("steamapps").join("libraryfolders.vdf");
        let text = r#""libraryfolders" { "0" { "path" "D:\\Games" "apps" { "440" "7" } } }"#;
        let games = SteamLibrary {
            folder: r"D:\Games".into(),
            games: [(440, 7)].into(),
        };
        let fs = FakeFs::new().dir(steam());
        assert_eq!(libraries(&fs), [], "Steam without a list");
        assert_eq!(libraries(&fs.file(list, text)), [games]);
        assert_eq!(libraries(&FakeFs::new()), [], "no Steam");
    }

    #[test]
    fn what_is_missing_is_named() {
        let of = |reg: &MemoryRegistry, fs: &FakeFs| steam_hours(reg, fs).unwrap_err();
        assert_eq!(
            of(&MemoryRegistry::default(), &FakeFs::new()),
            NoHours::NoSteam
        );
        let empty = FakeFs::new().dir(steam());
        assert_eq!(of(&registry(None), &empty), NoHours::NothingYet);
        let signed_in = FakeFs::new()
            .file(list(), &accounts(&[(FIRST, "One", "")]))
            .file(file_of(SECOND), &hours(ONE_GAME));
        assert_eq!(
            of(&registry(None), &signed_in),
            NoHours::NothingYet,
            "the hours of somebody else are not theirs"
        );
    }

    #[test]
    fn a_file_that_makes_no_sense_is_said_and_never_read_as_no_play() {
        for text in [
            "",
            "half a file {",
            r#""UserLocalConfigStore" { "Software" { } }"#,
        ] {
            let fs = FakeFs::new()
                .file(list(), &accounts(&[(FIRST, "One", "")]))
                .file(file_of(FIRST), text);
            let error = steam_hours(&registry(None), &fs).unwrap_err();
            assert!(matches!(error, NoHours::Unreadable(_)), "{text:?}: {error}");
        }
    }
}
