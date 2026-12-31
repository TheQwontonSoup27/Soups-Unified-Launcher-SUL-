//! What IGDB says about a game. It is a free list of games on the internet that belongs to Twitch, and it wants a key from everyone who
//! asks: the owner makes one there, free of charge.
//!
//! What it takes and gives stands in its documentation (`LINKS.md`): a question is a text of its own kind, four of them a second are
//! allowed, and what it does not know about a game it leaves out.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sul_launcher::pictures::is_picture;
use zeroize::Zeroizing;

use crate::ask::{Answer, How, Internet, NoAnswer, Question};
use crate::key::{Hidden, Key};
use crate::place::Place;

/// The time between two questions.
const PACE: Duration = Duration::from_millis(260);
/// How often SUL asks a place that is busy before it gives up. It waits longer each time.
const TRIES: u32 = 4;
/// How many games one question names. IGDB gives at most 500 rows, and one number of Steam can have several games there.
const STEAM_AT_ONCE: usize = 200;
const PAGES_AT_ONCE: usize = 100;
/// The longest answers. IGDB itself stops at 10 MB.
const MOST: usize = 10 * 1024 * 1024;
const MOST_OF_A_PICTURE: usize = 5 * 1024 * 1024;
/// IGDB's number for games on a PC with Windows.
const PC: u64 = 6;
/// IGDB's number for the theme that all erotic games have.
const EROTIC: u64 = 42;

/// Everything SUL shows of a game on IGDB. What IGDB does not say is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlinePage {
    pub id: u64,
    pub name: String,
    /// A game of its own, not an addition, a bundle or a new edition.
    pub main: bool,
    /// It is an erotic game.
    pub adult: bool,
    pub about: String,
    /// When it came out, in seconds since 1970.
    pub out: Option<i64>,
    /// What kind of game it is: IGDB's genres and themes, in the words of Steam's players.
    pub kinds: Vec<String>,
    /// Alone or together, in these words, too.
    pub modes: Vec<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub players: Players,
    /// IGDB's names for its pictures.
    pub cover: Option<String>,
    pub artworks: Vec<String>,
    pub screenshots: Vec<String>,
}

/// How many can play on a PC. A number is 0 when IGDB does not say it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Players {
    pub online: u32,
    pub online_coop: u32,
    /// At one PC, or in one house.
    pub offline: u32,
    pub offline_coop: u32,
    pub lan_coop: bool,
    pub split_screen: bool,
    /// The story can be played together.
    pub campaign_coop: bool,
    /// One can come and go while the others play.
    pub drop_in: bool,
}

/// A game that is offered for a name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hit {
    pub id: u64,
    pub name: String,
    pub other_names: Vec<String>,
    /// When it came out, in seconds since 1970.
    pub out: Option<i64>,
    pub main: bool,
    /// It is known to be for a PC.
    pub pc: bool,
    /// It is an erotic game.
    pub adult: bool,
    pub cover: Option<String>,
}

/// What a picture of a game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shows {
    Cover,
    Artwork,
    Screenshot,
}

/// How large a picture is to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// One of several, or beside a name.
    Small,
    /// For the library.
    Large,
}

/// What IGDB calls a picture of this size.
fn size_name(shows: Shows, size: Size) -> &'static str {
    match (shows, size) {
        // 180 by 256, and 528 by 748.
        (Shows::Cover, Size::Small) => "cover_small_2x",
        (Shows::Cover, Size::Large) => "cover_big_2x",
        // 569 by 320, and 1920 by 1080.
        (_, Size::Small) => "screenshot_med",
        (_, Size::Large) => "1080p",
    }
}

/// What went wrong, in words for the page. None of them repeats anything of the key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Trouble {
    #[error(transparent)]
    NoAnswer(#[from] NoAnswer),
    #[error(
        "Twitch does not accept this key. Copy the Client ID and the Client Secret once more, or make a new secret there"
    )]
    KeyRefused,
    #[error("SteamGridDB does not accept this key. Copy it once more, or make a new one there")]
    FanKeyRefused,
    #[error("{} has too much to do at the moment. Try again later", .0.host())]
    Busy(Place),
    #[error("{} did not do what SUL asked (it said {status})", place.host())]
    Unusual { place: Place, status: u16 },
    #[error("SUL does not understand what {} said", .0.host())]
    Nonsense(Place),
}

/// Asks IGDB, never faster than it allows. The key can be taken away also while it waits for an answer.
pub struct Igdb {
    net: Arc<dyn Internet>,
    wait: Box<dyn Fn(Duration) + Send + Sync>,
    talk: Mutex<Talk>,
    /// Held while a question signs in, so that others which come at the same time wait for that pass.
    signing_in: Mutex<()>,
}

#[derive(Default)]
struct Talk {
    /// From the last sign-in, with the key that it was for. It opens IGDB for about two months. SUL never writes it down.
    pass: Option<(Key, Hidden)>,
    /// How often the owner took the key away.
    signed_out: u64,
    /// When the next question may go to IGDB.
    next: Option<Instant>,
}

impl Igdb {
    pub fn new(net: Arc<dyn Internet>) -> Self {
        Self::with_wait(net, std::thread::sleep)
    }

    /// `wait` does the waiting.
    pub fn with_wait(
        net: Arc<dyn Internet>,
        wait: impl Fn(Duration) + Send + Sync + 'static,
    ) -> Self {
        Self {
            net,
            wait: Box::new(wait),
            talk: Mutex::default(),
            signing_in: Mutex::default(),
        }
    }

