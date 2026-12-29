//! The achievements of one Steam account, from Steam's own files on this PC. Nothing is written.
//!
//! For a game that was played here, Steam keeps two files in `appcache/stats`: `UserGameStatsSchema_<game>.bin` says which
//! achievements there are, and `UserGameStats_<account>_<game>.bin` which of them are unlocked and since when. Valve does not
//! describe them. A file that is laid out in another way gives nothing. Steam throws old files away, so for some games there are none.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use super::steam_binary::{Bytes, Value, each};

/// How the names of the two files begin.
const SCHEMA: &str = "UserGameStatsSchema_";
const OWN: &str = "UserGameStats_";

/// Where Steam keeps the achievements of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamAchievements {
    stats: PathBuf,
    account: u32,
}

/// One set of achievements. Most games have only one, and what is sold apart from the game can have one of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AchievementSet {
    /// `None` for the game itself.
    pub name: Option<String>,
    /// It belongs to something that is sold apart.
    pub dlc: bool,
    /// How many there are, as the Steam client counts them: every one, also those in `gone`. Valve tries out another way since
    /// October 2026, without those. When it leaves the beta, change it here and in `Tally`.
    pub total: usize,
    /// The newest first.
    pub unlocked: Vec<Achievement>,
    /// Those still to get: first what is nearest to its goal, then in the order of the game's makers.
    pub open: Vec<Achievement>,
    /// How many more there are to get that the game hides. What they are called is said once they are unlocked, as in Steam.
    pub hidden: usize,
    /// How many nobody can get any more, because the makers took them back. The owner does not have them either.
    pub gone: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Achievement {
    pub name: String,
    /// What has to be done for it.
    pub about: Option<String>,
    /// When it was unlocked, in Unix seconds.
    pub when: Option<u32>,
    /// How far it is, and how far it has to be, if the game counts something for it.
    pub progress: Option<(u32, u32)>,
}

impl SteamAchievements {
    /// `steam` is the folder Steam is installed in.
    pub fn new(steam: &Path, account: u32) -> Self {
        Self {
            stats: steam.join("appcache").join("stats"),
            account,
        }
    }

    pub fn account(&self) -> u32 {
        self.account
    }

    /// Every game that Steam has both files of, and when it wrote each of them, in microseconds since 1970.
    pub fn games(&self) -> BTreeMap<u32, [u64; 2]> {
        let own = format!("{OWN}{}_", self.account);
        let mut games: BTreeMap<u32, [Option<u64>; 2]> = BTreeMap::new();
        let files = std::fs::read_dir(&self.stats).into_iter().flatten();
        for file in files.flatten() {
            let name = file.file_name();
            let name = name.to_str().and_then(|name| name.strip_suffix(".bin"));
            let of = |start: &str| name?.strip_prefix(start)?.parse().ok();
            let Some((which, app)) = of(SCHEMA)
                .map(|app: u32| (0, app))
                .or_else(|| Some((1, of(&own)?)))
            else {
                continue;
            };
            let written = file.metadata().and_then(|about| about.modified()).ok();
            let written = written.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
            games.entry(app).or_default()[which] = written.map(|at| at.as_micros() as u64);
        }
        let both = |(app, [schema, own]): (_, [Option<u64>; 2])| Some((app, [schema?, own?]));
        games.into_iter().filter_map(both).collect()
    }

    /// The sets of a game, its own first. `None` when Steam does not have both files of it, or when they cannot be read, for example
    /// because Steam is writing them.
    pub fn of(&self, app: u32) -> Option<Vec<AchievementSet>> {
        let read = |name: String| std::fs::read(self.stats.join(name)).ok();
        let schema = read(format!("{SCHEMA}{app}.bin"))?;
        let own = read(format!("{OWN}{}_{app}.bin", self.account))?;
        let sets = sets(&schema, &own);
        if sets.is_none() {
            tracing::debug!(app, "Steam's files with the achievements make no sense");
        }
        sets
    }
}

