//! Fan art for the games of the library, from SteamGridDB.
//!
//! SUL asks only when the owner looks for a picture for one game. It sends the number that the game has in Steam's shop, or its name.
//! When several games can be meant, the owner says which one it is, and SUL remembers that.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use sul_launcher::kept::Kept;
use sul_launcher::service::GameView;

use crate::ask::Internet;
use crate::choose::{self, Choice};
use crate::igdb::{Hit, Size};
use crate::key::FanKey;
use crate::online::{Problem, Result, Site, Why, lock};
use crate::steamgriddb::{Form, Grid, SteamGridDb, There};
use crate::vault::Vault;

/// In which order the forms come. The cards of the library are squares.
const FORMS: [Form; 3] = [Form::Square, Form::Upright, Form::Wide];
/// With so many pictures SUL stops asking, until the owner wants more.
const ENOUGH: usize = 20;
/// SUL asks at most so often before it shows what it has.
const MOST_QUESTIONS: usize = 5;

/// What SteamGridDB has for one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FanArt {
    NotAsked {
        why: Why,
    },
    Known {
        /// The game there. None when it was found by its number in Steam's shop, so that there is no doubt.
        game: Option<FanGame>,
        /// The owner said that it is this one.
        chosen: bool,
        pictures: Vec<FanPicture>,
        /// Whether there can be more.
        more: bool,
    },
    /// The owner has to say which one it is.
    Several {
        hits: Vec<Hit>,
    },
    Unknown,
}

/// A game on SteamGridDB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanGame {
    pub id: u64,
    pub name: String,
    /// When it came out, in seconds since 1970.
    pub out: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FanPicture {
    pub id: u64,
    pub shows: Form,
}

/// Offers the owner the fan art of a game, and fetches what was offered.
pub(crate) struct Gallery {
    db: SteamGridDb,
    vault: Box<dyn Vault<FanKey>>,
    /// Which game there the owner chose for a game of the library, by the ids of the library.
    chosen: Kept<BTreeMap<String, FanGame>>,
    /// What was offered since SUL was opened, by the ids of the library. No other picture is fetched.
    offered: Mutex<BTreeMap<String, Offered>>,
}

struct Offered {
    from: Source,
    grids: BTreeMap<u64, Grid>,
}

/// Where the pictures for a game of the library come from, and how far SUL has got there.
#[derive(Clone, PartialEq, Eq)]
struct Source {
    there: There,
    game: Option<FanGame>,
    chosen: bool,
    /// What comes next: the place in `FORMS`, and the page. None when that was all.
    next: Option<(usize, u32)>,
}

impl Source {
    const fn new(there: There, game: Option<FanGame>, chosen: bool) -> Self {
        Self {
            there,
            game,
            chosen,
            next: Some((0, 0)),
        }
    }
}

impl Gallery {
    /// `folder` is where SUL keeps the library.
    pub fn open(
        folder: &Path,
        net: Arc<dyn Internet>,
        vault: Box<dyn Vault<FanKey>>,
    ) -> sul_core::Result<Self> {
        Ok(Self {
            db: SteamGridDb::new(net),
            vault,
            chosen: Kept::open(folder.join("fan-art.json"))?,
            offered: Mutex::default(),
        })
    }

    pub fn key(&self) -> Result<FanKey> {
        self.vault.read()?.ok_or(Problem::NoKey(Site::SteamGridDb))
    }

    /// Keep a key, once SteamGridDB has taken it.
    pub fn save_key(&self, text: &str) -> Result<()> {
        let key = FanKey::new(text)?;
        self.db.check(&key)?;
        Ok(self.vault.write(&key)?)
    }

    /// Remove the key, and forget which games the owner chose there.
    pub fn remove_key(&self) -> Result<()> {
        self.vault.remove()?;
        Ok(self.chosen.forget()?)
    }

