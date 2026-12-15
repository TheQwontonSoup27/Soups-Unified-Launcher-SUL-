//! What the owner has allowed J.A.R.V.I.S. to do with clips.
//!
//! In plain words: J.A.R.V.I.S. may have full control over clips, but only when the owner gives permission at that moment.
//! The owner described three kinds, and each is one [`Grant`]:
//!
//! * **Standing** ([`Grant::standing`]): a task that lasts until he says stop, such as "record any kills I get this session".
//!   It lists the actions he allows. It also ends when the game closes, as a safety net.
//! * **On the spot** ([`Grant::on_the_spot`]): "clip that, this long". It covers exactly his words: one clip, no longer than
//!   he said, and then it is over. Nothing is inferred beyond it.
//! * **Find** ([`Grant::find`]): "look for X; if you see it, clip it so I can see where it is". It allows making clips of
//!   that and nothing else, and ends when it is found, cancelled or the game closes.
//!
//! A grant carries the owner's own words, so the log can show what caused each action. [`Grant::authorize`] answers one
//! question: is this action allowed under this grant right now? A [`Denial`] always means "stop and ask the owner" (Tier 2 in
//! card 07); it is never something to work around. Making a clip also has to pass the [`CapGate`](crate::caps::CapGate), which
//! applies to every kind of grant alike, so a standing grant cannot flood the folder.
//!
//! Deleting is separate from creating: a grant lists the [`Action`]s it allows, and by default it reaches only the clips made
//! under that same grant ([`Reach::ThisGrantsClips`]). Touching any other clip needs [`Reach::AllClips`], which the owner
//! must ask for. Anything an AI deletes is moved to a recoverable place by the caller first; this module only says yes or no.

use std::fmt;
use thiserror::Error;

/// Something done to a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Make a clip (or a screenshot).
    Create,
    /// Change a clip: trim it, tag it, rename it.
    Edit,
    /// Remove a clip (the caller moves it somewhere recoverable first).
    Delete,
    /// Send a clip off the machine, to a destination the owner already set up.
    Upload,
}

impl Action {
    const fn bit(self) -> u8 {
        match self {
            Self::Create => 1,
            Self::Edit => 2,
            Self::Delete => 4,
            Self::Upload => 8,
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Create => "making clips",
            Self::Edit => "editing clips",
            Self::Delete => "deleting clips",
            Self::Upload => "uploading clips",
        })
    }
}

/// A set of [`Action`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actions(u8);

impl Actions {
    /// The set holding exactly the actions in `list`.
    pub fn of(list: &[Action]) -> Self {
        Self(list.iter().fold(0, |bits, action| bits | action.bit()))
    }

    /// Whether `action` is in the set.
    pub const fn contains(self, action: Action) -> bool {
        self.0 & action.bit() != 0
    }

    /// Whether the set holds nothing.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Which clips a grant may touch with the actions other than making a new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Only clips made under this same grant.
    ThisGrantsClips,
    /// Any clip. The owner must have asked for this.
    AllClips,
}

/// The three kinds of permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Until the owner says stop.
    Standing,
    /// One clip of the length he said.
    OnTheSpot,
    /// Look for something; clip it when found.
    Find,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Standing => "a standing task",
            Self::OnTheSpot => "an on-the-spot request",
            Self::Find => "a find request",
        })
    }
}

/// Why a grant is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// The owner said stop (a standing task).
    Stopped,
    /// The game closed.
    GameClosed,
    /// The one clip he asked for was made (an on-the-spot request).
    Completed,
    /// The thing was found (a find request).
    Found,
    /// The owner cancelled it.
    Cancelled,
}

impl fmt::Display for EndReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stopped => "the owner said stop",
            Self::GameClosed => "the game closed",
            Self::Completed => "the clip he asked for was made",
            Self::Found => "it was found",
            Self::Cancelled => "the owner cancelled it",
        })
    }
}

/// Whether a grant is still usable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// In force.
    Active,
    /// Over, and why. An ended grant never starts again; the owner gives a new one.
    Ended(EndReason),
}