    /// Whether Twitch takes this key.
    pub fn sign_in(&self, key: &Key) -> Result<(), Trouble> {
        self.new_pass(key).map(drop)
    }

    /// Forget the pass, so that nothing is left of a key that was removed.
    pub fn sign_out(&self) {
        let mut talk = lock(&self.talk);
        talk.pass = None;
        talk.signed_out += 1;
    }

    /// The pass that is there for this key, or a new one.
    fn pass(&self, key: &Key) -> Result<Hidden, Trouble> {
        let _others_wait = lock(&self.signing_in);
        let kept = match &lock(&self.talk).pass {
            Some((of, pass)) if of == key => Some(pass.clone()),
            _ => None,
        };
        kept.map_or_else(|| self.new_pass(key), Ok)
    }

    /// Forget a pass that IGDB refused. One that came meanwhile stays.
    fn forget(&self, refused: &Hidden) {
        let mut talk = lock(&self.talk);
        if matches!(&talk.pass, Some((_, pass)) if pass == refused) {
            talk.pass = None;
        }
    }

    fn new_pass(&self, key: &Key) -> Result<Hidden, Trouble> {
        let place = Place::TwitchSignIn;
        let signed_out = lock(&self.talk).signed_out;
        let text = Zeroizing::new(format!(
            "client_id={}&client_secret={}&grant_type=client_credentials",
            key.id(),
            key.proof().expose()
        ));
        let said = self.net.ask(&Question {
            to: place,
            path: "/oauth2/token",
            query: &[],
            how: How::Post(&text),
            headers: &[("Content-Type", "application/x-www-form-urlencoded")],
            most: 100_000,
        })?;
        match said.status {
            200 => {}
            400 | 401 | 403 => return Err(Trouble::KeyRefused),
            429 | 500.. => return Err(Trouble::Busy(place)),
            status => return Err(Trouble::Unusual { place, status }),
        }
        #[derive(Deserialize)]
        struct Signed {
            #[serde(rename = "access_token")]
            pass: String,
        }
        let signed: Signed =
            serde_json::from_slice(&said.body).map_err(|_| Trouble::Nonsense(place))?;
        let pass = Hidden::new(signed.pass);
        let mut talk = lock(&self.talk);
        // Otherwise the key was taken away meanwhile.
        if talk.signed_out == signed_out {
            talk.pass = Some((key.clone(), pass.clone()));
        }
        Ok(pass)
    }

    /// The rows that IGDB gives for a question.
    fn rows(&self, key: &Key, path: &str, text: &str) -> Result<Vec<Value>, Trouble> {
        let place = Place::Igdb;
        let mut renewed = false;
        let mut tries = 0;
        loop {
            let pass = self.pass(key)?;
            let said = self.once(key, &pass, path, text)?;
            match said.status {
                200 => {
                    return serde_json::from_slice(&said.body)
                        .map_err(|_| Trouble::Nonsense(place));
                }
                // The pass ran out, or was taken back.
                401 if !renewed => {
                    renewed = true;
                    self.forget(&pass);
                }
                401 => return Err(Trouble::KeyRefused),
                408 | 429 | 500.. => {
                    tries += 1;
                    if tries == TRIES {
                        return Err(Trouble::Busy(place));
                    }
                    (self.wait)(Duration::from_secs(1 << (tries - 1)));
                }
                status => return Err(Trouble::Unusual { place, status }),
            }
        }
    }

    fn once(&self, key: &Key, pass: &Hidden, path: &str, text: &str) -> Result<Answer, Trouble> {
        let says = Zeroizing::new(format!("Bearer {}", pass.expose()));
        self.wait_for_turn();
        Ok(self.net.ask(&Question {
            to: Place::Igdb,
            path,
            query: &[],
            how: How::Post(text),
            headers: &[("Client-ID", key.id()), ("Authorization", &says)],
            most: MOST,
        })?)
    }

    fn wait_for_turn(&self) {
        let now = Instant::now();
        let turn = {
            let mut talk = lock(&self.talk);
            let turn = talk.next.map_or(now, |next| next.max(now));
            talk.next = Some(turn + PACE);
            turn
        };
        if turn > now {
            (self.wait)(turn - now);
        }
    }

    /// Which games on IGDB belong to these numbers in Steam's shop. A number can have none, or more than one.
    pub fn of_steam(&self, key: &Key, apps: &[u32]) -> Result<Vec<(u32, u64)>, Trouble> {
        #[derive(Deserialize)]
        struct Row {
            uid: String,
            game: u64,
        }
        let mut found = Vec::new();
        for apps in apps.chunks(STEAM_AT_ONCE) {
            let uids: Vec<String> = apps.iter().map(|app| format!("\"{app}\"")).collect();
            let text = format!(
                "fields uid, game; where external_game_source = 1 & uid = ({}) & game != null; limit 500;",
                uids.join(",")
            );
            let rows = each::<Row>(self.rows(key, "/v4/external_games", &text)?);
            found.extend(rows.filter_map(|row| Some((row.uid.parse().ok()?, row.game))));
        }
        Ok(found)
    }

