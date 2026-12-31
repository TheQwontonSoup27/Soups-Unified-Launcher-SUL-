//! Which of the games that IGDB or SteamGridDB has is the one in the library.

use crate::igdb::{Hit, OnlinePage};

/// How many games are offered to choose from.
const OFFERED: usize = 6;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    One(u64),
    /// The owner has to say which. The most likely one comes first.
    Several(Vec<Hit>),
    Nothing,
}

/// Of the games that have the same number in Steam's shop: rather the game itself than an addition to it, rather the one with the
/// same name, and rather the one that IGDB has known for longer.
pub(crate) fn of_steam<'a>(
    name: &str,
    pages: impl IntoIterator<Item = &'a OnlinePage>,
) -> Option<&'a OnlinePage> {
    let name = plain(name);
    pages
        .into_iter()
        .min_by_key(|page| (!page.main, plain(&page.name) != name, page.id))
}

/// SUL decides by itself only when there is no doubt: one game has exactly this name.
pub(crate) fn by_name(name: &str, hits: Vec<Hit>) -> Choice {
    let wanted = plain(name);
    let is_it = |name: &String| !wanted.is_empty() && plain(name) == wanted;
    let mut named: Vec<&Hit> = hits.iter().filter(|hit| is_it(&hit.name)).collect();
    if named.is_empty() {
        let also = |hit: &&Hit| hit.other_names.iter().any(is_it);
        named = hits.iter().filter(also).collect();
    }
    // Rather a game itself than an addition to it, and rather one for a PC.
    let doubts: [fn(&Hit) -> bool; 3] = [|_| true, |hit| hit.main, |hit| hit.main && hit.pc];
    if let Some(one) = doubts.iter().find_map(|fits| only(&named, fits)) {
        return Choice::One(one.id);
    }
    let mut offered = hits;
    if offered.is_empty() {
        return Choice::Nothing;
    }
    // Those with this name first. The others stay in the order in which they came.
    offered.sort_by_key(|hit| !is_it(&hit.name));
    offered.truncate(OFFERED);
    Choice::Several(offered)
}

/// The one that fits, when no other does.
fn only<'a>(hits: &[&'a Hit], fits: impl Fn(&Hit) -> bool) -> Option<&'a Hit> {
    let mut fitting = hits.iter().filter(|hit| fits(hit));
    fitting.next().filter(|_| fitting.next().is_none()).copied()
}

