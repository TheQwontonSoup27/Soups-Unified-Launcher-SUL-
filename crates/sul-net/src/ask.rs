//! One question to one of the places, and its answer.

use crate::place::Place;

/// What SUL sends. It never sends more than what stands here: no cookies, and nothing about the PC or the person.
#[derive(Clone, Copy)]
pub struct Question<'a> {
    pub to: Place,
    /// What is asked for there. It begins with a slash.
    pub path: &'a str,
    /// What more is said about it, behind a question mark: names and what they are set to.
    pub query: &'a [(&'a str, &'a str)],
    pub how: How<'a>,
    pub headers: &'a [(&'a str, &'a str)],
    /// The longest answer that is taken, in bytes.
    pub most: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How<'a> {
    Get,
    /// With a text of its own.
    Post(&'a str),
}

/// What came back, whether the place could help or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// 200 when all is well, as in any browser.
    pub status: u16,
    pub body: Vec<u8>,
}

/// Why no answer came. The words are for the person who reads them on the page.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoAnswer {
    #[error("{} cannot be reached. Is this PC online?", .0.host())]
    NotReached(Place),
    #[error("{} took too long to answer", .0.host())]
    TooSlow(Place),
    #[error("the connection to {} is not safe, so SUL sent nothing. Is the clock of this PC right?", .0.host())]
    NotSafe(Place),
    #[error("{} sent more than SUL takes", .0.host())]
    TooMuch(Place),
    #[error("SUL can go online only on Windows")]
    NotHere,
    /// A question that no part of SUL should ask. Its words are not repeated here: a key may be in them.
    #[error("SUL did not ask {}, because the question was not a proper one", .0.host())]
    NotAsked(Place),
    #[error("the question to {} did not work (Windows says {code})", place.host())]
    Failed { place: Place, code: u32 },
}

/// The way to the places. The real one is Windows' own; the tests make one up.
pub trait Internet: Send + Sync {
    fn ask(&self, question: &Question<'_>) -> Result<Answer, NoAnswer>;
}

#[cfg(any(windows, test, feature = "test-support"))]
impl Question<'_> {
    /// The path, and behind it what more is said.
    #[cfg(any(windows, test, feature = "test-support"))]
    pub(crate) fn address(&self) -> String {
        let mut address = self.path.to_owned();
        let mut sign = '?';
        for (name, value) in self.query {
            address += &format!("{sign}{name}={value}");
            sign = '&';
        }
        address
    }

    /// Whether it says only what a question can say. A line break in the wrong place would make two questions out of one.
    pub(crate) fn is_proper(&self) -> bool {
        let clean = |text: &str| text.bytes().all(|b| (b' '..=b'~').contains(&b));
        let word = |text: &str| {
            !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"/_-.".contains(&b);
        let path = self.path.starts_with('/')
            && !self.path.starts_with("//")
            && !self.path.contains("..")
            && without_escapes(self.path).is_some_and(|path| path.bytes().all(plain));
        let part = |text: &str| {
            !text.is_empty()
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b",_".contains(&b))
        };
        let mut query = self.query.iter();
        let mut headers = self.headers.iter();
        path && query.all(|(name, value)| part(name) && part(value))
            && headers.all(|(name, value)| word(name) && clean(value))
    }
}

/// A path without its signs like `%20`. None when one of them is not whole, or stands for a sign that means something in a path or
/// ends a line.
#[cfg(any(windows, test, feature = "test-support"))]
fn without_escapes(path: &str) -> Option<String> {
    let mut parts = path.split('%');
    let mut rest = parts.next()?.to_owned();
    for part in parts {
        let sign = u8::from_str_radix(part.get(..2)?, 16).ok()?;
        if sign.is_ascii_control() || b"/\\.".contains(&sign) {
            return None;
        }
        rest += &part[2..];
    }
    Some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question<'a>(path: &'a str, headers: &'a [(&'a str, &'a str)]) -> Question<'a> {
        Question {
            to: Place::Igdb,
            path,
            query: &[],
            how: How::Get,
            headers,
            most: 1,
        }
    }

    #[test]
    fn a_question_is_one_question() {
        assert!(question("/v4/games", &[("Client-ID", "abc 123")]).is_proper());
        for path in [
            "/igdb/image/upload/t_cover_big_2x/co1abc.jpg",
            "/api/v2/search/autocomplete/Soup%20Quest%3A%20caf%C3%A9%21",
        ] {
            assert!(question(path, &[]).is_proper(), "{path:?}");
        }
        for path in [
            "",
            "v4/games",
            "//elsewhere.example/v4",
            "/v4/games HTTP/1.1",
            "/v4/../secret",
            "/v4/games?x=1",
            "/v4/games#x",
            "/v4\r\nHost: elsewhere.example",
            "/v4/gämes",
            // Behind a percent sign stand two signs that say which one is meant, and never one that means something in a path.
            "/v4/100%",
            "/v4/a%2",
            "/v4/a%2g",
            "/v4/a%+1",
            "/v4/%0D%0AHost",
            "/v4/%7F",
            "/v4/%2e%2e/secret",
            "/v4/a%2Fb",
            "/v4/a%5cb",
        ] {
            assert!(!question(path, &[]).is_proper(), "{path:?}");
        }
        for header in [
            ("", "x"),
            ("Client ID", "x"),
            ("Client-ID:", "x"),
            ("Client-ID", "x\r\nHost: elsewhere.example"),
            ("Client-ID", "x\0"),
            ("Client-ID", "ü"),
        ] {
            assert!(!question("/v4", &[header]).is_proper(), "{header:?}");
        }
    }

    #[test]
    fn what_is_asked_about_a_thing_stands_behind_its_path() {
        let asks = |query: &[(&str, &str)]| {
            let question = Question {
                query,
                ..question("/v4/games", &[])
            };
            question.is_proper().then(|| question.address())
        };
        assert_eq!(asks(&[]).unwrap(), "/v4/games");
        assert_eq!(
            asks(&[("dimensions", "600x900,342x482"), ("page", "0")]).unwrap(),
            "/v4/games?dimensions=600x900,342x482&page=0"
        );
        assert_eq!(
            asks(&[("feeds", "of_the_makers,others")]).unwrap(),
            "/v4/games?feeds=of_the_makers,others"
        );
        for bad in [
            ("", "1"),
            ("page", ""),
            ("page=1&nsfw", "any"),
            ("page", "1&nsfw=any"),
            ("page", "1&2"),
            ("page", "1=2"),
            ("page", "1 HTTP/1.1"),
            ("page", "1\r\nHost: elsewhere.example"),
            ("page\r\nHost: elsewhere.example\r\n", "1"),
            ("page", "1#2"),
            ("page", "1?2"),
            ("page", "%31"),
            ("page", "//elsewhere.example"),
        ] {
            assert_eq!(asks(&[("x", "1"), bad]), None, "{bad:?}");
        }
    }

    #[test]
    fn every_place_is_named_by_its_host_alone() {
        for place in Place::ALL {
            let host = place.host();
            assert!(
                host.split('.').count() == 3
                    && host
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.'),
                "{host}"
            );
        }
    }
}
