//! The pictures that the owner gave their games: a folder for each game, which they can open and fill themselves.
//!
//! SUL puts pictures there and reads them. It never deletes one.

use std::cmp::Reverse;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sha2::{Digest, Sha256};
use sul_core::fsops::{ProtectedRoots, atomic_write};
use sul_core::storage::validate_game_id;
use sul_core::{Error, Result};

use crate::pictures::{self, MAX_BYTES};

/// No more pictures of one game than this are listed.
pub const MAX_LISTED: usize = 200;

/// The folders with the pictures that the owner gave their games.
#[derive(Debug, Clone)]
pub struct OwnPictures {
    folder: PathBuf,
}

/// What is in the folder of a game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InFolder {
    /// The names of the pictures, the newest first.
    pub pictures: Vec<String>,
    /// How many files are there that SUL cannot show.
    pub others: usize,
}

impl OwnPictures {
    /// `beside` is the folder in which SUL keeps its files.
    pub fn new(beside: &Path) -> Self {
        Self {
            folder: beside.join("pictures"),
        }
    }

    /// The folder of a game, made when it is not there yet.
    pub fn folder(&self, game_id: &str) -> Result<PathBuf> {
        let folder = self.of(game_id)?;
        fs::create_dir_all(&folder).map_err(|source| Error::Io {
            path: folder.clone(),
            source,
        })?;
        Ok(folder)
    }

    /// The pictures of a game, whoever put them there.
    pub fn list(&self, game_id: &str) -> Result<InFolder> {
        let folder = self.of(game_id)?;
        let files = match fs::read_dir(&folder) {
            Ok(files) => files,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(InFolder::default()),
            Err(source) => {
                return Err(Error::Io {
                    path: folder,
                    source,
                });
            }
        };
        let (mut found, mut others) = (Vec::new(), 0);
        for file in files.flatten() {
            let Ok(about) = file.metadata() else {
                continue;
            };
            let name = file.file_name().into_string();
            if !about.is_file() || name.as_deref().is_ok_and(is_no_matter) {
                continue;
            }
            match name {
                Ok(name) if pictures::can_be_shown(&file.path()) => {
                    found.push((Reverse(came(&about)), name));
                }
                _ => others += 1,
            }
        }
        found.sort();
        found.truncate(MAX_LISTED);
        Ok(InFolder {
            pictures: found.into_iter().map(|(_, name)| name).collect(),
            others,
        })
    }

    /// The file of a picture that [`OwnPictures::list`] names. Nothing else has one.
    pub fn named(&self, game_id: &str, name: &str) -> Option<PathBuf> {
        let listed = self.list(game_id).ok()?.pictures;
        let found = listed.iter().any(|one| one == name);
        found.then(|| self.of(game_id).ok().map(|folder| folder.join(name)))?
    }

    /// The name of a file, if it lies in the folder of this game.
    pub fn name_of(&self, game_id: &str, file: &Path) -> Option<String> {
        let folder = self.of(game_id).ok()?.canonicalize().ok()?;
        let of_the_game = file.parent()?.canonicalize().ok()? == folder;
        let name = file.file_name()?.to_str()?;
        of_the_game.then(|| name.to_owned())
    }

    /// Put a picture into the folder of a game, and give its name there. The same picture always gets the same name.
    pub fn add(&self, game_id: &str, bytes: &[u8]) -> Result<String> {
        let ending = pictures::ending(bytes).ok_or_else(no_picture)?;
        let print = Sha256::digest(bytes);
        let print: String = print.iter().take(8).map(|b| format!("{b:02x}")).collect();
        let name = format!("{print}.{ending}");
        self.write(game_id, &name, bytes)?;
        Ok(name)
    }

    /// Keep a picture of another place in the folder of a game, under the name it has there. A newer one takes its place.
    pub fn keep(&self, game_id: &str, place: &str, name: &str, bytes: &[u8]) -> Result<PathBuf> {
        self.write(game_id, &kept_as(place, name), bytes)
    }

    fn write(&self, game_id: &str, name: &str, bytes: &[u8]) -> Result<PathBuf> {
        let path = self.of(game_id)?.join(name);
        if !pictures::is_picture(bytes) {
            return Err(no_picture());
        }
        if bytes.len() as u64 > MAX_BYTES {
            return Err(Error::Invalid(
                "this picture is larger than 20 MB, and SUL shows none that large".into(),
            ));
        }
        atomic_write(&ProtectedRoots::new(), &path, bytes)?;
        Ok(path)
    }

    fn of(&self, game_id: &str) -> Result<PathBuf> {
        validate_game_id(game_id)?;
        Ok(self.folder.join(game_id))
    }
}

/// What [`OwnPictures::keep`] calls a picture.
pub fn kept_as(place: &str, name: &str) -> String {
    format!("{place}-{}", name.replace(['/', '\\'], "-"))
}

fn no_picture() -> Error {
    Error::Invalid("this is not a picture that SUL can show: a PNG, JPEG or WebP file".into())
}