/// A name without what people write in different ways: capital letters and signs.
fn plain(name: &str) -> String {
    let mut plain = String::new();
    for letter in name.to_lowercase().chars() {
        match letter {
            '\'' | '’' => {}
            '&' => plain += " and ",
            letter if letter.is_alphanumeric() => plain.push(letter),
            _ => plain.push(' '),
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: u64, name: &str, main: bool) -> OnlinePage {
        OnlinePage {
            id,
            name: name.to_owned(),
            main,
            ..OnlinePage::default()
        }
    }

    fn hit(id: u64, name: &str, main: bool, others: &[&str]) -> Hit {
        Hit {
            id,
            name: name.to_owned(),
            other_names: others.iter().map(|o| (*o).to_owned()).collect(),
            out: None,
            main,
            pc: false,
            adult: false,
            cover: None,
        }
    }

    fn for_pc(hit: Hit) -> Hit {
        Hit { pc: true, ..hit }
    }

    fn ids(choice: Choice) -> Vec<u64> {
        match choice {
            Choice::Several(hits) => hits.iter().map(|h| h.id).collect(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn of_several_with_one_number_the_game_itself_is_taken() {
        let addition = page(3, "Soup Quest: Spoons", false);
        let game = page(9, "Soup Quest", true);
        let same_name = page(4, "SOUP QUEST™", true);
        let later = page(12, "Soup Quest", true);
        let taken = |pages: &[&OnlinePage]| {
            of_steam("Soup Quest", pages.iter().copied()).map(|page| page.id)
        };
        assert_eq!(taken(&[&addition, &game]), Some(9));
        assert_eq!(taken(&[&page(1, "Stew", true), &game]), Some(9));
        assert_eq!(taken(&[&later, &game, &same_name]), Some(4));
        // Even one that has exactly this name is only an addition.
        let edition = page(2, "Soup Quest", false);
        assert_eq!(
            taken(&[&edition, &page(5, "Soup Quest 2020", true)]),
            Some(5)
        );
        assert_eq!(taken(&[&addition]), Some(3));
        assert_eq!(taken(&[]), None);
    }

    #[test]
    fn a_game_with_exactly_this_name_is_taken() {
        let hits = || {
            vec![
                hit(1, "Soup Quest II", true, &[]),
                hit(2, "Soup Quest", true, &[]),
                hit(3, "Stew", true, &["Soup Quest"]),
            ]
        };
        assert_eq!(by_name("soup quest", hits()), Choice::One(2));
        assert_eq!(by_name("Soup-Quest®", hits()), Choice::One(2));
    }

    #[test]
    fn an_addition_with_the_same_name_does_not_stand_in_the_way() {
        let hits = vec![
            hit(1, "Soup Quest", false, &[]),
            hit(2, "Soup Quest", true, &[]),
        ];
        assert_eq!(by_name("Soup Quest", hits), Choice::One(2));
        let only = vec![hit(1, "Soup Quest", false, &[])];
        assert_eq!(by_name("Soup Quest", only), Choice::One(1));
    }

    #[test]
    fn of_two_games_with_the_same_name_the_only_one_for_a_pc_is_taken() {
        let soup = |id, main| hit(id, "Soup Quest", main, &[]);
        let hits = vec![soup(1, true), for_pc(soup(2, true)), for_pc(soup(3, false))];
        assert_eq!(by_name("Soup Quest", hits), Choice::One(2));
        let both = vec![for_pc(soup(1, true)), for_pc(soup(2, true))];
        assert_eq!(ids(by_name("Soup Quest", both)), [1, 2]);
        // IGDB does not know for what every game is. One that has the name alone is taken all the same.
        let alone = vec![soup(1, true), for_pc(hit(2, "Stew", true, &["Soup Quest"]))];
        assert_eq!(by_name("Soup Quest", alone), Choice::One(1));
    }

    #[test]
    fn another_name_of_a_game_counts_when_no_game_is_called_so() {
        let hits = vec![
            hit(1, "Stew", true, &["Soup Quest", "SQ"]),
            hit(2, "Broth", true, &["Bouillon"]),
        ];
        assert_eq!(by_name("Soup Quest", hits), Choice::One(1));
    }

    #[test]
    fn when_there_is_doubt_the_owner_chooses() {
        let twice = vec![
            hit(1, "Soup Quest II", true, &[]),
            hit(2, "Soup Quest", true, &[]),
            hit(3, "Soup Quest", true, &[]),
        ];
        assert_eq!(ids(by_name("Soup Quest", twice)), [2, 3, 1]);

        let other_names = vec![
            hit(1, "Stew", true, &["Soup Quest"]),
            hit(2, "Broth", true, &["Soup Quest"]),
        ];
        assert_eq!(ids(by_name("Soup Quest", other_names)), [1, 2]);

        // One that is only alike is not taken by itself, however alone it is.
        let alike = vec![hit(1, "Soup Quest II", true, &[])];
        assert_eq!(ids(by_name("Soup Quest", alike)), [1]);

        let many = (1..=20).map(|id| hit(id, "Soup", true, &[])).collect();
        assert_eq!(ids(by_name("Soup", many)), [1, 2, 3, 4, 5, 6]);
        assert_eq!(by_name("Soup Quest", Vec::new()), Choice::Nothing);
    }

    #[test]
    fn names_are_compared_without_what_people_write_in_different_ways() {
        for (one, other) in [
            ("Baldur's Gate 3", "BALDURS GATE 3"),
            ("Baldur’s Gate 3", "Baldur's Gate 3"),
            ("Soup & Bread", "Soup and Bread"),
            ("Soup: The Quest", "Soup - The Quest™"),
            ("Soup_Quest", " Soup  Quest! "),
        ] {
            assert_eq!(plain(one), plain(other));
        }
        for (one, other) in [("Soup 2", "Soup"), ("Soup II", "Soup I"), ("鍋", "釜")] {
            assert_ne!(plain(one), plain(other));
        }
        // A name of signs only is no name, and is like no other.
        assert_eq!(
            by_name("???", vec![hit(1, "!!!", true, &[])]),
            Choice::Several(vec![hit(1, "!!!", true, &[])])
        );
    }
}
