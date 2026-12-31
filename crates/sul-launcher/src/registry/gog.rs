//! GOG Galaxy installs, recorded under `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<id>`.
//!
//! The value names (`gameID`, `gameName`, `path`, `ver`, `dependsOn`) reflect how GOG Galaxy registers
//! games; they have not been checked against a live GOG install from this codebase.

use super::access::{Hive, KeyPath, RegistryAccess, View};
use super::paths::{clean_dir, store_id};
use super::{GameSource, InstalledGame, expand_env, version_text};
use sul_core::Result;

pub(crate) fn discover<R: RegistryAccess + ?Sized>(registry: &R) -> Result<Vec<InstalledGame>> {
    // GOG Galaxy is 32-bit: this is the WOW6432Node branch on 64-bit Windows.
    let games_key = KeyPath::new(
        Hive::LocalMachine,
        View::Registry32,
        r"SOFTWARE\GOG.com\Games",
    );

    let mut games = Vec::new();
    for key in registry.subkeys(&games_key)? {
        let Some(name) = key.string("gameName") else {
            continue;
        };
        let Some(dir) = key
            .string("path")
            .map(expand_env)
            .and_then(|path| clean_dir(&path))
        else {
            continue;
        };
        // An add-on names the game it belongs to, and lies in its folder.
        if key.string("dependsOn").is_some() {
            continue;
        }
        let game_id = key.string("gameID").unwrap_or(&key.name);

        games.push(InstalledGame {
            store_id: Some(game_id.to_owned()),
            version: key.string("ver").and_then(version_text),
            ..InstalledGame::new(store_id("gog", game_id), name, dir, GameSource::Gog)
        });
    }
    Ok(games)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::registry::access::{MemoryRegistry, s};

    fn listed(games: &[(&str, &[(&str, &str)])]) -> Vec<InstalledGame> {
        let mut reg = MemoryRegistry::default();
        for (key, values) in games {
            let values: Vec<_> = values.iter().map(|(name, text)| (*name, s(text))).collect();
            let key = format!(r"SOFTWARE\GOG.com\Games\{key}");
            reg.add(Hive::LocalMachine, View::Registry32, &key, &values);
        }
        discover(&reg).unwrap()
    }

    #[test]
    fn gog_notes_the_version() {
        // The first is how GOG writes it now, the second how it did years ago.
        for (name, path, ver) in [("gameName", "path", "ver"), ("GAMENAME", "PATH", "VER")] {
            let at = (path, r"D:\GOG Games\Foo");
            let games = listed(&[("7", &[(name, "Foo"), at, (ver, "1.0 GOG v1")])]);
            assert_eq!(games[0].version.as_deref(), Some("1.0 GOG v1"), "{ver}");
        }
        let without = listed(&[("7", &[("gameName", "Foo"), ("path", r"D:\Foo")])]);
        assert_eq!(without[0].version, None);
    }

    #[test]
    fn an_add_on_is_no_game() {
        // It lies in the folder of its game. With the lower number it would stand in the list instead of the game.
        let at = ("path", r"D:\GOG Games\Foo");
        let games = listed(&[
            ("5", &[("gameName", "More Foo"), at, ("dependsOn", "7")]),
            ("7", &[("gameName", "Foo"), at, ("dependsOn", "")]),
        ]);
        let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
        assert_eq!(names, ["Foo"]);
    }

    #[test]
    fn reads_gog_entries_and_skips_incomplete_ones() {
        let mut reg = MemoryRegistry::default();
        let base = r"SOFTWARE\GOG.com\Games";
        reg.add(
            Hive::LocalMachine,
            View::Registry32,
            &format!(r"{base}\1207658924"),
            &[
                ("gameID", s("1207658924")),
                ("gameName", s("The Witcher 3")),
                ("path", s(r"D:\GOG Games\The Witcher 3\")),
            ],
        );
        reg.add(
            Hive::LocalMachine,
            View::Registry32,
            &format!(r"{base}\broken"),
            &[("gameName", s("No Path"))],
        );
        reg.add(
            Hive::LocalMachine,
            View::Registry32,
            &format!(r"{base}\relative"),
            &[("gameName", s("Relative")), ("path", s("games\\foo"))],
        );

        let games = discover(&reg).unwrap();
        assert_eq!(games.len(), 1);
        let game = &games[0];
        assert_eq!(game.id, "gog-1207658924");
        assert_eq!(game.name, "The Witcher 3");
        assert_eq!(
            game.install_dir,
            PathBuf::from(r"D:\GOG Games\The Witcher 3")
        );
        assert_eq!(game.source, GameSource::Gog);
        assert_eq!(game.store_id.as_deref(), Some("1207658924"));
    }
}
