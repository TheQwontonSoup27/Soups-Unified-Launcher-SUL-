//! What SteamGridDB has: pictures for games that people drew or put together themselves. It is free, and wants a key from everyone who
//! asks: the owner makes one there.
//!
//! What it takes and gives stands in its documentation (`LINKS.md`). SUL asks for pictures that stand still, and leaves out what
//! SteamGridDB marks as adult or as a joke.

use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sul_launcher::pictures::{MAX_BYTES, is_picture};
use zeroize::Zeroizing;

use crate::ask::{How, Internet, Question};
use crate::igdb::{Hit, Size, Trouble, each, short};
use crate::key::FanKey;
use crate::place::Place;

/// How many pictures one answer has at most. SteamGridDB gives no more.
const AT_ONCE: usize = 50;
/// The longest answers.
const MOST: usize = 10 * 1024 * 1024;
const MOST_OF_A_SMALL_PICTURE: usize = 5 * 1024 * 1024;
/// The shops for PC games that SteamGridDB knows.
const FOR_A_PC: [&str; 6] = ["steam", "gog", "origin", "egs", "bnet", "uplay"];

/// A game there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum There {
    /// By its number in Steam's shop.
    Steam(u32),
    /// By SteamGridDB's own number.
    Game(u64),
}

/// The form of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Square,
    Upright,
    Wide,
}

impl Form {
    /// In which sizes SteamGridDB has pictures of this form.
    const fn sizes(self) -> &'static str {
        match self {
            Self::Square => "512x512,1024x1024",
            Self::Upright => "600x900,660x930,342x482",
            Self::Wide => "920x430,460x215",
        }
    }
}

/// One picture, and where its two sizes are on SteamGridDB's place for pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Grid {
    pub id: u64,
    small: String,
    large: String,
}

/// Some of the pictures of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Grids {
    pub grids: Vec<Grid>,
    /// Whether the next page has some, too.
    pub more: bool,
}

/// What SteamGridDB answers.
#[derive(Deserialize)]
struct Said<T> {
    success: bool,
    data: T,
    /// How many there are on all pages.
    total: Option<usize>,
}

#[derive(Deserialize)]
struct Game {
    id: u64,
    name: String,
    #[serde(default)]
    types: Vec<String>,
    /// Somebody at SteamGridDB looked at it.
    #[serde(default)]
    verified: bool,
    release_date: Option<i64>,
}

#[derive(Deserialize)]
struct Row {
    id: u64,
    /// A row that does not say these two is none that SUL can use.
    nsfw: bool,
    humor: bool,
    url: String,
    thumb: String,
}

/// Asks SteamGridDB. The owner is waiting for each answer, so nothing is asked twice when it is busy.
pub(crate) struct SteamGridDb {
    net: Arc<dyn Internet>,
}

impl SteamGridDb {
    pub fn new(net: Arc<dyn Internet>) -> Self {
        Self { net }
    }

    /// Whether SteamGridDB takes this key. It has no question of its own for that.
    pub fn check(&self, key: &FanKey) -> Result<(), Trouble> {
        self.named(key, "chess").map(drop)
    }

    /// The games whose names are like `name`, the best first.
    pub fn named(&self, key: &FanKey, name: &str) -> Result<Vec<Hit>, Trouble> {
        let name = in_a_path(name);
        if name.is_empty() {
            return Ok(Vec::new());
        }
        let said = self.ask(key, &format!("/api/v2/search/autocomplete/{name}"), &[])?;
        let games = said.map_or_else(Vec::new, |said: Said<Vec<Value>>| said.data);
        Ok(each::<Game>(games).map(Hit::from).collect())
    }

    /// A game, or none when SteamGridDB does not know it.
    pub fn game(&self, key: &FanKey, id: u64) -> Result<Option<Hit>, Trouble> {
        let said: Option<Said<Game>> = self.ask(key, &format!("/api/v2/games/id/{id}"), &[])?;
        Ok(said.map(|said| said.data.into()))
    }

