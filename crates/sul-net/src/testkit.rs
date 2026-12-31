//! A made-up internet for the tests: Twitch's sign-in, an IGDB and a SteamGridDB with the games of the test, and what is written about
//! games on Steam. Tests only.
//!
//! Compiled for this crate's own tests and when the `test-support` feature is on (the tests of the app turn it on).

#[cfg(any(test, feature = "test-support"))]
pub use kit::*;

#[cfg(any(test, feature = "test-support"))]
mod kit {
    use std::collections::{BTreeMap, VecDeque};
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    use serde_json::{Map, Value, json};

    use crate::ask::{Answer, How, Internet, NoAnswer, Question};
    use crate::key::{FanKey, Key};
    use crate::place::Place;
    use crate::vault::{Locked, Vault};

    pub const ID: &str = "abcdefghij0123456789abcdefghij";
    pub const PROOF: &str = "zyxwvutsrq9876543210zyxwvutsrq";

    pub fn key() -> Key {
        Key::new(ID, PROOF).unwrap()
    }

    /// The only key that the made-up SteamGridDB takes.
    pub const FAN_KEY: &str = "0123456789abcdef0123456789abcdef";

    pub fn fan_key() -> FanKey {
        FanKey::new(FAN_KEY).unwrap()
    }

    /// A picture as SteamGridDB shows it.
    pub fn grid(id: u64, width: u32, height: u32) -> Value {
        json!({
            "id": id, "score": 3, "style": "alternate", "width": width, "height": height, "nsfw": false, "humor": false,
            "epilepsy": false, "notes": null, "mime": "image/png", "language": "en", "lock": false, "upvotes": 3, "downvotes": 0,
            "url": format!("https://cdn2.steamgriddb.com/grid/{id:032x}.png"),
            "thumb": format!("https://cdn2.steamgriddb.com/thumb/{id:032x}.jpg"),
            "author": { "name": "Someone", "steam64": "1", "avatar": "https://avatars.example.org/1.jpg" },
        })
    }

    /// One question that was asked.
    #[derive(Debug, Clone)]
    pub struct Heard {
        pub to: Place,
        /// With what more is said about it, as it goes over the line.
        pub path: String,
        pub headers: Vec<(String, String)>,
        pub text: String,
        /// The longest answer that is taken.
        pub most: usize,
    }

    type Watcher = Arc<dyn Fn(&Heard) + Send + Sync>;

    #[derive(Default)]
    pub struct MadeUp(Mutex<State>);

    #[derive(Default)]
    struct State {
        games: Vec<Value>,
        steam: Vec<(u32, u64)>,
        fan: Vec<Value>,
        /// What is written on Steam, by the number of the game there.
        posts: BTreeMap<u32, Vec<Value>>,
        /// Answers that come before the usual ones, for what can go wrong.
        first: VecDeque<Result<Answer, NoAnswer>>,
        heard: Vec<Heard>,
        watcher: Option<Watcher>,
        passes: usize,
        /// How many more questions it answers before the line is dead.
        lives: Option<usize>,
    }

    /// A safe place for both keys that forgets everything when the test ends.
    #[derive(Default)]
    pub struct MadeUpVault {
        key: Mutex<Option<Key>>,
        fan_key: Mutex<Option<FanKey>>,
        /// What it says instead of doing anything.
        pub locked: Mutex<Option<Locked>>,
    }

    impl MadeUpVault {
        pub fn with_key() -> Self {
            Self {
                key: Mutex::new(Some(key())),
                ..Self::default()
            }
        }

        pub fn with_fan_key(self) -> Self {
            Self {
                fan_key: Mutex::new(Some(fan_key())),
                ..self
            }
        }

