//! Who may do what by voice (D-191).
use std::collections::HashMap;

/// Access tiers for people the owner authorises, lowest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Guest,
    Basics,
    Data,
    Trusted,
}

/// Everything a voice command can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Translate,
    Timer,
    Clip,
    Music,
    GameInfo,
    ReadStats,
    ReadBuilds,
    ListLibrary,
    LaunchGame,
    StopGame,
    ManageClips,
    ChangeOverlay,
    Delete,
    SendOffPc,
    ChangePermissions,
    InstallOrSpend,
}

impl Action {
    pub const ALL: [Action; 16] = [
        Action::Translate,
        Action::Timer,
        Action::Clip,
        Action::Music,
        Action::GameInfo,
        Action::ReadStats,
        Action::ReadBuilds,
        Action::ListLibrary,
        Action::LaunchGame,
        Action::StopGame,
        Action::ManageClips,
        Action::ChangeOverlay,
        Action::Delete,
        Action::SendOffPc,
        Action::ChangePermissions,
        Action::InstallOrSpend,
    ];

    /// The lowest tier that may do this, or `None` for a locked action
    /// that no tier may ever do.
    pub fn min_tier(self) -> Option<Tier> {
        match self {
            Action::Translate | Action::Timer => Some(Tier::Guest),
            Action::Clip | Action::Music | Action::GameInfo => Some(Tier::Basics),
            Action::ReadStats | Action::ReadBuilds | Action::ListLibrary => Some(Tier::Data),
            Action::LaunchGame | Action::StopGame | Action::ManageClips | Action::ChangeOverlay => {
                Some(Tier::Trusted)
            }
            Action::Delete
            | Action::SendOffPc
            | Action::ChangePermissions
            | Action::InstallOrSpend => None,
        }
    }

    pub fn is_locked(self) -> bool {
        self.min_tier().is_none()
    }
}

/// Who is speaking, as far as SUL can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    Owner,
    Person(Tier),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    NeedsVoiceLock,
    Refuse,
}

/// The one rule: locked actions are the owner's alone and need the voice
/// lock; a person gets exactly the actions their tier reaches; an unknown
/// speaker gets nothing.
pub fn decide(speaker: Speaker, action: Action, lock_proved: bool) -> Decision {
    match speaker {
        Speaker::Unknown => Decision::Refuse,
        Speaker::Owner => {
            if action.is_locked() && !lock_proved {
                Decision::NeedsVoiceLock
            } else {
                Decision::Allow
            }
        }
        Speaker::Person(tier) => match action.min_tier() {
            Some(min) if tier >= min => Decision::Allow,
            _ => Decision::Refuse,
        },
    }
}

/// How long a person's tier lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lasts {
    Call,
    Standing,
}

pub const MAX_PEOPLE: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GuestError {
    #[error("at most 32 people can hold a tier at once")]
    TooMany,
}

/// People the owner has given a tier, by their Discord account id.
#[derive(Debug, Default)]
pub struct Guests {
    people: HashMap<u64, (Tier, Lasts)>,
}

impl Guests {
    pub fn new() -> Self {
        Self::default()
    }

    /// Give a person a tier. Giving one to someone who already has one
    /// replaces it, even when the list is full.
    pub fn grant(&mut self, id: u64, tier: Tier, lasts: Lasts) -> Result<(), GuestError> {
        if !self.people.contains_key(&id) && self.people.len() >= MAX_PEOPLE {
            return Err(GuestError::TooMany);
        }
        self.people.insert(id, (tier, lasts));
        Ok(())
    }

    pub fn revoke(&mut self, id: u64) -> bool {
        self.people.remove(&id).is_some()
    }

    /// The call is over: drop every call-long tier, keep standing ones.
    /// Returns how many were dropped.
    pub fn end_call(&mut self) -> usize {
        let before = self.people.len();
        self.people
            .retain(|_, (_, lasts)| *lasts == Lasts::Standing);
        before - self.people.len()
    }

    /// `None` means SUL could not tell who spoke: refused, never guessed.
    pub fn speaker_for(&self, who: Option<u64>) -> Speaker {
        match who.and_then(|id| self.people.get(&id)) {
            Some((tier, _)) => Speaker::Person(*tier),
            None => Speaker::Unknown,
        }
    }

    pub fn len(&self) -> usize {
        self.people.len()
    }