/// When a file came here or was last changed. One that is copied keeps the day it was changed.
fn came(about: &fs::Metadata) -> Option<SystemTime> {
    about.created().ok().max(about.modified().ok())
}

/// What Windows puts into folders by itself, and a file that is only half written.
fn is_no_matter(name: &str) -> bool {
    let own = ["desktop.ini", "thumbs.db"];
    name.starts_with('.') || own.iter().any(|one| name.eq_ignore_ascii_case(one))
}

#[cfg(test)]
mod tests {
    use std::thread::sleep;
    use std::time::{Duration, SystemTime};

    use super::*;

    const GAME: &str = "gog-1";

    fn png(word: &str) -> Vec<u8> {
        [b"\x89PNG\r\n\x1a\n", word.as_bytes()].concat()
    }

    fn jpeg(word: &str) -> Vec<u8> {
        [b"\xFF\xD8\xFF\xE0", word.as_bytes()].concat()
    }

    struct Desk {
        dir: tempfile::TempDir,
        own: OwnPictures,
    }

    impl Desk {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let own = OwnPictures::new(dir.path());
            Self { dir, own }
        }

        /// What the owner does in the folder of the game themselves.
        fn put(&self, name: &str, bytes: &[u8], days_ago: u64) {
            let folder = self.own.folder(GAME).unwrap();
            let path = folder.join(name);
            fs::write(&path, bytes).unwrap();
            let time = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(time).unwrap();
        }

