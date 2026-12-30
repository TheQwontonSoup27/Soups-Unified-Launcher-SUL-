//! Pictures of games that are already on this PC: the ones Steam keeps for its own library, and a file the owner chose.
//!
//! SUL copies none and fetches none. It reads the one picture that a card shows, and hands it on only when it really is a picture.

use std::cmp::Reverse;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The largest picture that is read: 20 MiB. The largest that Steam keeps is about half a megabyte.
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;
/// A game has one or two folders with newer pictures; no more than this many are looked at.
const MAX_FOLDERS: usize = 16;

/// The pictures that Steam keeps on this PC. Valve does not describe the folder; how it is laid out was seen in other programs that
/// read it (`LINKS.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamPictures {
    /// Steam's own, in a folder for each game.
    kept: PathBuf,
    /// The ones that the person chose in Steam instead.
    chosen: Option<PathBuf>,
}

impl SteamPictures {
    /// `steam` is the folder Steam is installed in, `account` the one whose choice of pictures counts.
    pub fn new(steam: &Path, account: Option<u32>) -> Self {
        let of_account = |id: u32| steam.join("userdata").join(id.to_string());
        Self {
            kept: steam.join("appcache").join("librarycache"),
            chosen: account.map(|id| of_account(id).join("config").join("grid")),
        }
    }

    /// The picture of a game: the upright one, or the wide one when Steam has no upright one.
    pub fn of(&self, app: u32) -> Option<Vec<u8>> {
        let chosen = self.chosen.iter().flat_map(|folder| {
            ["png", "jpg", "jpeg", "webp"].map(|kind| folder.join(format!("{app}p.{kind}")))
        });
        chosen
            .chain(kept(&self.kept.join(app.to_string())))
            .find_map(|path| read(&path))
    }
}

/// The pictures in the folder of one game, the best first. For newer games they lie in folders of their own.
fn kept(game: &Path) -> Vec<PathBuf> {
    let (folders, mut found): (Vec<_>, Vec<_>) = entries(game).partition(|e| e.is_dir);
    for folder in folders.iter().take(MAX_FOLDERS) {
        found.extend(entries(&folder.path));
    }
    let mut ranked: Vec<_> = found
        .into_iter()
        .filter_map(|e| Some((rank(&e.path)?, Reverse(e.modified), e.path)))
        .collect();
    ranked.sort();
    ranked.into_iter().map(|(_, _, path)| path).collect()
}

/// Upright pictures come before wide ones. The names can end in a language.
fn rank(path: &Path) -> Option<u8> {
    let name = path.file_name()?.to_str()?;
    let starts = |with: &str| name.starts_with(with);
    if starts("library_600x900") || starts("library_capsule") {
        Some(0)
    } else if starts("library_header") || starts("header") {
        Some(1)
    } else {
        None
    }
}

struct Entry {
    path: PathBuf,
    is_dir: bool,
    modified: Option<SystemTime>,
}

fn entries(folder: &Path) -> impl Iterator<Item = Entry> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let about = e.metadata().ok()?;
            Some(Entry {
                path: e.path(),
                is_dir: about.is_dir(),
                modified: about.modified().ok(),
            })
        })
}

/// The whole file, if it is a picture that the page can show and not too large.
pub fn read(path: &Path) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let about = file.metadata().ok()?;
    if !about.is_file() || about.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(about.len() as usize);
    file.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    is_picture(&bytes).then_some(bytes)
}