    /// The fan art of a game: the first pictures, or `more` of them than were offered until now. `name` is the one to look for.
    pub fn of(&self, game: &GameView, name: &str, more: bool) -> Result<FanArt> {
        let Some(key) = self.vault.read()? else {
            return Ok(FanArt::NotAsked { why: Why::NoKey });
        };
        let id = game.id.as_str();
        let before = lock(&self.offered).get(id).map(|o| o.from.clone());
        if let Some(before) = before.filter(|_| more) {
            return self.offer(&key, id, before, true);
        }
        if let Some(chosen) = self.chosen.read(|games| games.get(id).cloned()) {
            let there = There::Game(chosen.id);
            return self.offer(&key, id, Source::new(there, Some(chosen), true), false);
        }
        if let Some(app) = game.steam_app_id {
            let from = Source::new(There::Steam(app), None, false);
            let art = self.offer(&key, id, from, false)?;
            if art != FanArt::Unknown {
                return Ok(art);
            }
        }
        let hits = self.db.named(&key, name)?;
        match choose::by_name(name, hits.clone()) {
            Choice::One(one) => {
                let hit = hits.into_iter().find(|hit| hit.id == one);
                let from = Source::new(There::Game(one), hit.map(FanGame::from), false);
                self.offer(&key, id, from, false)
            }
            Choice::Several(hits) => Ok(FanArt::Several { hits }),
            Choice::Nothing => Ok(FanArt::Unknown),
        }
    }

    fn offer(&self, key: &FanKey, id: &str, before: Source, more: bool) -> Result<FanArt> {
        let mut from = before.clone();
        let mut found = Vec::new();
        for _ in 0..MOST_QUESTIONS {
            let Some((nth, page)) = from.next.filter(|_| found.len() < ENOUGH) else {
                break;
            };
            let grids = match self.db.grids(key, from.there, FORMS[nth], page) {
                Ok(Some(grids)) => grids,
                Ok(None) => return Ok(FanArt::Unknown),
                Err(trouble) if found.is_empty() => return Err(trouble.into()),
                // Some are here already. Whoever wants more learns what is wrong.
                Err(_) => break,
            };
            from.next = if grids.more {
                Some((nth, page + 1))
            } else {
                (nth + 1 < FORMS.len()).then_some((nth + 1, 0))
            };
            found.extend(grids.grids.into_iter().map(|grid| (FORMS[nth], grid)));
        }
        let art = FanArt::Known {
            game: from.game.clone(),
            chosen: from.chosen,
            pictures: found
                .iter()
                .map(|(form, grid)| FanPicture {
                    id: grid.id,
                    shows: *form,
                })
                .collect(),
            more: from.next.is_some(),
        };
        let grids = found.into_iter().map(|(_, grid)| (grid.id, grid));
        let mut offered = lock(&self.offered);
        match offered.get_mut(id).filter(|_| more) {
            Some(offered) if offered.from == before => {
                offered.grids.extend(grids);
                offered.from = from;
            }
            // While SUL asked, the owner said that it is another game.
            Some(_) => {}
            None => {
                let grids = grids.collect();
                offered.insert(id.to_owned(), Offered { from, grids });
            }
        }
        Ok(art)
    }

    /// What SteamGridDB finds for a name that the owner typed.
    pub fn named(&self, name: &str) -> Result<Vec<Hit>> {
        Ok(self.db.named(&self.key()?, name)?)
    }

    /// The owner says which game there it is, or with none that SUL is to find it by itself. Gives its fan art.
    pub fn choose(&self, game: &GameView, name: &str, id: Option<u64>) -> Result<FanArt> {
        let key = self.key()?;
        let chosen = match id {
            None => None,
            Some(id) => {
                let there = self.db.game(&key, id)?;
                Some(there.ok_or(Problem::Gone(Site::SteamGridDb))?)
            }
        };
        let choose = |games: &mut BTreeMap<String, FanGame>| match chosen {
            None => games.remove(&game.id),
            Some(there) => games.insert(game.id.clone(), there.into()),
        };
        self.chosen.change(choose).1?;
        self.of(game, name, false)
    }

