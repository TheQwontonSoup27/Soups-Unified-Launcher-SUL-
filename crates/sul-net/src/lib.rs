//! What SUL asks the internet, and the only way it gets there (D-227).
//!
//! | What | Where |
//! |---|---|
//! | The few places that SUL can ask, and no other | [`Place`] |
//! | The way there: Windows' own web functions, https only, without cookies and redirects, with a limit for size and time | `windows_client` |
//! | The owner's key, in Windows' store for passwords | [`Key`], `windows_vault` |
//! | IGDB, a list of games: what SUL asks it, and what the answers mean | [`Igdb`] |
//! | Which of IGDB's games is the one in the library, and when the owner has to say it | `choose` |
//! | What was found, kept on this PC | [`Online`] |
//!
//! Before the owner gives SUL a key, nothing is asked. With one, SUL sends the number that a game has in Steam, or its name. The secret
//! half of the key goes to Twitch's sign-in and nowhere else: into no address, no file and no line of the log.
//!
//! Limits: Windows is not asked whether a certificate was taken back, and any program that the owner starts can ask Windows for the
//! key. The tests use a made-up IGDB (`testkit`) and, on Windows, a server on the same PC.

mod ask;
mod choose;
mod igdb;
mod key;
mod online;
mod place;
pub mod testkit;
mod vault;
#[cfg(windows)]
mod windows_client;
#[cfg(windows)]
mod windows_vault;

use std::path::Path;
use std::sync::Arc;

pub use ask::{Answer, How, Internet, NoAnswer, Question};
pub use igdb::{Hit, Igdb, OnlinePage, Players, Shows, Size, Trouble};
pub use key::{Hidden, Key, NotAKey};
pub use online::{
    Cards, Library, Online, OnlineGame, OnlinePicture, OnlineView, Problem, Progress, Why,
};
pub use place::Place;
pub use vault::{Locked, Vault};

/// What SUL knows from the internet, kept in `folder`, with the real way there and the real safe place for the key. Both are Windows'
/// own, so on any other system there are none.
pub fn system(folder: &Path) -> sul_core::Result<Online> {
    #[cfg(windows)]
    {
        let net = windows_client::WindowsClient::new(windows_client::PATIENCE);
        let vault = windows_vault::WindowsVault::new("SUL: IGDB");
        Online::open(folder, Arc::new(net), Box::new(vault))
    }
    #[cfg(not(windows))]
    offline(folder)
}

/// The same without any way to the internet, and without a place for a key.
pub fn offline(folder: &Path) -> sul_core::Result<Online> {
    Online::open(folder, Arc::new(Nowhere), Box::new(Nowhere))
}

struct Nowhere;

impl Internet for Nowhere {
    fn ask(&self, _: &Question<'_>) -> Result<Answer, NoAnswer> {
        Err(NoAnswer::NotHere)
    }
}

impl Vault for Nowhere {
    fn read(&self) -> Result<Option<Key>, Locked> {
        Err(Locked::NotHere)
    }

    fn write(&self, _: &Key) -> Result<(), Locked> {
        Err(Locked::NotHere)
    }

    fn remove(&self) -> Result<(), Locked> {
        Err(Locked::NotHere)
    }
}