    /// The numbers that this game on IGDB has in Steam's shop. Mostly it is one. More are for other editions, and SUL takes the three that
    /// IGDB knew first.
    pub fn in_steam(&self, key: &Key, game: u64) -> Result<Vec<u32>, Trouble> {
        #[derive(Deserialize)]
        struct Row {
            uid: String,
        }
        let text = format!(
            "fields uid; where external_game_source = 1 & game = {game}; sort id asc; limit 3;"
        );
        let rows = each::<Row>(self.rows(key, "/v4/external_games", &text)?);
        Ok(rows.filter_map(|row| row.uid.parse().ok()).collect())
    }

    /// The games whose names have the words of `name`, the best first.
    pub fn named(&self, key: &Key, name: &str) -> Result<Vec<Hit>, Trouble> {
        // What could end the name and begin something else is left out. IGDB looks for words, so it finds the game all the same.
        let name = name.replace(|c: char| c.is_control() || "\"\\;".contains(c), " ");
        let words: Vec<&str> = name.split_whitespace().take(20).collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let text = format!(
            "search \"{}\"; fields name, alternative_names.name, first_release_date, game_type.type, platforms, themes.name, cover.image_id; limit 50;",
            words.join(" ")
        );
        let hit = |row: Row| Hit {
            main: row.is_main(),
            pc: row.platforms.contains(&PC),
            adult: row.is_erotic(),
            out: row.first_release_date,
            other_names: names(row.alternative_names),
            cover: row.cover.and_then(Picture::id),
            name: short(row.name, 200),
            id: row.id,
        };
        Ok(each(self.rows(key, "/v4/games", &text)?).map(hit).collect())
    }

    /// Everything SUL shows of these games.
    pub fn pages(&self, key: &Key, ids: &[u64]) -> Result<Vec<OnlinePage>, Trouble> {
        let mut pages = Vec::new();
        for ids in ids.chunks(PAGES_AT_ONCE) {
            let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
            let text = format!("{PAGE_FIELDS} where id = ({}); limit 500;", ids.join(","));
            pages.extend(each(self.rows(key, "/v4/games", &text)?).map(Row::into_page));
        }
        Ok(pages)
    }

    /// One picture. IGDB gives it to everyone, without a key.
    pub fn picture(&self, id: &str, shows: Shows, size: Size) -> Result<Vec<u8>, Trouble> {
        let place = Place::IgdbPictures;
        if !is_a_name(id) {
            return Err(Trouble::Nonsense(place));
        }
        let size = size_name(shows, size);
        let said = self.net.ask(&Question {
            to: place,
            path: &format!("/igdb/image/upload/t_{size}/{id}.jpg"),
            query: &[],
            how: How::Get,
            headers: &[],
            most: MOST_OF_A_PICTURE,
        })?;
        match said.status {
            200 if is_picture(&said.body) => Ok(said.body),
            200 => Err(Trouble::Nonsense(place)),
            status => Err(Trouble::Unusual { place, status }),
        }
    }
}

/// What [`Row::into_page`] reads.
const PAGE_FIELDS: &str = "fields name, summary, first_release_date, game_type.type, genres.name, themes.name, game_modes.name, \
    involved_companies.company.name, involved_companies.developer, involved_companies.publisher, \
    multiplayer_modes.platform, multiplayer_modes.onlinemax, multiplayer_modes.onlinecoopmax, multiplayer_modes.offlinemax, \
    multiplayer_modes.offlinecoopmax, multiplayer_modes.lancoop, multiplayer_modes.splitscreen, multiplayer_modes.campaigncoop, \
    multiplayer_modes.dropin, cover.image_id, artworks.image_id, screenshots.image_id;";

/// What IGDB calls otherwise than Steam's players do. In their words, what both say is one category for the owner.
const WORDS: &[(&str, &str)] = &[
    ("4X (explore, expand, exploit, and exterminate)", "4X"),
    ("Card & Board Game", "Board Game"),
    ("Co-operative", "Co-op"),
    ("Educational", "Education"),
    ("Hack and slash/Beat 'em up", "Hack and Slash"),
    ("Kids", "Family Friendly"),
    (
        "Massively Multiplayer Online (MMO)",
        "Massively Multiplayer",
    ),
    ("Open world", "Open World"),
    ("Platform", "Platformer"),
    ("Point-and-click", "Point & Click"),
    ("Quiz/Trivia", "Trivia"),
    ("Real Time Strategy (RTS)", "RTS"),
    ("Role-playing (RPG)", "RPG"),
    ("Science fiction", "Sci-fi"),
    ("Simulator", "Simulation"),
    ("Single player", "Singleplayer"),
    ("Split screen", "Split Screen"),
    ("Sport", "Sports"),
    ("Turn-based strategy (TBS)", "Turn-Based Strategy"),
    ("Warfare", "War"),
];

/// A game as IGDB gives it. It leaves out what it does not know.
#[derive(Deserialize)]
struct Row {
    id: u64,
    name: String,
    #[serde(default)]
    alternative_names: Vec<Named>,
    #[serde(default)]
    summary: String,
    first_release_date: Option<i64>,
    game_type: Option<Type>,
    #[serde(default)]
    platforms: Vec<u64>,
    #[serde(default)]
    genres: Vec<Named>,
    #[serde(default)]
    themes: Vec<Named>,
    #[serde(default)]
    game_modes: Vec<Named>,
    #[serde(default)]
    involved_companies: Vec<Involved>,
    #[serde(default)]
    multiplayer_modes: Vec<Multiplayer>,
    cover: Option<Picture>,
    #[serde(default)]
    artworks: Vec<Picture>,
    #[serde(default)]
    screenshots: Vec<Picture>,
}

