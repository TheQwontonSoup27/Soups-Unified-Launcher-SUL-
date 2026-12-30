//! What Steam's store says about a game, from Steam's own files on this PC: what kind of game it is, what it can do, what it runs on
//! and what it is about. No key, no internet, and nothing is written.
//!
//! Most of it is in the lists that [`SteamApps`] reads, which say each kind of thing with a number. The names of Steam's tags are in
//! `appcache/localization.vdf`, in the language of the Steam client. The few sentences about a game are in the account's folder
//! `config/librarycache`, only for games whose page was opened in Steam.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::steam_apps::{SteamApps, word_of};
use super::steam_binary::{Bytes, Value, each};
use super::vdf;
use crate::fsys::{FileSystem, StdFs};

/// Where Steam keeps what its store says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamStore {
    apps: SteamApps,
    names: PathBuf,
    /// Of the account that is signed in, if that is known.
    pages: Option<PathBuf>,
}

/// What the store says about one game. What Steam does not say is left out: that is not the same as "no".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StorePage {
    /// A few sentences about it.
    pub about: Option<String>,
    /// The whole description, with Steam's marks in it, such as `[b]`.
    pub text: Option<String>,
    /// What kind of game it is, in the words of Steam's players, the best word first.
    pub tags: Vec<String>,
    /// Steam's numbers for what it can do. 38, for example, is co-op over the internet.
    pub features: BTreeSet<u32>,
    pub controller: Option<Controller>,
    /// Steam's words for them: `windows`, `macos` and `linux`.
    pub systems: Vec<String>,
    /// How it runs on Valve's own devices, where Valve has tried it.
    pub deck: Option<Rating>,
    pub machine: Option<Rating>,
    pub frame: Option<Rating>,
    /// Valve found out that it needs the internet also when one plays alone.
    pub needs_internet: bool,
    pub languages: Vec<Language>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    /// When it came out, in Unix seconds.
    pub out: Option<u32>,
    pub reviews: Option<Reviews>,
    /// What the critics gave it on Metacritic, of 100.
    pub critics: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Controller {
    Partial,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rating {
    Unsupported,
    Playable,
    Verified,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Language {
    /// Steam's word for it, such as `koreana`.
    pub name: String,
    /// It is spoken, not only written.
    pub voices: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Reviews {
    /// From 1, overwhelmingly negative, to 9, overwhelmingly positive.
    pub score: u32,
    /// How many of 100 players recommend it.
    pub percent: u32,
}

impl SteamStore {
    /// `steam` is the folder Steam is installed in.
    pub fn new(steam: &Path, account: Option<u32>) -> Self {
        let pages = |account: u32| {
            let own = steam.join("userdata").join(account.to_string());
            own.join("config").join("librarycache")
        };
        Self {
            apps: SteamApps::new(steam),
            names: steam.join("appcache").join("localization.vdf"),
            pages: account.map(pages),
        }
    }

    /// What the store says about a game. `None` for one that Steam's lists do not know.
    pub fn page(&self, app: u32) -> Option<StorePage> {
        let (page, tags) = self.apps.look([app], listed).remove(&app)?;
        let [about, text] = self.texts(app).unwrap_or_default();
        Some(StorePage {
            about,
            text,
            tags: named(&tags, &self.names()),
            ..page
        })
    }

    /// What kind of games these are, each with the best word first. Those that Steam's lists do not know are missing.
    pub fn tags(&self, apps: impl IntoIterator<Item = u32>) -> BTreeMap<u32, Vec<String>> {
        let names = self.names();
        let found = self.apps.look(apps, listed).into_iter();
        found
            .map(|(app, (_, tags))| (app, named(&tags, &names)))
            .collect()
    }

    /// The names of Steam's tags by their numbers.
    fn names(&self) -> BTreeMap<u32, String> {
        let text = StdFs.read_to_string(&self.names).ok();
        let document = text.and_then(|text| vdf::parse(&text));
        let languages = document.as_ref().and_then(|d| d.get("localization"));
        // There is one, the language of the Steam client.
        let mut languages = languages.map_or(&[][..], vdf::Value::entries).iter();
        let tags = languages.find_map(|(_, words)| words.get("store_tags"));
        let name = |(tag, name): &(String, vdf::Value)| {
            Some((tag.parse().ok()?, name.as_str()?.trim().to_owned()))
        };
        let tags = tags.map_or(&[][..], vdf::Value::entries).iter();
        tags.filter_map(name).collect()
    }

    /// The sentences on top of the game's page in Steam, and the whole description below them.
    fn texts(&self, app: u32) -> Option<[Option<String>; 2]> {
        let file = self.pages.as_ref()?.join(format!("{app}.json"));
        let parts: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        let texts = &parts.iter().find(|part| part[0] == "descriptions")?[1]["data"];
        let text = |name| {
            let text = plain(texts[name].as_str()?);
            (!text.is_empty()).then_some(text)
        };
        Some([text("strSnippet"), text("strFullDescription")])
    }
}

/// Steam gives a tag that is new a number before its files say what it is called. Such a one is left out.
fn named(tags: &[u32], names: &BTreeMap<u32, String>) -> Vec<String> {
    tags.iter()
        .filter_map(|tag| names.get(tag))
        .cloned()
        .collect()
}

/// In one line, and without the signs that stand for others on a web page.
fn plain(web: &str) -> String {
    let signs = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ];
    let text = signs
        .iter()
        .fold(web.to_owned(), |text, (web, sign)| text.replace(web, sign));
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the lists say about a game, and the numbers of its tags, the best one first.
fn listed(values: Bytes, words: &[&[u8]], _kind: u32) -> Option<(StorePage, Vec<u32>)> {
    let mut page = StorePage::default();
    let (mut score, mut percent) = (0, 0);
    let mut tags = BTreeMap::new();
    let mut makers: BTreeMap<u32, [String; 2]> = BTreeMap::new();
    let mut languages: Vec<(bool, Language)> = Vec::new();
    each(values, word_of(words), |blocks, key, value| {
        let [_, b"common", inside @ ..] = blocks else {
            return;
        };
        match (inside, key) {
            ([], b"oslist") => {
                let systems = value.text();
                let systems = systems.split(',').filter(|system| !system.is_empty());
                page.systems = systems.map(str::to_owned).collect();
            }
            ([], b"controller_support") => {
                page.controller = match value.text().as_str() {
                    "full" => Some(Controller::Full),
                    "partial" => Some(Controller::Partial),
                    _ => None,
                }
            }
            ([], b"review_score") => score = value.number(),
            ([], b"review_percentage") => percent = value.number(),
            ([], b"metacritic_score") => page.critics = some(value.number()),
            ([], b"original_release_date" | b"steam_release_date") => {
                let days = page.out.into_iter().chain(some(value.number()));
                page.out = days.min();
            }
            ([b"category"], _) if yes(value) => {
                let number = key.strip_prefix(b"category_").map(number);
                page.features.extend(number.and_then(some));
            }
            ([b"store_tags"], _) => _ = tags.insert(number(key), value.number()),
            ([b"associations", at], b"type") => {
                makers.entry(number(at)).or_default()[0] = value.text();
            }
            ([b"associations", at], b"name") => {
                makers.entry(number(at)).or_default()[1] = value.text();
            }
            ([b"supported_languages", name], _) => {
                let name = String::from_utf8_lossy(name);
                if languages.last().is_none_or(|(_, last)| last.name != name) {
                    let name = name.into_owned();
                    languages.push((
                        false,
                        Language {
                            name,
                            ..Language::default()
                        },
                    ));
                }
                let (there, language) = languages.last_mut().expect("it was just added");
                match key {
                    b"supported" => *there = yes(value),
                    b"full_audio" => language.voices = yes(value),
                    _ => {}
                }
            }
            ([b"steam_deck_compatibility"], b"category") => page.deck = rating(value),
            ([b"steam_deck_compatibility"], b"steam_machine_compatibility") => {
                page.machine = rating(value);
            }
            ([b"steam_frame_compatibility"], b"category") => page.frame = rating(value),
            (
                [b"steam_deck_compatibility", b"configuration"],
                b"requires_internet_for_singleplayer",
            ) => page.needs_internet = yes(value),
            _ => {}
        }
    })?;
    if page.controller.is_none() {
        let has = |feature| page.features.contains(&feature);
        page.controller = has(28)
            .then_some(Controller::Full)
            .or(has(18).then_some(Controller::Partial));
    }
    page.reviews = (1..=9)
        .contains(&score)
        .then_some(Reviews { score, percent });
    let names = |of: &str| {
        let these = makers
            .values()
            .filter(|[kind, name]| kind == of && !name.is_empty());
        these.map(|[_, name]| name.clone()).collect()
    };
    page.developers = names("developer");
    page.publishers = names("publisher");
    page.languages = languages
        .into_iter()
        .filter_map(|(there, language)| there.then_some(language))
        .collect();
    Some((page, tags.into_values().collect()))
}

/// Steam writes 0 for what is not known.
fn some(number: u32) -> Option<u32> {
    (number > 0).then_some(number)
}

/// The same files hold `true` in some places and 1 in others.
fn yes(value: Value) -> bool {
    matches!(value.text().as_str(), "1" | "true")
}

/// 0 for a word that is no number.
fn number(word: &[u8]) -> u32 {
    Value::Text(word).number()
}

fn rating(value: Value) -> Option<Rating> {
    match value.number() {
        1 => Some(Rating::Unsupported),
        2 => Some(Rating::Playable),
        3 => Some(Rating::Verified),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::steam_apps::fake::{block, file_of_values, number, text};
    use super::*;

    const ME: u32 = 1001;

    /// Steam's folder with one game in it, whose page has these values, and the store that reads it.
    fn steam(app: u32, common: &[Vec<u8>]) -> (tempfile::TempDir, SteamStore) {
        let dir = tempfile::tempdir().unwrap();
        let other = [text("oslist", "linux"), number("metacritic_score", 1)];
        let values = block(
            "appinfo",
            &[
                number("appid", app),
                block("common", common),
                // What is not the store's page can look like it.
                block(
                    "extended",
                    &[text("developer", "Nobody"), block("common", &other)],
                ),
                block("config", &other),
            ],
        );
        let file = super::super::steam_apps::file_of(app);
        put(
            dir.path(),
            &format!("appcache/appinfo/appinfo_{file:02x}.vdf"),
            &file_of_values(file, &[(app, 1, values)]),
        );
        let store = SteamStore::new(dir.path(), Some(ME));
        (dir, store)
    }

    fn put(steam: &Path, name: &str, content: &[u8]) {
        let path = steam.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn language(name: &str, voices: bool) -> Language {
        Language {
            name: name.into(),
            voices,
        }
    }

    #[test]
    fn steam_says_what_a_game_can_do_and_what_it_runs_on() {
        let who = |kind: &str, name: &str| [text("type", kind), text("name", name)];
        let common = [
            text("name", "Soup Quest"),
            text("oslist", "windows,macos"),
            text("controller_support", "full"),
            number("review_score", 8),
            number("review_percentage", 93),
            number("metacritic_score", 85),
            number("original_release_date", 1_500_000_000),
            number("steam_release_date", 1_600_000_000),
            block(
                "category",
                &[
                    number("category_38", 1),
                    number("category_2", 1),
                    number("category_62", 0),
                    number("category_x", 1),
                ],
            ),
            block(
                "associations",
                &[
                    block("0", &who("developer", "Ladle Works")),
                    block("1", &who("developer", " Spoon & Sons ")),
                    block("2", &who("publisher", "Big Bowl")),
                    block("3", &who("publisher", " ")),
                    block("10", &who("franchise", "Soups")),
                ],
            ),
            block(
                "supported_languages",
                &[
                    block(
                        "english",
                        &[text("supported", "true"), text("full_audio", "true")],
                    ),
                    block("german", &[number("supported", 1), number("subtitles", 1)]),
                    block("koreana", &[text("supported", "1")]),
                    block(
                        "latam",
                        &[text("supported", "0"), text("subtitles", "true")],
                    ),
                ],
            ),
            block(
                "steam_deck_compatibility",
                &[
                    number("category", 2),
                    number("steamos_compatibility", 1),
                    number("steam_machine_compatibility", 3),
                    block("tests", &[number("category", 1)]),
                    block(
                        "configuration",
                        &[number("requires_internet_for_singleplayer", 1)],
                    ),
                ],
            ),
            block("steam_frame_compatibility", &[number("category", 1)]),
        ];
        let (_dir, store) = steam(480, &common);
        let expected = StorePage {
            about: None,
            text: None,
            tags: Vec::new(),
            features: BTreeSet::from([2, 38]),
            controller: Some(Controller::Full),
            systems: vec!["windows".into(), "macos".into()],
            deck: Some(Rating::Playable),
            machine: Some(Rating::Verified),
            frame: Some(Rating::Unsupported),
            needs_internet: true,
            languages: vec![
                language("english", true),
                language("german", false),
                language("koreana", false),
            ],
            developers: vec!["Ladle Works".into(), "Spoon & Sons".into()],
            publishers: vec!["Big Bowl".into()],
            out: Some(1_500_000_000),
            reviews: Some(Reviews {
                score: 8,
                percent: 93,
            }),
            critics: Some(85),
        };
        assert_eq!(store.page(480), Some(expected));
        assert_eq!(store.page(481), None, "a game Steam does not know");
    }

    #[test]
    fn what_steam_does_not_say_is_left_out() {
        let nothing = [
            text("name", "Soup Quest"),
            text("oslist", ""),
            text("controller_support", "none"),
            number("review_score", 0),
            number("review_percentage", 0),
            number("metacritic_score", 0),
            number("steam_release_date", 0),
            block("steam_deck_compatibility", &[number("category", 0)]),
        ];
        let (_dir, store) = steam(480, &nothing);
        assert_eq!(store.page(480), Some(StorePage::default()));
    }

    /// The page has a word for each of the nine.
    #[test]
    fn a_score_beyond_steams_nine_is_left_out() {
        let of = |score| {
            let reviews = [
                number("review_score", score),
                number("review_percentage", 95),
            ];
            let page = steam(480, &reviews).1.page(480).unwrap();
            page.reviews.map(|reviews| reviews.score)
        };
        assert_eq!([1, 9, 10].map(of), [Some(1), Some(9), None]);
    }

    #[test]
    fn how_well_a_controller_works_is_a_word_or_only_a_number() {
        let with = |said| steam(480, &[said]).1.page(480).unwrap().controller;
        let word = |word| with(text("controller_support", word));
        assert_eq!(word("full"), Some(Controller::Full));
        assert_eq!(word("partial"), Some(Controller::Partial));
        let features = |these: &[&str]| {
            let these: Vec<_> = these.iter().map(|feature| number(feature, 1)).collect();
            with(block("category", &these))
        };
        assert_eq!(
            features(&["category_18", "category_28"]),
            Some(Controller::Full)
        );
        assert_eq!(features(&["category_18"]), Some(Controller::Partial));
        assert_eq!(features(&["category_38"]), None);
    }

    #[test]
    fn the_day_it_came_out_is_the_first_one() {
        let out = |original, on_steam| {
            let dates = [
                number("original_release_date", original),
                number("steam_release_date", on_steam),
            ];
            steam(480, &dates).1.page(480).unwrap().out
        };
        assert_eq!(out(5, 9), Some(5));
        assert_eq!(out(9, 5), Some(5));
        assert_eq!(out(0, 5), Some(5));
        assert_eq!(out(5, 0), Some(5));
    }

    #[test]
    fn steams_tags_have_names_and_the_best_one_comes_first() {
        let tags = [
            number("10", 21),
            number("1", 19),
            number("2", 404),
            number("0", 122),
        ];
        let (dir, store) = steam(480, &[block("store_tags", &tags)]);
        assert_eq!(store.page(480).unwrap().tags, [""; 0], "no names");

        let names = r#""localization" { "german" { "other" { "19" "Falsch" }
            "store_tags" { "21" "Abenteuer" "122" "RPG" "19" " Action " "5" "Suppe" } } }"#;
        put(dir.path(), "appcache/localization.vdf", names.as_bytes());
        let expected = ["RPG", "Action", "Abenteuer"];
        assert_eq!(store.page(480).unwrap().tags, expected);
        let all = store.tags([480, 481]);
        assert_eq!(all.keys().collect::<Vec<_>>(), [&480]);
        assert_eq!(all[&480], expected);
    }

    #[test]
    fn the_texts_about_a_game_are_there_when_its_page_was_opened_in_steam() {
        let (dir, store) = steam(480, &[]);
        let texts = |content: &str| {
            let file = format!("userdata/{ME}/config/librarycache/480.json");
            put(dir.path(), &file, content.as_bytes());
            let page = store.page(480).unwrap();
            [page.about, page.text]
        };
        let none = [None, None];
        let page = store.page(480).unwrap();
        assert_eq!([page.about, page.text], none, "no file");
        let written = |short: &str, long: &str| {
            let data = serde_json::json!({ "strFullDescription": long, "strSnippet": short });
            serde_json::json!([["achievements", { "data": [1] }], ["descriptions", { "version": 1, "data": data }]])
                .to_string()
        };
        let both = texts(&written(
            " Stir.\r\nThen eat. ",
            "[b]Stir[/b]\n\n for 4 players",
        ));
        let expected = ["Stir. Then eat.", "[b]Stir[/b] for 4 players"];
        assert_eq!(both, expected.map(|text| Some(text.to_owned())));
        for nothing in [
            &written("  ", ""),
            "[]",
            "{}",
            "not json",
            r#"[["descriptions"]]"#,
            r#"[["descriptions",{"data":{"strSnippet":5}}]]"#,
        ] {
            assert_eq!(texts(nothing), none, "{nothing}");
        }
        assert_eq!(texts(&written("Stir.", "")), [Some("Stir.".into()), None]);
        let nobody = SteamStore::new(dir.path(), None);
        assert_eq!(nobody.page(480).unwrap().about, None);
    }

    /// The store writes some signs the way web pages do.
    #[test]
    fn a_text_for_web_pages_becomes_plain() {
        for (web, text) in [
            ("Salt &amp; pepper", "Salt & pepper"),
            (
                "&quot;Hot&quot; &lt;3 &gt; &#39;it&#39;",
                "\"Hot\" <3 > 'it'",
            ),
            ("&amp;lt;b&amp;gt;", "&lt;b&gt;"),
            ("Tom & Jerry; 1 < 2", "Tom & Jerry; 1 < 2"),
            (" One\r\n\ttwo ", "One two"),
        ] {
            assert_eq!(plain(web), text);
        }
    }

    #[test]
    fn a_broken_file_gives_nothing_and_never_stops_sul() {
        let common = [
            text("oslist", "windows"),
            block("category", &[number("category_2", 1)]),
        ];
        let values = block("appinfo", &[number("appid", 480), block("common", &common)]);
        let good = [&values[..], &[8]].concat();
        let words: Vec<&[u8]> = vec![b"appinfo"; 60];
        assert!(listed(Bytes(&good), &words, 1).is_some());
        for end in 0..good.len() {
            assert!(listed(Bytes(&good[..end]), &words, 1).is_none(), "{end}");
        }
    }
}
