//! Which games run that Steam does not count, and how long they were played (D-223).
//!
//! * A game that SUL started runs until its last program has ended. SUL is told when that is.
//! * A game that was started elsewhere runs while a program from its folder shows a window.
//! * One that has shown a window and shows none any more was only left behind, so its time does not count.
//!
//! Times are how long the PC has been awake. Pure rules: what can be seen, and when, comes from outside.

use std::collections::BTreeMap;
use std::time::Duration;

/// What a crash of SUL may lose at most.
const OFTEN_ENOUGH: Duration = Duration::from_secs(5 * 60);

/// A game with a program that shows a window now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seen {
    /// It is the program that Play starts, so it is the game and no tool that lies in its folder.
    pub surely: bool,
    /// How long it has been running since its time was counted last, if ever.
    pub uncounted: Duration,
}

#[derive(Debug, Clone, Copy)]
struct Run {
    /// SUL started it, and is told when it ends.
    own: bool,
    /// It is the game and no tool that lies in its folder.
    surely: bool,
    /// Whether it shows a window, once it has shown one.
    window: Option<bool>,
    /// When its time was counted last. It has none while Windows still asks the owner whether to start it.
    counted: Option<Duration>,
}

impl Run {
    /// How long it was played since its time was counted last.
    fn count(&mut self, awake: Duration) -> Duration {
        let Some(counted) = self.counted else {
            return Duration::ZERO;
        };
        self.counted = Some(awake);
        if self.window == Some(false) {
            return Duration::ZERO;
        }
        awake.saturating_sub(counted)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Runs {
    now: BTreeMap<String, Run>,
    /// How long games were played, as far as nobody has written it down yet.
    played: BTreeMap<String, Duration>,
    /// When SUL looked last.
    looked: Option<Duration>,
}

impl Runs {
    /// The owner wants to play this game. The answer is `false` when it runs already.
    pub fn begin(&mut self, game: &str) -> bool {
        if self.now.get(game).is_some_and(|run| run.surely) {
            return false;
        }
        let run = Run {
            own: true,
            surely: true,
            window: None,
            counted: None,
        };
        self.now.insert(game.to_owned(), run);
        true
    }

    pub fn did_not_start(&mut self, game: &str) {
        self.now.remove(game);
    }

    pub fn started(&mut self, game: &str, awake: Duration) {
        if let Some(run) = self.now.get_mut(game) {
            run.counted = Some(awake);
        }
    }

    /// The last program of a game that SUL started has ended.
    pub fn end(&mut self, game: &str, awake: Duration) {
        if let Some(mut run) = self.now.remove(game) {
            add(&mut self.played, game, run.count(awake));
        }
    }

    /// SUL has looked, and these are the games that show a window.
    pub fn look(&mut self, seen: &BTreeMap<String, Seen>, awake: Duration) {
        let last = self.looked.replace(awake);
        let since = last.map_or(Duration::MAX, |last| awake.saturating_sub(last));
        self.now.retain(|game, run| {
            let seen = seen.get(game);
            run.window = seen.map(|_| true).or(run.window.map(|_| false));
            run.surely = run.own || seen.is_some_and(|seen| seen.surely);
            add(&mut self.played, game, run.count(awake));
            run.own || seen.is_some()
        });
        for (game, seen) in seen {
            self.now.entry(game.clone()).or_insert_with(|| {
                add(&mut self.played, game, seen.uncounted.min(since));
                Run {
                    own: false,
                    surely: seen.surely,
                    window: Some(true),
                    counted: Some(awake),
                }
            });
        }
    }

    /// The games that run, and not only a tool from their folder.
    pub fn ids(&self) -> Vec<String> {
        let surely = self.now.iter().filter(|(_, run)| run.surely);
        surely.map(|(game, _)| game.clone()).collect()
    }

    /// Whether it is time to write down how long games were played: one has ended, or was played for a while since the last time.
    pub fn is_due(&self) -> bool {
        self.played.iter().any(|(game, played)| {
            let ended = !self.now.contains_key(game) && played.as_secs() > 0;
            *played >= OFTEN_ENOUGH || ended
        })
    }

    /// Hands over how long every game was played since the last time, in whole seconds. What is left waits for the next time.
    pub fn take(&mut self) -> BTreeMap<String, Duration> {
        let mut whole = BTreeMap::new();
        for (game, played) in &mut self.played {
            let seconds = Duration::from_secs(played.as_secs());
            add(&mut whole, game, seconds);
            *played -= seconds;
        }
        whole
    }

    /// It could not be written down, so it is handed over again the next time.
    pub fn give_back(&mut self, played: BTreeMap<String, Duration>) {
        for (game, played) in played {
            add(&mut self.played, &game, played);
        }
    }
}

fn add(all: &mut BTreeMap<String, Duration>, game: &str, played: Duration) {
    if played > Duration::ZERO {
        *all.entry(game.to_owned()).or_default() += played;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn minutes(minutes: u64) -> Duration {
        Duration::from_secs(minutes * 60)
    }

    /// The program that Play starts shows a window, and nobody has counted these minutes yet.
    fn game(game: &str, uncounted: u64) -> BTreeMap<String, Seen> {
        window(game, true, uncounted)
    }

    fn window(game: &str, surely: bool, uncounted: u64) -> BTreeMap<String, Seen> {
        let uncounted = minutes(uncounted);
        BTreeMap::from([(game.to_owned(), Seen { surely, uncounted })])
    }

    fn nothing() -> BTreeMap<String, Seen> {
        BTreeMap::new()
    }

    /// SUL has started "a" after so many minutes.
    fn started(at: u64) -> Runs {
        let mut runs = Runs::default();
        assert!(runs.begin("a"));
        runs.started("a", minutes(at));
        runs
    }

    #[track_caller]
    fn was_played(runs: &mut Runs, games: &[(&str, u64)]) {
        let games = games
            .iter()
            .map(|(game, n)| (game.to_string(), minutes(*n)));
        assert_eq!(runs.take(), games.collect());
    }

    /// The hours are written down in whole seconds, and that happens often.
    #[test]
    fn a_part_of_a_second_waits_for_the_next_time() {
        let tenths = |n: u64| Duration::from_millis(n * 100);
        let mut runs = started(0);
        let taken = |runs: &mut Runs| runs.take().remove("a").unwrap_or_default().as_millis();
        for (at, expected) in [(16, 1000), (32, 2000), (36, 0), (48, 1000)] {
            runs.look(&nothing(), tenths(at));
            assert_eq!(taken(&mut runs), expected, "at {at}");
        }
        runs.end("a", tenths(49));
        assert!(!runs.is_due(), "less than a second is left");
        assert_eq!(taken(&mut runs), 0);
    }

    #[test]
    fn a_game_that_sul_started_counts_from_its_start_to_its_end() {
        let mut runs = Runs::default();
        assert!(runs.begin("a"));
        assert_eq!(runs.ids(), ["a"]);
        runs.look(&nothing(), minutes(3)); // Windows still asks the owner about it.
        runs.started("a", minutes(10));
        runs.look(&nothing(), minutes(12));
        runs.look(&game("a", 99), minutes(15));
        assert_eq!(runs.ids(), ["a"]);
        runs.end("a", minutes(40));
        assert!(runs.ids().is_empty());
        was_played(&mut runs, &[("a", 30)]);
        was_played(&mut runs, &[]); // It is handed over once.
    }

    #[test]
    fn a_game_that_runs_is_not_started_again_but_one_that_did_not_start_is() {
        let mut runs = Runs::default();
        assert!(runs.begin("a"));
        assert!(!runs.begin("a"));
        assert!(runs.begin("b"));
        runs.did_not_start("a");
        assert_eq!(runs.ids(), ["b"]);
        assert!(runs.begin("a"));
        runs.look(&game("c", 0), minutes(5));
        assert!(!runs.begin("c"), "nor one that was started elsewhere");
        was_played(&mut runs, &[]);
    }

    #[test]
    fn what_was_left_behind_without_a_window_does_not_count() {
        let mut runs = started(0);
        runs.look(&game("a", 5), minutes(5));
        runs.look(&nothing(), minutes(6));
        runs.look(&nothing(), minutes(500));
        assert_eq!(runs.ids(), ["a"], "its program has not ended");
        runs.look(&game("a", 0), minutes(501));
        runs.look(&nothing(), minutes(502));
        runs.end("a", minutes(900));
        was_played(&mut runs, &[("a", 5 + 1)]);
    }

    #[test]
    fn a_game_that_never_shows_a_window_of_its_own_counts_until_it_ends() {
        let mut runs = started(0);
        runs.look(&nothing(), minutes(10));
        runs.look(&nothing(), minutes(20));
        runs.end("a", minutes(30));
        was_played(&mut runs, &[("a", 30)]);
    }

    #[test]
    fn a_game_that_was_started_elsewhere_counts_while_it_shows_a_window() {
        let mut runs = Runs::default();
        runs.look(&game("a", 40), minutes(100));
        assert_eq!(runs.ids(), ["a"]);
        runs.look(&game("a", 41), minutes(101));
        runs.look(&nothing(), minutes(102));
        assert!(runs.ids().is_empty());
        runs.look(&nothing(), minutes(103));
        was_played(&mut runs, &[("a", 41)]);
    }

    /// It may have been running all day without a window.
    #[test]
    fn what_shows_a_window_only_now_counts_since_the_last_look_at_most() {
        let mut runs = Runs::default();
        runs.look(&nothing(), minutes(100));
        runs.look(&game("a", 90), minutes(102));
        was_played(&mut runs, &[("a", 2)]);
        runs.look(&nothing(), minutes(110));
        let both = [game("a", 90), game("b", 1)]
            .into_iter()
            .flatten()
            .collect();
        runs.look(&both, minutes(113));
        was_played(&mut runs, &[("a", 3), ("b", 1)]);
    }

    #[test]
    fn a_tool_from_the_folder_of_a_game_counts_but_the_game_can_still_be_started() {
        let mut runs = Runs::default();
        runs.look(&window("a", false, 7), minutes(10));
        assert!(runs.ids().is_empty());
        runs.look(&game("a", 0), minutes(11));
        assert_eq!(runs.ids(), ["a"], "the game was started elsewhere");
        runs.look(&window("a", false, 0), minutes(12));
        assert!(runs.ids().is_empty());
        assert!(runs.begin("a"));
        runs.started("a", minutes(12));
        runs.look(&window("a", false, 0), minutes(13));
        assert_eq!(runs.ids(), ["a"], "SUL started it");
        runs.end("a", minutes(20));
        was_played(&mut runs, &[("a", 7 + 1 + 1 + 8)]);
    }

    #[test]
    fn it_is_time_to_write_it_down_every_few_minutes_and_when_a_game_has_ended() {
        let mut runs = started(0);
        assert!(!runs.is_due());
        runs.look(&game("a", 0), minutes(4));
        assert!(!runs.is_due());
        runs.look(&game("a", 0), minutes(5));
        assert!(runs.is_due());
        was_played(&mut runs, &[("a", 5)]);
        assert!(!runs.is_due());
        runs.look(&game("a", 0), minutes(6));
        assert!(!runs.is_due());
        runs.end("a", minutes(7));
        assert!(runs.is_due());
        was_played(&mut runs, &[("a", 2)]);
        assert!(!runs.is_due());
    }

    #[test]
    fn what_could_not_be_written_down_is_handed_over_again() {
        let mut runs = started(0);
        runs.look(&game("a", 0), minutes(5));
        let played = runs.take();
        runs.look(&game("a", 0), minutes(6));
        runs.give_back(played);
        assert!(runs.is_due());
        was_played(&mut runs, &[("a", 6)]);
    }
}
