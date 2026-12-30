//! Pictures of games that are already on this PC: the ones Steam keeps for its own library, and a file the owner chose.
//!
//! SUL copies none and fetches none. It reads the one picture that a card shows, and hands it on only when it really is a picture.

use std::cmp::Reverse;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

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
        self.found(app)
            .into_iter()
            .filter(|one| one.shape != Shape::Background)
            .find_map(|one| read(&one.path))
    }

    /// Every picture of a game that would do for its card, the best first, and each of them once.
    pub fn all(&self, app: u32) -> Vec<SteamPicture> {
        let mut all: Vec<(SteamPicture, Vec<u8>)> = Vec::new();
        for one in self.found(app) {
            let Some(bytes) = read(&one.path) else {
                continue;
            };
            if all.iter().all(|(_, known)| *known != bytes) {
                all.push((one, bytes));
            }
        }
        let small: Vec<_> = all
            .iter()
            .filter_map(|(one, _)| Some(one.path.with_file_name(smaller(&one.path)?)))
            .collect();
        let all = all.into_iter().map(|(one, _)| one);
        all.filter(|one| !small.contains(&one.path)).collect()
    }

    /// The file of the picture that [`SteamPictures::all`] calls `name`.
    pub fn named(&self, app: u32, name: &str) -> Option<PathBuf> {
        let mut found = self.found(app).into_iter();
        found.find(|one| one.name == name).map(|one| one.path)
    }

    /// The pictures of a game by their names alone, the best first. The ones that the person chose come before Steam's own.
    fn found(&self, app: u32) -> Vec<SteamPicture> {
        let chosen = self.chosen.iter().flat_map(|folder| chosen(folder, app));
        let kept = kept(&self.kept.join(app.to_string()));
        let mut found: Vec<_> = chosen.chain(kept).collect();
        found.sort_by_key(|one| one.shape);
        found
    }
}

/// One of the pictures that Steam has of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamPicture {
    /// Tells it apart from the game's other pictures.
    pub name: String,
    pub shape: Shape,
    pub path: PathBuf,
}

/// What a picture was made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    Upright,
    Wide,
    Background,
}

/// Where the pictures lie that the person chose for a game in Steam. Most of these files are not there.
fn chosen(folder: &Path, app: u32) -> Vec<SteamPicture> {
    let mut places = Vec::new();
    for (ending, shape) in [
        ("p", Shape::Upright),
        ("", Shape::Wide),
        ("_hero", Shape::Background),
    ] {
        for kind in ["png", "jpg", "jpeg", "webp"] {
            let file = format!("{app}{ending}.{kind}");
            let path = folder.join(&file);
            let name = format!("grid/{file}");
            places.push(SteamPicture { name, shape, path });
        }
    }
    places
}

/// The pictures in the folder of one game, the newest first. For newer games they lie in folders of their own.
fn kept(game: &Path) -> Vec<SteamPicture> {
    let (folders, mut found): (Vec<_>, Vec<_>) = entries(game).partition(|e| e.is_dir);
    for folder in folders.iter().take(MAX_FOLDERS) {
        found.extend(entries(&folder.path));
    }
    found.sort_by(|a, b| (Reverse(a.modified), &a.path).cmp(&(Reverse(b.modified), &b.path)));
    found
        .into_iter()
        .filter_map(|e| {
            let shape = shape(e.path.file_name()?.to_str()?)?;
            let parts: Option<Vec<_>> = e
                .path
                .strip_prefix(game)
                .ok()?
                .iter()
                .map(|part| part.to_str())
                .collect();
            let name = parts?.join("/");
            let path = e.path;
            Some(SteamPicture { name, shape, path })
        })
        .collect()
}

/// What Steam uses a picture for, told by its name, which can end in a language. The game's logo and its blurred background are no
/// pictures for a card.
fn shape(name: &str) -> Option<Shape> {
    let starts = |with: &str| name.starts_with(with);
    if starts("library_600x900") || starts("library_capsule") {
        Some(Shape::Upright)
    } else if starts("library_header") || starts("header") {
        Some(Shape::Wide)
    } else if starts("library_hero") && !starts("library_hero_blur") {
        Some(Shape::Background)
    } else {
        None
    }
}

