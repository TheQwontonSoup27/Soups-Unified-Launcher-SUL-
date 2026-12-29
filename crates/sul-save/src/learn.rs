//! Learning a game's save folder by watching it play (D-196). SUL notes which files were written while one game ran and
//! proposes a folder; it is used only after the owner confirms it. This module only turns the list of written files into
//! proposals: the watching and the asking are the caller's.
//!
//! Paths use `/` and are complete (for example `C:/Users/me/Documents/My Games/Terraria/Players/a.plr`). Names are
//! compared without regard to letter case, as Windows does; proposals keep the spelling first seen.

use std::collections::{BTreeMap, HashSet};

pub const MAX_EVENTS: usize = 100_000;
pub const MAX_PROPOSALS: usize = 5;

/// Folders that hold throw-away data, never saves.
pub const IGNORED_FOLDERS: [&str; 14] = [
    "cache",
    "caches",
    "code cache",
    "gpucache",
    "shadercache",
    "logs",
    "log",
    "temp",
    "tmp",
    "crashes",
    "crashpad",
    "crashdumps",
    "webcache",
    "dumps",
];

/// File endings that are never saves.
pub const IGNORED_ENDINGS: [&str; 6] = ["log", "tmp", "dmp", "etl", "cache", "lock"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub folder: String,
    pub files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LearnError {
    #[error("more than {MAX_EVENTS} written files")]
    TooMany,
    #[error("written file {0} has a bad path")]
    BadPath(usize),
    #[error("search folder {0} has a bad path")]
    BadRoot(usize),
    #[error("the install folder has a bad path")]
    BadInstall,
}

fn valid(p: &str) -> bool {
    !p.contains('\\')
        && !p.chars().any(char::is_control)
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

fn parts(p: &str) -> Vec<&str> {
    p.split('/').collect()
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn starts_with(path: &[&str], prefix: &[&str]) -> bool {
    path.len() >= prefix.len() && path.iter().zip(prefix).all(|(a, b)| same(a, b))
}

fn ignored_file(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| IGNORED_ENDINGS.iter().any(|i| same(e, i)))
}

struct Group {
    root: usize,
    common: Vec<String>,
    files: usize,
}

/// `roots` are the folders saves usually live under (Documents, Saved Games, the AppData folders); `install_dir` is the
/// game's own folder, which is never learned from; `written` are the files written while the game ran.
pub fn propose(
    roots: &[&str],
    install_dir: &str,
    written: &[&str],
) -> Result<Vec<Candidate>, LearnError> {
    if written.len() > MAX_EVENTS {
        return Err(LearnError::TooMany);
    }
    if let Some(i) = roots.iter().position(|r| !valid(r)) {
        return Err(LearnError::BadRoot(i));
    }
    if !valid(install_dir) {
        return Err(LearnError::BadInstall);
    }
    if let Some(i) = written.iter().position(|w| !valid(w)) {
        return Err(LearnError::BadPath(i));
    }
    let root_parts: Vec<Vec<&str>> = roots.iter().map(|r| parts(r)).collect();
    let install = parts(install_dir);
    let mut seen: HashSet<String> = HashSet::new();
    let mut groups: BTreeMap<(usize, String), Group> = BTreeMap::new();
    for w in written {
        if !seen.insert(w.to_ascii_lowercase()) {
            continue;
        }
        let p = parts(w);
        if starts_with(&p, &install) {
            continue;
        }
        let Some((ri, rp)) = root_parts
            .iter()
            .enumerate()
            .filter(|(_, rp)| starts_with(&p, rp))
            .max_by_key(|(_, rp)| rp.len())
        else {
            continue;
        };
        let rel = &p[rp.len()..];
        // a file straight in a search folder tells nothing about a game folder
        if rel.len() < 2 {
            continue;
        }
        let folders = &rel[..rel.len() - 1];
        let name = rel[rel.len() - 1];
        if folders
            .iter()
            .any(|f| IGNORED_FOLDERS.iter().any(|i| same(f, i)))
            || ignored_file(name)
        {
            continue;
        }
        let g = groups
            .entry((ri, rel[0].to_ascii_lowercase()))
            .or_insert_with(|| Group {
                root: ri,
                common: folders.iter().map(|s| (*s).to_string()).collect(),
                files: 0,
            });
        g.files += 1;
        let keep = g
            .common
            .iter()
            .zip(folders)
            .take_while(|(a, b)| same(a, b))
            .count();
        g.common.truncate(keep);
    }
    let mut out: Vec<Candidate> = groups
        .into_values()
        .map(|g| Candidate {
            folder: std::iter::once(roots[g.root])
                .chain(g.common.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join("/"),
            files: g.files,
        })
        .collect();
    out.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.folder.cmp(&b.folder)));
    out.truncate(MAX_PROPOSALS);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCS: &str = "C:/Users/me/Documents";
    const ROAMING: &str = "C:/Users/me/AppData/Roaming";
    const INSTALL: &str = "D:/Steam/steamapps/common/Terraria";

    fn run(written: &[&str]) -> Vec<Candidate> {
        propose(&[DOCS, ROAMING], INSTALL, written).unwrap()
    }

    fn c(folder: &str, files: usize) -> Candidate {
        Candidate {
            folder: folder.into(),
            files,
        }
    }

    #[test]
    fn terraria_style_saves_give_the_game_folder() {
        let got = run(&[
            "C:/Users/me/Documents/My Games/Terraria/Players/a.plr",
            "C:/Users/me/Documents/My Games/Terraria/Players/a.map",
            "C:/Users/me/Documents/My Games/Terraria/Worlds/w.wld",
        ]);
        assert_eq!(got, vec![c("C:/Users/me/Documents/My Games/Terraria", 3)]);
    }

    #[test]
    fn saves_and_config_side_by_side() {
        let got = run(&[
            "C:/Users/me/AppData/Roaming/Arrowhead/Helldivers2/Saves/s1.sav",
            "C:/Users/me/AppData/Roaming/Arrowhead/Helldivers2/user_settings.config",
        ]);
        assert_eq!(
            got,
            vec![c("C:/Users/me/AppData/Roaming/Arrowhead/Helldivers2", 2)]
        );
    }

    #[test]
    fn a_single_file_names_its_own_folder() {
        let got = run(&["C:/Users/me/Documents/Game/Slot1/save.dat"]);
        assert_eq!(got, vec![c("C:/Users/me/Documents/Game/Slot1", 1)]);
    }

    #[test]
    fn a_file_straight_in_a_search_folder_is_ignored() {
        assert_eq!(run(&["C:/Users/me/Documents/notes.txt"]), vec![]);
        let got = run(&["C:/Users/me/Documents/Game/save.dat"]);
        assert_eq!(got, vec![c("C:/Users/me/Documents/Game", 1)]);
    }

    #[test]
    fn throw_away_folders_and_endings_are_ignored() {
        let got = run(&[
            "C:/Users/me/Documents/My Games/Terraria/Logs/x.txt",
            "C:/Users/me/Documents/My Games/Terraria/Players/CACHE/y.dat",
            "C:/Users/me/Documents/My Games/Terraria/Players/a.log",
            "C:/Users/me/Documents/My Games/Terraria/Players/a.TMP",
            "C:/Users/me/Documents/My Games/Terraria/Players/a.dmp",
            "C:/Users/me/Documents/My Games/Terraria/Players/a.etl",
            "C:/Users/me/Documents/My Games/Terraria/Players/a.cache",
            "C:/Users/me/Documents/My Games/Terraria/Players/a.lock",
            "C:/Users/me/Documents/My Games/Terraria/Players/real.plr",
        ]);
        assert_eq!(
            got,
            vec![c("C:/Users/me/Documents/My Games/Terraria/Players", 1)]
        );
        for dir in IGNORED_FOLDERS {
            let path = format!("{DOCS}/Game/{dir}/x.dat");
            assert_eq!(run(&[&path]), vec![], "{dir}");
        }
        for end in IGNORED_ENDINGS {
            let path = format!("{DOCS}/Game/x.{end}");
            assert_eq!(run(&[&path]), vec![], "{end}");
        }
    }

    #[test]
    fn similar_names_are_not_ignored() {
        // only whole names count; a name that merely contains a word, or a file with no ending, stays
        assert_eq!(
            run(&["C:/Users/me/Documents/Game/Cacheless/x.dat"]).len(),
            1
        );
        assert_eq!(run(&["C:/Users/me/Documents/Game/Slot/log"]).len(), 1);
        assert_eq!(run(&["C:/Users/me/Documents/Game/Slot/x.logbook"]).len(), 1);
    }

    #[test]
    fn the_install_folder_is_never_learned_from() {
        let got = propose(
            &["D:/Steam/steamapps/common", DOCS],
            INSTALL,
            &[
                "D:/Steam/steamapps/common/Terraria/Saves/a.dat",
                "D:/Steam/steamapps/common/Terraria/b.dat",
                "D:/Steam/steamapps/common/Other/Saves/a.dat",
            ],
        )
        .unwrap();
        assert_eq!(got, vec![c("D:/Steam/steamapps/common/Other/Saves", 1)]);
        // the install folder's own name, in another letter case
        let got = propose(
            &[DOCS],
            "c:/users/ME/documents/game",
            &["C:/Users/me/Documents/Game/Saves/a.dat"],
        )
        .unwrap();
        assert_eq!(got, vec![]);
    }

    #[test]
    fn a_sibling_folder_that_only_starts_the_same_is_not_the_install_folder() {
        let got = propose(
            &[DOCS],
            "C:/Users/me/Documents/Game",
            &["C:/Users/me/Documents/Game2/Saves/a.dat"],
        )
        .unwrap();
        assert_eq!(got, vec![c("C:/Users/me/Documents/Game2/Saves", 1)]);
    }

    #[test]
    fn files_outside_every_search_folder_are_ignored() {
        assert_eq!(run(&["E:/Other/Game/Saves/a.dat"]), vec![]);
        assert_eq!(run(&["C:/Users/me/Documents"]), vec![]);
        assert_eq!(run(&["C:/Users/me/DocumentsExtra/Game/a.dat"]), vec![]);
    }

    #[test]
    fn letter_case_does_not_matter_and_the_first_spelling_is_kept() {
        let got = run(&[
            "c:/users/ME/documents/My Games/Terraria/Players/a.plr",
            "C:/Users/me/Documents/my games/TERRARIA/Worlds/w.wld",
        ]);
        assert_eq!(got, vec![c("C:/Users/me/Documents/My Games/Terraria", 2)]);
    }

    #[test]
    fn the_same_file_is_counted_once() {
        let got = run(&[
            "C:/Users/me/Documents/G/a.dat",
            "C:/Users/me/Documents/G/a.dat",
            "c:/users/me/documents/g/A.DAT",
        ]);
        assert_eq!(got, vec![c("C:/Users/me/Documents/G", 1)]);
    }

    #[test]
    fn the_longest_search_folder_wins() {
        let got = propose(
            &["C:/Users/me", "C:/Users/me/Documents"],
            INSTALL,
            &["C:/Users/me/Documents/G/Saves/a.dat"],
        )
        .unwrap();
        assert_eq!(got, vec![c("C:/Users/me/Documents/G/Saves", 1)]);
        let got = propose(
            &["C:/Users/me/Documents", "C:/Users/me"],
            INSTALL,
            &["C:/Users/me/Documents/G/Saves/a.dat"],
        )
        .unwrap();
        assert_eq!(got, vec![c("C:/Users/me/Documents/G/Saves", 1)]);
    }

    #[test]
    fn separate_game_folders_are_separate_proposals_best_first() {
        let got = run(&[
            "C:/Users/me/Documents/B/x.dat",
            "C:/Users/me/Documents/A/y.dat",
            "C:/Users/me/Documents/C/1.dat",
            "C:/Users/me/Documents/C/2.dat",
            "C:/Users/me/AppData/Roaming/A/z.dat",
        ]);
        assert_eq!(
            got,
            vec![
                c("C:/Users/me/Documents/C", 2),
                c("C:/Users/me/AppData/Roaming/A", 1),
                c("C:/Users/me/Documents/A", 1),
                c("C:/Users/me/Documents/B", 1),
            ]
        );
    }

    #[test]
    fn only_the_best_five_are_proposed() {
        let written: Vec<String> = (0..7).map(|i| format!("{DOCS}/G{i}/Saves/a.dat")).collect();
        let refs: Vec<&str> = written.iter().map(String::as_str).collect();
        let got = run(&refs);
        assert_eq!(got.len(), MAX_PROPOSALS);
        assert_eq!(got[4].folder, "C:/Users/me/Documents/G4/Saves");
    }

    #[test]
    fn nothing_written_gives_nothing() {
        assert_eq!(run(&[]), vec![]);
    }

    #[test]
    fn bad_input_is_refused() {
        for bad in [
            "C:\\a\\b",
            "C:/a//b",
            "C:/a/./b",
            "C:/a/../b",
            "",
            "C:/a/",
            "C:/a\tb",
        ] {
            assert_eq!(
                propose(&[DOCS], INSTALL, &["C:/Users/me/Documents/G/ok.dat", bad]),
                Err(LearnError::BadPath(1)),
                "{bad:?}"
            );
            assert_eq!(propose(&[bad], INSTALL, &[]), Err(LearnError::BadRoot(0)));
            assert_eq!(propose(&[DOCS], bad, &[]), Err(LearnError::BadInstall));
        }
        assert_eq!(
            propose(&[DOCS, "x\\y"], INSTALL, &[]),
            Err(LearnError::BadRoot(1))
        );
    }

    #[test]
    fn the_event_limit() {
        let one = "C:/Users/me/Documents/G/a.dat";
        let ok = vec![one; MAX_EVENTS];
        assert!(propose(&[DOCS], INSTALL, &ok).is_ok());
        let over = vec![one; MAX_EVENTS + 1];
        assert_eq!(propose(&[DOCS], INSTALL, &over), Err(LearnError::TooMany));
    }

    #[test]
    fn the_numbers_are_the_ones_on_the_card() {
        assert_eq!((MAX_EVENTS, MAX_PROPOSALS), (100_000, 5));
    }

    #[test]
    fn a_double_ending_is_judged_by_its_last_part() {
        let got = run(&[
            "C:/Users/me/Documents/G/world.old.log",
            "C:/Users/me/Documents/G/world.bak.tmp",
            "C:/Users/me/Documents/G/world.log.sav",
        ]);
        assert_eq!(got, vec![c("C:/Users/me/Documents/G", 1)]);
    }

    #[test]
    fn two_games_under_a_nested_search_folder_stay_two_proposals() {
        let got = propose(
            &["C:/Users/me", "C:/Users/me/Documents"],
            INSTALL,
            &[
                "C:/Users/me/Documents/A/x.dat",
                "C:/Users/me/Documents/B/y.dat",
            ],
        )
        .unwrap();
        assert_eq!(
            got,
            vec![
                c("C:/Users/me/Documents/A", 1),
                c("C:/Users/me/Documents/B", 1)
            ]
        );
    }

    #[test]
    fn folders_of_the_same_length_but_different_names_are_not_common() {
        let got = run(&[
            "C:/Users/me/Documents/G/Saves/Slot1/a.sav",
            "C:/Users/me/Documents/G/Saves/Slot2/b.sav",
        ]);
        assert_eq!(got, vec![c("C:/Users/me/Documents/G/Saves", 2)]);
    }

    #[test]
    fn a_path_equal_to_the_install_folder_is_the_install_folder() {
        let got = propose(
            &[DOCS],
            "C:/Users/me/Documents/G/Install",
            &["C:/Users/me/Documents/G/Install"],
        )
        .unwrap();
        assert_eq!(got, vec![]);
    }

    #[test]
    fn a_hundred_thousand_different_files_are_handled() {
        let written: Vec<String> = (0..MAX_EVENTS)
            .map(|i| format!("{DOCS}/G{}/Saves/f{i}.dat", i % 7))
            .collect();
        let refs: Vec<&str> = written.iter().map(String::as_str).collect();
        let got = run(&refs);
        // seven game folders, the best five are proposed: G0 to G4 hold 14,286 files each, G5 and G6 hold 14,285
        assert_eq!(got.len(), MAX_PROPOSALS);
        assert!(got.iter().all(|g| g.files == 14_286));
    }
}
