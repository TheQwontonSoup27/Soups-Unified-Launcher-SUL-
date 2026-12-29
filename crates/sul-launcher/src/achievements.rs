//! The achievements the owner unlocked, of all games together.
//!
//! Steam's files about them are large, and Steam throws old ones away. So SUL writes down what it found, and reads the files of a
//! game again only when Steam changed them. That stays on this PC, in one file beside the library, and
//! [`AchievementsService::forget`] empties it.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::kept::Kept;
use crate::registry::{AchievementSet, SteamAchievements, paths::steam_id};
use sul_core::Result;

/// How far the owner is with the achievements of one game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    /// How many there are, and how many of them are unlocked. What is sold apart from the game does not count, as on Steam.
    pub total: usize,
    pub unlocked: usize,
    /// When the last one was unlocked, in Unix seconds, if there is nothing left to get and Steam knows all the days.
    #[serde(default)]
    pub finished: Option<u32>,
    /// Every one that is unlocked, the newest first. Here what is sold apart counts too.
    pub list: Vec<Unlocked>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unlocked {
    pub name: String,
    /// In Unix seconds, if Steam knows.
    pub when: Option<u32>,
}

impl Tally {
    fn of(sets: Vec<AchievementSet>) -> Self {
        let mut tally = Self::default();
        let mut days = Vec::new();
        for set in sets {
            if !set.dlc {
                tally.unlocked += set.unlocked.len();
                tally.total += set.unlocked.len() + set.open.len() + set.hidden;
                days.extend(set.unlocked.iter().filter_map(|a| a.when));
            }
            let unlocked = set.unlocked.into_iter();
            tally.list.extend(unlocked.map(|a| Unlocked {
                name: a.name,
                when: a.when,
            }));
        }
        tally.list.sort_by_key(|one| Reverse(one.when));
        if days.len() == tally.total {
            tally.finished = days.into_iter().max();
        }
        tally
    }
}

/// The file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Accounts {
    /// The account that was read last, by Steam's number on this PC.
    last: Option<u32>,
    /// The games of each account, by their id in the library.
    accounts: BTreeMap<u32, BTreeMap<String, Game>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Game {
    /// When Steam had written the two files that this was read from.
    read: [u64; 2],
    /// The [`FORM`] that it was written down in.
    #[serde(default)]
    form: u32,
    tally: Tally,
}

/// One more each time that SUL learns to read something else from Steam's files. Then they are read again.
const FORM: u32 = 1;

impl Accounts {
    fn look(&mut self, steam: Option<&SteamAchievements>) -> BTreeMap<String, Tally> {
        if let Some(steam) = steam {
            self.last = Some(steam.account());
            let known = self.accounts.entry(steam.account()).or_default();
            for (app, written) in steam.games() {
                let id = steam_id(app);
                let is_new = |game: &Game| (game.read, game.form) != (written, FORM);
                if known.get(&id).is_none_or(is_new)
                    && let Some(sets) = steam.of(app)
                {
                    let game = Game {
                        read: written,
                        form: FORM,
                        tally: Tally::of(sets),
                    };
                    known.insert(id, game);
                }
            }
        }
        let known = self.last.and_then(|account| self.accounts.get(&account));
        let some = |game: &Game| game.tally.total + game.tally.list.len() > 0;
        known
            .into_iter()
            .flatten()
            .filter(|(_, game)| some(game))
            .map(|(id, game)| (id.clone(), game.tally.clone()))
            .collect()
    }
}

/// The saved achievements. Share it behind an `Arc`.
#[derive(Debug)]
pub struct AchievementsService(Kept<Accounts>);