#[derive(Deserialize)]
struct Named {
    #[serde(default)]
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct Type {
    r#type: String,
}

#[derive(Deserialize)]
struct Involved {
    company: Named,
    #[serde(default)]
    developer: bool,
    #[serde(default)]
    publisher: bool,
}

/// How many can play a game on one kind of device, or on all of them when it names none.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Multiplayer {
    platform: u64,
    onlinemax: u32,
    onlinecoopmax: u32,
    offlinemax: u32,
    offlinecoopmax: u32,
    lancoop: bool,
    splitscreen: bool,
    campaigncoop: bool,
    dropin: bool,
}

#[derive(Deserialize)]
struct Picture {
    image_id: String,
}

impl Row {
    fn is_main(&self) -> bool {
        self.game_type
            .as_ref()
            .is_some_and(|t| t.r#type == "Main Game")
    }

    fn is_erotic(&self) -> bool {
        self.themes.iter().any(|theme| theme.id == EROTIC)
    }

    fn into_page(self) -> OnlinePage {
        let (main, adult) = (self.is_main(), self.is_erotic());
        let (mut developers, mut publishers) = (Vec::new(), Vec::new());
        for Involved {
            company,
            developer,
            publisher,
        } in self.involved_companies
        {
            let name = short(company.name, 100);
            if developer {
                developers.push(name.clone());
            }
            if publisher {
                publishers.push(name);
            }
        }
        OnlinePage {
            main,
            adult,
            id: self.id,
            name: short(self.name, 200),
            about: short(self.summary, 5_000),
            out: self.first_release_date,
            kinds: words(self.genres.into_iter().chain(self.themes)),
            modes: words(self.game_modes),
            developers: few(developers),
            publishers: few(publishers),
            players: players(&self.multiplayer_modes),
            cover: self.cover.and_then(Picture::id),
            artworks: few(self.artworks.into_iter().filter_map(Picture::id)),
            screenshots: few(self.screenshots.into_iter().filter_map(Picture::id)),
        }
    }
}

impl Picture {
    fn id(self) -> Option<String> {
        is_a_name(&self.image_id).then_some(self.image_id)
    }
}

/// Whether this can be IGDB's name for a picture. It becomes a part of an address.
fn is_a_name(id: &str) -> bool {
    let letters = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    (1..=64).contains(&id.len()) && id.bytes().all(letters)
}

/// The most that is said for a PC. IGDB can have a row for each kind of device, and one for all of them.
fn players(rows: &[Multiplayer]) -> Players {
    let mut most = Players::default();
    for row in rows.iter().filter(|row| [0, PC].contains(&row.platform)) {
        most.online = most.online.max(row.onlinemax);
        most.online_coop = most.online_coop.max(row.onlinecoopmax);
        most.offline = most.offline.max(row.offlinemax);
        most.offline_coop = most.offline_coop.max(row.offlinecoopmax);
        most.lan_coop |= row.lancoop;
        most.split_screen |= row.splitscreen;
        most.campaign_coop |= row.campaigncoop;
        most.drop_in |= row.dropin;
    }
    most
}

/// Every row that can be read. One that is odd does not spoil the others.
pub(crate) fn each<T: DeserializeOwned>(rows: Vec<Value>) -> impl Iterator<Item = T> {
    rows.into_iter()
        .filter_map(|row| serde_json::from_value(row).ok())
}

fn names(named: impl IntoIterator<Item = Named>) -> Vec<String> {
    few(named.into_iter().map(|n| short(n.name, 100)))
}

fn words(named: impl IntoIterator<Item = Named>) -> Vec<String> {
    few(named.into_iter().map(|n| word(short(n.name, 100))))
}

fn word(name: String) -> String {
    match WORDS.iter().find(|(igdb, _)| *igdb == name) {
        Some((_, theirs)) => (*theirs).to_owned(),
        None => name,
    }
}

/// The first of them, each only once.
fn few(texts: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    texts
        .into_iter()
        .filter(|text| !text.is_empty() && seen.insert(text.clone()))
        .take(30)
        .collect()
}

/// A text from the internet, without what is around it, and no longer than `most` letters.
pub(crate) fn short(text: String, most: usize) -> String {
    text.trim().chars().take(most).collect()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::json;

    use super::*;
    use crate::testkit::{ID, MadeUp, PROOF, answer, key};

    /// An IGDB client that only writes down how long it would have waited.
    fn igdb(net: &Arc<MadeUp>) -> (Igdb, Arc<Mutex<Vec<Duration>>>) {
        let waits = Arc::new(Mutex::new(Vec::new()));
        let noted = waits.clone();
        let wait = move |time| noted.lock().unwrap().push(time);
        (Igdb::with_wait(net.clone(), wait), waits)
    }

    fn soup_quest() -> Value {
        json!({
            "id": 7, "name": "Soup Quest", "summary": "Cook.\n\nThen eat.", "first_release_date": 1_600_000_000,
            "game_type": { "id": 0, "type": "Main Game" },
            "alternative_names": [{ "id": 1, "name": "SQ" }], "platforms": [48, 6],
            "genres": [{ "id": 12, "name": "Role-playing (RPG)" }, { "id": 32, "name": "Indie" }],
            "themes": [{ "id": 27, "name": "Comedy" }],
            "game_modes": [{ "id": 1, "name": "Single player" }, { "id": 3, "name": "Co-operative" }],
            "involved_companies": [
                { "id": 1, "company": { "id": 5, "name": "Ladle" }, "developer": true, "publisher": true },
                { "id": 2, "company": { "id": 6, "name": "Spoon" }, "developer": false, "publisher": true },
                { "id": 3, "company": { "id": 8, "name": "Port" }, "developer": false, "publisher": false },
            ],
            "multiplayer_modes": [
                { "id": 1, "platform": 48, "onlinemax": 99, "splitscreen": true },
                { "id": 2, "platform": 6, "onlinecoopmax": 4, "offlinecoopmax": 0, "campaigncoop": true, "dropin": true },
                { "id": 3, "onlinemax": 8, "lancoop": true, "onlinecoopmax": 2 },
            ],
            "cover": { "id": 1, "image_id": "co1abc" },
            "artworks": [{ "id": 1, "image_id": "ar1" }, { "id": 2, "image_id": "../../secret" }],
            "screenshots": [{ "id": 1, "image_id": "sc1" }],
        })
    }

    #[test]
    fn it_signs_in_once_and_says_the_secret_only_there() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let (igdb, _) = igdb(&net);
        igdb.pages(&key(), &[7]).unwrap();
        igdb.pages(&key(), &[7]).unwrap();
        let heard = net.heard();
        let places: Vec<Place> = heard.iter().map(|h| h.to).collect();
        assert_eq!(places, [Place::TwitchSignIn, Place::Igdb, Place::Igdb]);
        let form = (
            "Content-Type".to_owned(),
            "application/x-www-form-urlencoded".to_owned(),
        );
        assert_eq!(heard[0].headers, [form]);
        for question in &heard[1..] {
            assert!(!format!("{question:?}").contains(PROOF));
            assert!(
                question
                    .headers
                    .contains(&("Client-ID".to_owned(), ID.to_owned()))
            );
        }
    }