        fn open<'a, K>(
            &self,
            place: &'a Mutex<Option<K>>,
        ) -> Result<MutexGuard<'a, Option<K>>, Locked> {
            match *self.locked.lock().unwrap() {
                Some(locked) => Err(locked),
                None => Ok(place.lock().unwrap()),
            }
        }
    }

    macro_rules! keeps {
        ($kind:ty, $place:ident) => {
            impl Vault<$kind> for Arc<MadeUpVault> {
                fn read(&self) -> Result<Option<$kind>, Locked> {
                    Ok(self.open(&self.$place)?.clone())
                }

                fn write(&self, key: &$kind) -> Result<(), Locked> {
                    *self.open(&self.$place)? = Some(key.clone());
                    Ok(())
                }

                fn remove(&self) -> Result<(), Locked> {
                    *self.open(&self.$place)? = None;
                    Ok(())
                }
            }
        };
    }
    keeps!(Key, key);
    keeps!(FanKey, fan_key);

    pub fn answer(status: u16, body: impl AsRef<[u8]>) -> Answer {
        Answer {
            status,
            body: body.as_ref().to_vec(),
        }
    }

    impl MadeUp {
        /// `games` as IGDB would show them with everything that belongs to them.
        pub fn new(games: impl IntoIterator<Item = Value>) -> Self {
            let made_up = Self::default();
            made_up.has(games);
            made_up
        }

        /// From now on it has these games.
        pub fn has(&self, games: impl IntoIterator<Item = Value>) {
            self.with(|state| state.games = games.into_iter().collect());
        }

        /// Which of its games have which number in Steam's shop.
        pub fn in_steam(self, steam: &[(u32, u64)]) -> Self {
            self.with(|state| state.steam = steam.to_vec());
            self
        }

        /// From now on SteamGridDB has these games: as it shows them, and with `steam`, the number that a game has in Steam's shop, and
        /// `grids`, its pictures.
        pub fn has_fan_art(&self, games: impl IntoIterator<Item = Value>) {
            self.with(|state| state.fan = games.into_iter().collect());
        }

        /// What stands on Steam about the game with this number, the newest first.
        pub fn with_posts(self, app: u32, posts: Vec<Value>) -> Self {
            self.with(|state| state.posts.insert(app, posts));
            self
        }

        fn with<T>(&self, work: impl FnOnce(&mut State) -> T) -> T {
            work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
        }

        /// The next question gets this answer, whatever it is.
        pub fn answers(&self, answer: Result<Answer, NoAnswer>) {
            self.with(|state| state.first.push_back(answer));
        }

        /// After this many more questions this PC is offline.
        pub fn dies_after(&self, questions: usize) {
            self.with(|state| state.lives = Some(questions));
        }

        /// `look` sees every question before it is answered. It can do whatever the owner could do at that moment.
        pub fn watched(&self, look: impl Fn(&Heard) + Send + Sync + 'static) {
            self.with(|state| state.watcher = Some(Arc::new(look)));
        }

        /// What it was asked since the last time this was looked at.
        pub fn heard(&self) -> Vec<Heard> {
            self.with(|state| std::mem::take(&mut state.heard))
        }
    }

    impl Internet for MadeUp {
        fn ask(&self, question: &Question<'_>) -> Result<Answer, NoAnswer> {
            assert!(question.is_proper(), "{}", question.address());
            let text = match question.how {
                How::Get => "",
                How::Post(text) => text,
            };
            let headers: Vec<(String, String)> = question
                .headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            let heard = Heard {
                to: question.to,
                path: question.address(),
                headers: headers.clone(),
                text: text.to_owned(),
                most: question.most,
            };
            if let Some(look) = self.with(|state| state.watcher.clone()) {
                look(&heard);
            }
            self.with(|state| {
                state.heard.push(heard);
                if let Some(lives) = &mut state.lives {
                    let Some(left) = lives.checked_sub(1) else {
                        return Err(NoAnswer::NotReached(question.to));
                    };
                    *lives = left;
                }
                if let Some(first) = state.first.pop_front() {
                    return first;
                }
                let said = match question.to {
                    Place::TwitchSignIn => state.sign_in(question.path, text),
                    Place::Igdb => state.igdb(question.path, &headers, text),
                    Place::SteamGridDb => state.steamgriddb(question, &headers),
                    Place::IgdbPictures | Place::SteamGridDbPictures => answer(
                        200,
                        [b"\xFF\xD8\xFF\xE0", question.path.as_bytes()].concat(),
                    ),
                    Place::SteamNews => state.news(question.path, question.query),
                };
                if said.body.len() > question.most {
                    return Err(NoAnswer::TooMuch(question.to));
                }
                Ok(said)
            })
        }
    }

    impl State {
        fn sign_in(&mut self, path: &str, text: &str) -> Answer {
            let right =
                format!("client_id={ID}&client_secret={PROOF}&grant_type=client_credentials");
            if path != "/oauth2/token" || text != right {
                return answer(
                    403,
                    json!({ "status": 403, "message": "invalid client secret" }).to_string(),
                );
            }
            self.passes += 1;
            let pass = json!({ "access_token": format!("pass{}", self.passes), "expires_in": 5_000_000, "token_type": "bearer" });
            answer(200, pass.to_string())
        }

        fn news(&self, path: &str, query: &[(&str, &str)]) -> Answer {
            if path != "/ISteamNews/GetNewsForApp/v2/" {
                return answer(404, "<html>Not Found</html>");
            }
            let asked = |name: &str| {
                query
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, value)| *value)
            };
            let number = |name: &str| asked(name).map(|value| value.parse::<u64>().unwrap());
            // With another length Steam cuts the texts off and leaves their marks out.
            assert_eq!(number("maxlength"), Some(0));
            let app = u32::try_from(number("appid").unwrap()).unwrap();
            let Some(posts) = self.posts.get(&app) else {
                return answer(403, "{}");
            };
            let until = number("enddate").unwrap_or(u64::MAX);
            let feeds: Vec<&str> = asked("feeds").unwrap().split(',').collect();
            let wanted = |post: &&Value| {
                post["date"].as_u64().unwrap() <= until
                    && feeds.contains(&post["feedname"].as_str().unwrap())
            };
            let there: Vec<&Value> = posts.iter().filter(wanted).collect();
            let some = &there[..there.len().min(number("count").unwrap() as usize)];
            let news = json!({ "appid": app, "newsitems": some, "count": there.len() });
            answer(200, json!({ "appnews": news }).to_string())
        }

        fn igdb(&self, path: &str, headers: &[(String, String)], text: &str) -> Answer {
            let pass = format!("Bearer pass{}", self.passes);
            let right = [("Client-ID", ID), ("Authorization", &pass)];
            if !right
                .iter()
                .all(|(name, value)| headers.iter().any(|(n, v)| n == name && v == value))
            {
                return answer(401, "{\"message\":\"Authorization Failure\"}");
            }
            let parts: Vec<&str> = text.split(';').map(str::trim).collect();
            let part = |word: &str| parts.iter().find_map(|part| part.strip_prefix(word));
            let fields: Vec<&str> = part("fields ").unwrap().split(", ").collect();
            let between = |text: &str, from: char, to: char| {
                let start = text.find(from).unwrap() + 1;
                text[start..start + text[start..].find(to).unwrap()].to_owned()
            };
            let limit: usize = part("limit ").unwrap().parse().unwrap();
            let rows: Vec<Value> = match (path, part("search "), part("where ")) {
                ("/v4/external_games", None, Some(filter)) if filter.contains("& game = ") => {
                    let (source, game) = filter.split_once(" & game = ").unwrap();
                    assert_eq!(source, "external_game_source = 1");
                    assert_eq!(part("sort "), Some("id asc"));
                    let mut rows: Vec<Value> = self
                        .steam
                        .iter()
                        .filter(|(_, id)| *id == game.parse::<u64>().unwrap())
                        .map(|(app, id)| json!({ "id": app + 7, "uid": app.to_string(), "game": id }))
                        .collect();
                    rows.sort_by_key(|row| row["id"].as_u64());
                    rows
                }
                ("/v4/external_games", None, Some(filter)) => {
                    assert!(filter.starts_with("external_game_source = 1 & uid = ("));
                    let uids = between(filter, '(', ')');
                    self.steam
                        .iter()
                        .filter(|(app, _)| uids.split(',').any(|uid| uid == format!("\"{app}\"")))
                        .map(|(app, game)| json!({ "id": app + 7, "uid": app.to_string(), "game": game }))
                        .collect()
                }
                ("/v4/games", Some(search), None) => {
                    let search = between(search, '"', '"').to_lowercase();
                    let has = |game: &Value| {
                        let mut names = vec![&game["name"]];
                        names.extend(
                            game["alternative_names"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .map(|other| &other["name"]),
                        );
                        names.iter().any(|name| {
                            let name = name.as_str().unwrap_or_default().to_lowercase();
                            search.split_whitespace().all(|word| name.contains(word))
                        })
                    };
                    self.games
                        .iter()
                        .filter(|game| has(game))
                        .cloned()
                        .collect()
                }
                ("/v4/games", None, Some(filter)) => {
                    let ids = between(filter, '(', ')');
                    self.games
                        .iter()
                        .filter(|game| {
                            ids.split(',')
                                .any(|id| game["id"].as_u64() == id.parse().ok())
                        })
                        .cloned()
                        .collect()
                }
                _ => return answer(400, "[{\"title\":\"Syntax Error\",\"status\":400}]"),
            };
            let rows: Vec<Value> = rows
                .iter()
                .take(limit)
                .map(|row| only(row, &fields))
                .collect();
            answer(200, Value::from(rows).to_string())
        }
    }

    /// What SteamGridDB says when it does not help.
    fn no(status: u16, why: &str) -> Answer {
        answer(
            status,
            json!({ "success": false, "errors": [why] }).to_string(),
        )
    }

    impl State {
        fn steamgriddb(&self, question: &Question<'_>, headers: &[(String, String)]) -> Answer {
            let right = ("Authorization".to_owned(), format!("Bearer {FAN_KEY}"));
            match headers {
                [] => return no(401, "Authentication Required"),
                [one] if *one == right => {}
                _ => return no(401, "Invalid API key"),
            }
            let parts: Vec<&str> = question.path.split('/').collect();
            let game = |name: &str, number: &str| {
                let mut games = self.fan.iter();
                games.find(|game| game[name].as_u64().is_some_and(|n| n.to_string() == number))
            };
            let about = |game: &Value| {
                let mut about = game.clone();
                about["steam"].take();
                about["grids"].take();
                about
            };
            match parts[..] {
                ["", "api", "v2", "search", "autocomplete", name] => {
                    let name = spelled_out(name).to_lowercase();
                    let has = |game: &&Value| {
                        let of_game = game["name"].as_str().unwrap().to_lowercase();
                        name.split_whitespace().all(|word| of_game.contains(word))
                    };
                    let found: Vec<Value> = self.fan.iter().filter(has).map(about).collect();
                    answer(200, json!({ "success": true, "data": found }).to_string())
                }
                ["", "api", "v2", "games", "id", id] => match game("id", id) {
                    None => no(404, "Game not found"),
                    Some(game) => answer(
                        200,
                        json!({ "success": true, "data": about(game) }).to_string(),
                    ),
                },
                ["", "api", "v2", "grids", by @ ("steam" | "game"), number] => {
                    match game(if by == "game" { "id" } else { by }, number) {
                        None => no(404, "Game not found"),
                        Some(game) => grids(game, question.query),
                    }
                }
                _ => no(404, "Not found"),
            }
        }
    }

    /// The pictures of a game, one page of them.
    fn grids(game: &Value, query: &[(&str, &str)]) -> Answer {
        let query: BTreeMap<&str, &str> = query.iter().copied().collect();
        let number = |name, usual| query.get(name).map_or(usual, |n| n.parse().unwrap());
        let (page, limit): (usize, usize) = (number("page", 0), number("limit", 50));
        assert!(limit <= 50);
        // Without another word SteamGridDB shows none that are marked.
        let marked = |name: &str, one: &Value| {
            assert!(matches!(query.get(name), None | Some(&"false")));
            one[name] == json!(true)
        };
        let fits = |one: &&Value| {
            let size = format!("{}x{}", one["width"], one["height"]);
            let sizes = query.get("dimensions");
            sizes.is_none_or(|sizes| sizes.split(',').any(|one| one == size))
                && !marked("nsfw", one)
                && !marked("humor", one)
        };
        let all: Vec<&Value> = game["grids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(fits)
            .collect();
        let shown: Vec<&&Value> = all.iter().skip(page * limit).take(limit).collect();
        let page = json!({ "success": true, "page": page, "total": all.len(), "limit": limit, "data": shown });
        answer(200, page.to_string())
    }

    /// A text without its signs like `%20`.
    fn spelled_out(text: &str) -> String {
        let mut parts = text.split('%');
        let mut bytes = parts.next().unwrap().as_bytes().to_vec();
        for part in parts {
            bytes.push(u8::from_str_radix(&part[..2], 16).unwrap());
            bytes.extend(part[2..].bytes());
        }
        String::from_utf8(bytes).unwrap()
    }

    /// A row with nothing but what was asked for, as IGDB gives it. What was not asked for with its parts is only a number.
    fn only(row: &Value, fields: &[&str]) -> Value {
        let mut asked: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for field in fields {
            let (head, rest) = field.split_once('.').unwrap_or((field, ""));
            let rests = asked.entry(head).or_default();
            if !rest.is_empty() {
                rests.push(rest);
            }
        }
        let part = |value: &Value, rests: &[&str]| match value {
            Value::Object(_) if rests.is_empty() => value["id"].clone(),
            Value::Object(_) => only(value, rests),
            value => value.clone(),
        };
        let mut out = Map::new();
        out.insert("id".to_owned(), row["id"].clone());
        for (head, rests) in asked {
            match row.get(head) {
                None => {}
                Some(Value::Array(many)) => {
                    let many = many.iter().map(|value| part(value, &rests)).collect();
                    out.insert(head.to_owned(), Value::Array(many));
                }
                Some(value) => {
                    out.insert(head.to_owned(), part(value, &rests));
                }
            }
        }
        Value::Object(out)
    }
}