/// A grant could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GrantError {
    /// A grant has to carry the owner's words, so the log can show what caused each action.
    #[error("a permission must carry the owner's own words")]
    NoWords,
    /// A standing grant that allows nothing is a mistake, not a permission.
    #[error("a standing permission must allow at least one action")]
    NoActions,
    /// An on-the-spot request has to state how long the clip is.
    #[error("an on-the-spot request must state a clip length above 0")]
    NoLength,
}

/// A grant could not be ended that way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EndError {
    /// It was over already.
    #[error("this permission already ended: {0}")]
    AlreadyEnded(EndReason),
    /// That reason does not apply to this kind of permission.
    #[error("{kind} cannot end because {reason}")]
    NotForThisKind {
        /// The kind of grant.
        kind: Kind,
        /// The reason that was tried.
        reason: EndReason,
    },
}

/// What is being asked under a grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    /// What is to be done.
    pub action: Action,
    /// For [`Action::Create`]: the length of the clip, in milliseconds, if it is known.
    pub clip_ms: Option<u64>,
    /// For the other actions: whether the clip was made under this same grant.
    pub clip_made_under_this_grant: bool,
}

/// Why an action is not allowed. Every one means "stop and ask the owner".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Denial {
    /// The permission is over.
    #[error("this permission is over ({0}); ask the owner again")]
    Ended(EndReason),
    /// The owner did not allow this action.
    #[error("this permission does not include {0}; ask the owner")]
    ActionNotGranted(Action),
    /// The clip was not made under this permission.
    #[error(
        "this permission covers only the clips made under it; ask the owner before touching any other clip"
    )]
    OutsideReach,
    /// The clip is longer than the owner's words allow.
    #[error(
        "the owner's words allow a clip of at most {allowed_ms} ms, and {asked_ms} ms was asked for"
    )]
    TooLong {
        /// The longest allowed.
        allowed_ms: u64,
        /// The length that was asked for.
        asked_ms: u64,
    },
    /// The permission names a length and none was given.
    #[error("this permission allows one clip of a stated length, and no length was given")]
    LengthNotStated,
}

/// One permission from the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    id: u64,
    kind: Kind,
    owner_words: String,
    issued_at_ms: u64,
    actions: Actions,
    reach: Reach,
    max_clip_ms: Option<u64>,
    uses_left: Option<u32>,
    state: State,
}

impl Grant {
    /// A standing task: the actions in `actions`, reaching the clips in `reach`, until the owner says stop or the game closes.
    pub fn standing(
        id: u64,
        owner_words: &str,
        issued_at_ms: u64,
        actions: &[Action],
        reach: Reach,
    ) -> Result<Self, GrantError> {
        let owner_words = words(owner_words)?;
        let actions = Actions::of(actions);
        if actions.is_empty() {
            return Err(GrantError::NoActions);
        }
        Ok(Self {
            id,
            kind: Kind::Standing,
            owner_words,
            issued_at_ms,
            actions,
            reach,
            max_clip_ms: None,
            uses_left: None,
            state: State::Active,
        })
    }

    /// An on-the-spot request: exactly one clip of at most `clip_ms` milliseconds. Nothing else is covered.
    pub fn on_the_spot(
        id: u64,
        owner_words: &str,
        issued_at_ms: u64,
        clip_ms: u64,
    ) -> Result<Self, GrantError> {
        let owner_words = words(owner_words)?;
        if clip_ms == 0 {
            return Err(GrantError::NoLength);
        }
        Ok(Self {
            id,
            kind: Kind::OnTheSpot,
            owner_words,
            issued_at_ms,
            actions: Actions::of(&[Action::Create]),
            reach: Reach::ThisGrantsClips,
            max_clip_ms: Some(clip_ms),
            uses_left: Some(1),
            state: State::Active,
        })
    }

    /// A find request: clips may be made of what is found, and nothing else is allowed.
    pub fn find(id: u64, owner_words: &str, issued_at_ms: u64) -> Result<Self, GrantError> {
        let owner_words = words(owner_words)?;
        Ok(Self {
            id,
            kind: Kind::Find,
            owner_words,
            issued_at_ms,
            actions: Actions::of(&[Action::Create]),
            reach: Reach::ThisGrantsClips,
            max_clip_ms: None,
            uses_left: None,
            state: State::Active,
        })
    }