    /// The pictures of a game that have this form, or none when SteamGridDB does not know the game. The best come first.
    pub fn grids(
        &self,
        key: &FanKey,
        game: There,
        form: Form,
        page: u32,
    ) -> Result<Option<Grids>, Trouble> {
        let game = match game {
            There::Steam(app) => format!("steam/{app}"),
            There::Game(id) => format!("game/{id}"),
        };
        let query = [
            ("dimensions", form.sizes()),
            ("types", "static"),
            ("nsfw", "false"),
            ("humor", "false"),
            ("limit", &AT_ONCE.to_string()),
            ("page", &page.to_string()),
        ];
        let said = self.ask::<Vec<Value>>(key, &format!("/api/v2/grids/{game}"), &query)?;
        let Some(said) = said else {
            return Ok(None);
        };
        let shown = said.data.len();
        let usable = |row: Row| Some((row.nsfw || row.humor, row.into_grid()?));
        let usable: Vec<(bool, Grid)> = each(said.data).filter_map(usable).collect();
        if usable.is_empty() && shown > 0 {
            return Err(Trouble::Nonsense(Place::SteamGridDb));
        }
        let unmarked = usable.into_iter().filter(|(marked, _)| !marked);
        Ok(Some(Grids {
            grids: unmarked.map(|(_, grid)| grid).collect(),
            // With nothing on this page there is nothing on the next, whatever it says.
            more: match said.total {
                Some(total) => shown > 0 && (page as usize + 1) * AT_ONCE < total,
                None => shown == AT_ONCE,
            },
        }))
    }

    /// One picture. SteamGridDB gives it to everyone, without a key.
    pub fn picture(&self, grid: &Grid, size: Size) -> Result<Vec<u8>, Trouble> {
        let place = Place::SteamGridDbPictures;
        let (path, most) = match size {
            Size::Small => (&grid.small, MOST_OF_A_SMALL_PICTURE),
            Size::Large => (&grid.large, MAX_BYTES as usize),
        };
        let said = self.net.ask(&Question {
            to: place,
            path,
            query: &[],
            how: How::Get,
            headers: &[],
            most,
        })?;
        match said.status {
            200 if is_picture(&said.body) => Ok(said.body),
            200 => Err(Trouble::Nonsense(place)),
            408 | 429 | 500.. => Err(Trouble::Busy(place)),
            status => Err(Trouble::Unusual { place, status }),
        }
    }

