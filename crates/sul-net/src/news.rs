//! What the makers of a game write about it on Steam: what an update changes, and other news.
//!
//! Steam gives these posts to everyone who knows the game's number in its shop, without a key (`LINKS.md`). SUL sends that number and
//! nothing else, and it keeps nothing of what comes.

use std::cmp::Reverse;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ask::{How, Internet, Question};
use crate::igdb::{Trouble, each};
use crate::place::Place;
use crate::post_text::{Line, lines, one_line};

/// How many posts come at a time.
const AT_ONCE: usize = 100;
/// The longest answer. The longest one that was seen has 1.5 MB.
const MOST: usize = 8 * 1024 * 1024;
/// Steam's two lists that tell about updates: what the makers write, and one with the updates of games from before 2014. Its other lists
/// are what magazines write, and sales.
const BY_THE_MAKERS: &str = "steam_community_announcements";
const OLDER_UPDATES: &str = "steam_updates";
/// Some posts stand in both lists, and some makers write one twice. They are never further apart than this, in seconds.
const TOLD_TWICE_WITHIN: u64 = 60 * 60;

/// One post.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Post {
    /// In seconds since 1970.
    pub at: u64,
    pub title: String,
    /// It tells about an update, as far as SUL can see.
    pub update: bool,
    pub lines: Vec<Line>,
}

/// Some posts, the newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Posts {
    pub posts: Vec<Post>,
    /// Older ones come when Steam is asked with this.
    pub older: Option<u64>,
}

/// Asks Steam for what the makers of a game write.
pub struct News(Arc<dyn Internet>);

impl News {
    pub fn new(net: Arc<dyn Internet>) -> Self {
        Self(net)
    }

    /// The newest posts about the game with this number in Steam's shop, or those that are not newer than `until`. There are none when
    /// Steam has no such game.
    pub fn of(&self, app: u32, until: Option<u64>) -> Result<Posts, Trouble> {
        let place = Place::SteamNews;
        let (app, count) = (app.to_string(), AT_ONCE.to_string());
        let feeds = format!("{BY_THE_MAKERS},{OLDER_UPDATES}");
        let until = until.map(|until| until.to_string());
        let mut query = vec![
            ("appid", app.as_str()),
            ("count", &count),
            // The whole text, with its marks.
            ("maxlength", "0"),
            ("feeds", &feeds),
        ];
        query.extend(until.as_deref().map(|until| ("enddate", until)));
        let said = self.0.ask(&Question {
            to: place,
            path: "/ISteamNews/GetNewsForApp/v2/",
            query: &query,
            how: How::Get,
            headers: &[],
            most: MOST,
        })?;
        match said.status {
            200 => {}
            // So Steam says that it has no such game.
            403 if said.body == b"{}" => return Ok(Posts::default()),
            429 | 500.. => return Err(Trouble::Busy(place)),
            status => return Err(Trouble::Unusual { place, status }),
        }
        let said: Said =
            serde_json::from_slice(&said.body).map_err(|_| Trouble::Nonsense(place))?;
        Ok(said.appnews.into_posts())
    }
}

#[derive(Deserialize)]
struct Said {
    appnews: Piece,
}

#[derive(Deserialize)]
struct Piece {
    newsitems: Vec<Value>,
    /// How many there are, with those that did not come.
    count: usize,
}

#[derive(Deserialize)]
struct Item {
    date: u64,
    title: String,
    contents: String,
    #[serde(default)]
    feedname: String,
    #[serde(default)]
    tags: Vec<String>,
}

impl Piece {
    fn into_posts(self) -> Posts {
        let more = self.count > self.newsitems.len();
        let mut items: Vec<Item> = each(self.newsitems).collect();
        items.sort_by_key(|item| Reverse(item.date));
        let mut older = None;
        if let (true, [first, .., last]) = (more, &items[..]) {
            let (newest, oldest) = (first.date, last.date);
            if newest > oldest {
                // There can be others of the same second, so all of them come the next time.
                items.retain(|item| item.date > oldest);
                older = Some(oldest);
            } else {
                older = Some(oldest.saturating_sub(1));
            }
        }
        let mut told: Vec<Item> = Vec::new();
        for item in items {
            if !told.iter().rev().any(|other| item.is_the_same_as(other)) {
                told.push(item);
            }
        }
        Posts {
            posts: told.into_iter().map(Item::into_post).collect(),
            older,
        }
    }
}

impl Item {
    fn is_the_same_as(&self, other: &Self) -> bool {
        let apart = self.date.abs_diff(other.date);
        let told_twice = self.feedname != other.feedname || self.contents == other.contents;
        self.title == other.title && (apart == 0 || (apart <= TOLD_TWICE_WITHIN && told_twice))
    }