    /// Whether `request` is allowed under this grant now. On `Ok` a use is counted, and an on-the-spot grant is over.
    pub fn authorize(&mut self, request: Request) -> Result<(), Denial> {
        if let State::Ended(reason) = self.state {
            return Err(Denial::Ended(reason));
        }
        if !self.actions.contains(request.action) {
            return Err(Denial::ActionNotGranted(request.action));
        }
        if request.action != Action::Create
            && self.reach == Reach::ThisGrantsClips
            && !request.clip_made_under_this_grant
        {
            return Err(Denial::OutsideReach);
        }
        if let (Action::Create, Some(allowed_ms)) = (request.action, self.max_clip_ms) {
            match request.clip_ms {
                None => return Err(Denial::LengthNotStated),
                Some(asked_ms) if asked_ms > allowed_ms => {
                    return Err(Denial::TooLong {
                        allowed_ms,
                        asked_ms,
                    });
                }
                Some(_) => {}
            }
        }
        if let Some(left) = self.uses_left.as_mut() {
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.state = State::Ended(EndReason::Completed);
            }
        }
        Ok(())
    }

    /// Ends the grant for `reason`, if that reason applies to this kind. The game closing ends every kind. A standing task
    /// ends by [`EndReason::Stopped`]; an on-the-spot request by [`EndReason::Cancelled`] (or `Completed`, which
    /// [`authorize`](Self::authorize) sets itself); a find request by [`EndReason::Found`] or `Cancelled`.
    pub fn end(&mut self, reason: EndReason) -> Result<(), EndError> {
        if let State::Ended(done) = self.state {
            return Err(EndError::AlreadyEnded(done));
        }
        let applies = matches!(
            (self.kind, reason),
            (_, EndReason::GameClosed)
                | (Kind::Standing, EndReason::Stopped)
                | (Kind::OnTheSpot, EndReason::Cancelled | EndReason::Completed)
                | (Kind::Find, EndReason::Found | EndReason::Cancelled)
        );
        if !applies {
            return Err(EndError::NotForThisKind {
                kind: self.kind,
                reason,
            });
        }
        self.state = State::Ended(reason);
        Ok(())
    }

    /// The grant's number, as the log records it.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Which kind it is.
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// The owner's words that caused it, trimmed.
    pub fn owner_words(&self) -> &str {
        &self.owner_words
    }

    /// When it was given, in milliseconds on the caller's clock.
    pub const fn issued_at_ms(&self) -> u64 {
        self.issued_at_ms
    }

    /// The actions it allows.
    pub const fn actions(&self) -> Actions {
        self.actions
    }

    /// Which clips it reaches.
    pub const fn reach(&self) -> Reach {
        self.reach
    }

    /// Whether it is still in force or over.
    pub const fn state(&self) -> State {
        self.state
    }

    /// Whether it is still in force.
    pub const fn is_active(&self) -> bool {
        matches!(self.state, State::Active)
    }
}

