//! Which versions of a game were on this PC, and since when.
//!
//! Nobody else keeps this. Steam's files name only the build that is there now, and the installers and folders of the other
//! games only their last version. So SUL writes one down whenever it sees another one.

use serde::{Deserialize, Serialize};

use crate::registry::{GameSource, InstalledGame};

/// A version that was on this PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    /// As the installer, the launcher or the folder of the game calls it. For a Steam game it is the number of the build.
    pub name: String,
    /// In seconds since 1970. Steam notes when a build came; for every other game it is when SUL saw the version first.
    pub since: u64,
}

/// How many are kept of each game. The oldest go first.
const MOST: usize = 100;

/// Writes down the version of `game` that is there at `now`, unless it is the last one in the list already.
pub(crate) fn note(versions: &mut Vec<Version>, game: &InstalledGame, now: u64) {
    let (name, came) = if game.source == GameSource::Steam {
        let steam = game.steam.as_ref();
        (
            steam.and_then(|says| says.build_id.as_ref()),
            steam.and_then(|says| says.updated),
        )
    } else {
        (game.version.as_ref(), None)
    };
    let last = versions.last();
    let Some(name) = name.filter(|&name| last.is_none_or(|last| last.name != *name)) else {
        return;
    };
    let since = came.filter(|&at| at <= now).unwrap_or(now);
    let since = last.map_or(since, |last| last.since.max(since));
    versions.push(Version {
        name: name.clone(),
        since,
    });
    versions.drain(..versions.len().saturating_sub(MOST));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::SteamAppInfo;

    /// What is written down when a game has these versions at these times.
    fn noted(seen: &[(Option<&str>, u64)]) -> Vec<(String, u64)> {
        let mut versions = Vec::new();
        for (version, now) in seen {
            let game = InstalledGame {
                version: version.map(str::to_owned),
                ..InstalledGame::new("foo", "Foo", r"D:\Games\Foo", GameSource::Gog)
            };
            note(&mut versions, &game, *now);
        }
        told(versions)
    }

    fn told(versions: Vec<Version>) -> Vec<(String, u64)> {
        versions.into_iter().map(|v| (v.name, v.since)).collect()
    }

    fn list(versions: &[(&str, u64)]) -> Vec<(String, u64)> {
        versions
            .iter()
            .map(|(name, since)| ((*name).to_owned(), *since))
            .collect()
    }

    #[test]
    fn another_version_is_written_down_when_it_is_seen_first() {
        let seen = [
            (Some("1.0"), 100),
            (Some("1.0"), 200),
            (Some("1.1"), 300),
            // The owner went back to the old one.
            (Some("1.0"), 400),
        ];
        assert_eq!(
            noted(&seen),
            list(&[("1.0", 100), ("1.1", 300), ("1.0", 400)])
        );
    }

    #[test]
    fn nothing_is_written_down_while_nothing_tells_the_version() {
        assert_eq!(noted(&[(None, 100)]), []);
        let seen = [(Some("1.0"), 100), (None, 200), (Some("1.0"), 300)];
        assert_eq!(noted(&seen), list(&[("1.0", 100)]));
    }

    #[test]
    fn the_order_holds_when_the_clock_is_set_back() {
        let seen = [(Some("1.0"), 100), (Some("1.1"), 50)];
        assert_eq!(noted(&seen), list(&[("1.0", 100), ("1.1", 100)]));
    }

    #[test]
    fn steam_tells_when_a_build_came() {
        let mut versions = Vec::new();
        let mut see = |build: Option<&str>, updated, now| {
            let game = InstalledGame {
                // Whatever else calls itself a version of a Steam game knows nothing of its updates.
                version: Some("1.0".into()),
                steam: Some(SteamAppInfo {
                    build_id: build.map(str::to_owned),
                    updated,
                    ..SteamAppInfo::default()
                }),
                ..InstalledGame::new("foo", "Foo", r"D:\Games\Foo", GameSource::Steam)
            };
            note(&mut versions, &game, now);
        };
        see(None, Some(10), 100);
        see(Some("7"), Some(60), 100);
        // The files were checked, and no other build came.
        see(Some("7"), Some(150), 200);
        see(Some("8"), Some(250), 300);
        // It does not say when, or something that cannot be.
        see(Some("9"), None, 400);
        see(Some("10"), Some(9_999), 500);
        assert_eq!(
            told(versions),
            list(&[("7", 60), ("8", 250), ("9", 400), ("10", 500)])
        );
    }

    #[test]
    fn the_last_hundred_are_kept() {
        let names: Vec<String> = (0..150).map(|n| n.to_string()).collect();
        let seen: Vec<_> = names
            .iter()
            .zip(0..)
            .map(|(name, at)| (Some(name.as_str()), at))
            .collect();
        let kept = noted(&seen);
        assert_eq!(kept.len(), 100);
        assert_eq!((kept[0].1, kept[99].1), (50, 149));
    }
}
