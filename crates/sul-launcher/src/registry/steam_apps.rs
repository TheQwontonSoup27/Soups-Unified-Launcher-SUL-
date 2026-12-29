//! What Steam itself says about its games: the name, whether it is a program, and whether it is for adults.
//!
//! Since the end of 2026 Steam keeps this in 256 files, `appcache/appinfo/appinfo_00.vdf` to `appinfo_ff.vdf`, for everything the
//! account owns or has looked at, so also for games that are not installed. Valve does not describe the files; the project
//! SteamAppInfo does (see `LINKS.md`). A file that is laid out in another way gives no names, never wrong ones. Nothing is written.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// What the first four bytes of a file say about how it is laid out.
const LAYOUT: u32 = 0x0756_442A;
const FILES: u32 = 256;
/// Eleven numbers.
const HEADER: usize = 44;
/// The kinds "application" and "tool", as bits.
const PROGRAM: u32 = 2 | 4;
/// Steam's marks "adult only sexual content" and "frequent nudity or sexual content".
const FOR_ADULTS: [u32; 2] = [3, 4];

/// What Steam says about one of its games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SteamApp {
    pub name: String,
    /// It is a program or a tool, not a game.
    pub program: bool,
    pub adult: bool,
}

/// Steam's lists on this PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamApps(PathBuf);

impl SteamApps {
    /// `steam` is the folder Steam is installed in.
    pub fn new(steam: &Path) -> Self {
        Self(steam.join("appcache").join("appinfo"))
    }

    /// What the lists say about these games. Those they do not know are missing from the answer.
    pub fn find(&self, wanted: impl IntoIterator<Item = u32>) -> BTreeMap<u32, SteamApp> {
        let mut files: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for app in wanted {
            files.entry(file_of(app)).or_default().push(app);
        }
        let mut found = BTreeMap::new();
        for (number, wanted) in files {
            let path = self.0.join(format!("appinfo_{number:02x}.vdf"));
            match File::open(&path).and_then(|mut file| read(&mut file, number, &wanted)) {
                Ok(apps) => found.extend(apps),
                Err(error) => {
                    tracing::debug!(file = %path.display(), %error, "Steam's list of games could not be read");
                }
            }
        }
        found
    }
}

/// The number of the file that holds a game: Steam mixes the bits of the game's number, so that the files get equally long.
fn file_of(app: u32) -> u32 {
    let mut h = app;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h % FILES
}

/// First eleven numbers, then the index with one entry for each game, then the words that are used as keys, then the games.
fn read(
    file: &mut (impl Read + Seek),
    number: u32,
    wanted: &[u32],
) -> Result<Vec<(u32, SteamApp)>> {
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    let mut fields = Bytes(&header);
    let mut field = || fields.number().unwrap_or(0);
    let [
        layout,
        _universe,
        this,
        files,
        games,
        index,
        _words,
        words,
        ..,
    ] = std::array::from_fn::<_, 11, _>(|_| field());
    if (layout, this, files) != (LAYOUT, number, FILES) {
        return Err(other("this is not the file it should be"));
    }
    let tables = u64::from(index) + u64::from(words);
    let mut bytes = Vec::new();
    file.take(tables).read_to_end(&mut bytes)?;
    let (index, words) = bytes
        .split_at_checked(index as usize)
        .ok_or_else(|| other("it ends too early"))?;
    let words: Vec<_> = words.split(|b| *b == 0).collect();

    let mut index = Bytes(index);
    let mut found = Vec::new();
    for _ in 0..games {
        let entry = index.entry().ok_or_else(|| other("its index is broken"))?;
        if !wanted.contains(&entry.app) {
            continue;
        }
        file.seek(SeekFrom::Start(
            HEADER as u64 + tables + u64::from(entry.at),
        ))?;
        let mut values = Vec::new();
        let size = file.take(u64::from(entry.size)).read_to_end(&mut values)?;
        if size != entry.size as usize {
            return Err(other("it ends too early"));
        }
        if let Some(app) = describe(Bytes(&values), &words, entry.kind) {
            found.push((entry.app, app));
        }
    }
    Ok(found)
}

fn other(why: &str) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

/// Where a game is in the file, and what kind of thing it is.
struct Entry {
    app: u32,
    at: u32,
    size: u32,
    kind: u32,
}