    /// The answer to a question, or none when SteamGridDB knows nothing about it.
    fn ask<T: DeserializeOwned>(
        &self,
        key: &FanKey,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Option<Said<T>>, Trouble> {
        let place = Place::SteamGridDb;
        let says = Zeroizing::new(format!("Bearer {}", key.proof().expose()));
        let said = self.net.ask(&Question {
            to: place,
            path,
            query,
            how: How::Get,
            headers: &[("Authorization", &says)],
            most: MOST,
        })?;
        match said.status {
            200 => {}
            401 | 403 => return Err(Trouble::FanKeyRefused),
            404 => return Ok(None),
            408 | 429 | 500.. => return Err(Trouble::Busy(place)),
            status => return Err(Trouble::Unusual { place, status }),
        }
        let said: Option<Said<T>> = serde_json::from_slice(&said.body).ok();
        let said = said.filter(|said| said.success);
        said.map(Some).ok_or(Trouble::Nonsense(place))
    }
}

impl From<Game> for Hit {
    fn from(game: Game) -> Self {
        Self {
            id: game.id,
            name: short(game.name, 200),
            out: game.release_date,
            main: game.verified,
            pc: game
                .types
                .iter()
                .any(|shop| FOR_A_PC.contains(&shop.as_str())),
            ..Self::default()
        }
    }
}

impl Row {
    fn into_grid(self) -> Option<Grid> {
        Some(Grid {
            id: self.id,
            small: place_of(&self.thumb)?,
            large: place_of(&self.url)?,
        })
    }
}

/// Where a picture that stands still is on the place for pictures. None when the address leads anywhere else.
fn place_of(address: &str) -> Option<String> {
    let path = address
        .strip_prefix("https://")?
        .strip_prefix(Place::SteamGridDbPictures.host())?;
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/_-.".contains(&b);
    let there = path.starts_with('/') && !path.starts_with("//") && !path.contains("..");
    let still = [".png", ".jpg", ".jpeg", ".webp"];
    let still = still.iter().any(|ending| path.ends_with(ending));
    (there && still && path.bytes().all(plain)).then(|| path.to_owned())
}

/// A name as one part of a path. What means something in a path or ends a line is left out, and so are the marks behind a name; every
/// other sign that is no letter or digit is written as a number.
fn in_a_path(name: &str) -> String {
    let name = name.replace(|c: char| c.is_control() || "/\\".contains(c), " ");
    let name = name.replace(['™', '®', '©'], "").replace("..", "");
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|w| *w != ".")
        .take(20)
        .collect();
    let mut path = String::new();
    for byte in short(words.join(" "), 200).bytes() {
        if byte.is_ascii_alphanumeric() || b"_-.".contains(&byte) {
            path.push(char::from(byte));
        } else {
            path += &format!("%{byte:02X}");
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::ask::NoAnswer;
    use crate::testkit::{FAN_KEY, MadeUp, answer, fan_key, grid};

    fn soup_quest() -> Value {
        json!({
            "id": 5, "name": "Soup Quest", "types": ["steam"], "verified": true, "release_date": 1_600_000_000, "steam": 100,
            "grids": [grid(1, 600, 900), grid(2, 920, 430), grid(3, 1024, 1024), grid(4, 660, 930)],
        })
    }

    fn net() -> Arc<MadeUp> {
        let net = MadeUp::default();
        net.has_fan_art([soup_quest()]);
        Arc::new(net)
    }

    fn ids(grids: Option<Grids>) -> Vec<u64> {
        grids.unwrap().grids.iter().map(|grid| grid.id).collect()
    }

    #[test]
    fn the_key_goes_into_the_head_of_a_question_and_nowhere_else() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        db.check(&fan_key()).unwrap();
        db.named(&fan_key(), "Soup").unwrap();
        db.game(&fan_key(), 5).unwrap();
        db.grids(&fan_key(), There::Game(5), Form::Upright, 0)
            .unwrap();
        let heard = net.heard();
        assert_eq!(heard.len(), 4);
        for question in heard {
            assert_eq!(question.to, Place::SteamGridDb);
            let bearer = ("Authorization".to_owned(), format!("Bearer {FAN_KEY}"));
            assert_eq!(question.headers, [bearer]);
            assert!(!question.path.contains(FAN_KEY) && question.text.is_empty());
        }
    }

    #[test]
    fn a_key_that_steamgriddb_does_not_know_is_refused() {
        let db = SteamGridDb::new(net());
        let other = FanKey::new("00000000001111111111").unwrap();
        let trouble = db.check(&other).unwrap_err();
        assert_eq!(trouble, Trouble::FanKeyRefused);
        assert!(!format!("{trouble:?} {trouble}").contains("0000"));
        db.check(&fan_key()).unwrap();
    }

    #[test]
    fn games_are_found_by_name() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        let hit = Hit {
            id: 5,
            name: "Soup Quest".into(),
            out: Some(1_600_000_000),
            main: true,
            pc: true,
            ..Hit::default()
        };
        assert_eq!(
            db.named(&fan_key(), "soup quest").unwrap(),
            std::slice::from_ref(&hit)
        );
        assert_eq!(db.game(&fan_key(), 5).unwrap(), Some(hit));
        assert_eq!(db.game(&fan_key(), 6).unwrap(), None);
        assert_eq!(db.named(&fan_key(), "stew").unwrap(), []);

        // One of which SteamGridDB knows only the name.
        let bare = json!({ "id": 6, "name": "Broth", "types": [], "verified": false });
        let odd = json!({ "id": 7, "name": null });
        let for_a_console =
            json!({ "id": 8, "name": "Stock", "types": ["eshop"], "verified": true });
        let said = json!({ "success": true, "data": [bare, odd, for_a_console] });
        net.answers(Ok(answer(200, said.to_string())));
        let hits = db.named(&fan_key(), "broth").unwrap();
        let known: Vec<_> = hits
            .iter()
            .map(|hit| (hit.id, hit.main, hit.pc, hit.out))
            .collect();
        assert_eq!(known, [(6, false, false, None), (8, true, false, None)]);
    }

