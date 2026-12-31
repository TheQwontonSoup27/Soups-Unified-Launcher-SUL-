//! The other launchers: Epic Games, Xbox, EA, Ubisoft and so on.
//!
//! Each marks its games in its own way, so there are several signs. Epic and Ubisoft keep a list that can be read
//! ([`of_epic`], [`of_ubisoft`]). Others are named by the command that takes a game off the PC ([`by_command`]), by the
//! folder into which they put their games ([`super::drives`]), or by what they leave in the folder of a game ([`by_mark`]).
//!
//! These signs are known from open source programs that read them. Not every one has been checked against its launcher from
//! this codebase.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::access::{Hive, KeyPath, RegistryAccess, View};
use super::paths::{clean_dir, name_id};
use super::{GameSource, InstalledGame, expand_env, path_key, version_text};
use crate::fsys::{DirEntryInfo, FileSystem};
use sul_core::Result;

pub(super) const AMAZON: &str = "Amazon Games";
pub(super) const BATTLE_NET: &str = "Battle.net";
pub(super) const EA: &str = "EA";
pub(super) const EPIC: &str = "Epic Games";
/// Games that GOG's own installer put on the PC. Those of GOG Galaxy are a [`GameSource`] of their own.
pub(super) const GOG: &str = "GOG";
pub(super) const ITCH: &str = "itch.io";
pub(super) const RIOT: &str = "Riot Games";
pub(super) const ROCKSTAR: &str = "Rockstar Games";
pub(super) const UBISOFT: &str = "Ubisoft";
pub(super) const XBOX: &str = "Xbox";

/// What stands in the command that takes a game off the PC, in small letters. All the words of a row have to be there.
const COMMANDS: [(&[&str], &str); 6] = [
    (&["battle.net", "--uid="], BATTLE_NET),
    (&["riotclientservices.exe"], RIOT),
    (&["rockstar games", "-uninstall="], ROCKSTAR),
    (&["uplay://"], UBISOFT),
    (&["\\eainstaller\\"], EA),
    (&["amazon game remover"], AMAZON),
];

/// How a file or folder is called, or how its name begins, that a launcher leaves in the folder of its game, in small
/// letters. The first one that is there counts: Rockstar marks its games in every store.
const MARKS: [(&str, &str); 8] = [
    (".egstore", EPIC),
    ("goggame-", GOG),
    (".itch", ITCH),
    ("fuel.json", AMAZON),
    ("uplay_install.", UBISOFT),
    ("__installer", EA),
    (".build.info", BATTLE_NET),
    ("title.rgl", ROCKSTAR),
];

/// The launcher whose games are taken off the PC with such a command.
pub(super) fn by_command(uninstall: &str) -> Option<&'static str> {
    let command = uninstall.to_ascii_lowercase();
    let says = |words: &[&str]| words.iter().all(|word| command.contains(word));
    let row = COMMANDS.iter().find(|(words, _)| says(words));
    row.map(|(_, launcher)| *launcher)
}

/// The launcher that a game belongs to with this in its folder.
pub(super) fn by_mark(inside: &[DirEntryInfo]) -> Option<&'static str> {
    let is_there = |mark: &str| {
        let mut heads = inside.iter().filter_map(|e| e.name.get(..mark.len()));
        heads.any(|head| head.eq_ignore_ascii_case(mark))
    };
    let row = MARKS.iter().find(|(mark, _)| is_there(mark));
    row.map(|(_, launcher)| *launcher)
}

/// A game from the list of a launcher. It gets the id that the search through the drives gives this folder, so a game that
/// SUL has listed already stays the same one.
fn listed(dir: &str, name: Option<&str>, launcher: &str) -> Option<InstalledGame> {
    let dir = clean_dir(dir)?;
    let folder = dir.rsplit('\\').next()?;
    let name = name.unwrap_or(folder).trim();
    let id = name_id("lib", folder, &path_key(Path::new(&dir)));
    (!name.is_empty()).then(|| InstalledGame {
        launcher: Some(launcher.to_owned()),
        ..InstalledGame::new(id, name, &dir, GameSource::DriveScan)
    })
}