impl AchievementsService {
    /// Open the achievements kept at `path`.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        Kept::open(path).map(Self)
    }

    /// Write down what is new in Steam's files, and say how far the owner is with every game that has achievements, by its id in the
    /// library. Without Steam, that is what the last look found.
    pub fn look(&self, steam: Option<&SteamAchievements>) -> BTreeMap<String, Tally> {
        let (tallies, saved) = self.0.change(|accounts| accounts.look(steam));
        if let Err(error) = saved {
            tracing::warn!(%error, "the achievements could not be saved");
        }
        tallies
    }

    /// Empty every file in which SUL wrote achievements down.
    pub fn forget(&self) -> Result<()> {
        self.0.forget()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs::File;
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    use super::{AchievementsService, Tally};
    use crate::registry::fake_achievements::{self as fake, Game, Made};

    const ME: u32 = 7;

    fn made(name: &'static str, when: Option<u32>) -> Made {
        Made {
            name,
            when,
            ..Made::default()
        }
    }

    fn game(achievements: &[Made]) -> Game<'_> {
        Game {
            achievements,
            ..Game::default()
        }
    }

    fn service(dir: &Path) -> AchievementsService {
        AchievementsService::open(dir.join("achievements.json")).unwrap()
    }

    /// How many of how many, by game.
    fn counts(view: &BTreeMap<String, Tally>) -> Vec<(&str, usize, usize)> {
        view.iter()
            .map(|(id, tally)| (id.as_str(), tally.unlocked, tally.total))
            .collect()
    }

    /// Steam wrote both files of a game at this time.
    fn written(steam: &Path, app: u32, seconds: u64) {
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        for name in [
            format!("UserGameStatsSchema_{app}.bin"),
            format!("UserGameStats_{ME}_{app}.bin"),
        ] {
            let path = steam.join("appcache").join("stats").join(name);
            let file = File::options().write(true).open(path).unwrap();
            file.set_modified(at).unwrap();
        }
    }

    #[test]
    fn it_says_how_far_every_game_is() {
        let dir = tempfile::tempdir().unwrap();
        let soup = [
            made("Spoon", Some(5)),
            Made {
                hidden: true,
                ..made("Secret", None)
            },
            made("Chef", None),
            Made {
                set: Some(1),
                ..made("Hot", Some(9))
            },
            Made {
                set: Some(1),
                ..made("Extra Hot", None)
            },
        ];
        let soup = Game {
            sets: &[("The Hot Pack", true)],
            ..game(&soup)
        };
        fake::write(dir.path(), ME, 480, &soup);
        fake::write(dir.path(), ME, 20, &game(&[made("Bowl", None)]));
        let steam = fake::write(dir.path(), ME, 30, &game(&[]));
        let view = service(dir.path()).look(Some(&steam));
        assert_eq!(counts(&view), [("steam-20", 0, 1), ("steam-480", 1, 3)]);
        let list: Vec<_> = view["steam-480"]
            .list
            .iter()
            .map(|u| (u.name.as_str(), u.when))
            .collect();
        assert_eq!(list, [("Hot", Some(9)), ("Spoon", Some(5))]);
    }

    #[test]
    fn a_game_can_have_only_some_that_are_sold_apart() {
        let dir = tempfile::tempdir().unwrap();
        let write = |app, when| {
            let hot = Made {
                set: Some(1),
                ..made("Hot", when)
            };
            let game = Game {
                achievements: &[hot],
                sets: &[("The Hot Pack", true)],
                ..Game::default()
            };
            fake::write(dir.path(), ME, app, &game)
        };
        write(20, None);
        let steam = write(480, Some(9));
        let view = service(dir.path()).look(Some(&steam));
        assert_eq!(counts(&view), [("steam-480", 0, 0)]);
        assert_eq!(view["steam-480"].list[0].name, "Hot");
    }

    /// What is sold apart does not count for it, and neither does a day that nobody knows.
    #[test]
    fn a_game_is_finished_when_the_last_of_its_own_is_unlocked() {
        let dir = tempfile::tempdir().unwrap();
        let hot = Made {
            set: Some(1),
            ..made("Hot", Some(9))
        };
        let finished = |app, all: &[Made]| {
            let game = Game {
                sets: &[("The Hot Pack", true)],
                ..game(all)
            };
            let steam = fake::write(dir.path(), ME, app, &game);
            service(dir.path()).look(Some(&steam))[&format!("steam-{app}")].finished
        };
        let (spoon, chef) = (made("Spoon", Some(5)), made("Chef", Some(8)));
        assert_eq!(finished(10, &[spoon, chef, hot]), Some(8));
        assert_eq!(finished(20, &[spoon, made("Chef", None), hot]), None);
        let secret = Made {
            hidden: true,
            ..made("Secret", None)
        };
        assert_eq!(finished(30, &[spoon, secret]), None);
        assert_eq!(finished(40, &[spoon, made("Chef", Some(0))]), None);
        assert_eq!(finished(50, &[hot]), None, "it has none of its own");
    }

    /// SUL can learn to read more of the same files.
    #[test]
    fn what_an_older_sul_wrote_down_is_read_anew() {
        let dir = tempfile::tempdir().unwrap();
        let steam = fake::write(dir.path(), ME, 480, &game(&[made("Spoon", Some(5))]));
        written(dir.path(), 480, 100);
        service(dir.path()).look(Some(&steam));
        let path = dir.path().join("achievements.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let game = &mut file["accounts"]["7"]["steam-480"];
        assert_eq!(game["tally"]["finished"], 5);
        // The first form of the file knew neither of the two.
        game.as_object_mut().unwrap().remove("form").unwrap();
        let tally = game["tally"].as_object_mut().unwrap();
        tally.remove("finished").unwrap();
        std::fs::write(&path, file.to_string()).unwrap();
        let first = service(dir.path()).look(None);
        assert_eq!(counts(&first), [("steam-480", 1, 1)]);
        assert_eq!(first["steam-480"].finished, None);
        let view = service(dir.path()).look(Some(&steam));
        assert_eq!(view["steam-480"].finished, Some(5));
    }

    #[test]
    fn files_are_read_again_only_when_steam_changed_them() {
        let dir = tempfile::tempdir().unwrap();
        let steam = fake::write(dir.path(), ME, 480, &game(&[made("Spoon", None)]));
        written(dir.path(), 480, 100);
        let achievements = service(dir.path());
        achievements.look(Some(&steam));

        fake::write(dir.path(), ME, 480, &game(&[made("Spoon", Some(5))]));
        written(dir.path(), 480, 100);
        let view = achievements.look(Some(&steam));
        assert_eq!(
            counts(&view),
            [("steam-480", 0, 1)],
            "nothing new, so not read"
        );
        let view = service(dir.path()).look(Some(&steam));
        assert_eq!(counts(&view), [("steam-480", 0, 1)], "also after a restart");

        written(dir.path(), 480, 200);
        let view = achievements.look(Some(&steam));
        assert_eq!(counts(&view), [("steam-480", 1, 1)]);
    }

    #[test]
    fn what_steam_throws_away_stays_known() {
        let dir = tempfile::tempdir().unwrap();
        let steam = fake::write(dir.path(), ME, 480, &game(&[made("Spoon", Some(5))]));
        service(dir.path()).look(Some(&steam));
        let stats = dir.path().join("appcache").join("stats");
        std::fs::rename(&stats, dir.path().join("gone")).unwrap();
        std::fs::create_dir(&stats).unwrap();
        for steam in [Some(&steam), None] {
            let view = service(dir.path()).look(steam);
            assert_eq!(counts(&view), [("steam-480", 1, 1)]);
        }
    }

    /// Steam can be writing the file at this very moment.
    #[test]
    fn a_file_that_makes_no_sense_changes_nothing_and_is_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let spoon = [made("Spoon", Some(5))];
        let steam = fake::write(dir.path(), ME, 480, &game(&spoon));
        written(dir.path(), 480, 100);
        let achievements = service(dir.path());
        achievements.look(Some(&steam));

        let own = dir
            .path()
            .join(format!("appcache/stats/UserGameStats_{ME}_480.bin"));
        std::fs::write(own, b"half").unwrap();
        written(dir.path(), 480, 200);
        let view = achievements.look(Some(&steam));
        assert_eq!(counts(&view), [("steam-480", 1, 1)]);

        let both = [made("Spoon", Some(5)), made("Chef", Some(6))];
        fake::write(dir.path(), ME, 480, &game(&both));
        written(dir.path(), 480, 200);
        let view = achievements.look(Some(&steam));
        assert_eq!(counts(&view), [("steam-480", 2, 2)]);
    }

    #[test]
    fn every_account_has_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let mine = fake::write(dir.path(), ME, 480, &game(&[made("Spoon", Some(5))]));
        let other = fake::write(dir.path(), 8, 480, &game(&[made("Spoon", None)]));
        let achievements = service(dir.path());
        assert_eq!(
            counts(&achievements.look(Some(&mine))),
            [("steam-480", 1, 1)]
        );
        assert_eq!(
            counts(&achievements.look(Some(&other))),
            [("steam-480", 0, 1)]
        );
        let view = service(dir.path()).look(None);
        assert_eq!(
            counts(&view),
            [("steam-480", 0, 1)],
            "the one that was read last"
        );
    }

    #[test]
    fn forgetting_leaves_nothing_of_it_in_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let steam = fake::write(dir.path(), ME, 480, &game(&[made("Spoon", Some(5))]));
        let achievements = service(dir.path());
        achievements.look(Some(&steam));
        let file = || std::fs::read_to_string(dir.path().join("achievements.json")).unwrap();
        assert!(file().contains("Spoon"));
        achievements.forget().unwrap();
        assert!(!file().contains("Spoon") && !file().contains("480"));
        assert_eq!(achievements.look(None), BTreeMap::new());
    }
}