    #[test]
    fn a_key_that_twitch_does_not_know_is_refused() {
        let other = Key::new(ID, "00000000001111111111").unwrap();
        for no in [
            None,
            Some(answer(
                400,
                "{\"status\":400,\"message\":\"invalid client\"}",
            )),
        ] {
            let net = Arc::new(MadeUp::default());
            if let Some(no) = no {
                net.answers(Ok(no));
            }
            let (igdb, _) = igdb(&net);
            let trouble = igdb.sign_in(&other).unwrap_err();
            assert_eq!(trouble, Trouble::KeyRefused);
            assert!(!format!("{trouble:?} {trouble}").contains("0000"));
        }
        let net = Arc::new(MadeUp::default());
        igdb(&net).0.sign_in(&key()).unwrap();
    }

    #[test]
    fn a_sign_in_that_goes_wrong_does_not_blame_the_key() {
        let place = Place::TwitchSignIn;
        for (said, trouble) in [
            (answer(429, ""), Trouble::Busy(place)),
            (answer(503, ""), Trouble::Busy(place)),
            (answer(404, ""), Trouble::Unusual { place, status: 404 }),
            (answer(200, "<html>"), Trouble::Nonsense(place)),
        ] {
            let net = Arc::new(MadeUp::default());
            net.answers(Ok(said));
            assert_eq!(igdb(&net).0.sign_in(&key()), Err(trouble));
        }
    }