    /// One of the pictures that were offered for a game.
    pub fn picture(&self, game: &GameView, id: u64, size: Size) -> Result<Vec<u8>> {
        // Its place for pictures asks for no key, but without one the owner does not want SUL to go there.
        self.key()?;
        let one = lock(&self.offered)
            .get(&game.id)
            .and_then(|offered| offered.grids.get(&id).cloned());
        let one = one.ok_or(Problem::NoPicture(Site::SteamGridDb))?;
        Ok(self.db.picture(&one, size)?)
    }

    /// Forget which games the owner chose for these.
    pub fn forget(&self, games: &[&str]) -> sul_core::Result<()> {
        let forget = |chosen: &mut BTreeMap<String, FanGame>| {
            chosen.retain(|id, _| !games.contains(&id.as_str()));
        };
        self.chosen.change(forget).1
    }
}

impl From<Hit> for FanGame {
    fn from(hit: Hit) -> Self {
        Self {
            id: hit.id,
            name: hit.name,
            out: hit.out,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ops::RangeInclusive;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::{Value, json};
    use sul_launcher::pictures::is_picture;

    use super::*;
    use crate::ask::NoAnswer;
    use crate::igdb::Trouble;
    use crate::online::tests::{game, of_steam};
    use crate::place::Place;
    use crate::testkit::{FAN_KEY, MadeUp, MadeUpVault, answer, fan_key, grid};
    use crate::vault::Locked;

    struct Desk {
        dir: tempfile::TempDir,
        net: Arc<MadeUp>,
        vault: Arc<MadeUpVault>,
        gallery: Gallery,
    }

    impl Desk {
        fn new(vault: MadeUpVault, games: impl IntoIterator<Item = Value>) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let (net, vault) = (Arc::new(MadeUp::default()), Arc::new(vault));
            net.has_fan_art(games);
            let gallery = Gallery::open(dir.path(), net.clone(), Box::new(vault.clone()));
            Self {
                gallery: gallery.unwrap(),
                dir,
                net,
                vault,
            }
        }

        fn with_key(games: impl IntoIterator<Item = Value>) -> Self {
            Self::new(MadeUpVault::default().with_fan_key(), games)
        }

        /// SUL was closed and opened again.
        fn again(self) -> Self {
            let vault = Box::new(self.vault.clone());
            Self {
                gallery: Gallery::open(self.dir.path(), self.net.clone(), vault).unwrap(),
                ..self
            }
        }

        fn of(&self, game: &GameView) -> FanArt {
            self.gallery.of(game, &game.name, false).unwrap()
        }

        fn more(&self, game: &GameView) -> FanArt {
            self.gallery.of(game, &game.name, true).unwrap()
        }

        fn choose(&self, game: &GameView, id: Option<u64>) -> Result<FanArt> {
            self.gallery.choose(game, &game.name, id)
        }

        /// What SteamGridDB was asked, without the details.
        fn asked(&self) -> Vec<String> {
            let path = |path: &str| {
                let path = path.split('?').next().unwrap();
                path.trim_start_matches("/api/v2/").to_owned()
            };
            self.net
                .heard()
                .iter()
                .map(|heard| path(&heard.path))
                .collect()
        }
    }

    fn there(id: u64, name: &str, grids: impl IntoIterator<Item = Value>) -> Value {
        let grids: Vec<Value> = grids.into_iter().collect();
        json!({ "id": id, "name": name, "types": ["steam"], "verified": true, "release_date": id * 1000, "grids": grids })
    }

    fn in_steam(app: u32, mut game: Value) -> Value {
        game["steam"] = json!(app);
        game
    }

    fn square(ids: RangeInclusive<u64>) -> Vec<Value> {
        ids.map(|id| grid(id, 1024, 1024)).collect()
    }

    fn upright(ids: RangeInclusive<u64>) -> Vec<Value> {
        ids.map(|id| grid(id, 600, 900)).collect()
    }

    fn wide(ids: RangeInclusive<u64>) -> Vec<Value> {
        ids.map(|id| grid(id, 460, 215)).collect()
    }

    fn known_as(id: u64, name: &str) -> Option<FanGame> {
        Some(FanGame {
            id,
            name: name.into(),
            out: Some(id as i64 * 1000),
        })
    }

    /// The game there, whether the owner chose it, its pictures, and whether there are more.
    fn known(art: FanArt) -> (Option<FanGame>, bool, Vec<u64>, bool) {
        match art {
            FanArt::Known {
                game,
                chosen,
                pictures,
                more,
            } => (game, chosen, pictures.iter().map(|p| p.id).collect(), more),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn without_a_key_nothing_is_asked() {
        let soup = game("a", "Soup Quest");
        let desk = Desk::new(
            MadeUpVault::default(),
            [there(5, "Soup Quest", upright(1..=2))],
        );
        assert_eq!(desk.of(&soup), FanArt::NotAsked { why: Why::NoKey });
        let no_key = |problem| matches!(problem, Problem::NoKey(Site::SteamGridDb));
        assert!(no_key(desk.gallery.named("Soup").unwrap_err()));
        assert!(no_key(desk.choose(&soup, Some(5)).unwrap_err()));
        assert!(no_key(
            desk.gallery.picture(&soup, 1, Size::Small).unwrap_err()
        ));
        assert!(desk.asked().is_empty());
    }

    #[test]
    fn a_game_from_steam_is_found_by_its_number() {
        let desk = Desk::with_key([
            in_steam(100, there(5, "Soup Quest: Spoons", square(1..=20))),
            there(6, "Soup Quest", square(21..=40)),
        ]);
        let said = desk.of(&of_steam(100, "Soup Quest"));
        assert_eq!(known(said), (None, false, (1..=20).collect(), true));
        assert_eq!(desk.asked(), ["grids/steam/100"]);
    }

    /// The library shows squares.
    #[test]
    fn square_pictures_come_first_then_upright_ones_then_wide_ones() {
        let grids = [wide(1..=2), upright(3..=4), square(5..=6)].concat();
        let desk = Desk::with_key([there(5, "Soup", grids), there(6, "Stew", [])]);
        let picture = |(id, shows)| FanPicture { id, shows };
        let pictures = [
            (5, Form::Square),
            (6, Form::Square),
            (3, Form::Upright),
            (4, Form::Upright),
            (1, Form::Wide),
            (2, Form::Wide),
        ];
        let wanted = FanArt::Known {
            game: known_as(5, "Soup"),
            chosen: false,
            pictures: pictures.map(picture).to_vec(),
            more: false,
        };
        assert_eq!(desk.of(&game("a", "Soup")), wanted);
        // It knows this game, and has nothing for it.
        let none = (known_as(6, "Stew"), false, vec![], false);
        assert_eq!(known(desk.of(&game("b", "Stew"))), none);
    }

    #[test]
    fn any_other_game_is_found_by_its_name() {
        let desk = Desk::with_key([
            there(5, "Soup Quest", upright(1..=2)),
            there(6, "Soup Quest II", upright(3..=4)),
        ]);
        let named = known_as(5, "Soup Quest");
        let said = desk.of(&game("a", "soup quest™"));
        assert_eq!(known(said), (named.clone(), false, vec![1, 2], false));
        // Whoever asks can know a better name than the library.
        let said = desk.gallery.of(&game("a", "sq2 (1)"), "Soup Quest", false);
        assert_eq!(known(said.unwrap()).0, named);
        // SteamGridDB does not know every number in Steam's shop.
        desk.net.heard();
        let said = desk.of(&of_steam(100, "Soup Quest"));
        assert_eq!(known(said), (named, false, vec![1, 2], false));
        assert_eq!(
            desk.asked(),
            [
                "grids/steam/100",
                "search/autocomplete/Soup%20Quest",
                "grids/game/5",
                "grids/game/5",
                "grids/game/5",
            ]
        );
        assert_eq!(desk.of(&game("b", "Toast")), FanArt::Unknown);
    }

    #[test]
    fn when_several_games_can_be_meant_the_owner_says_which_one_it_is() {
        let soup = game("a", "Soup");
        let desk = Desk::with_key([
            there(5, "Soup Quest", upright(1..=2)),
            there(6, "Soup Quest II", upright(3..=4)),
        ]);
        let FanArt::Several { hits } = desk.of(&soup) else {
            panic!("{:?}", desk.of(&soup));
        };
        assert_eq!(hits.iter().map(|hit| hit.id).collect::<Vec<_>>(), [5, 6]);

        let second = (known_as(6, "Soup Quest II"), true, vec![3, 4], false);
        assert_eq!(known(desk.choose(&soup, Some(6)).unwrap()), second);
        // It stays so, also for a game that Steam has a number for.
        let desk = desk.again();
        desk.net.heard();
        let from_steam = GameView {
            steam_app_id: Some(100),
            ..soup.clone()
        };
        assert_eq!(known(desk.of(&from_steam)), second);
        assert_eq!(desk.asked(), ["grids/game/6"; 3]);
        // Another game of the library does not know of it.
        assert!(matches!(
            desk.of(&game("b", "Soup")),
            FanArt::Several { .. }
        ));

        let gone = desk.choose(&soup, Some(99)).unwrap_err();
        assert!(matches!(gone, Problem::Gone(Site::SteamGridDb)), "{gone}");
        assert_eq!(known(desk.of(&soup)), second);

        // And SUL finds it by itself again.
        assert!(matches!(
            desk.choose(&soup, None).unwrap(),
            FanArt::Several { .. }
        ));
        assert!(matches!(desk.again().of(&soup), FanArt::Several { .. }));
    }

    #[test]
    fn a_chosen_game_that_is_gone_there_can_be_chosen_anew() {
        let soup = game("a", "Soup");
        let desk = Desk::with_key([there(5, "Stew", upright(1..=2))]);
        desk.choose(&soup, Some(5)).unwrap();
        desk.net.has_fan_art([there(6, "Broth", upright(3..=4))]);
        assert_eq!(desk.of(&soup), FanArt::Unknown);
        let hits = desk.gallery.named("broth").unwrap();
        assert_eq!(hits[0].id, 6);
        assert_eq!(known(desk.choose(&soup, Some(6)).unwrap()).2, [3, 4]);
    }

    #[test]
    fn more_pictures_come_when_the_owner_wants_them() {
        let all = [square(1..=60), upright(61..=90), wide(91..=95)].concat();
        let desk = Desk::with_key([there(5, "Soup", all)]);
        let soup = game("a", "Soup");
        let named = known_as(5, "Soup");
        let first = (named.clone(), false, (1..=50).collect(), true);
        assert_eq!(known(desk.of(&soup)), first);
        assert_eq!(desk.asked().len(), 2);
        // The last square ones are too few alone.
        let next = (named.clone(), false, (51..=90).collect(), true);
        assert_eq!(known(desk.more(&soup)), next);
        assert_eq!(desk.asked(), ["grids/game/5"; 2]);
        let last = (named.clone(), false, (91..=95).collect(), false);
        assert_eq!(known(desk.more(&soup)), last);
        assert_eq!(desk.asked(), ["grids/game/5"]);
        // All of them can be fetched.
        for id in [1, 50, 51, 95] {
            let bytes = desk.gallery.picture(&soup, id, Size::Large).unwrap();
            assert!(is_picture(&bytes));
        }
        desk.asked();
        assert_eq!(known(desk.more(&soup)), (named, false, vec![], false));
        assert_eq!(desk.asked().len(), 0);
        // Who looks anew sees the first ones again.
        assert_eq!(known(desk.of(&soup)), first);
        // Of a game that was not looked at there is nothing to go on with.
        assert_eq!(desk.more(&game("b", "Stew")), FanArt::Unknown);
    }

    #[test]
    fn what_came_already_is_shown_when_the_next_question_fails() {
        let grids = [square(1..=3), upright(4..=6)].concat();
        let desk = Desk::with_key([in_steam(100, there(5, "Soup", grids))]);
        let soup = of_steam(100, "Soup");
        desk.net.dies_after(1);
        assert_eq!(known(desk.of(&soup)), (None, false, vec![1, 2, 3], true));
        let offline = NoAnswer::NotReached(Place::SteamGridDb);
        let said = desk.gallery.of(&soup, "Soup", true).unwrap_err();
        assert!(matches!(said, Problem::Trouble(Trouble::NoAnswer(why)) if why == offline));
        // Then it goes on from there.
        desk.net.dies_after(usize::MAX);
        assert_eq!(known(desk.more(&soup)), (None, false, vec![4, 5, 6], false));
    }

    #[test]
    fn it_does_not_go_on_asking_for_ever() {
        let desk = Desk::with_key([there(5, "Soup", square(1..=20))]);
        let soup = game("a", "Soup");
        desk.choose(&soup, Some(5)).unwrap();
        desk.asked();
        let mut marked = grid(1, 512, 512);
        marked["nsfw"] = json!(true);
        let said =
            json!({ "success": true, "page": 0, "total": 9999, "limit": 50, "data": [marked] });
        for _ in 0..20 {
            desk.net.answers(Ok(answer(200, said.to_string())));
        }
        assert_eq!(
            known(desk.of(&soup)),
            (known_as(5, "Soup"), true, vec![], true)
        );
        assert_eq!(desk.asked().len(), MOST_QUESTIONS);
    }

    #[test]
    fn an_answer_about_the_game_before_does_not_count_for_the_new_one() {
        let desk = Desk::with_key([
            there(5, "Soup", square(1..=120)),
            there(6, "Stew", square(201..=320)),
        ]);
        let soup = game("a", "Soup");
        desk.of(&soup);
        // While SUL asks for more of the first one, the owner says that it is the other.
        let gallery = Arc::new(desk.gallery);
        let (owner, asked) = (gallery.clone(), AtomicUsize::new(0));
        let same = soup.clone();
        desk.net.watched(move |heard| {
            if heard.path.contains("page=1") && asked.fetch_add(1, Ordering::Relaxed) == 0 {
                owner.choose(&same, "Soup", Some(6)).unwrap();
            }
        });
        gallery.of(&soup, "Soup", true).unwrap();
        let next = gallery.of(&soup, "Soup", true).unwrap();
        assert_eq!(known(next).2, (251..=300).collect::<Vec<_>>());
    }

    #[test]
    fn a_picture_is_fetched_only_when_it_was_shown_for_this_game() {
        let desk = Desk::with_key([
            there(5, "Soup", upright(1..=2)),
            there(6, "Stew", upright(3..=4)),
        ]);
        let (soup, stew) = (game("a", "Soup"), game("b", "Stew"));
        let no_picture = |game: &GameView, id| {
            let said = desk.gallery.picture(game, id, Size::Small);
            assert!(
                matches!(said, Err(Problem::NoPicture(Site::SteamGridDb))),
                "{said:?}"
            );
        };
        no_picture(&soup, 1);
        desk.of(&soup);
        desk.of(&stew);
        desk.net.heard();
        no_picture(&soup, 3);
        no_picture(&stew, 1);
        assert!(desk.asked().is_empty());
        for (game, id, size, asked) in [
            (&soup, 1, Size::Small, format!("/thumb/{:032x}.jpg", 1)),
            (&stew, 4, Size::Large, format!("/grid/{:032x}.png", 4)),
        ] {
            desk.gallery.picture(game, id, size).unwrap();
            assert_eq!(desk.asked(), [asked]);
        }
        // Another game has other pictures.
        desk.choose(&soup, Some(6)).unwrap();
        no_picture(&soup, 1);
    }

    #[test]
    fn a_key_is_kept_only_when_steamgriddb_takes_it() {
        let desk = Desk::new(MadeUpVault::default(), []);
        let wrong = desk.gallery.save_key("00000000001111111111").unwrap_err();
        assert!(
            matches!(wrong, Problem::Trouble(Trouble::FanKeyRefused)),
            "{wrong}"
        );
        let half = desk.gallery.save_key("0000").unwrap_err();
        assert!(matches!(half, Problem::NotAKey(_)), "{half}");
        assert_eq!(desk.asked().len(), 1);
        assert!(desk.gallery.key().is_err());

        desk.gallery.save_key(&format!("{FAN_KEY}\n")).unwrap();
        assert_eq!(desk.gallery.key().unwrap(), fan_key());
        desk.choose(&game("a", "Soup"), None).unwrap();
        // Nothing of it is written into SUL's files.
        for file in std::fs::read_dir(desk.dir.path()).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains(FAN_KEY), "{text}");
        }
    }

    #[test]
    fn a_removed_key_opens_nothing_any_more() {
        let desk = Desk::with_key([
            there(5, "Soup Quest", upright(1..=2)),
            there(6, "Soup Quest II", upright(3..=4)),
        ]);
        let soup = game("a", "Soup");
        desk.choose(&soup, Some(6)).unwrap();
        desk.net.heard();
        desk.gallery.remove_key().unwrap();
        assert_eq!(desk.of(&soup), FanArt::NotAsked { why: Why::NoKey });
        let said = desk.gallery.picture(&soup, 3, Size::Small);
        assert!(matches!(said, Err(Problem::NoKey(_))), "{said:?}");
        assert!(desk.asked().is_empty());
        // SUL also forgot what the owner had chosen there.
        let desk = desk.again();
        desk.vault.write(&fan_key()).unwrap();
        assert!(matches!(desk.of(&soup), FanArt::Several { .. }));
    }

    #[test]
    fn what_was_chosen_can_be_forgotten_for_some_games() {
        let desk = Desk::with_key([
            there(5, "Soup Quest", upright(1..=2)),
            there(6, "Soup Quest II", upright(3..=4)),
        ]);
        let games = ["a", "b"].map(|id| game(id, "Soup"));
        for game in &games {
            desk.choose(game, Some(6)).unwrap();
        }
        desk.gallery.forget(&["a", "c"]).unwrap();
        assert!(matches!(desk.of(&games[0]), FanArt::Several { .. }));
        assert_eq!(known(desk.of(&games[1])).2, [3, 4]);
    }

    #[test]
    fn what_goes_wrong_is_said() {
        let desk = Desk::with_key([in_steam(100, there(5, "Soup", upright(1..=2)))]);
        let soup = of_steam(100, "Soup");
        for _ in 0..2 {
            desk.net.answers(Ok(answer(503, "")));
            let said = desk.gallery.of(&soup, "Soup", false);
            assert!(
                matches!(said, Err(Problem::Trouble(Trouble::Busy(_)))),
                "{said:?}"
            );
        }
        assert_eq!(desk.asked().len(), 2);
        assert_eq!(known(desk.of(&soup)).2, [1, 2]);

        *desk.vault.locked.lock().unwrap() = Some(Locked::Windows(5));
        desk.net.heard();
        let said = desk.gallery.of(&soup, "Soup", false);
        assert!(matches!(said, Err(Problem::Locked(_))), "{said:?}");
        assert!(desk.gallery.picture(&soup, 1, Size::Small).is_err());
        assert!(desk.asked().is_empty());
    }
}