/// The sets, from what is in the two files. `None` when one of them is laid out in another way.
fn sets(schema: &[u8], own: &[u8]) -> Option<Vec<AchievementSet>> {
    let Schema {
        achievements,
        mut sets,
        names,
        whole,
    } = Schema::read(schema)?;
    let own = Own::read(own)?;
    let numbers: BTreeMap<_, _> = whole
        .iter()
        .filter_map(|stat| Some((names.get(stat)?, own.so_far(*stat))))
        .collect();
    for (at, made) in achievements {
        let unlocked = own.unlocked(at);
        let set = Some(made.set).filter(|set| sets.contains_key(set));
        let set = sets.entry(set.unwrap_or(0)).or_default();
        set.total += 1;
        if made.archived && !unlocked {
            set.gone += 1;
            continue;
        }
        if made.hidden && !unlocked {
            set.hidden += 1;
            continue;
        }
        let so_far = numbers.get(&made.number).filter(|_| made.goal > 0);
        let list = if unlocked {
            &mut set.unlocked
        } else {
            &mut set.open
        };
        list.push(Achievement {
            name: if made.name.is_empty() {
                made.id
            } else {
                made.name
            },
            about: Some(made.about).filter(|about| !about.is_empty()),
            when: own.times.get(&at).copied().filter(|when| *when > 0),
            progress: so_far.map(|so_far| (made.goal.min(*so_far), made.goal)),
        });
    }
    let mut sets: Vec<_> = sets.into_values().collect();
    sets.retain(|set| set.total > 0);
    for set in &mut sets {
        set.unlocked.sort_by_key(|a| Reverse(a.when));
        set.open.sort_by(|a, b| b.share().total_cmp(&a.share()));
    }
    Some(sets)
}

impl Achievement {
    fn share(&self) -> f64 {
        self.progress
            .map_or(0.0, |(so_far, goal)| f64::from(so_far) / f64::from(goal))
    }
}

/// An achievement is one bit of a number: which number, and which bit.
type At = (u32, u32);

/// What the makers of a game wrote down.
#[derive(Default)]
struct Schema {
    achievements: BTreeMap<At, Made>,
    /// By their number. 0 is the game itself.
    sets: BTreeMap<u32, AchievementSet>,
    /// What the numbers are called.
    names: BTreeMap<u32, String>,
    /// Which of them are whole numbers.
    whole: BTreeSet<u32>,
}

/// One achievement.
#[derive(Default)]
struct Made {
    id: String,
    name: String,
    about: String,
    hidden: bool,
    /// Nobody can get it any more.
    archived: bool,
    set: u32,
    /// The number that shows how far it is, and what that has to be.
    number: String,
    goal: u32,
}

impl Schema {
    fn read(bytes: &[u8]) -> Option<Self> {
        let mut schema = Self::default();
        schema.sets.insert(0, AchievementSet::default());
        each(Bytes(bytes), Bytes::text, |blocks, key, value| {
            schema.note(blocks, key, value);
        })?;
        Some(schema)
    }

    fn note(&mut self, blocks: &[&[u8]], key: &[u8], value: Value) {
        match (blocks, key) {
            ([_, b"stats", stat, b"bits", bit, inside @ ..], _) => {
                let made = self.achievements.entry((number(stat), number(bit)));
                made.or_default().note(inside, key, value);
            }
            ([_, b"stats", stat], b"name") => {
                self.names.insert(number(stat), value.text());
            }
            ([_, b"stats", stat], b"type" | b"type_int")
                if value.number() == 1 || value.text() == "INT" =>
            {
                self.whole.insert(number(stat));
            }
            ([_, b"groups", set], b"dlcappid") => {
                self.sets.entry(number(set)).or_default().dlc = true;
            }
            ([_, b"groups", set, b"name"], b"english") => {
                self.sets.entry(number(set)).or_default().name = Some(value.text());
            }
            _ => {}
        }
    }
}

impl Made {
    fn note(&mut self, blocks: &[&[u8]], key: &[u8], value: Value) {
        match (blocks, key) {
            ([], b"name") => self.id = value.text(),
            ([], b"groupid") => self.set = value.number(),
            ([], b"archived") => self.archived = value.number() != 0,
            ([b"display"], b"hidden") => self.hidden = value.number() != 0,
            // A name in no language stands where otherwise the block with the languages is.
            ([b"display"], b"name") | ([b"display", b"name"], b"english") => {
                self.name = value.text();
            }
            ([b"display"], b"desc") | ([b"display", b"desc"], b"english") => {
                self.about = value.text();
            }
            ([b"progress"], b"max_val") => self.goal = value.number(),
            ([b"progress", b"value"], b"operand1") => self.number = value.text(),
            _ => {}
        }
    }
}