fn words(text: &str) -> Result<String, GrantError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Err(GrantError::NoWords)
    } else {
        Ok(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "record any kills I get this session";

    fn create(clip_ms: Option<u64>) -> Request {
        Request {
            action: Action::Create,
            clip_ms,
            clip_made_under_this_grant: false,
        }
    }

    fn touch(action: Action, own: bool) -> Request {
        Request {
            action,
            clip_ms: None,
            clip_made_under_this_grant: own,
        }
    }

    fn standing(actions: &[Action], reach: Reach) -> Grant {
        Grant::standing(1, WORDS, 1_000, actions, reach).unwrap()
    }

    #[test]
    fn a_grant_has_to_carry_the_owners_words_and_a_task_has_to_allow_something() {
        assert_eq!(
            Grant::standing(1, "   ", 0, &[Action::Create], Reach::ThisGrantsClips),
            Err(GrantError::NoWords)
        );
        assert_eq!(
            Grant::on_the_spot(1, "", 0, 5_000),
            Err(GrantError::NoWords)
        );
        assert_eq!(Grant::find(1, "\n\t", 0), Err(GrantError::NoWords));
        assert_eq!(
            Grant::standing(1, WORDS, 0, &[], Reach::ThisGrantsClips),
            Err(GrantError::NoActions)
        );
        assert_eq!(
            Grant::on_the_spot(1, "clip that", 0, 0),
            Err(GrantError::NoLength)
        );
    }

    #[test]
    fn the_words_are_kept_trimmed_with_the_id_the_kind_and_the_time() {
        let g = Grant::standing(
            7,
            "  clip my kills \n",
            42,
            &[Action::Create],
            Reach::ThisGrantsClips,
        )
        .unwrap();
        assert_eq!(
            (g.id(), g.kind(), g.issued_at_ms()),
            (7, Kind::Standing, 42)
        );
        assert_eq!(g.owner_words(), "clip my kills");
        assert!(g.is_active());
    }

    #[test]
    fn a_standing_task_allows_what_was_listed_and_nothing_more() {
        let mut g = standing(&[Action::Create, Action::Edit], Reach::ThisGrantsClips);
        assert_eq!(g.authorize(create(None)), Ok(()));
        assert_eq!(g.authorize(touch(Action::Edit, true)), Ok(()));
        assert_eq!(
            g.authorize(touch(Action::Delete, true)),
            Err(Denial::ActionNotGranted(Action::Delete))
        );
        assert_eq!(
            g.authorize(touch(Action::Upload, true)),
            Err(Denial::ActionNotGranted(Action::Upload))
        );
    }

    #[test]
    fn a_standing_task_can_make_any_number_of_clips() {
        let mut g = standing(&[Action::Create], Reach::ThisGrantsClips);
        for _ in 0..1_000 {
            assert_eq!(g.authorize(create(Some(30_000))), Ok(()));
        }
        assert!(g.is_active());
    }

    #[test]
    fn a_grant_reaches_only_its_own_clips_unless_the_owner_asked_for_all() {
        let mut own = standing(&[Action::Delete], Reach::ThisGrantsClips);
        assert_eq!(own.authorize(touch(Action::Delete, true)), Ok(()));
        assert_eq!(
            own.authorize(touch(Action::Delete, false)),
            Err(Denial::OutsideReach)
        );
        let mut all = standing(&[Action::Delete], Reach::AllClips);
        assert_eq!(all.authorize(touch(Action::Delete, false)), Ok(()));
    }

    #[test]
    fn making_a_new_clip_is_never_about_reach() {
        let mut g = standing(&[Action::Create], Reach::ThisGrantsClips);
        assert_eq!(g.authorize(touch(Action::Create, false)), Ok(()));
    }

    #[test]
    fn an_on_the_spot_request_covers_one_clip_of_the_length_he_said_and_then_ends() {
        let mut g = Grant::on_the_spot(2, "clip the last 30 seconds", 0, 30_000).unwrap();
        assert_eq!(g.actions(), Actions::of(&[Action::Create]));
        assert_eq!(g.authorize(create(Some(30_000))), Ok(()));
        assert_eq!(g.state(), State::Ended(EndReason::Completed));
        assert_eq!(
            g.authorize(create(Some(1_000))),
            Err(Denial::Ended(EndReason::Completed))
        );
    }

    #[test]
    fn an_on_the_spot_request_refuses_a_longer_clip_or_no_length_and_stays_usable() {
        let mut g = Grant::on_the_spot(2, "clip the last 30 seconds", 0, 30_000).unwrap();
        assert_eq!(
            g.authorize(create(Some(30_001))),
            Err(Denial::TooLong {
                allowed_ms: 30_000,
                asked_ms: 30_001
            })
        );
        assert_eq!(g.authorize(create(None)), Err(Denial::LengthNotStated));
        assert!(g.is_active());
        assert_eq!(g.authorize(create(Some(10_000))), Ok(()));
    }

    #[test]
    fn an_on_the_spot_request_allows_nothing_but_the_clip() {
        let mut g = Grant::on_the_spot(2, "clip that", 0, 5_000).unwrap();
        for action in [Action::Edit, Action::Delete, Action::Upload] {
            assert_eq!(
                g.authorize(touch(action, true)),
                Err(Denial::ActionNotGranted(action))
            );
        }
        assert!(g.is_active());
    }

    #[test]
    fn a_find_request_allows_clips_until_it_is_found() {
        let mut g = Grant::find(3, "find the supply crate and clip it", 0).unwrap();
        assert_eq!(g.authorize(create(None)), Ok(()));
        assert_eq!(g.authorize(create(Some(9_000))), Ok(()));
        assert_eq!(
            g.authorize(touch(Action::Delete, true)),
            Err(Denial::ActionNotGranted(Action::Delete))
        );
        g.end(EndReason::Found).unwrap();
        assert_eq!(
            g.authorize(create(None)),
            Err(Denial::Ended(EndReason::Found))
        );
    }

    #[test]
    fn the_owner_stopping_ends_a_standing_task_and_it_stays_over() {
        let mut g = standing(&[Action::Create], Reach::ThisGrantsClips);
        g.end(EndReason::Stopped).unwrap();
        assert_eq!(g.state(), State::Ended(EndReason::Stopped));
        assert_eq!(
            g.authorize(create(None)),
            Err(Denial::Ended(EndReason::Stopped))
        );
        assert_eq!(
            g.end(EndReason::GameClosed),
            Err(EndError::AlreadyEnded(EndReason::Stopped))
        );
    }

    #[test]
    fn the_game_closing_ends_every_kind() {
        let mut grants = [
            standing(&[Action::Create], Reach::ThisGrantsClips),
            Grant::on_the_spot(1, "clip that", 0, 5_000).unwrap(),
            Grant::find(1, "find it", 0).unwrap(),
        ];
        for g in &mut grants {
            assert_eq!(g.end(EndReason::GameClosed), Ok(()));
            assert!(!g.is_active());
        }
    }

    #[test]
    fn a_reason_that_does_not_fit_the_kind_is_refused_and_changes_nothing() {
        let mut standing_grant = standing(&[Action::Create], Reach::ThisGrantsClips);
        for reason in [EndReason::Found, EndReason::Completed, EndReason::Cancelled] {
            assert_eq!(
                standing_grant.end(reason),
                Err(EndError::NotForThisKind {
                    kind: Kind::Standing,
                    reason
                })
            );
        }
        assert!(standing_grant.is_active());
        let mut spot = Grant::on_the_spot(1, "clip that", 0, 5_000).unwrap();
        assert!(spot.end(EndReason::Stopped).is_err());
        assert!(spot.end(EndReason::Found).is_err());
        assert!(spot.is_active());
        assert_eq!(spot.end(EndReason::Cancelled), Ok(()));
        let mut find = Grant::find(1, "find it", 0).unwrap();
        assert!(find.end(EndReason::Stopped).is_err());
        assert!(find.end(EndReason::Completed).is_err());
        assert!(find.is_active());
        assert_eq!(find.end(EndReason::Cancelled), Ok(()));
    }

    #[test]
    fn a_denial_never_uses_up_or_ends_anything() {
        let mut g = Grant::on_the_spot(2, "clip that", 0, 5_000).unwrap();
        for _ in 0..5 {
            assert!(g.authorize(touch(Action::Delete, true)).is_err());
        }
        assert!(g.is_active());
        assert_eq!(g.authorize(create(Some(5_000))), Ok(()));
    }

    #[test]
    fn the_action_set_holds_exactly_what_it_was_given() {
        let set = Actions::of(&[Action::Create, Action::Upload]);
        assert!(set.contains(Action::Create) && set.contains(Action::Upload));
        assert!(!set.contains(Action::Edit) && !set.contains(Action::Delete));
        assert!(Actions::of(&[]).is_empty() && !set.is_empty());
    }

    #[test]
    fn every_denial_and_error_reads_as_a_sentence() {
        let denials = [
            Denial::Ended(EndReason::Found),
            Denial::ActionNotGranted(Action::Upload),
            Denial::OutsideReach,
            Denial::TooLong {
                allowed_ms: 1,
                asked_ms: 2,
            },
            Denial::LengthNotStated,
        ];
        for denial in denials {
            let text = denial.to_string();
            assert!(text.len() > 20 && !text.contains('{'), "{text}");
        }
        let errors = [
            EndError::AlreadyEnded(EndReason::Stopped).to_string(),
            EndError::NotForThisKind {
                kind: Kind::Find,
                reason: EndReason::Stopped,
            }
            .to_string(),
            GrantError::NoWords.to_string(),
            GrantError::NoActions.to_string(),
            GrantError::NoLength.to_string(),
        ];
        for text in errors {
            assert!(text.len() > 20 && !text.contains('{'), "{text}");
        }
    }
}