    #[test]
    fn the_pass_of_one_key_is_not_used_for_another() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let (igdb, _) = igdb(&net);
        igdb.pages(&key(), &[7]).unwrap();
        net.heard();
        let other = Key::new("00000000001111111111", PROOF).unwrap();
        assert_eq!(igdb.pages(&other, &[7]), Err(Trouble::KeyRefused));
        let places: Vec<Place> = net.heard().iter().map(|h| h.to).collect();
        assert_eq!(places, [Place::TwitchSignIn]);
    }

    #[test]
    fn a_pass_that_ran_out_is_renewed_once() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let (igdb, _) = igdb(&net);
        igdb.pages(&key(), &[7]).unwrap();
        net.heard();
        net.answers(Ok(answer(401, "")));
        assert_eq!(igdb.pages(&key(), &[7]).unwrap().len(), 1);
        let places: Vec<Place> = net.heard().iter().map(|h| h.to).collect();
        assert_eq!(places, [Place::Igdb, Place::TwitchSignIn, Place::Igdb]);

        // Twitch gives a new pass, and IGDB does not take that one either.
        let pass = "{\"access_token\":\"x\",\"expires_in\":9}";
        for no in [answer(401, ""), answer(200, pass), answer(401, "")] {
            net.answers(Ok(no));
        }
        assert_eq!(igdb.pages(&key(), &[7]), Err(Trouble::KeyRefused));
    }

    /// How often Twitch was asked for a pass since the last time this was looked at.
    fn sign_ins(net: &MadeUp) -> usize {
        let to = net.heard().into_iter().map(|h| h.to);
        to.filter(|to| *to == Place::TwitchSignIn).count()
    }

    /// The same question from several threads, for the look-up and the owner can ask at the same time.
    fn at_once(igdb: &Igdb, questions: usize) {
        std::thread::scope(|threads| {
            for _ in 0..questions {
                threads.spawn(|| igdb.pages(&key(), &[7]).unwrap());
            }
        });
    }

    #[test]
    fn questions_that_come_together_sign_in_once() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let (igdb, _) = igdb(&net);
        // Every question is there before Twitch answers the first one.
        net.watched(|heard| {
            if heard.to == Place::TwitchSignIn {
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        at_once(&igdb, 3);
        assert_eq!(sign_ins(&net), 1);

        // The pass runs out while two questions are on their way.
        for _ in 0..2 {
            net.answers(Ok(answer(401, "")));
        }
        let (both, asked) = (Barrier::new(2), AtomicUsize::new(0));
        net.watched(move |heard| match heard.to {
            Place::Igdb if asked.fetch_add(1, Ordering::Relaxed) < 2 => {
                both.wait();
            }
            Place::TwitchSignIn => std::thread::sleep(Duration::from_millis(100)),
            _ => {}
        });
        at_once(&igdb, 2);
        assert_eq!(sign_ins(&net), 1);
    }

    #[test]
    fn a_pass_that_came_meanwhile_is_not_thrown_away() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let igdb = Arc::new(igdb(&net).0);
        igdb.sign_in(&key()).unwrap();
        let (owner, asked) = (igdb.clone(), AtomicUsize::new(0));
        net.watched(move |heard| {
            // The owner gives the key once more, and the pass that this question has is over with it.
            if heard.to == Place::Igdb && asked.fetch_add(1, Ordering::Relaxed) == 0 {
                owner.sign_in(&key()).unwrap();
            }
        });
        net.heard();
        assert_eq!(igdb.pages(&key(), &[7]).unwrap().len(), 1);
        assert_eq!(sign_ins(&net), 1);
    }

    #[test]
    fn it_never_asks_faster_than_igdb_allows() {
        assert!(PACE * 4 > Duration::from_secs(1));
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let last = Arc::new(Mutex::new(None));
        let noted = last.clone();
        net.watched(move |heard| {
            if heard.to == Place::Igdb {
                *lock(&noted) = Some(Instant::now());
            }
        });
        let igdb = Igdb::new(net.clone());
        // The look-up and the owner can ask at the same time.
        let time_for = |questions: u32| {
            let start = Instant::now();
            std::thread::scope(|threads| {
                for _ in 0..questions {
                    threads.spawn(|| igdb.named(&key(), "Soup").unwrap());
                }
            });
            lock(&last).unwrap() - start
        };
        assert!(time_for(3) >= PACE * 2);
        // A pause before does not allow more.
        std::thread::sleep(PACE * 2);
        assert!(time_for(2) >= PACE);
    }

    #[test]
    fn a_key_can_be_taken_away_while_an_answer_is_waited_for() {
        for place in [Place::TwitchSignIn, Place::Igdb] {
            let net = Arc::new(MadeUp::new([soup_quest()]));
            let igdb = Arc::new(igdb(&net).0);
            let (tell, told) = std::sync::mpsc::channel();
            let (told, owner) = (Mutex::new(told), igdb.clone());
            let waited = Arc::new(Mutex::new(false));
            let noted = waited.clone();
            net.watched(move |heard| {
                if heard.to == place {
                    let (owner, tell) = (owner.clone(), tell.clone());
                    std::thread::spawn(move || {
                        owner.sign_out();
                        tell.send(())
                    });
                    let in_time = lock(&told).recv_timeout(Duration::from_secs(2));
                    *lock(&noted) = in_time.is_err();
                }
            });
            igdb.pages(&key(), &[7]).unwrap();
            assert!(!*lock(&waited), "it had to wait for {place:?}");
            // Nothing is left of it.
            net.watched(|_| {});
            net.heard();
            igdb.pages(&key(), &[7]).unwrap();
            assert_eq!(net.heard()[0].to, Place::TwitchSignIn);
        }
    }

    #[test]
    fn when_igdb_is_busy_it_waits_and_asks_again() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let (igdb, waits) = igdb(&net);
        igdb.sign_in(&key()).unwrap();
        for status in [429, 503, 408] {
            net.answers(Ok(answer(status, "")));
        }
        assert_eq!(igdb.pages(&key(), &[7]).unwrap().len(), 1);
        assert!(waits.lock().unwrap().iter().sum::<Duration>() >= Duration::from_secs(7));

        for _ in 0..TRIES {
            net.answers(Ok(answer(429, "")));
        }
        assert_eq!(igdb.pages(&key(), &[7]), Err(Trouble::Busy(Place::Igdb)));
        assert_eq!(igdb.pages(&key(), &[7]).unwrap().len(), 1);
    }

    #[test]
    fn what_goes_wrong_is_said_as_it_is() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let (igdb, _) = igdb(&net);
        igdb.sign_in(&key()).unwrap();
        for (said, trouble) in [
            (
                Err(NoAnswer::NotReached(Place::Igdb)),
                Trouble::NoAnswer(NoAnswer::NotReached(Place::Igdb)),
            ),
            (
                Ok(answer(400, "[{\"title\":\"Syntax Error\"}]")),
                Trouble::Unusual {
                    place: Place::Igdb,
                    status: 400,
                },
            ),
            (Ok(answer(200, "<html>")), Trouble::Nonsense(Place::Igdb)),
            (Ok(answer(200, "{}")), Trouble::Nonsense(Place::Igdb)),
        ] {
            net.answers(said);
            assert_eq!(igdb.pages(&key(), &[7]), Err(trouble));
        }
    }

    #[test]
    fn games_are_found_by_their_numbers_in_steam() {
        let steam: Vec<(u32, u64)> = (1..=450).map(|n| (n, u64::from(n) + 1000)).collect();
        let net = Arc::new(MadeUp::default().in_steam(&steam));
        let (igdb, _) = igdb(&net);
        let apps: Vec<u32> = (1..=460).collect();
        assert_eq!(igdb.of_steam(&key(), &apps).unwrap(), steam);
        assert_eq!(net.heard().len(), 1 + 3);
        assert_eq!(igdb.of_steam(&key(), &[]).unwrap(), []);
        assert_eq!(net.heard().len(), 0);
        igdb.of_steam(&key(), &[5, 6]).unwrap();
        assert_eq!(
            net.heard()[0].text,
            "fields uid, game; where external_game_source = 1 & uid = (\"5\",\"6\") & game != null; limit 500;"
        );
    }

    #[test]
    fn a_game_can_have_some_numbers_in_steam() {
        let net =
            Arc::new(MadeUp::default().in_steam(&[(40, 7), (30, 7), (10, 7), (20, 8), (50, 7)]));
        let (igdb, _) = igdb(&net);
        assert_eq!(igdb.in_steam(&key(), 7).unwrap(), [10, 30, 40]);
        assert!(igdb.in_steam(&key(), 9).unwrap().is_empty());
        assert_eq!(
            net.heard()[1].text,
            "fields uid; where external_game_source = 1 & game = 7; sort id asc; limit 3;"
        );
    }

    #[test]
    fn it_takes_no_endless_answer() {
        let net = Arc::new(MadeUp::new([soup_quest()]));
        let (igdb, _) = igdb(&net);
        igdb.pages(&key(), &[7]).unwrap();
        igdb.picture("co1abc", Shows::Cover, Size::Large).unwrap();
        let most: Vec<usize> = net.heard().iter().map(|heard| heard.most).collect();
        assert_eq!(most, [100_000, 10 << 20, 5 << 20]);
    }

    #[test]
    fn games_are_found_by_name_and_no_name_can_ask_something_else() {
        let net = Arc::new(MadeUp::new([
            soup_quest(),
            json!({ "id": 8, "name": "Stew" }),
        ]));
        let (igdb, _) = igdb(&net);
        let hit = Hit {
            id: 7,
            name: "Soup Quest".into(),
            other_names: vec!["SQ".into()],
            out: Some(1_600_000_000),
            main: true,
            pc: true,
            adult: false,
            cover: Some("co1abc".into()),
        };
        assert_eq!(igdb.named(&key(), "soup quest").unwrap(), [hit]);
        let bare = &igdb.named(&key(), "stew").unwrap()[0];
        assert!(!bare.pc && !bare.main);
        net.heard();
        let searched = |name: &str| {
            igdb.named(&key(), name).unwrap();
            let text = net.heard().remove(0).text;
            text.split_once("; fields ").unwrap().0.to_owned()
        };
        assert_eq!(
            searched("a\"; where id = 8;\r\n\\ b\0\u{1b}"),
            "search \"a where id = 8 b\""
        );
        assert_eq!(
            searched(&"soup ".repeat(30)),
            format!("search \"{}\"", ["soup"; 20].join(" "))
        );
        // Nothing to look for.
        assert_eq!(igdb.named(&key(), " \"; ").unwrap(), []);
        assert_eq!(net.heard().len(), 0);
    }

    #[test]
    fn a_page_says_what_igdb_knows() {
        let bare = json!({ "id": 8, "name": "Stew", "game_type": { "id": 3, "type": "Bundle" } });
        let odd = json!({ "id": 9, "name": 5 });
        let net = Arc::new(MadeUp::new([soup_quest(), odd, bare]));
        let (igdb, _) = igdb(&net);
        let pages = igdb.pages(&key(), &[7, 8, 9]).unwrap();
        let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            pages,
            [
                OnlinePage {
                    id: 7,
                    name: "Soup Quest".into(),
                    main: true,
                    adult: false,
                    about: "Cook.\n\nThen eat.".into(),
                    out: Some(1_600_000_000),
                    kinds: words(&["RPG", "Indie", "Comedy"]),
                    modes: words(&["Singleplayer", "Co-op"]),
                    developers: words(&["Ladle"]),
                    publishers: words(&["Ladle", "Spoon"]),
                    players: Players {
                        online: 8,
                        online_coop: 4,
                        lan_coop: true,
                        campaign_coop: true,
                        drop_in: true,
                        ..Players::default()
                    },
                    cover: Some("co1abc".into()),
                    artworks: words(&["ar1"]),
                    screenshots: words(&["sc1"]),
                },
                OnlinePage {
                    id: 8,
                    name: "Stew".into(),
                    ..OnlinePage::default()
                },
            ]
        );
    }

    #[test]
    fn of_all_rows_that_are_for_a_pc_the_most_counts() {
        let small = json!({ "platform": 6, "onlinemax": 2, "onlinecoopmax": 3, "offlinemax": 4, "offlinecoopmax": 5 });
        let large = json!({
            "onlinemax": 12, "onlinecoopmax": 13, "offlinemax": 14, "offlinecoopmax": 15,
            "lancoop": true, "splitscreen": true, "campaigncoop": true, "dropin": true,
        });
        let of_a_console = json!({ "platform": 48, "offlinemax": 99 });
        let row = |value: &Value| serde_json::from_value::<Multiplayer>(value.clone()).unwrap();
        let most = Players {
            online: 12,
            online_coop: 13,
            offline: 14,
            offline_coop: 15,
            lan_coop: true,
            split_screen: true,
            campaign_coop: true,
            drop_in: true,
        };
        for rows in [
            [&small, &large, &of_a_console],
            [&of_a_console, &large, &small],
        ] {
            assert_eq!(players(&rows.map(row)), most);
        }
        assert_eq!(players(&[]), Players::default());
    }

    #[test]
    fn long_and_empty_texts_from_the_internet_are_cut() {
        let many: Vec<Value> = (0..40)
            .map(|n| json!({ "id": n, "name": format!("Kind {n}") }))
            .collect();
        let game = json!({
            "id": 7, "name": "x".repeat(300), "summary": format!(" {} ", "y".repeat(6_000)),
            "genres": [{ "id": 1, "name": " Cooking " }, { "id": 2, "name": "" }, { "id": 3, "name": "z".repeat(200) }],
            "game_modes": many,
        });
        let (igdb, _) = igdb(&Arc::new(MadeUp::new([game])));
        let page = igdb.pages(&key(), &[7]).unwrap().pop().unwrap();
        assert_eq!(page.name.len(), 200);
        assert_eq!(page.about, "y".repeat(5_000));
        assert_eq!(page.kinds, ["Cooking".to_owned(), "z".repeat(100)]);
        assert_eq!(page.modes.len(), 30);
        assert_eq!(
            igdb.named(&key(), &"x".repeat(300)).unwrap()[0].name.len(),
            200
        );
    }

    #[test]
    fn kinds_have_the_words_of_steams_players_so_that_they_are_one_category() {
        let named = |name: &str| json!({ "id": 1, "name": name });
        let game = json!({
            "id": 7, "name": "Soup",
            "genres": [named("Platform"), named("Puzzle"), named("Hack and slash/Beat 'em up")],
            "themes": [named("Science fiction"), named("Platform")],
            "game_modes": [named("Massively Multiplayer Online (MMO)"), named("Battle Royale")],
        });
        let (igdb, _) = igdb(&Arc::new(MadeUp::new([game])));
        let page = igdb.pages(&key(), &[7]).unwrap().pop().unwrap();
        assert_eq!(
            page.kinds,
            ["Platformer", "Puzzle", "Hack and Slash", "Sci-fi"]
        );
        assert_eq!(page.modes, ["Massively Multiplayer", "Battle Royale"]);
        // No word of Steam's players is itself translated.
        for (_, theirs) in WORDS {
            assert_eq!(word((*theirs).to_owned()), *theirs);
        }
    }

    #[test]
    fn a_game_for_adults_is_known_by_its_theme() {
        let games = [
            json!({ "id": 1, "name": "Grown Up", "themes": [{ "id": 1, "name": "Action" }, { "id": 42, "name": "Erotic" }] }),
            json!({ "id": 2, "name": "Soup", "themes": [{ "id": 1, "name": "Action" }], "genres": [{ "id": 42, "name": "Cooking" }] }),
        ];
        let (igdb, _) = igdb(&Arc::new(MadeUp::new(games)));
        let pages = igdb.pages(&key(), &[1, 2]).unwrap();
        assert_eq!(
            pages.iter().map(|p| p.adult).collect::<Vec<_>>(),
            [true, false]
        );
        for (name, adult) in [("grown", true), ("soup", false)] {
            assert_eq!(igdb.named(&key(), name).unwrap()[0].adult, adult, "{name}");
        }
    }

    #[test]
    fn many_games_are_asked_for_in_parts() {
        let ids: Vec<u64> = (1..=250).collect();
        let games = ids.iter().map(|id| json!({ "id": id, "name": "Soup" }));
        let net = Arc::new(MadeUp::new(games));
        let (igdb, _) = igdb(&net);
        assert_eq!(igdb.pages(&key(), &ids).unwrap().len(), 250);
        assert_eq!(net.heard().len(), 1 + 3);
    }

    #[test]
    fn a_picture_needs_no_key_and_has_to_be_one() {
        let net = Arc::new(MadeUp::default());
        let (igdb, _) = igdb(&net);
        let bytes = igdb.picture("co1abc", Shows::Cover, Size::Large).unwrap();
        assert!(bytes.starts_with(b"\xFF\xD8\xFF"));
        let heard = net.heard();
        assert_eq!(heard.len(), 1);
        assert_eq!(
            heard[0].path,
            "/igdb/image/upload/t_cover_big_2x/co1abc.jpg"
        );
        assert_eq!(heard[0].headers, []);
        igdb.picture("co1abc", Shows::Cover, Size::Small).unwrap();
        assert_eq!(
            net.heard()[0].path,
            "/igdb/image/upload/t_cover_small_2x/co1abc.jpg"
        );

        for id in ["", "../x", "a/b", "a b", "CO1", &"x".repeat(65)] {
            let said = igdb.picture(id, Shows::Cover, Size::Small);
            assert_eq!(said, Err(Trouble::Nonsense(Place::IgdbPictures)), "{id:?}");
        }
        assert_eq!(net.heard().len(), 0);
        net.answers(Ok(answer(200, "<html>")));
        let said = igdb.picture("co1abc", Shows::Cover, Size::Small);
        assert_eq!(said, Err(Trouble::Nonsense(Place::IgdbPictures)));
        net.answers(Ok(answer(404, "")));
        let said = igdb.picture("co1abc", Shows::Cover, Size::Small);
        assert_eq!(
            said,
            Err(Trouble::Unusual {
                place: Place::IgdbPictures,
                status: 404
            })
        );
    }
}