/// What Steam wrote down for the account.
#[derive(Default)]
struct Own {
    numbers: BTreeMap<u32, u32>,
    times: BTreeMap<At, u32>,
}

impl Own {
    fn read(bytes: &[u8]) -> Option<Self> {
        let mut own = Self::default();
        each(Bytes(bytes), Bytes::text, |blocks, key, value| {
            match (blocks, key) {
                ([_, stat], b"data") => {
                    own.numbers.insert(number(stat), value.number());
                }
                ([_, stat, b"AchievementTimes"], bit) => {
                    own.times
                        .insert((number(stat), number(bit)), value.number());
                }
                _ => {}
            }
        })?;
        Some(own)
    }

    fn unlocked(&self, (stat, bit): At) -> bool {
        let bits = self.numbers.get(&stat).copied().unwrap_or(0);
        bits.checked_shr(bit).is_some_and(|bits| bits & 1 == 1)
    }

    /// Steam writes nothing down before there is something.
    fn so_far(&self, stat: u32) -> u32 {
        let number = self.numbers.get(&stat).copied().unwrap_or(0);
        number.cast_signed().max(0).cast_unsigned()
    }
}

/// The names of many blocks are numbers.
fn number(name: &[u8]) -> u32 {
    Value::Text(name).number()
}

/// Steam's files with made-up achievements.
#[cfg(test)]
pub(crate) mod fake {
    use super::SteamAchievements;
    use std::path::Path;

    /// One achievement.
    #[derive(Clone, Copy, Default)]
    pub struct Made {
        pub name: &'static str,
        pub about: &'static str,
        pub when: Option<u32>,
        pub hidden: bool,
        pub archived: bool,
        /// The number of its set. Without one it belongs to the game itself.
        pub set: Option<u32>,
        /// What the game counts for it, and how far that has to be.
        pub goal: Option<(&'static str, u32)>,
    }