/// The name of the same picture in half the size, if this is the large one.
fn smaller(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    name.contains("_2x").then(|| name.replacen("_2x", "", 1))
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

/// How many bytes tell what a picture is.
const FIRST_BYTES: u64 = 12;

/// Whether [`read`] gives this file. Only its first bytes are read, so a folder full of large pictures is listed at once.
pub fn can_be_shown(path: &Path) -> bool {
    let first = || {
        let file = File::open(path).ok()?;
        let about = file.metadata().ok()?;
        let fits = about.is_file() && about.len() <= MAX_BYTES;
        let mut first = Vec::new();
        file.take(FIRST_BYTES).read_to_end(&mut first).ok()?;
        fits.then_some(first)
    };
    first().is_some_and(|first| is_picture(&first))
}

/// Told by its first bytes, never by its name.
pub fn is_picture(bytes: &[u8]) -> bool {
    ending(bytes).is_some()
}

/// How the name of a file with this picture ends.
pub fn ending(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\xFF\xD8\xFF") {
        Some("jpg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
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

        /// The names of the pictures that the owner can choose from.
        fn offers(&self) -> Vec<String> {
            let all = SteamPictures::new(self.dir.path(), Some(77)).all(APP);
            for one in &all {
                assert!(read(&one.path).is_some(), "{one:?}");
            }
            all.into_iter().map(|one| one.name).collect()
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
    fn every_picture_that_would_do_for_a_card_can_be_chosen_the_best_first() {
        let steam = Steam::new();
        assert_eq!(steam.offers(), [""; 0]);
        for name in [
            "logo.png",
            "library_hero.jpg",
            "library_hero_blur.jpg",
            "header.jpg",
        ] {
            steam.keeps(name);
        }
        steam.keeps(&format!("{HASH}/library_600x900.jpg"));
        steam.keeps(&format!("{HASH}/{OTHER_HASH}.jpg"));
        for name in [
            "553850_logo.png",
            "553850_hero.png",
            "553850.png",
            "553850p.png",
        ] {
            steam.put(&format!("userdata/77/config/grid/{name}"), &jpeg(name));
        }
        steam.put("userdata/78/config/grid/553850p.png", &jpeg("of another"));
        assert_eq!(
            steam.offers(),
            [
                "grid/553850p.png",
                &format!("{HASH}/library_600x900.jpg"),
                "grid/553850.png",
                "header.jpg",
                "grid/553850_hero.png",
                "library_hero.jpg",
            ]
        );
    }

    #[test]
    fn what_the_person_chose_in_steam_can_be_any_kind_of_picture() {
        for kind in ["png", "jpg", "jpeg", "webp"] {
            let steam = Steam::new();
            let name = format!("grid/553850p.{kind}");
            steam.put(&format!("userdata/77/config/{name}"), &jpeg("chosen"));
            assert_eq!(steam.offers(), [name]);
        }
    }

    #[test]
    fn the_same_picture_can_be_chosen_only_once() {
        let steam = Steam::new();
        steam.put(
            &format!("appcache/librarycache/{APP}/library_hero.jpg"),
            &jpeg("small"),
        );
        steam.put(
            &format!("appcache/librarycache/{APP}/library_hero_2x.jpg"),
            &jpeg("the same, but larger"),
        );
        made(&steam.keeps("header.jpg"), 5);
        let copy = format!("appcache/librarycache/{APP}/{HASH}/library_header.jpg");
        made(&steam.put(&copy, &jpeg("header.jpg")), 9);
        assert_eq!(steam.offers(), ["header.jpg", "library_hero_2x.jpg"]);
        steam.put(
            &format!("appcache/librarycache/{APP}/library_hero_2x.jpg"),
            b"half of it",
        );
        assert_eq!(steam.offers(), ["header.jpg", "library_hero.jpg"]);
    }

    #[test]
    fn a_picture_is_found_again_by_its_name_and_nothing_else_is() {
        let steam = Steam::new();
        let kept = steam.keeps(&format!("{HASH}/library_600x900.jpg"));
        steam.keeps("logo.png");
        steam.put(
            "appcache/librarycache/570/library_600x900.jpg",
            &jpeg("of another game"),
        );
        let pictures = SteamPictures::new(steam.dir.path(), Some(77));
        let name = format!("{HASH}/library_600x900.jpg");
        assert_eq!(pictures.named(APP, &name), Some(kept));
        for other in ["logo.png", "../570/library_600x900.jpg", ""] {
            assert_eq!(pictures.named(APP, other), None, "{other}");
        }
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
        assert_eq!(steam.offers(), [""; 0]);
        steam.keeps("header.jpg");
        assert_eq!(steam.shows().as_deref(), Some("header.jpg"));
        assert_eq!(steam.offers(), ["header.jpg"]);
    }

    #[test]
    fn only_whole_pictures_of_a_sensible_size_are_read() {
        let steam = Steam::new();
        let png = steam.put("a", b"\x89PNG\r\n\x1a\n and more");
        let webp = steam.put("b", b"RIFF\x10\0\0\0WEBPVP8 ");
        let read = |path: &Path| {
            let whole = read(path);
            assert_eq!(can_be_shown(path), whole.is_some(), "{path:?}");
            whole
        };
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