/// Bytes that are read one after the other. `None` when there are not enough.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (these, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(these)
    }

    fn number(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    /// Text ends with a zero.
    fn text(&mut self) -> Option<&'a [u8]> {
        let end = self.0.iter().position(|b| *b == 0)?;
        let text = self.take(end);
        self.take(1)?;
        text
    }

    fn entry(&mut self) -> Option<Entry> {
        let (app, at, size) = (self.number()?, self.number()?, self.number()?);
        // The size of the rest, the number and time of the last change, a key, a mark, and the sum of the text.
        self.take(4 + 4 + 4 + 8 + 1 + 20)?;
        let kind = self.number()?;
        // The game it belongs to, and a mark.
        self.take(4 + 1)?;
        let extras = self.number()? as usize;
        self.take(extras.checked_mul(4)?)?;
        // Whether it is out, three times, a mark, and the countries that this is about.
        self.take(3 * 4 + 1)?;
        self.text()?;
        Some(Entry {
            app,
            at,
            size,
            kind,
        })
    }
}

/// The values of one game are blocks in blocks. The name and Steam's marks are in the block "common".
fn describe(mut values: Bytes, words: &[&[u8]], kind: u32) -> Option<SteamApp> {
    // The sum of what follows.
    values.take(20)?;
    let mut blocks: Vec<&[u8]> = Vec::new();
    let (mut name, mut adult) = (None, false);
    while let Some([sort]) = values.take(1) {
        if *sort == 8 {
            // A block ends. The last one is the end of it all.
            if blocks.pop().is_none() {
                break;
            }
            continue;
        }
        let key = *words.get(values.number()? as usize)?;
        // Blocks further in can have the same names.
        let in_common = blocks.len() <= 2 && blocks.ends_with(&[b"common"]);
        match sort {
            0 => blocks.push(key),
            1 => {
                let text = values.text()?;
                if in_common && key == b"name" {
                    name = Some(String::from_utf8_lossy(text));
                }
            }
            2 => {
                let number = values.number()?;
                adult |= blocks.ends_with(&[b"common", b"content_descriptors"])
                    && FOR_ADULTS.contains(&number);
            }
            3 | 4 | 6 => _ = values.take(4)?,
            7 | 10 => _ = values.take(8)?,
            _ => return None,
        }
    }
    Some(SteamApp {
        name: name?.trim().to_owned(),
        program: kind & PROGRAM != 0,
        adult,
    })
}