        fn listed(&self) -> Vec<String> {
            self.own.list(GAME).unwrap().pictures
        }
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let Ok(files) = fs::read_dir(folder) else {
            return Vec::new();
        };
        let name = |e: fs::DirEntry| e.file_name().into_string().unwrap();
        let mut names: Vec<_> = files.map(|e| name(e.unwrap())).collect();
        names.sort();
        names
    }

    #[test]
    fn a_picture_that_is_added_lies_in_the_games_own_folder() {
        let desk = Desk::new();
        let name = desk.own.add(GAME, &png("fan art")).unwrap();
        let path = desk.dir.path().join("pictures").join(GAME).join(&name);
        assert_eq!(fs::read(&path).unwrap(), png("fan art"));
        assert_eq!(desk.own.named(GAME, &name), Some(path));
        assert_eq!(desk.listed(), [name]);
        assert_eq!(desk.own.list("gog-2").unwrap(), InFolder::default());
    }

    #[test]
    fn the_ending_says_what_the_file_really_is() {
        let desk = Desk::new();
        for (bytes, ending) in [
            (png("a"), "png"),
            (jpeg("a"), "jpg"),
            (b"RIFF\x10\0\0\0WEBPVP8 ".to_vec(), "webp"),
        ] {
            let name = desk.own.add(GAME, &bytes).unwrap();
            assert_eq!(name.rsplit_once('.').unwrap().1, ending);
        }
    }

    #[test]
    fn the_same_picture_twice_is_one_file() {
        let desk = Desk::new();
        let first = desk.own.add(GAME, &png("a")).unwrap();
        let other = desk.own.add(GAME, &png("b")).unwrap();
        assert_ne!(first, other);
        assert_eq!(desk.own.add(GAME, &png("a")).unwrap(), first);
        assert_eq!(desk.listed().len(), 2);
    }

    #[test]
    fn what_the_owner_puts_there_is_listed_the_newest_first() {
        let desk = Desk::new();
        assert_eq!(desk.listed(), [""; 0]);
        // A file that is copied keeps the day it was last changed, so that alone does not say when it came here.
        for (name, bytes, days_ago) in [
            ("no ending", jpeg("1"), 1),
            ("Fan art (2).PNG", png("2"), 3),
            ("saved from a page.jfif", jpeg("3"), 9),
        ] {
            desk.put(name, &bytes, days_ago);
            sleep(Duration::from_millis(30));
        }
        assert_eq!(
            desk.listed(),
            ["saved from a page.jfif", "Fan art (2).PNG", "no ending"]
        );
        // One that was changed is new again.
        let changed = desk.own.folder(GAME).unwrap().join("no ending");
        fs::write(changed, png("4")).unwrap();
        assert_eq!(desk.listed()[0], "no ending");
    }

    #[test]
    fn files_that_sul_cannot_show_are_counted() {
        let desk = Desk::new();
        desk.put("moving.gif", b"GIF89a", 0);
        desk.put("only the name.png", b"words", 0);
        desk.put("empty.jpg", b"", 0);
        desk.put("large.jpg", &jpeg("large"), 0);
        let folder = desk.own.folder(GAME).unwrap();
        let large = fs::File::options()
            .write(true)
            .open(folder.join("large.jpg"))
            .unwrap();
        large.set_len(MAX_BYTES).unwrap();
        // What Windows itself puts into folders, a file that is only half written, and folders.
        for name in ["desktop.ini", "Thumbs.db", ".a.png.tmp"] {
            desk.put(name, &png(name), 0);
        }
        fs::create_dir(folder.join("older.png")).unwrap();
        let said = |pictures: &[&str], others| InFolder {
            pictures: pictures.iter().map(|&name| name.to_owned()).collect(),
            others,
        };
        assert_eq!(desk.own.list(GAME).unwrap(), said(&["large.jpg"], 3));
        large.set_len(MAX_BYTES + 1).unwrap();
        assert_eq!(desk.own.list(GAME).unwrap(), said(&[], 4));
    }

    #[test]
    fn only_a_name_from_the_list_leads_to_a_file() {
        let desk = Desk::new();
        desk.put("mine.png", &png("mine"), 0);
        desk.put("notes.txt", b"words", 0);
        let other = desk.own.add("gog-2", &png("of another")).unwrap();
        let outside = desk.dir.path().join("pictures/gog-2").join(&other);
        for name in [
            "",
            ".",
            "..",
            "notes.txt",
            "gone.png",
            &format!("../gog-2/{other}"),
            outside.to_str().unwrap(),
        ] {
            assert_eq!(desk.own.named(GAME, name), None, "{name}");
        }
        assert!(desk.own.named(GAME, "mine.png").is_some());
    }

    #[test]
    fn a_name_of_a_game_cannot_lead_out_of_the_folder() {
        let desk = Desk::new();
        for id in ["", "..", "../elsewhere", "a/b", "nul"] {
            assert!(desk.own.add(id, &png("a")).is_err(), "{id}");
            assert!(desk.own.keep(id, "steam", "a.png", &png("a")).is_err());
            assert!(desk.own.folder(id).is_err(), "{id}");
            assert!(desk.own.list(id).is_err(), "{id}");
            assert_eq!(desk.own.named(id, "a.png"), None, "{id}");
        }
        assert_eq!(files_in(desk.dir.path()), [""; 0]);
    }

    #[test]
    fn what_is_no_picture_is_not_added() {
        let desk = Desk::new();
        let mut large = png("large");
        large.resize(MAX_BYTES as usize + 1, 0);
        for (bytes, word) in [
            (&b""[..], "PNG"),
            (b"GIF89a", "PNG"),
            (b"<svg xmlns='http://www.w3.org/2000/svg'/>", "PNG"),
            (&large, "20 MB"),
        ] {
            let error = desk.own.add(GAME, bytes).unwrap_err().to_string();
            assert!(error.contains(word), "{error}");
            assert!(desk.own.keep(GAME, "igdb", "a.jpg", bytes).is_err());
        }
        assert_eq!(files_in(desk.dir.path()), [""; 0]);
        large.truncate(MAX_BYTES as usize);
        assert!(desk.own.add(GAME, &large).is_ok());
    }

    #[test]
    fn a_picture_from_elsewhere_keeps_its_name_and_a_newer_one_takes_its_place() {
        let desk = Desk::new();
        let keep = |bytes: &[u8]| {
            let name = r"0123/..\library_600x900.jpg";
            desk.own.keep(GAME, "steam", name, bytes).unwrap()
        };
        let path = keep(&jpeg("old"));
        let name = "steam-0123-..-library_600x900.jpg";
        assert_eq!(kept_as("steam", r"0123/..\library_600x900.jpg"), name);
        assert_eq!(path, desk.own.folder(GAME).unwrap().join(name));
        assert_eq!(fs::read(&path).unwrap(), jpeg("old"));
        assert_eq!(keep(&jpeg("new")), path);
        assert_eq!(fs::read(&path).unwrap(), jpeg("new"));
        assert_eq!(desk.listed(), [name]);
    }

    #[test]
    fn a_file_is_known_to_lie_in_the_folder_of_a_game() {
        let desk = Desk::new();
        let name = desk.own.add(GAME, &png("a")).unwrap();
        let folder = desk.own.folder(GAME).unwrap();
        let path = folder.join(&name);
        for path in [path.canonicalize().unwrap(), path] {
            assert_eq!(desk.own.name_of(GAME, &path).as_ref(), Some(&name));
        }
        let of_another = desk.own.folder("gog-2").unwrap().join(&name);
        for elsewhere in [
            of_another,
            desk.dir.path().join(&name),
            folder.join("deeper").join(&name),
            folder,
        ] {
            assert_eq!(desk.own.name_of(GAME, &elsewhere), None, "{elsewhere:?}");
        }
    }

    #[test]
    fn very_many_pictures_are_not_all_listed() {
        let desk = Desk::new();
        for at in 0..MAX_LISTED {
            desk.put(&format!("{at}.png"), &png("a"), 0);
        }
        sleep(Duration::from_millis(30));
        desk.put("newest.png", &png("a"), 0);
        let listed = desk.listed();
        assert_eq!(listed.len(), MAX_LISTED);
        assert_eq!(listed[0], "newest.png");
    }
}