/// Told by its first bytes, never by its name.
pub fn is_picture(bytes: &[u8]) -> bool {
    let jpeg = bytes.starts_with(b"\xFF\xD8\xFF");
    let png = bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    let webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    jpeg || png || webp
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const APP: u32 = 553_850;
    const HASH: &str = "0123456789abcdef0123456789abcdef01234567";
    const OTHER_HASH: &str = "ffffffffffffffffffffffffffffffffffffffff";

    /// The first bytes of a JPEG, and a word that tells the pictures of a test apart.
    fn jpeg(word: &str) -> Vec<u8> {
        [b"\xFF\xD8\xFF\xE0", word.as_bytes()].concat()
    }

    struct Steam {
        dir: tempfile::TempDir,
    }

    impl Steam {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn put(&self, path: &str, bytes: &[u8]) -> PathBuf {
            let path = self.dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, bytes).unwrap();
            path
        }

        /// A picture in the folder that Steam has for the game.
        fn keeps(&self, name: &str) -> PathBuf {
            self.put(&format!("appcache/librarycache/{APP}/{name}"), &jpeg(name))
        }

        /// The word in the picture that SUL shows for the game.
        fn shows(&self) -> Option<String> {
            let picture = SteamPictures::new(self.dir.path(), Some(77)).of(APP)?;
            Some(String::from_utf8(picture[4..].to_vec()).unwrap())
        }
    }

    fn made(path: &Path, days_ago: u64) {
        let time = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
        fs::File::options()
            .write(true)
            .open(path)
            .and_then(|file| file.set_modified(time))
            .unwrap();
    }

    #[test]
    fn the_upright_picture_is_shown_and_not_the_other_ones() {
        let steam = Steam::new();
        for name in ["header.jpg", "library_hero.jpg", "logo.png"] {
            steam.keeps(name);
        }
        made(&steam.keeps("library_600x900.jpg"), 9);
        assert_eq!(steam.shows().as_deref(), Some("library_600x900.jpg"));
    }

    #[test]
    fn a_newer_game_has_its_pictures_one_folder_deeper() {
        let steam = Steam::new();
        steam.keeps("header.jpg");
        steam.keeps(&format!("{HASH}/library_capsule.jpg"));
        assert_eq!(
            steam.shows().unwrap(),
            format!("{HASH}/library_capsule.jpg")
        );
    }

    #[test]
    fn of_two_pictures_the_newer_one_is_shown() {
        let steam = Steam::new();
        let first = steam.keeps(&format!("{HASH}/library_600x900.jpg"));
        let second = steam.keeps(&format!("{OTHER_HASH}/library_600x900.jpg"));
        made(&first, 1);
        made(&second, 9);
        assert!(steam.shows().unwrap().starts_with(HASH));
        made(&first, 10);
        assert!(steam.shows().unwrap().starts_with(OTHER_HASH));
    }

    #[test]
    fn the_wide_picture_is_shown_when_there_is_no_upright_one() {
        let steam = Steam::new();
        steam.keeps("library_hero.jpg");
        steam.keeps("logo.png");
        assert_eq!(steam.shows(), None);
        let old = steam.keeps("header.jpg");
        assert_eq!(steam.shows().as_deref(), Some("header.jpg"));
        made(&old, 1);
        steam.keeps(&format!("{HASH}/library_header.jpg"));
        assert_eq!(steam.shows().unwrap(), format!("{HASH}/library_header.jpg"));
    }

    #[test]
    fn a_picture_that_was_chosen_in_steam_comes_first() {
        let steam = Steam::new();
        steam.keeps("library_600x900.jpg");
        steam.put(
            "userdata/78/config/grid/553850p.png",
            &jpeg("of someone else"),
        );
        steam.put("userdata/77/config/grid/553850.png", &jpeg("wide"));
        steam.put("userdata/77/config/grid/553850_hero.png", &jpeg("hero"));
        steam.put(
            "userdata/77/config/grid/1553850p.png",
            &jpeg("of another game"),
        );
        assert_eq!(steam.shows().as_deref(), Some("library_600x900.jpg"));
        steam.put("userdata/77/config/grid/553850p.jpg", &jpeg("chosen"));
        assert_eq!(steam.shows().as_deref(), Some("chosen"));

        let nobody = SteamPictures::new(steam.dir.path(), None);
        assert_eq!(nobody.of(APP).unwrap(), jpeg("library_600x900.jpg"));
    }

    #[test]
    fn a_file_that_is_no_picture_is_passed_over() {
        let steam = Steam::new();
        assert_eq!(steam.shows(), None, "Steam has no folder for the game");
        steam.put(
            &format!("appcache/librarycache/{APP}/library_600x900.jpg"),
            b"<html>",
        );
        assert_eq!(steam.shows(), None);
        fs::create_dir_all(
            steam
                .dir
                .path()
                .join(format!("appcache/librarycache/{APP}/library_capsule.jpg")),
        )
        .unwrap();
        assert_eq!(steam.shows(), None);
        steam.keeps("header.jpg");
        assert_eq!(steam.shows().as_deref(), Some("header.jpg"));
    }

    #[test]
    fn only_whole_pictures_of_a_sensible_size_are_read() {
        let steam = Steam::new();
        let png = steam.put("a", b"\x89PNG\r\n\x1a\n and more");
        let webp = steam.put("b", b"RIFF\x10\0\0\0WEBPVP8 ");
        assert!(read(&png).is_some());
        assert!(read(&webp).is_some());
        for (name, bytes) in [
            ("gif", &b"GIF89a"[..]),
            ("svg", b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
            ("wav", b"RIFF\x10\0\0\0WAVEfmt "),
            ("short", b"\xFF\xD8"),
            ("empty", b""),
        ] {
            assert_eq!(read(&steam.put(name, bytes)), None, "{name}");
        }
        assert_eq!(read(&steam.dir.path().join("gone")), None);
        assert_eq!(read(steam.dir.path()), None, "a folder");

        let large = steam.put("large", &jpeg(""));
        let grow = |size| {
            let file = fs::File::options().write(true).open(&large).unwrap();
            file.set_len(size).unwrap();
        };
        grow(MAX_BYTES);
        assert_eq!(read(&large).unwrap().len() as u64, MAX_BYTES);
        grow(MAX_BYTES + 1);
        assert_eq!(read(&large), None);
    }
}