/// Steam's files with made-up games.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    const WORDS: [&str; 10] = [
        "appinfo",
        "appid",
        "common",
        "type",
        "name",
        "content_descriptors",
        "0",
        "1",
        "config",
        "size",
    ];

    /// One value: its sort, its key, and what it holds.
    fn value(sort: u8, key: &str, holds: &[u8]) -> Vec<u8> {
        let key = WORDS.iter().position(|word| *word == key).unwrap() as u32;
        [&[sort], &key.to_le_bytes()[..], holds].concat()
    }

    fn text(key: &str, text: &str) -> Vec<u8> {
        value(1, key, &[text.as_bytes(), &[0]].concat())
    }

    fn number(key: &str, number: u32) -> Vec<u8> {
        value(2, key, &number.to_le_bytes())
    }

    fn block(key: &str, inside: &[Vec<u8>]) -> Vec<u8> {
        value(0, key, &[inside.concat(), vec![8]].concat())
    }

    /// The values of a game, with others that look like the ones SUL reads.
    fn values(app: u32, name: &str, mark: u32) -> Vec<u8> {
        let common = [
            value(3, "size", &[1; 4]),
            value(7, "size", &[1; 8]),
            value(10, "size", &[1; 8]),
            text("name", name),
            text("type", "Game"),
            number("0", 3),
            block("content_descriptors", &[number("0", mark), number("1", 5)]),
        ];
        let config = [
            text("name", "Not this"),
            block("common", &[text("name", "Nor this")]),
        ];
        block(
            "appinfo",
            &[
                number("appid", app),
                block("config", &config),
                block("common", &common),
                block("config", &config),
            ],
        )
    }

    /// One game: its number, its kind, its name and one of Steam's marks.
    pub type Made = (u32, u32, &'static str, u32);

    /// A file as Steam writes it, with these games.
    pub fn file(number_of_file: u32, games: &[Made]) -> Vec<u8> {
        let (mut index, mut data) = (Vec::new(), Vec::new());
        for (app, kind, name, mark) in games {
            let entry = [vec![7; 20], values(*app, name, *mark), vec![8]].concat();
            for n in [*app, data.len() as u32, entry.len() as u32, 74, 1, 2] {
                index.extend(n.to_le_bytes());
            }
            index.extend([9; 8 + 1 + 20]);
            index.extend(kind.to_le_bytes());
            index.extend([0; 4 + 1]);
            // Two extras, to see that they are passed over.
            index.extend([2, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2]);
            index.extend([0; 3 * 4 + 1]);
            index.extend(b"CA US\0");
            data.extend(entry);
        }
        let words: Vec<u8> = WORDS
            .iter()
            .flat_map(|w| [w.as_bytes(), &[0]].concat())
            .collect();
        let sizes = [
            games.len(),
            index.len(),
            WORDS.len(),
            words.len(),
            data.len(),
        ];
        let header = [LAYOUT, 1, number_of_file, FILES]
            .into_iter()
            .chain(sizes.map(|n| n as u32))
            .chain([0, 0]);
        let header: Vec<u8> = header.flat_map(u32::to_le_bytes).collect();
        [header, index, words, data].concat()
    }

    /// Put these games into Steam's lists in the folder `steam`.
    pub fn write(steam: &Path, games: &[Made]) -> SteamApps {
        let apps = SteamApps::new(steam);
        std::fs::create_dir_all(&apps.0).unwrap();
        let mut files: BTreeMap<u32, Vec<Made>> = BTreeMap::new();
        for game in games {
            files.entry(file_of(game.0)).or_default().push(*game);
        }
        for (number, games) in files {
            let path = apps.0.join(format!("appinfo_{number:02x}.vdf"));
            std::fs::write(path, file(number, &games)).unwrap();
        }
        apps
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn app(name: &str, program: bool, adult: bool) -> SteamApp {
        SteamApp {
            name: name.into(),
            program,
            adult,
        }
    }

    /// The first pair was seen in a real file.
    #[test]
    fn the_number_of_a_game_leads_to_its_file() {
        let files = [8500, 480, 553_850].map(file_of);
        assert_eq!(files, [0, 169, 246]);
    }

    #[test]
    fn steam_says_what_a_game_is_called_and_what_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let made = [
            (480, 1, "Spacewar", 5),
            (553_850, 1, " Ünder the Séa ", 1),
            (10, 2, "A Program", 0),
            (20, 4, "A Tool", 2),
            (30, 1, "Grown Up", 3),
            (40, 8, "Grown Up Too", 4),
        ];
        let apps = fake::write(dir.path(), &made);
        let expected = BTreeMap::from([
            (480, app("Spacewar", false, false)),
            (553_850, app("Ünder the Séa", false, false)),
            (10, app("A Program", true, false)),
            (20, app("A Tool", true, false)),
            (30, app("Grown Up", false, true)),
            (40, app("Grown Up Too", false, true)),
        ]);
        assert_eq!(apps.find(made.map(|m| m.0)), expected);
        assert_eq!(
            apps.find([480, 99]).len(),
            1,
            "only what was asked for and is known"
        );
        assert_eq!(apps.find([]), BTreeMap::new());
    }

    #[test]
    fn games_in_one_file_are_told_apart() {
        let made = [(1, 1, "One", 0), (2, 1, "Two", 0), (3, 2, "Three", 0)];
        let file = fake::file(7, &made);
        let found = |wanted: &[u32]| read(&mut Cursor::new(&file), 7, wanted).unwrap();
        assert_eq!(found(&[2]), [(2, app("Two", false, false))]);
        assert_eq!(found(&[3, 1]).len(), 2);
    }

    #[test]
    fn a_file_that_is_laid_out_in_another_way_gives_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            SteamApps::new(dir.path()).find([480]),
            BTreeMap::new(),
            "no file"
        );

        let good = fake::file(7, &[(480, 1, "Spacewar", 0)]);
        let read_as = |bytes: &[u8], number| read(&mut Cursor::new(bytes), number, &[480]);
        assert_eq!(read_as(&good, 7).unwrap().len(), 1);
        assert!(read_as(&good, 8).is_err(), "the file of other games");
        for at in [0, 12] {
            let mut newer = good.clone();
            newer[at] += 1;
            assert!(read_as(&newer, 7).is_err(), "another layout: {at}");
        }
    }

    /// Steam can be writing the file, and a disk can have holes in it.
    #[test]
    fn a_broken_file_never_stops_sul_and_never_gives_a_name_that_is_not_there() {
        let good = fake::file(7, &[(480, 1, "Spacewar", 0)]);
        let read_as = |bytes: &[u8]| read(&mut Cursor::new(bytes), 7, &[480]).unwrap_or_default();
        for end in 0..good.len() {
            assert_eq!(read_as(&good[..end]), [], "cut off after {end} bytes");
        }
        for at in 0..good.len() {
            for wrong in [0x00, 0x01, 0x08, 0x7F, 0xFF] {
                let mut broken = good.clone();
                broken[at] = wrong;
                read_as(&broken);
            }
        }
    }
}
