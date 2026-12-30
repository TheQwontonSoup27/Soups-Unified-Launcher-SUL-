//! The places on the internet that SUL can ask.

/// One of the few places. Nothing in SUL can name another one: a question takes one of these, never an address as text, so no page,
/// no file and no answer can send SUL anywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// Gives whoever has a key a pass for some weeks. IGDB belongs to Twitch.
    TwitchSignIn,
    /// Knows about games.
    Igdb,
    /// Has IGDB's pictures.
    IgdbPictures,
}

impl Place {
    pub const ALL: [Self; 3] = [Self::TwitchSignIn, Self::Igdb, Self::IgdbPictures];

    pub const fn host(self) -> &'static str {
        match self {
            Self::TwitchSignIn => "id.twitch.tv",
            Self::Igdb => "api.igdb.com",
            Self::IgdbPictures => "images.igdb.com",
        }
    }
}