/// What SUL reads of one of Epic's lists. There is one for each thing that Epic has installed.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicItem {
    display_name: String,
    install_location: String,
    app_name: String,
    /// For an add-on the game that it belongs to, otherwise the game itself.
    #[serde(default)]
    main_game_app_name: String,
    /// Epic installs other things than games, too: its engine, for example.
    #[serde(default)]
    app_categories: Vec<String>,
    #[serde(default)]
    app_version_string: String,
}

impl EpicItem {
    fn is_a_game(&self) -> bool {
        (self.main_game_app_name.is_empty() || self.main_game_app_name == self.app_name)
            && self.app_categories.iter().any(|one| one == "games")
    }
}

/// The version of the Xbox game in `dir`. Every one of them brings a file that says what it is.
pub(super) fn xbox_version<F: FileSystem + ?Sized>(fs: &F, dir: &Path) -> Option<String> {
    let config = dir.join("Content").join("MicrosoftGame.config");
    version_in(&fs.read_to_string(&config).ok()?)
}

/// `1.0.0.0` in `<Identity Name="Foo" Publisher="CN=Foo Studio" Version="1.0.0.0"/>`.
fn version_in(config: &str) -> Option<String> {
    let (identity, _) = config.split_once("<Identity")?.1.split_once('>')?;
    let mut parts = identity.split_whitespace();
    let version = parts.find_map(|part| part.strip_prefix("Version=\""))?;
    version_text(version.split_once('"')?.0)
}

/// Where Epic keeps its lists.
pub(super) fn epics_lists() -> PathBuf {
    expand_env(r"%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests").into()
}

/// The games that Epic lists, wherever they are.
pub(super) fn of_epic<F: FileSystem + ?Sized>(fs: &F, lists: &Path) -> Vec<InstalledGame> {
    let read = |file: DirEntryInfo| {
        if !file.name.to_ascii_lowercase().ends_with(".item") {
            return None;
        }
        let text = fs.read_to_string(&lists.join(&file.name)).ok()?;
        let item: EpicItem = serde_json::from_str(&text)
            .inspect_err(|error| {
                tracing::warn!(file = %file.name, %error, "one of Epic's lists could not be read");
            })
            .ok()?;
        let game = item
            .is_a_game()
            .then(|| listed(&item.install_location, Some(&item.display_name), EPIC))??;
        Some(InstalledGame {
            version: version_text(&item.app_version_string),
            ..game
        })
    };
    let files = fs.list_dir(lists).unwrap_or_default();
    files.into_iter().filter_map(read).collect()
}

