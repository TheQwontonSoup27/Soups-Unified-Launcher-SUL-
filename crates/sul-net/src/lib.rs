//! What SUL asks the internet, and the only way it gets there (D-227, D-231).
//!
//! | What | Where |
//! |---|---|
//! | The few places that SUL can ask, and no other | [`Place`] |
//! | The way there: Windows' own web functions, https only, without cookies and redirects, with a limit for size and time | `windows_client` |
//! | The owner's keys, in Windows' store for passwords | [`Key`], [`FanKey`], `windows_vault` |
//! | IGDB, a list of games: what SUL asks it, and what the answers mean | [`Igdb`] |
//! | SteamGridDB, which has fan art: the same | `steamgriddb` |
//! | Which of their games is the one in the library, and when the owner has to say it | `choose` |
//! | What IGDB says about the library, kept on this PC | [`Online`] |
//! | The fan art of a game, asked for when the owner looks for a picture | `fan_art` |
//! | What the makers of a game write about it on Steam, and the words of that without its marks | `news`, `post_text` |
//!
//! Without a key SUL asks one thing only: what is written on Steam about a game from there, and only when the owner opens its version
//! history (D-234). It sends the game's number in Steam. With a key it sends that number, or the name of a game, to the place that the
//! key is for. The secret half of the key for IGDB goes to Twitch's sign-in and nowhere else, and the key for SteamGridDB only there:
//! into no address, no file and no line of the log.
//!
//! Limits: Windows is not asked whether a certificate was taken back, and any program that the owner starts can ask Windows for the
//! keys. The tests use a made-up IGDB and SteamGridDB (`testkit`) and, on Windows, a server on the same PC.

mod ask;
mod choose;
mod fan_art;
mod igdb;
mod key;
mod news;
mod online;
mod place;
mod post_text;
mod steamgriddb;
pub mod testkit;
mod vault;
#[cfg(windows)]
mod windows_client;
#[cfg(windows)]
mod windows_vault;

use std::path::Path;
use std::sync::Arc;

pub use ask::{Answer, How, Internet, NoAnswer, Question};
pub use fan_art::{FanArt, FanGame, FanPicture};
pub use igdb::{Hit, Igdb, OnlinePage, Players, Shows, Size, Trouble};
pub use key::{FanKey, Hidden, Key, NotAKey};
pub use news::Post;
pub use online::{
    Cards, GameNews, Library, Online, OnlineGame, OnlinePicture, OnlineView, Problem, Progress,
    Site, Why, WhyNoNews,
};
pub use place::Place;
pub use post_text::{Kind, Line};
pub use steamgriddb::Form;
pub use vault::{Locked, Vault};

/// What SUL knows from the internet, kept in `folder`, with the real way there and the real safe place for the key. Both are Windows'
/// own, so on any other system there are none.
pub fn system(folder: &Path) -> sul_core::Result<Online> {
    #[cfg(windows)]
    {
        let net = windows_client::WindowsClient::new(windows_client::PATIENCE);
        let igdb = windows_vault::WindowsVault::new("SUL: IGDB");
        let fan_art = windows_vault::WindowsVault::new("SUL: SteamGridDB");
        Online::open(folder, Arc::new(net), Box::new(igdb), Box::new(fan_art))
    }
    #[cfg(not(windows))]
    offline(folder)
}

/// The same without any way to the internet, and without a place for a key.
pub fn offline(folder: &Path) -> sul_core::Result<Online> {
    Online::open(
        folder,
        Arc::new(Nowhere),
        Box::new(Nowhere),
        Box::new(Nowhere),
    )
}

struct Nowhere;

impl Internet for Nowhere {
    fn ask(&self, _: &Question<'_>) -> Result<Answer, NoAnswer> {
        Err(NoAnswer::NotHere)
    }
}

impl<K> Vault<K> for Nowhere {
    fn read(&self) -> Result<Option<K>, Locked> {
        Err(Locked::NotHere)
    }

    fn write(&self, _: &K) -> Result<(), Locked> {
        Err(Locked::NotHere)
    }

    fn remove(&self) -> Result<(), Locked> {
        Err(Locked::NotHere)
    }
}