    pub fn is_empty(&self) -> bool {
        self.people.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIERS: [Tier; 4] = [Tier::Guest, Tier::Basics, Tier::Data, Tier::Trusted];

    #[test]
    fn tiers_are_ordered_lowest_first() {
        assert!(
            Tier::Guest < Tier::Basics && Tier::Basics < Tier::Data && Tier::Data < Tier::Trusted
        );
    }

    #[test]
    fn exactly_four_actions_are_locked() {
        let locked: Vec<Action> = Action::ALL
            .iter()
            .copied()
            .filter(|a| a.is_locked())
            .collect();
        assert_eq!(
            locked,
            vec![
                Action::Delete,
                Action::SendOffPc,
                Action::ChangePermissions,
                Action::InstallOrSpend
            ]
        );
    }

    #[test]
    fn every_tier_gets_exactly_what_it_reaches() {
        let expected = |tier: Tier| -> Vec<Action> {
            match tier {
                Tier::Guest => vec![Action::Translate, Action::Timer],
                Tier::Basics => vec![
                    Action::Translate,
                    Action::Timer,
                    Action::Clip,
                    Action::Music,
                    Action::GameInfo,
                ],
                Tier::Data => vec![
                    Action::Translate,
                    Action::Timer,
                    Action::Clip,
                    Action::Music,
                    Action::GameInfo,
                    Action::ReadStats,
                    Action::ReadBuilds,
                    Action::ListLibrary,
                ],
                Tier::Trusted => vec![
                    Action::Translate,
                    Action::Timer,
                    Action::Clip,
                    Action::Music,
                    Action::GameInfo,
                    Action::ReadStats,
                    Action::ReadBuilds,
                    Action::ListLibrary,
                    Action::LaunchGame,
                    Action::StopGame,
                    Action::ManageClips,
                    Action::ChangeOverlay,
                ],
            }
        };
        for tier in TIERS {
            let allowed: Vec<Action> = Action::ALL
                .iter()
                .copied()
                .filter(|&a| decide(Speaker::Person(tier), a, false) == Decision::Allow)
                .collect();
            assert_eq!(allowed, expected(tier), "{tier:?}");
        }
    }

    #[test]
    fn no_person_ever_does_a_locked_action_even_with_the_lock_claimed() {
        for tier in TIERS {
            for a in Action::ALL.iter().copied().filter(|a| a.is_locked()) {
                assert_eq!(decide(Speaker::Person(tier), a, true), Decision::Refuse);
                assert_eq!(decide(Speaker::Person(tier), a, false), Decision::Refuse);
            }
        }
    }

    #[test]
    fn the_owner_needs_the_lock_for_locked_actions_only() {
        for a in Action::ALL {
            let without = decide(Speaker::Owner, a, false);
            let with = decide(Speaker::Owner, a, true);
            assert_eq!(with, Decision::Allow);
            assert_eq!(
                without,
                if a.is_locked() {
                    Decision::NeedsVoiceLock
                } else {
                    Decision::Allow
                }
            );
        }
    }

    #[test]
    fn an_unknown_speaker_gets_nothing() {
        for a in Action::ALL {
            assert_eq!(decide(Speaker::Unknown, a, true), Decision::Refuse);
        }
    }

    #[test]
    fn grants_replace_revoke_and_end_with_the_call() {
        let mut g = Guests::new();
        assert!(g.is_empty());
        assert_eq!(g.speaker_for(Some(7)), Speaker::Unknown);
        g.grant(7, Tier::Basics, Lasts::Call).unwrap();
        g.grant(8, Tier::Trusted, Lasts::Standing).unwrap();
        assert_eq!(g.speaker_for(Some(7)), Speaker::Person(Tier::Basics));
        g.grant(7, Tier::Data, Lasts::Call).unwrap();
        assert_eq!(g.speaker_for(Some(7)), Speaker::Person(Tier::Data));
        assert_eq!(g.len(), 2);
        assert_eq!(g.end_call(), 1);
        assert_eq!(g.speaker_for(Some(7)), Speaker::Unknown);
        assert_eq!(g.speaker_for(Some(8)), Speaker::Person(Tier::Trusted));
        assert!(g.revoke(8));
        assert!(!g.revoke(8));
        assert_eq!(g.speaker_for(Some(8)), Speaker::Unknown);
    }

    #[test]
    fn nobody_identified_means_unknown() {
        let mut g = Guests::new();
        g.grant(1, Tier::Trusted, Lasts::Standing).unwrap();
        assert_eq!(g.speaker_for(None), Speaker::Unknown);
    }

    #[test]
    fn the_list_holds_32_and_a_33rd_is_refused_but_a_replacement_is_not() {
        let mut g = Guests::new();
        for id in 0..32u64 {
            g.grant(id, Tier::Guest, Lasts::Call).unwrap();
        }
        assert_eq!(
            g.grant(99, Tier::Guest, Lasts::Call),
            Err(GuestError::TooMany)
        );
        assert_eq!(g.len(), 32);
        g.grant(5, Tier::Data, Lasts::Standing).unwrap();
        assert_eq!(g.speaker_for(Some(5)), Speaker::Person(Tier::Data));
        assert_eq!(g.len(), 32);
        assert!(g.revoke(0));
        g.grant(99, Tier::Guest, Lasts::Call).unwrap();
    }
}
