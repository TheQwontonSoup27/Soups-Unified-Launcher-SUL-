use thiserror::Error;
pub const MAX_WINDOWS: usize = 8;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Standing,
    OnTheSpot,
    Find,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    Stopped,
    GameClosed,
    Completed,
    Found,
    Cancelled,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Active,
    Ended(EndReason),
}
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GrantError {
    #[error("a permission has to carry the owner's words")]
    NoWords,
    #[error("a standing read has to name at least one window")]
    NoWindows,
    #[error("a standing read can name at most 8 windows")]
    TooManyWindows,
    #[error(
        "a window name is 1 to 64 characters with no control characters and no spaces at the ends"
    )]
    BadWindow,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Denial {
    #[error("that permission has ended")]
    Ended(EndReason),
    #[error("that window is not one the permission covers")]
    WrongWindow,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EndError {
    #[error("that permission has already ended")]
    AlreadyEnded(EndReason),
    #[error("that reason does not end this kind of permission")]
    NotForThisKind { kind: Kind, reason: EndReason },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrGrant {
    id: u64,
    words: String,
    kind: Kind,
    issued_at_ms: u64,
    windows: Vec<String>,
    state: State,
}
fn window_ok(w: &str) -> bool {
    !w.is_empty() && w.chars().count() <= 64 && w == w.trim() && !w.chars().any(char::is_control)
}
fn words(w: &str) -> Result<String, GrantError> {
    let t = w.trim();
    if t.is_empty() {
        Err(GrantError::NoWords)
    } else {
        Ok(t.to_owned())
    }
}
impl OcrGrant {
    pub fn standing(
        id: u64,
        owner_words: &str,
        issued_at_ms: u64,
        windows: &[&str],
    ) -> Result<Self, GrantError> {
        let words = words(owner_words)?;
        if windows.is_empty() {
            return Err(GrantError::NoWindows);
        }
        if windows.len() > MAX_WINDOWS {
            return Err(GrantError::TooManyWindows);
        }
        if !windows.iter().all(|w| window_ok(w)) {
            return Err(GrantError::BadWindow);
        }
        Ok(Self {
            id,
            words,
            kind: Kind::Standing,
            issued_at_ms,
            windows: windows.iter().map(|w| (*w).to_owned()).collect(),
            state: State::Active,
        })
    }
    pub fn on_the_spot(
        id: u64,
        owner_words: &str,
        issued_at_ms: u64,
        window: &str,
    ) -> Result<Self, GrantError> {
        let words = words(owner_words)?;
        if !window_ok(window) {
            return Err(GrantError::BadWindow);
        }
        Ok(Self {
            id,
            words,
            kind: Kind::OnTheSpot,
            issued_at_ms,
            windows: vec![window.to_owned()],
            state: State::Active,
        })
    }
    pub fn find(id: u64, owner_words: &str, issued_at_ms: u64) -> Result<Self, GrantError> {
        Ok(Self {
            id,
            words: words(owner_words)?,
            kind: Kind::Find,
            issued_at_ms,
            windows: Vec::new(),
            state: State::Active,
        })
    }
    pub fn authorize_read(&mut self, window: &str) -> Result<(), Denial> {
        if let State::Ended(r) = self.state {
            return Err(Denial::Ended(r));
        }
        if self.kind != Kind::Find && !self.windows.iter().any(|w| w.eq_ignore_ascii_case(window)) {
            return Err(Denial::WrongWindow);
        }
        if self.kind == Kind::OnTheSpot {
            self.state = State::Ended(EndReason::Completed);
        }
        Ok(())
    }
    pub fn end(&mut self, reason: EndReason) -> Result<(), EndError> {
        if let State::Ended(done) = self.state {
            return Err(EndError::AlreadyEnded(done));
        }
        let applies = matches!(
            (self.kind, reason),
            (_, EndReason::GameClosed)
                | (Kind::Standing, EndReason::Stopped)
                | (Kind::OnTheSpot, EndReason::Cancelled | EndReason::Completed)
                | (Kind::Find, EndReason::Found | EndReason::Cancelled)
        );
        if !applies {
            return Err(EndError::NotForThisKind {
                kind: self.kind,
                reason,
            });
        }
        self.state = State::Ended(reason);
        Ok(())
    }
    pub const fn id(&self) -> u64 {
        self.id
    }
    pub const fn kind(&self) -> Kind {
        self.kind
    }
    pub fn owner_words(&self) -> &str {
        &self.words
    }
    pub const fn issued_at_ms(&self) -> u64 {
        self.issued_at_ms
    }
    pub fn windows(&self) -> &[String] {
        &self.windows
    }
    pub const fn state(&self) -> State {
        self.state
    }
}
pub fn reading_light_on(grants: &[OcrGrant]) -> bool {
    grants.iter().any(|g| g.state == State::Active)
}
#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn standing() {
        let mut g =
            OcrGrant::standing(1, "  read the kill feed  ", 5, &["helldivers2.exe"]).unwrap();
        assert_eq!(
            (g.owner_words(), g.id(), g.kind(), g.issued_at_ms()),
            ("read the kill feed", 1, Kind::Standing, 5)
        );
        assert_eq!(g.authorize_read("HELLDIVERS2.EXE"), Ok(()));
        assert_eq!(g.authorize_read("helldivers2.exe"), Ok(()));
        assert_eq!(g.authorize_read("discord.exe"), Err(Denial::WrongWindow));
        assert_eq!(g.state(), State::Active);
        assert_eq!(
            g.end(EndReason::Found),
            Err(EndError::NotForThisKind {
                kind: Kind::Standing,
                reason: EndReason::Found
            })
        );
        assert_eq!(g.end(EndReason::Stopped), Ok(()));
        assert_eq!(
            g.authorize_read("helldivers2.exe"),
            Err(Denial::Ended(EndReason::Stopped))
        );
        assert_eq!(
            g.end(EndReason::GameClosed),
            Err(EndError::AlreadyEnded(EndReason::Stopped))
        );
    }
    #[test]
    fn on_the_spot() {
        let mut g = OcrGrant::on_the_spot(2, "read the chat", 0, "discord.exe").unwrap();
        assert_eq!(g.authorize_read("other.exe"), Err(Denial::WrongWindow));
        assert_eq!(g.state(), State::Active);
        assert_eq!(g.authorize_read("discord.exe"), Ok(()));
        assert_eq!(g.state(), State::Ended(EndReason::Completed));
        assert_eq!(
            g.authorize_read("discord.exe"),
            Err(Denial::Ended(EndReason::Completed))
        );
        let mut c = OcrGrant::on_the_spot(3, "x", 0, "a.exe").unwrap();
        assert_eq!(
            c.end(EndReason::Stopped),
            Err(EndError::NotForThisKind {
                kind: Kind::OnTheSpot,
                reason: EndReason::Stopped
            })
        );
        assert_eq!(c.end(EndReason::Cancelled), Ok(()));
    }
    #[test]
    fn find() {
        let mut g = OcrGrant::find(4, "find the extraction marker", 0).unwrap();
        assert_eq!(g.authorize_read("anything.exe"), Ok(()));
        assert_eq!(g.authorize_read("another.exe"), Ok(()));
        assert_eq!(g.state(), State::Active);
        assert_eq!(
            g.end(EndReason::Stopped),
            Err(EndError::NotForThisKind {
                kind: Kind::Find,
                reason: EndReason::Stopped
            })
        );
        assert_eq!(g.end(EndReason::Found), Ok(()));
    }
    #[test]
    fn the_game_closing_ends_every_kind() {
        for mut g in [
            OcrGrant::standing(1, "w", 0, &["a.exe"]).unwrap(),
            OcrGrant::on_the_spot(2, "w", 0, "a.exe").unwrap(),
            OcrGrant::find(3, "w", 0).unwrap(),
        ] {
            assert_eq!(g.end(EndReason::GameClosed), Ok(()));
        }
    }
    #[test]
    fn construction() {
        assert_eq!(
            OcrGrant::standing(1, "  ", 0, &["a"]),
            Err(GrantError::NoWords)
        );
        assert_eq!(
            OcrGrant::on_the_spot(1, "", 0, "a"),
            Err(GrantError::NoWords)
        );
        assert_eq!(OcrGrant::find(1, "\t", 0), Err(GrantError::NoWords));
        assert_eq!(
            OcrGrant::standing(1, "w", 0, &[]),
            Err(GrantError::NoWindows)
        );
        let nine = ["a"; 9];
        assert_eq!(
            OcrGrant::standing(1, "w", 0, &nine),
            Err(GrantError::TooManyWindows)
        );
        assert!(OcrGrant::standing(1, "w", 0, &nine[..8]).is_ok());
        for bad in ["", " a", "a ", "a\nb"] {
            assert_eq!(
                OcrGrant::standing(1, "w", 0, &[bad]),
                Err(GrantError::BadWindow),
                "{bad:?}"
            );
            assert_eq!(
                OcrGrant::on_the_spot(1, "w", 0, bad),
                Err(GrantError::BadWindow)
            );
        }
        assert_eq!(
            OcrGrant::standing(1, "w", 0, &[&"x".repeat(65)]),
            Err(GrantError::BadWindow)
        );
        assert!(OcrGrant::standing(1, "w", 0, &[&"x".repeat(64)]).is_ok());
    }
    #[test]
    fn light() {
        assert!(!reading_light_on(&[]));
        let mut a = OcrGrant::find(1, "w", 0).unwrap();
        let b = OcrGrant::standing(2, "w", 0, &["a.exe"]).unwrap();
        assert!(reading_light_on(&[a.clone(), b.clone()]));
        a.end(EndReason::Found).unwrap();
        assert!(reading_light_on(&[a.clone(), b]));
        assert!(!reading_light_on(&[a]));
    }
}