    fn into_post(self) -> Post {
        Post {
            at: self.date,
            update: self.is_an_update(),
            title: one_line(&self.title),
            lines: lines(&self.contents),
        }
    }

    /// The makers can mark the posts that tell what an update changes, and many forget it. Looked at with 2,225 posts of 25 games in
    /// December 2026: the mark alone finds 6 of 10 updates. With the title it is 9 of 10, and 1 of 8 other posts is taken for one, too.
    fn is_an_update(&self) -> bool {
        let title = self.title.to_lowercase();
        let version = |b: &[u8]| b[0].is_ascii_digit() && b[1] == b'.' && b[2].is_ascii_digit();
        self.tags.iter().any(|tag| tag == "patchnotes")
            || self.feedname == OLDER_UPDATES
            || ["patch", "hotfix", "hot fix", "update"]
                .iter()
                .any(|word| title.contains(word))
            || title.as_bytes().windows(3).any(version)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ask::NoAnswer;
    use crate::post_text::Kind;
    use crate::testkit::{MadeUp, answer};

    fn post(date: u64, title: &str) -> Value {
        json!({
            "gid": date.to_string(), "title": title, "contents": format!("[p]About {title}[/p]"), "date": date,
            "feedname": BY_THE_MAKERS, "url": "https://example.com/", "author": "ladle", "appid": 7,
        })
    }

    fn with(mut post: Value, name: &str, value: Value) -> Value {
        post[name] = value;
        post
    }

    fn news(posts: Vec<Value>) -> (News, Arc<MadeUp>) {
        let net = Arc::new(MadeUp::default().with_posts(7, posts));
        (News::new(net.clone()), net)
    }

    fn titles(posts: &Posts) -> Vec<(u64, &str)> {
        posts
            .posts
            .iter()
            .map(|post| (post.at, post.title.as_str()))
            .collect()
    }

    #[test]
    fn the_posts_come_with_their_day_their_title_and_their_text() {
        let long = json!("[h2]Pots[/h2][list][*]Fixed the [b]lid[/b][/list]");
        let (news, _) = news(vec![
            with(post(2_000, " Update \u{200b} 2 "), "contents", long),
            post(1_000, "We are cooking"),
        ]);
        let line = |kind, text: &str| Line {
            kind,
            depth: 0,
            spoiler: false,
            text: text.to_owned(),
        };
        assert_eq!(
            news.of(7, None).unwrap(),
            Posts {
                posts: vec![
                    Post {
                        at: 2_000,
                        title: "Update 2".to_owned(),
                        update: true,
                        lines: vec![
                            line(Kind::Heading, "Pots"),
                            line(Kind::Point, "Fixed the lid")
                        ],
                    },
                    Post {
                        at: 1_000,
                        title: "We are cooking".to_owned(),
                        update: false,
                        lines: vec![line(Kind::Text, "About We are cooking")],
                    },
                ],
                older: None,
            }
        );
    }

    #[test]
    fn steam_is_told_the_number_of_the_game_and_nothing_else() {
        let (news, net) = news(vec![post(1_000, "Soup")]);
        news.of(7, None).unwrap();
        news.of(7, Some(1_500)).unwrap();
        let heard = net.heard();
        let asked: Vec<&str> = heard.iter().map(|heard| heard.path.as_str()).collect();
        let first = "/ISteamNews/GetNewsForApp/v2/?appid=7&count=100&maxlength=0&feeds=steam_community_announcements,steam_updates";
        assert_eq!(asked, [first, &format!("{first}&enddate=1500")]);
        for heard in &heard {
            assert_eq!(heard.to, Place::SteamNews);
            assert!(heard.headers.is_empty() && heard.text.is_empty());
        }
    }

    #[test]
    fn an_update_is_known_by_its_mark_its_list_or_its_title() {
        for (title, update) in [
            ("Patch Notes", true),
            ("HOTFIX #3", true),
            ("A small Hot Fix", true),
            ("The Kitchen Update is here", true),
            ("Soup Quest 1.4 is out now", true),
            ("v0.9.12b", true),
            ("Happy holidays!", false),
            ("50% off this week", false),
            ("Part 2. Of 3.", false),
            ("", false),
        ] {
            let (news, _) = news(vec![post(1_000, title)]);
            assert_eq!(news.of(7, None).unwrap().posts[0].update, update, "{title}");
        }
        let quiet = || post(1_000, "The big one");
        for told in [
            with(quiet(), "tags", json!(["mod_reviewed", "patchnotes"])),
            with(quiet(), "feedname", json!(OLDER_UPDATES)),
        ] {
            assert!(news(vec![told]).0.of(7, None).unwrap().posts[0].update);
        }
        let other = with(quiet(), "tags", json!(["mod_reviewed"]));
        assert!(!news(vec![other]).0.of(7, None).unwrap().posts[0].update);
    }

    #[test]
    fn older_posts_come_piece_by_piece_and_none_is_lost() {
        // Three at the same second, where one piece ends and the next one begins.
        let at = |n: u64| {
            if (99..=101).contains(&n) {
                9_900
            } else {
                10_000 - n
            }
        };
        let all: Vec<Value> = (0..250)
            .map(|n| post(at(n), &format!("Post {n}")))
            .collect();
        let (news, net) = news(all);
        let (mut until, mut seen) = (None, Vec::new());
        loop {
            let piece = news.of(7, until).unwrap();
            assert!(!piece.posts.is_empty());
            seen.extend(piece.posts.into_iter().map(|post| post.title));
            until = piece.older;
            if until.is_none() {
                break;
            }
        }
        let wanted: Vec<String> = (0..250).map(|n| format!("Post {n}")).collect();
        assert_eq!(seen, wanted);
        assert_eq!(net.heard().len(), 3);
    }

    #[test]
    fn a_whole_piece_of_one_second_does_not_go_round_in_circles() {
        let all = (0..150)
            .map(|n| post(5_000, &format!("Post {n}")))
            .collect();
        let (news, _) = news(all);
        let piece = news.of(7, None).unwrap();
        assert_eq!((piece.posts.len(), piece.older), (100, Some(4_999)));
        assert_eq!(news.of(7, Some(4_999)).unwrap(), Posts::default());
    }

    #[test]
    fn a_post_that_stands_there_twice_is_shown_once() {
        let old = |date, title| with(post(date, title), "feedname", json!(OLDER_UPDATES));
        let (news, _) = news(vec![
            // In both lists, some minutes apart.
            post(90_600, "Update Released"),
            old(90_000, "Update Released"),
            // The next one, on the same day and with the same title.
            post(80_600, "Update Released"),
            old(80_000, "Update Released"),
            // Twice in one list.
            post(70_000, "Hello"),
            post(70_000, "Hello"),
            // Written once more, with the same words.
            post(65_010, "Oops"),
            post(65_000, "Oops"),
            // Not the same.
            post(60_010, "Patch"),
            with(post(60_000, "Patch"), "contents", json!("Another lid")),
            post(50_000, "One"),
            post(50_000, "Two"),
            old(40_000, "Far"),
            post(40_000 - TOLD_TWICE_WITHIN - 1, "Far"),
        ]);
        assert_eq!(
            titles(&news.of(7, None).unwrap()),
            [
                (90_600, "Update Released"),
                (80_600, "Update Released"),
                (70_000, "Hello"),
                (65_010, "Oops"),
                (60_010, "Patch"),
                (60_000, "Patch"),
                (50_000, "One"),
                (50_000, "Two"),
                (40_000, "Far"),
                (36_399, "Far"),
            ]
        );
    }

    #[test]
    fn the_newest_comes_first_however_steam_gives_them() {
        let (news, _) = news(vec![
            post(1_000, "One"),
            post(3_000, "Three"),
            post(2_000, "Two"),
        ]);
        assert_eq!(
            titles(&news.of(7, None).unwrap()),
            [(3_000, "Three"), (2_000, "Two"), (1_000, "One")]
        );
    }

    #[test]
    fn a_game_can_have_none() {
        let (news, _) = news(Vec::new());
        assert_eq!(news.of(7, None).unwrap(), Posts::default());
        // This is what Steam says about a number that is no game.
        assert_eq!(news.of(8, None).unwrap(), Posts::default());
    }

    #[test]
    fn a_post_that_is_odd_does_not_spoil_the_others() {
        let (news, _) = news(vec![
            post(3_000, "One"),
            with(post(2_000, "Two"), "title", json!(null)),
            post(1_000, "Three"),
        ]);
        assert_eq!(
            titles(&news.of(7, None).unwrap()),
            [(3_000, "One"), (1_000, "Three")]
        );
    }

    #[test]
    fn what_goes_wrong_is_said() {
        let place = Place::SteamNews;
        let ask = |said| {
            let (news, net) = news(Vec::new());
            net.answers(said);
            news.of(7, None).unwrap_err()
        };
        for (status, body, trouble) in [
            (429, "", Trouble::Busy(place)),
            (503, "{}", Trouble::Busy(place)),
            (404, "{}", Trouble::Unusual { place, status: 404 }),
            // Not the empty answer of a game that is not there: somebody on the way says no.
            (
                403,
                "<html>Access Denied</html>",
                Trouble::Unusual { place, status: 403 },
            ),
            (200, "<html>", Trouble::Nonsense(place)),
            (200, "{}", Trouble::Nonsense(place)),
        ] {
            assert_eq!(ask(Ok(answer(status, body))), trouble, "{status} {body}");
        }
        let dead = NoAnswer::NotReached(place);
        assert_eq!(ask(Err(dead.clone())), Trouble::NoAnswer(dead));
    }
}
