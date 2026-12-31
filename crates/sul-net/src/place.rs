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
    /// Knows which fan art there is of a game.
    SteamGridDb,
    /// Has SteamGridDB's pictures.
    SteamGridDbPictures,
    /// Has what the makers of a game write about it on Steam, for everyone and without a key.
    SteamNews,
}

impl Place {
    pub const ALL: [Self; 6] = [
        Self::TwitchSignIn,
        Self::Igdb,
        Self::IgdbPictures,
        Self::SteamGridDb,
        Self::SteamGridDbPictures,
        Self::SteamNews,
    ];

    pub const fn host(self) -> &'static str {
        match self {
            Self::TwitchSignIn => "id.twitch.tv",
            Self::Igdb => "api.igdb.com",
            Self::IgdbPictures => "images.igdb.com",
            Self::SteamGridDb => "www.steamgriddb.com",
            Self::SteamGridDbPictures => "cdn2.steamgriddb.com",
            Self::SteamNews => "api.steampowered.com",
        }
    }
}
