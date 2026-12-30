//! One question to one of the places, and its answer.

use crate::place::Place;

/// What SUL sends. It never sends more than what stands here: no cookies, and nothing about the PC or the person.
#[derive(Clone, Copy)]
pub struct Question<'a> {
    pub to: Place,
    /// What is asked for there. It begins with a slash.
    pub path: &'a str,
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

impl Question<'_> {
    /// Whether it says only what a question can say. A line break in the wrong place would make two questions out of one.
    #[cfg(any(windows, test, feature = "test-support"))]
    pub(crate) fn is_proper(&self) -> bool {
        let clean = |text: &str| text.bytes().all(|b| (b' '..=b'~').contains(&b));
        let word = |text: &str| {
            !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        let path = self.path.starts_with('/')
            && !self.path.starts_with("//")
            && self
                .path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
            && !self.path.contains("..");
        path && self
            .headers
            .iter()
            .all(|(name, value)| word(name) && clean(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question<'a>(path: &'a str, headers: &'a [(&'a str, &'a str)]) -> Question<'a> {
        Question {
            to: Place::Igdb,
            path,
            how: How::Get,
            headers,
            most: 1,
        }
    }

    #[test]
    fn a_question_is_one_question() {
        assert!(question("/v4/games", &[("Client-ID", "abc 123")]).is_proper());
        assert!(question("/igdb/image/upload/t_cover_big_2x/co1abc.jpg", &[]).is_proper());
        for path in [
            "",
            "v4/games",
            "//elsewhere.example/v4",
            "/v4/games HTTP/1.1",
            "/v4/../secret",
            "/v4/games?x=1",
            "/v4\r\nHost: elsewhere.example",
            "/v4/gämes",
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
    fn every_place_is_named_by_its_host_alone() {
        for place in Place::ALL {
            let host = place.host();
            assert!(
                host.split('.').count() == 3
                    && host.bytes().all(|b| b.is_ascii_lowercase() || b == b'.'),
                "{host}"
            );
        }
    }
}