    /// Something else that a game counts: its name, whether it is a whole number, and what Steam has of it.
    pub type Number = (&'static str, bool, Option<u32>);

    /// A game: its achievements, its other sets with their name and whether they are sold apart, and what else it counts.
    #[derive(Clone, Copy, Default)]
    pub struct Game<'a> {
        pub achievements: &'a [Made],
        pub sets: &'a [(&'static str, bool)],
        pub numbers: &'a [Number],
    }

    fn value(sort: u8, key: &str, holds: &[u8]) -> Vec<u8> {
        [&[sort], key.as_bytes(), &[0], holds].concat()
    }

    pub fn text(key: &str, text: &str) -> Vec<u8> {
        value(1, key, &[text.as_bytes(), &[0]].concat())
    }

    pub fn number(key: &str, number: u32) -> Vec<u8> {
        value(2, key, &number.to_le_bytes())
    }

    pub fn block(key: &str, inside: &[Vec<u8>]) -> Vec<u8> {
        value(0, key, &[inside.concat(), vec![8]].concat())
    }

    /// A text in several languages, English neither first nor last.
    fn languages(key: &str, english: &str) -> Vec<u8> {
        let all = [
            text("german", "Auf Deutsch"),
            text("english", english),
            text("token", "NEW_ACHIEVEMENT_1_0"),
        ];
        block(key, &all)
    }

    fn defined(bit: usize, made: &Made) -> Vec<u8> {
        let display = [
            languages("name", made.name),
            languages("desc", made.about),
            text("hidden", if made.hidden { "1" } else { "0" }),
            text("icon", "0a1b.jpg"),
            text("icon_gray", "2c3d.jpg"),
        ];
        let mut inside = vec![
            text("name", &format!("ACH_{bit}")),
            number("bit", bit as u32),
            block("display", &display),
        ];
        if made.archived {
            inside.push(number("archived", 1));
        }
        if let Some(set) = made.set {
            inside.push(text("groupid", &set.to_string()));
        }
        if let Some((what, goal)) = made.goal {
            let value = [text("operation", "statvalue"), text("operand1", what)];
            let progress = [
                text("min_val", "0"),
                text("max_val", &goal.to_string()),
                block("value", &value),
            ];
            inside.push(block("progress", &progress));
        }
        block(&bit.to_string(), &inside)
    }

    /// Which achievements there are. A block has room for 32 of them. The numbers come first, each in a block of its own.
    pub fn schema(app: u32, game: &Game) -> Vec<u8> {
        let numbers = game.numbers.iter().map(|(name, whole, _)| {
            vec![
                text("name", name),
                text("type", if *whole { "INT" } else { "FLOAT" }),
                block("display", &[text("name", name)]),
            ]
        });
        let achievements = game.achievements.chunks(32).map(|made| {
            let bits: Vec<_> = made
                .iter()
                .enumerate()
                .map(|(bit, m)| defined(bit, m))
                .collect();
            vec![text("type", "ACHIEVEMENTS"), block("bits", &bits)]
        });
        let stats: Vec<_> = (1..)
            .zip(numbers.chain(achievements))
            .map(|(at, inside): (u32, _)| block(&at.to_string(), &inside))
            .collect();
        let sets: Vec<_> = (1..)
            .zip(game.sets)
            .map(|(at, (name, dlc)): (u32, _)| {
                let dlc = dlc.then(|| number("dlcappid", 99));
                let inside: Vec<_> = [languages("name", name)].into_iter().chain(dlc).collect();
                block(&at.to_string(), &inside)
            })
            .collect();
        let inside = [
            text("gamename", "A Game"),
            number("version", 7),
            block("stats", &stats),
            block("groups", &sets),
        ];
        [block(&app.to_string(), &inside), vec![8]].concat()
    }

    /// Which of them are unlocked, and what the numbers are.
    pub fn own(game: &Game) -> Vec<u8> {
        let numbers = game.numbers.iter();
        let numbers = numbers.map(|(_, _, n)| n.map(|n| number("data", n)).into_iter().collect());
        let achievements = game.achievements.chunks(32).map(|made| {
            let made = made.iter().enumerate();
            let got: Vec<_> = made.filter_map(|(bit, m)| Some((bit, m.when?))).collect();
            let data = got.iter().fold(0, |data, (bit, _)| data | 1 << bit);
            let times = got
                .iter()
                .map(|(bit, when)| number(&bit.to_string(), *when));
            let times: Vec<_> = times.collect();
            vec![number("data", data), block("AchievementTimes", &times)]
        });
        let stats = (1..)
            .zip(numbers.chain(achievements))
            .map(|(at, inside): (u32, _)| block(&at.to_string(), &inside));
        let cache: Vec<_> = [number("crc", 5), number("PendingChanges", 0)]
            .into_iter()
            .chain(stats)
            .collect();
        [block("cache", &cache), vec![8]].concat()
    }

    /// Put a game into Steam's files in the folder `steam`.
    pub fn write(steam: &Path, account: u32, app: u32, game: &Game) -> SteamAchievements {
        let achievements = SteamAchievements::new(steam, account);
        let stats = &achievements.stats;
        std::fs::create_dir_all(stats).unwrap();
        let schema = schema(app, game);
        std::fs::write(stats.join(format!("UserGameStatsSchema_{app}.bin")), schema).unwrap();
        let own = own(game);
        std::fs::write(
            stats.join(format!("UserGameStats_{account}_{app}.bin")),
            own,
        )
        .unwrap();
        achievements
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{Game, Made};
    use super::*;

    const ME: u32 = 7;

    fn made(name: &'static str) -> Made {
        Made {
            name,
            ..Made::default()
        }
    }

    fn at(name: &'static str, when: u32) -> Made {
        Made {
            when: Some(when),
            ..made(name)
        }
    }

    /// What SUL reads when Steam wrote this game down.
    fn read(game: &Game) -> Vec<AchievementSet> {
        let dir = tempfile::tempdir().unwrap();
        fake::write(dir.path(), ME, 480, game).of(480).unwrap()
    }

    fn only_set(achievements: &[Made]) -> AchievementSet {
        let mut sets = read(&Game {
            achievements,
            ..Game::default()
        });
        assert_eq!(sets.len(), 1);
        sets.remove(0)
    }

    fn names(list: &[Achievement]) -> Vec<&str> {
        list.iter().map(|a| a.name.as_str()).collect()
    }

    #[test]
    fn what_is_unlocked_comes_newest_first_and_what_is_left_in_the_makers_order() {
        let spoon = Made {
            about: "Eat a soup.",
            ..at("First Spoon", 1_700_000_000)
        };
        let all = [
            spoon,
            made("Big Bowl"),
            at("Night Soup", 1_760_000_000),
            made("Chef"),
        ];
        let set = only_set(&all);
        assert_eq!(names(&set.unlocked), ["Night Soup", "First Spoon"]);
        assert_eq!(names(&set.open), ["Big Bowl", "Chef"]);
        assert_eq!((set.name, set.dlc, set.hidden), (None, false, 0));
        assert_eq!((set.total, set.gone), (4, 0));
        let expected = Achievement {
            name: "First Spoon".into(),
            about: Some("Eat a soup.".into()),
            when: Some(1_700_000_000),
            progress: None,
        };
        assert_eq!(set.unlocked[1], expected);
        assert_eq!((set.open[0].when, &set.open[0].about), (None, &None));
    }

    /// Steam did not always write the day down.
    #[test]
    fn one_without_a_day_is_unlocked_all_the_same() {
        let set = only_set(&[at("Old Spoon", 0), at("Night Soup", 5)]);
        let said: Vec<_> = set.unlocked.iter().map(|a| (&*a.name, a.when)).collect();
        assert_eq!(said, [("Night Soup", Some(5)), ("Old Spoon", None)]);
    }

    #[test]
    fn a_hidden_one_is_only_counted_until_it_is_unlocked() {
        let hidden = |made| Made {
            hidden: true,
            ..made
        };
        let set = only_set(&[
            hidden(made("Secret Spice")),
            hidden(at("Old Secret", 5)),
            made("Chef"),
            hidden(made("Secret Room")),
        ]);
        assert_eq!(names(&set.unlocked), ["Old Secret"]);
        assert_eq!((names(&set.open), set.hidden), (vec!["Chef"], 2));
        assert_eq!(set.total, 4);
    }

    #[test]
    fn a_game_can_have_more_than_fit_into_one_number() {
        let of = |n| {
            if [31, 32, 69].contains(&n) {
                at("Got", n)
            } else {
                made("Open")
            }
        };
        let set = only_set(&(0..70).map(of).collect::<Vec<_>>());
        let when: Vec<_> = set.unlocked.iter().filter_map(|a| a.when).collect();
        assert_eq!(when, [69, 32, 31]);
        assert_eq!(set.open.len(), 67);
    }

    #[test]
    fn what_is_sold_apart_has_a_set_of_its_own() {
        let of = |set, made| Made {
            set: Some(set),
            ..made
        };
        let sets = read(&Game {
            achievements: &[
                of(2, made("Extra Hot")),
                made("Chef"),
                of(2, at("Hot", 3)),
                of(1, made("Season One")),
                of(9, made("Of a set that is not there")),
            ],
            sets: &[
                ("Seasons", false),
                ("The Hot Pack", true),
                ("Nothing in it", true),
            ],
            ..Game::default()
        });
        let said: Vec<_> = sets.iter().map(|s| (s.name.as_deref(), s.dlc)).collect();
        let expected = [
            (None, false),
            (Some("Seasons"), false),
            (Some("The Hot Pack"), true),
        ];
        assert_eq!(said, expected);
        let sorted: Vec<_> = sets
            .iter()
            .map(|s| (names(&s.unlocked), names(&s.open), s.total))
            .collect();
        let expected = [
            (vec![], vec!["Chef", "Of a set that is not there"], 2),
            (vec![], vec!["Season One"], 1),
            (vec!["Hot"], vec!["Extra Hot"], 2),
        ];
        assert_eq!(sorted, expected);
    }

    /// The makers can take one back. Whoever has it keeps it, and for all others it is only counted.
    #[test]
    fn one_that_nobody_can_get_any_more_is_only_counted() {
        let archived = |made| Made {
            archived: true,
            ..made
        };
        let set = only_set(&[
            archived(made("Winter 2024")),
            archived(at("Summer 2024", 9)),
            made("Chef"),
        ]);
        assert_eq!(
            (names(&set.unlocked), names(&set.open)),
            (vec!["Summer 2024"], vec!["Chef"])
        );
        assert_eq!((set.hidden, set.gone, set.total), (0, 1, 3));

        let all_gone = only_set(&[archived(made("Winter 2024"))]);
        assert_eq!((all_gone.gone, all_gone.total), (1, 1));
    }

    #[test]
    fn what_is_nearest_to_its_goal_comes_first() {
        let goal = |name, what, goal| Made {
            goal: Some((what, goal)),
            ..made(name)
        };
        let sets = read(&Game {
            achievements: &[
                made("Chef"),
                goal("Ten Soups", "soups", 10),
                goal("Many Spoons", "spoons", 1000),
                goal("Twenty Soups", "soups", 20),
                goal("Forks", "forks", 5),
                goal("Litres", "litres", 5),
                goal("First Bowl", "bowls", 1),
                goal("Full Shelf", "jars", 11),
                goal("Deep Cellar", "steps", 5),
                goal("No Goal", "soups", 0),
            ],
            numbers: &[
                ("soups", true, Some(8)),
                ("spoons", true, Some(990)),
                ("litres", false, Some(3)),
                ("bowls", true, None),
                ("jars", true, Some(15)),
                ("steps", true, Some((-3_i32).cast_unsigned())),
            ],
            ..Game::default()
        });
        let open: Vec<_> = sets[0]
            .open
            .iter()
            .map(|a| (a.name.as_str(), a.progress))
            .collect();
        let expected = [
            // Never more than the goal, and never less than nothing.
            ("Full Shelf", Some((11, 11))),
            ("Many Spoons", Some((990, 1000))),
            ("Ten Soups", Some((8, 10))),
            ("Twenty Soups", Some((8, 20))),
            ("Chef", None),
            // The game says it counts forks, but Steam has no such number.
            ("Forks", None),
            // How Steam writes what is not whole is not proven yet.
            ("Litres", None),
            // Steam writes nothing down before there is something.
            ("First Bowl", Some((0, 1))),
            ("Deep Cellar", Some((0, 5))),
            ("No Goal", None),
        ];
        assert_eq!(open, expected);
    }

    #[test]
    fn a_game_without_achievements_or_without_files_has_no_sets() {
        assert_eq!(read(&Game::default()), []);
        let dir = tempfile::tempdir().unwrap();
        let steam = SteamAchievements::new(dir.path(), ME);
        assert_eq!(steam.of(480), None, "no files at all");
        let game = Game {
            achievements: &[made("Chef")],
            ..Game::default()
        };
        fake::write(dir.path(), ME, 480, &game);
        assert_eq!(steam.of(480).unwrap().len(), 1);
        assert_eq!(
            SteamAchievements::new(dir.path(), 8).of(480),
            None,
            "another account"
        );
    }

    #[test]
    fn games_are_those_with_both_files_and_when_steam_wrote_them() {
        let dir = tempfile::tempdir().unwrap();
        let game = Game {
            achievements: &[made("Chef")],
            ..Game::default()
        };
        let steam = fake::write(dir.path(), ME, 480, &game);
        fake::write(dir.path(), 8, 570, &game);
        let put = |name: &str| std::fs::write(steam.stats.join(name), "").unwrap();
        put("UserGameStatsSchema_730.bin");
        put(&format!("UserGameStats_{ME}_440.bin"));
        put("UserGameStatsSchema_x.bin");
        for (name, micros) in [
            ("UserGameStatsSchema_480.bin", 1_500_000),
            ("UserGameStats_7_480.bin", 2_000_001),
        ] {
            let mut file = std::fs::File::options();
            let file = file.write(true).open(steam.stats.join(name)).unwrap();
            let at = UNIX_EPOCH + std::time::Duration::from_micros(micros);
            file.set_modified(at).unwrap();
        }
        let expected = BTreeMap::from([(480, [1_500_000, 2_000_001])]);
        assert_eq!(steam.games(), expected);
        let nowhere = SteamAchievements::new(&dir.path().join("nowhere"), ME);
        assert_eq!(nowhere.games(), BTreeMap::new());
    }

    /// The makers change their games: Steam can remember an achievement that is gone.
    #[test]
    fn what_the_game_does_not_have_any_more_is_not_counted() {
        let dir = tempfile::tempdir().unwrap();
        let before = [at("Kept", 1), at("Gone", 2)];
        let game = |achievements| Game {
            achievements,
            ..Game::default()
        };
        let steam = fake::write(dir.path(), ME, 480, &game(&before));
        let schema = fake::schema(480, &game(&before[..1]));
        std::fs::write(steam.stats.join("UserGameStatsSchema_480.bin"), schema).unwrap();
        assert_eq!(names(&steam.of(480).unwrap()[0].unlocked), ["Kept"]);
    }

    /// Seen in real files: numbers where others have a text, a name in no language, a game that names nothing, and a whole number
    /// that is called one in three ways.
    #[test]
    fn files_of_different_age_are_read_the_same() {
        use super::fake::{block, number, text};
        let counting = |bit, what| {
            let value = block("value", &[text("operand1", what)]);
            let progress = block("progress", &[number("max_val", 10), value]);
            block(bit, &[text("name", what), progress])
        };
        let bits = [
            block(
                "0",
                &[
                    text("name", "PLAIN"),
                    block(
                        "display",
                        &[text("name", "In no language"), number("hidden", 0)],
                    ),
                ],
            ),
            block(
                "1",
                &[
                    text("name", "NUMBER"),
                    block("display", &[block("name", &[number("english", 2048)])]),
                ],
            ),
            block("2", &[text("name", "NO_NAME")]),
            block(
                "3",
                &[
                    text("name", "SECRET"),
                    block("display", &[number("hidden", 1)]),
                ],
            ),
            counting("4", "soups"),
            counting("5", "bowls"),
        ];
        let stats = [
            block("7", &[text("name", "soups"), text("type", "1")]),
            block("8", &[text("name", "bowls"), number("type_int", 1)]),
            block("9", &[text("type", "4"), block("bits", &bits)]),
        ];
        let schema = [block("480", &[block("stats", &stats)]), vec![8]].concat();
        let cache = [
            block("7", &[number("data", 6)]),
            block("8", &[number("data", 5)]),
            block("9", &[number("data", 0b100)]),
        ];
        let cache = [block("cache", &cache), vec![8]].concat();
        let sets = sets(&schema, &cache).unwrap();
        let open = &sets[0].open;
        assert_eq!(names(open), ["soups", "bowls", "In no language", "2048"]);
        let progress = (open[0].progress, open[1].progress);
        assert_eq!(progress, (Some((6, 10)), Some((5, 10))));
        assert_eq!(
            (names(&sets[0].unlocked), sets[0].unlocked[0].when),
            (vec!["NO_NAME"], None)
        );
        assert_eq!(sets[0].hidden, 1);
    }

    /// Steam can be writing the file, and a disk can have holes in it.
    #[test]
    fn a_broken_file_never_stops_sul() {
        let game = Game {
            achievements: &[at("Spoon", 3), made("Chef")],
            sets: &[("Pack", true)],
            numbers: &[("soups", true, Some(8))],
        };
        let files = [fake::schema(480, &game), fake::own(&game)];
        assert_eq!(sets(&files[0], &files[1]).unwrap().len(), 1);
        for which in 0..2 {
            for end in 0..files[which].len() {
                let mut broken = files.clone();
                broken[which].truncate(end);
                assert_eq!(
                    sets(&broken[0], &broken[1]),
                    None,
                    "cut off after {end} bytes"
                );
            }
            for at in 0..files[which].len() {
                for wrong in [0x00, 0x01, 0x08, 0x7F, 0xFF] {
                    let mut broken = files.clone();
                    broken[which][at] = wrong;
                    let _ = sets(&broken[0], &broken[1]);
                }
            }
        }
    }
}