/// The games that Ubisoft lists, wherever they are. The list does not say their names, so they are called like their folders.
pub(super) fn of_ubisoft<R: RegistryAccess + ?Sized>(registry: &R) -> Result<Vec<InstalledGame>> {
    // Ubisoft's launcher is a 32-bit program.
    let list = KeyPath::new(
        Hive::LocalMachine,
        View::Registry32,
        r"SOFTWARE\Ubisoft\Launcher\Installs",
    );
    let games = registry.subkeys(&list)?;
    let read = |game: &super::RawKey| listed(game.string("InstallDir")?, None, UBISOFT);
    Ok(games.iter().filter_map(read).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsys::fake::FakeFs;
    use crate::registry::access::{MemoryRegistry, s};
    use sul_core::storage::validate_game_id;

    #[test]
    fn the_command_that_takes_a_game_off_the_pc_names_its_launcher() {
        for (command, launcher) in [
            (
                r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=foo --displayname="Foo Craft""#,
                Some("Battle.net"),
            ),
            (
                r#""C:\Riot Games\Riot Client\RiotClientServices.exe" --uninstall-product=foo --uninstall-patchline=live"#,
                Some("Riot Games"),
            ),
            (
                r#""C:\Program Files\Rockstar Games\Launcher\Launcher.exe" -enableFullMode -uninstall=foo"#,
                Some("Rockstar Games"),
            ),
            (
                r#""C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\UbisoftConnect.exe" uplay://uninstall/720"#,
                Some("Ubisoft"),
            ),
            (
                r#""C:\Program Files\Common Files\EAInstaller\Foo\Cleanup.exe" uninstall_game -autologging"#,
                Some("EA"),
            ),
            (
                r#""C:\Users\Me\AppData\Local\Amazon Games\App\Amazon Game Remover.exe" -m Game -p foo"#,
                Some("Amazon Games"),
            ),
            (r#""D:\Games\Foo\unins000.exe""#, None),
            ("MsiExec.exe /X{ABC}", None),
            // Parts of the launchers, which are no games.
            (
                r"C:\Program Files\Rockstar Games\Social Club\uninstallRGSCRedistributable.exe",
                None,
            ),
            (
                r"C:\Users\Me\AppData\Local\Amazon Games\App\Uninstall Amazon Games.exe",
                None,
            ),
            (
                r#""C:\ProgramData\Package Cache\{ABC}\EAappInstaller.exe" /uninstall"#,
                None,
            ),
        ] {
            assert_eq!(by_command(command), launcher, "{command}");
        }
    }

    /// The files and folders (with a `/` at the end) in the folder of a game.
    fn inside(names: &[&str]) -> Vec<DirEntryInfo> {
        let entry = |name: &&str| DirEntryInfo {
            name: name.trim_end_matches('/').to_owned(),
            is_dir: name.ends_with('/'),
        };
        names.iter().map(entry).collect()
    }

    #[test]
    fn what_a_launcher_leaves_in_the_folder_of_a_game_names_it() {
        for (names, launcher) in [
            (&["Foo.exe", ".egstore/"][..], Some("Epic Games")),
            (&["foo.exe", "goggame-1207658924.info"], Some("GOG")),
            (&[".itch/", "foo.exe"], Some("itch.io")),
            (&["Fuel.json", "foo.exe"], Some("Amazon Games")),
            (&["foo.exe", "uplay_install.manifest"], Some("Ubisoft")),
            (&["__Installer/", "foo.exe"], Some("EA")),
            (&[".build.info", "Foo Launcher.exe"], Some("Battle.net")),
            (&["Foo.exe", "title.rgl"], Some("Rockstar Games")),
            // Rockstar marks its games in every store. The store counts.
            (&["Foo.exe", "title.rgl", ".egstore/"], Some("Epic Games")),
            (&["foo.exe", "installer/", "build.info", "goggame"], None),
            (&[], None),
        ] {
            assert_eq!(by_mark(&inside(names)), launcher, "{names:?}");
        }
    }

    const LISTS: &str = r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests";

    /// One of Epic's lists, with the fields that SUL reads and one more.
    fn item(name: &str, folder: &str, app: &str, main: &str, categories: &[&str]) -> String {
        let item = serde_json::json!({
            "FormatVersion": 0,
            "DisplayName": name,
            "InstallLocation": folder,
            "AppName": app,
            "MainGameAppName": main,
            "AppCategories": categories,
        });
        item.to_string()
    }

    fn epics(files: &[(&str, &str)]) -> Vec<InstalledGame> {
        let lists = PathBuf::from(LISTS);
        let fs = files.iter().fold(FakeFs::new(), |fs, (name, text)| {
            fs.file(lists.join(name), text)
        });
        of_epic(&fs, &lists)
    }

    /// As the search through the drives lists a game in this folder, and with its launcher.
    fn game_of(name: &str, dir: &str, launcher: &str) -> InstalledGame {
        let folder = dir.rsplit('\\').next().unwrap();
        InstalledGame {
            launcher: Some(launcher.into()),
            ..InstalledGame::new(
                name_id("lib", folder, &path_key(Path::new(dir))),
                name,
                dir,
                GameSource::DriveScan,
            )
        }
    }

    const GAME: &[&str] = &["public", "games", "applications"];

    #[test]
    fn epics_lists_name_its_games_wherever_they_are() {
        let foo = item("Foo Quest", r"F:\Play\FooQuest", "abc", "abc", GAME);
        // Written with the other separator, and by a version that does not say which game it belongs to.
        let bar = item("Bar", "D:/Epic Games/Bar/", "Bar", "", GAME);
        let games = epics(&[("1A2B.item", &foo), ("3C4D.ITEM", &bar)]);
        assert_eq!(
            games,
            [
                game_of("Foo Quest", r"F:\Play\FooQuest", "Epic Games"),
                game_of("Bar", r"D:\Epic Games\Bar", "Epic Games")
            ]
        );
        for game in &games {
            validate_game_id(&game.id).unwrap();
        }
    }

    #[test]
    fn epics_lists_tell_the_version() {
        let foo = item("Foo", r"F:\Play\Foo", "abc", "abc", GAME);
        let with = |version: &str| {
            let mut item: serde_json::Value = serde_json::from_str(&foo).unwrap();
            item["AppVersionString"] = version.into();
            epics(&[("1A2B.item", &item.to_string())])[0]
                .version
                .clone()
        };
        assert_eq!(with("1.0.7-shipping").as_deref(), Some("1.0.7-shipping"));
        assert_eq!(with(" "), None);
        assert_eq!(epics(&[("1A2B.item", &foo)])[0].version, None);
    }

    #[test]
    fn an_xbox_game_tells_its_version_itself() {
        let identity = r#"Name="Foo.Quest" Publisher="CN=Foo Studio""#;
        for (config, version) in [
            (
                format!(
                    "<?xml version=\"1.0\"?>\r\n<Game configVersion=\"1\">\r\n  <Identity {identity}\r\n    Version=\"1.4.0.0\"/>\r\n</Game>"
                ),
                Some("1.4.0.0"),
            ),
            (
                format!(r#"<Game><Identity Version="2.0.1.0" {identity} /></Game>"#),
                Some("2.0.1.0"),
            ),
            // Another version than that of the game.
            (
                format!(
                    r#"<Game configVersion="1"><Identity {identity}/><Foo Version="9.9"/></Game>"#
                ),
                None,
            ),
            (
                format!(r#"<Game><Identity {identity} MinVersion="9.9"/></Game>"#),
                None,
            ),
            (r#"<Game><Identity Version=""/></Game>"#.into(), None),
            ("<Identity Version=\"1.0".into(), None),
            (String::new(), None),
        ] {
            assert_eq!(version_in(&config).as_deref(), version, "{config}");
        }
    }

    #[test]
    fn what_epic_lists_but_is_no_game_stays_out() {
        let at = r"D:\Epic Games\Foo";
        let good = item("Foo", at, "foo", "foo", GAME);
        let addon = item("More Foo", at, "more", "foo", &["public", "addons"]);
        let playable_addon = item("Foo 2", at, "two", "foo", GAME);
        let engine = item("Unreal Engine", at, "UE_5.0", "UE_5.0", &["engines"]);
        let nowhere = item("Nowhere", "", "no", "no", GAME);
        let nameless = item(" ", at, "less", "less", GAME);
        assert!(!epics(&[("good.item", &good)]).is_empty());
        for (name, text) in [
            ("addon.item", addon.as_str()),
            ("playable.item", &playable_addon),
            ("engine.item", &engine),
            ("nowhere.item", &nowhere),
            ("nameless.item", &nameless),
            ("old.item.bak", &good),
            ("broken.item", "{ \"DisplayName\": "),
            ("other.item", "[1, 2]"),
            ("empty.item", "{}"),
        ] {
            assert_eq!(epics(&[(name, text)]), [], "{name}");
            // It does not hide the others either.
            let both = epics(&[(name, text), ("good.item", &good)]);
            assert_eq!(both, [game_of("Foo", at, "Epic Games")], "{name}");
        }
    }

    #[test]
    fn ubisofts_list_names_the_folders_of_its_games() {
        let mut reg = MemoryRegistry::default();
        for (number, value, dir) in [
            ("720", "InstallDir", "F:/Foo's Creed/"),
            ("8000", "InstallDir", r"D:\Ubi\Bar"),
            // No folder, or one that cannot be that of a game.
            ("1", "Language", "en"),
            ("2", "InstallDir", "F:/"),
            ("3", "InstallDir", "somewhere"),
        ] {
            let key = format!(r"SOFTWARE\Ubisoft\Launcher\Installs\{number}");
            reg.add(
                Hive::LocalMachine,
                View::Registry32,
                &key,
                &[(value, s(dir))],
            );
        }
        let mut games = of_ubisoft(&reg).unwrap();
        games.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            games,
            [
                game_of("Bar", r"D:\Ubi\Bar", "Ubisoft"),
                game_of("Foo's Creed", r"F:\Foo's Creed", "Ubisoft")
            ]
        );
    }
}