    #[test]
    fn no_name_can_ask_something_else() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        let searched = |name: &str| {
            db.named(&fan_key(), name).unwrap();
            let path = net.heard().remove(0).path;
            path.strip_prefix("/api/v2/search/autocomplete/")
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            searched("Soup Quest™ 2: Café"),
            "Soup%20Quest%202%3A%20Caf%C3%A9"
        );
        assert_eq!(
            searched("a/../../b\\c?d=e#f%2Fg\r\nHost: h\0\u{1b}"),
            "a%20b%20c%3Fd%3De%23f%252Fg%20Host%3A%20h"
        );
        assert_eq!(searched(&"soup ".repeat(30)), ["soup"; 20].join("%20"));
        assert_eq!(searched(&"ö".repeat(300)), "%C3%B6".repeat(200));
        // Nothing to look for.
        for name in ["", " / ", "...", "™"] {
            assert_eq!(db.named(&fan_key(), name).unwrap(), [], "{name:?}");
        }
        assert_eq!(net.heard().len(), 0);
    }

    #[test]
    fn the_pictures_of_a_game_come_by_its_number_in_steam_or_there() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        for (game, path) in [(There::Steam(100), "steam/100"), (There::Game(5), "game/5")] {
            for (form, wanted, sizes) in [
                (Form::Square, vec![3], "512x512,1024x1024"),
                (Form::Upright, vec![1, 4], "600x900,660x930,342x482"),
                (Form::Wide, vec![2], "920x430,460x215"),
            ] {
                assert_eq!(ids(db.grids(&fan_key(), game, form, 0).unwrap()), wanted);
                let details = "types=static&nsfw=false&humor=false&limit=50&page=0";
                assert_eq!(
                    net.heard().remove(0).path,
                    format!("/api/v2/grids/{path}?dimensions={sizes}&{details}")
                );
            }
        }
        for unknown in [There::Steam(5), There::Game(100)] {
            assert_eq!(db.grids(&fan_key(), unknown, Form::Square, 0), Ok(None));
        }
    }

    #[test]
    fn many_pictures_come_page_by_page() {
        let mut many = soup_quest();
        many["grids"] = (1..=100).map(|id| grid(id, 600, 900)).collect();
        let net = net();
        net.has_fan_art([many]);
        let db = SteamGridDb::new(net.clone());
        let page = |n| {
            let said = db
                .grids(&fan_key(), There::Game(5), Form::Upright, n)
                .unwrap()
                .unwrap();
            let ids: Vec<u64> = said.grids.iter().map(|grid| grid.id).collect();
            (ids, said.more)
        };
        assert_eq!(page(0), ((1..=50).collect(), true));
        assert_eq!(page(1), ((51..=100).collect(), false));
        assert_eq!(page(2), (Vec::new(), false));
        // It says that there are more, and shows none: then that is all.
        let said = json!({ "success": true, "page": 0, "total": 1000, "limit": 50, "data": [] });
        net.answers(Ok(answer(200, said.to_string())));
        assert_eq!(page(0), (Vec::new(), false));
        // It does not say how many there are: then only a full page can have more behind it.
        let rows: Vec<Value> = (1..=50).map(|id| grid(id, 600, 900)).collect();
        for (shown, more) in [(50, true), (49, false)] {
            let said = json!({ "success": true, "data": rows[..shown] });
            net.answers(Ok(answer(200, said.to_string())));
            assert_eq!(page(0).1, more, "{shown}");
        }
    }

    #[test]
    fn what_is_marked_as_adult_or_as_a_joke_is_left_out() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        let marked = |id, mark: &str| {
            let mut one = grid(id, 600, 900);
            one[mark] = json!(true);
            one
        };
        let rows = [marked(1, "nsfw"), grid(2, 600, 900), marked(3, "humor")];
        // Even when SteamGridDB sends it although SUL did not want it.
        let said = json!({ "success": true, "page": 0, "total": 3, "limit": 50, "data": rows });
        net.answers(Ok(answer(200, said.to_string())));
        assert_eq!(
            ids(db
                .grids(&fan_key(), There::Game(5), Form::Upright, 0)
                .unwrap()),
            [2]
        );
        let said =
            json!({ "success": true, "page": 0, "total": 1, "limit": 50, "data": rows[..1] });
        net.answers(Ok(answer(200, said.to_string())));
        assert!(
            ids(db
                .grids(&fan_key(), There::Game(5), Form::Upright, 0)
                .unwrap())
            .is_empty()
        );
    }

    #[test]
    fn a_picture_is_fetched_only_from_the_place_for_pictures() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        let said = |rows: &[Value]| {
            let said = json!({ "success": true, "page": 0, "total": rows.len(), "limit": 50, "data": rows });
            net.answers(Ok(answer(200, said.to_string())));
            db.grids(&fan_key(), There::Game(5), Form::Upright, 0)
        };
        let at = |name: &str, address: &str| {
            let mut one = grid(1, 600, 900);
            one[name] = json!(address);
            one
        };
        for address in [
            "https://elsewhere.example/grid/1.png",
            "http://cdn2.steamgriddb.com/grid/1.png",
            "https://cdn2.steamgriddb.com.elsewhere.example/grid/1.png",
            "https://cdn2.steamgriddb.com",
            "https://cdn2.steamgriddb.com//elsewhere.example/1.png",
            "https://cdn2.steamgriddb.com/grid/../1.png",
            "https://cdn2.steamgriddb.com/grid/1.png?to=2",
            "https://cdn2.steamgriddb.com/grid/1%2F.png",
            // This one moves, and is a film.
            "https://cdn2.steamgriddb.com/thumb/1.webm",
            "",
        ] {
            for name in ["url", "thumb"] {
                let rows = [at(name, address), grid(2, 600, 900)];
                assert_eq!(ids(said(&rows).unwrap()), [2], "{name} {address}");
            }
        }
        // When there is not one that SUL can use, something is wrong, and it is not that there are no pictures.
        let nonsense = Trouble::Nonsense(Place::SteamGridDb);
        let elsewhere = at("url", "https://cdn3.steamgriddb.com/grid/1.png");
        assert_eq!(said(&[elsewhere]), Err(nonsense));
        assert!(ids(said(&[]).unwrap()).is_empty());
    }

    #[test]
    fn a_picture_comes_small_and_large_without_the_key() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        let one = db
            .grids(&fan_key(), There::Game(5), Form::Upright, 0)
            .unwrap()
            .unwrap()
            .grids
            .remove(0);
        net.heard();
        let name = format!("{:032x}", 1);
        for (size, path, most) in [
            (Size::Small, format!("/thumb/{name}.jpg"), 5 << 20),
            (Size::Large, format!("/grid/{name}.png"), 20 << 20),
        ] {
            let bytes = db.picture(&one, size).unwrap();
            assert!(sul_launcher::pictures::is_picture(&bytes));
            let heard = net.heard().remove(0);
            assert_eq!(heard.to, Place::SteamGridDbPictures);
            assert_eq!((heard.path, heard.most), (path, most));
            assert!(heard.headers.is_empty());
        }
        let place = Place::SteamGridDbPictures;
        for (said, trouble) in [
            (answer(200, "{\"success\":false}"), Trouble::Nonsense(place)),
            (answer(404, ""), Trouble::Unusual { place, status: 404 }),
            (answer(503, ""), Trouble::Busy(place)),
        ] {
            net.answers(Ok(said));
            assert_eq!(db.picture(&one, Size::Small), Err(trouble));
        }
    }

    #[test]
    fn what_goes_wrong_is_said_as_it_is() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        let place = Place::SteamGridDb;
        for (said, trouble) in [
            (
                Err(NoAnswer::NotReached(place)),
                Trouble::NoAnswer(NoAnswer::NotReached(place)),
            ),
            (Ok(answer(401, "")), Trouble::FanKeyRefused),
            (Ok(answer(403, "")), Trouble::FanKeyRefused),
            (Ok(answer(408, "")), Trouble::Busy(place)),
            (Ok(answer(429, "")), Trouble::Busy(place)),
            (Ok(answer(502, "")), Trouble::Busy(place)),
            (Ok(answer(400, "")), Trouble::Unusual { place, status: 400 }),
            (Ok(answer(200, "<html>")), Trouble::Nonsense(place)),
            (
                Ok(answer(200, "{\"success\":false}")),
                Trouble::Nonsense(place),
            ),
            (
                Ok(answer(200, "{\"success\":false,\"data\":[]}")),
                Trouble::Nonsense(place),
            ),
        ] {
            let what = format!("{said:?}");
            net.answers(said.clone());
            assert_eq!(db.named(&fan_key(), "Soup"), Err(trouble.clone()), "{what}");
            net.answers(said.clone());
            assert_eq!(db.check(&fan_key()), Err(trouble.clone()), "{what}");
            net.answers(said.clone());
            assert_eq!(db.game(&fan_key(), 5), Err(trouble.clone()), "{what}");
            net.answers(said);
            let grids = db.grids(&fan_key(), There::Game(5), Form::Upright, 0);
            assert_eq!(grids, Err(trouble), "{what}");
        }
        // Asked once each time: the owner is waiting, and can ask again.
        assert_eq!(net.heard().len(), 10 * 4);
        // It says so, too, when it finds nothing.
        net.answers(Ok(answer(404, "")));
        assert_eq!(db.named(&fan_key(), "Soup"), Ok(Vec::new()));
    }

    #[test]
    fn it_takes_no_endless_answer() {
        let net = net();
        let db = SteamGridDb::new(net.clone());
        db.named(&fan_key(), "Soup").unwrap();
        db.grids(&fan_key(), There::Game(5), Form::Upright, 0)
            .unwrap();
        let most: Vec<usize> = net.heard().iter().map(|heard| heard.most).collect();
        assert_eq!(most, [10 << 20; 2]);
    }
}
