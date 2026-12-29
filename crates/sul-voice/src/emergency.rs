//! Emergency help for anyone at the PC: a fixed set of four, nothing more (D-191).
use crate::tiers::Action;
use std::collections::VecDeque;

/// Smallest gap between two messages to the trusted contact (10 minutes).
pub const CONTACT_GAP_MS: u64 = 600_000;
/// How many log entries are kept.
pub const LOG_MAX: usize = 100;

/// What was asked in an emergency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    LoudAlert,
    ShowSavedInfo,
    MessageContact,
    OfferCall,
    /// Any other action: an emergency never unlocks it.
    Other(Action),
}

/// What is done. `OfferCall` only shows the steps; SUL never dials by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given {
    LoudAlert,
    ShowSavedInfo,
    MessageContact,
    OfferCall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EmergencyError {
    #[error("an emergency never unlocks anything beyond its four actions")]
    NotAnEmergencyAction,
    #[error("the contact was messaged a moment ago; wait {wait_ms} ms")]
    ContactMessageTooSoon { wait_ms: u64 },
    #[error("the clock went backwards")]
    ClockWentBackwards,
}

/// One log line: when, and what was done (`None` when it was refused).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub at_ms: u64,
    pub given: Option<Given>,
}

#[derive(Debug)]
pub struct Emergency {
    contact_gap_ms: u64,
    last_contact_ms: Option<u64>,
    last_seen_ms: u64,
    log: VecDeque<Entry>,
}

impl Emergency {
    pub fn new(contact_gap_ms: u64) -> Self {
        Self {
            contact_gap_ms,
            last_contact_ms: None,
            last_seen_ms: 0,
            log: VecDeque::new(),
        }
    }

    /// Ask for something. Every ask that gets past the clock check is
    /// logged, done or refused. A clock that went backwards changes nothing.
    pub fn ask(&mut self, asked: Asked, now_ms: u64) -> Result<Given, EmergencyError> {
        if now_ms < self.last_seen_ms {
            return Err(EmergencyError::ClockWentBackwards);
        }
        let result = match asked {
            Asked::Other(_) => Err(EmergencyError::NotAnEmergencyAction),
            Asked::LoudAlert => Ok(Given::LoudAlert),
            Asked::ShowSavedInfo => Ok(Given::ShowSavedInfo),
            Asked::OfferCall => Ok(Given::OfferCall),
            Asked::MessageContact => match self.last_contact_ms {
                Some(last) if now_ms - last < self.contact_gap_ms => {
                    Err(EmergencyError::ContactMessageTooSoon {
                        wait_ms: self.contact_gap_ms - (now_ms - last),
                    })
                }
                _ => {
                    self.last_contact_ms = Some(now_ms);
                    Ok(Given::MessageContact)
                }
            },
        };
        self.last_seen_ms = now_ms;
        self.log.push_back(Entry {
            at_ms: now_ms,
            given: result.ok(),
        });
        while self.log.len() > LOG_MAX {
            self.log.pop_front();
        }
        result
    }

    pub fn log(&self) -> impl Iterator<Item = &Entry> {
        self.log.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_actions_work() {
        let mut e = Emergency::new(CONTACT_GAP_MS);
        assert_eq!(e.ask(Asked::LoudAlert, 1), Ok(Given::LoudAlert));
        assert_eq!(e.ask(Asked::ShowSavedInfo, 2), Ok(Given::ShowSavedInfo));
        assert_eq!(e.ask(Asked::OfferCall, 3), Ok(Given::OfferCall));
        assert_eq!(e.ask(Asked::MessageContact, 4), Ok(Given::MessageContact));
    }

    #[test]
    fn nothing_else_is_ever_unlocked() {
        let mut e = Emergency::new(CONTACT_GAP_MS);
        for (i, a) in Action::ALL.iter().copied().enumerate() {
            assert_eq!(
                e.ask(Asked::Other(a), i as u64),
                Err(EmergencyError::NotAnEmergencyAction),
                "{a:?}"
            );
        }
        // refusing did not use up the contact message
        assert_eq!(e.ask(Asked::MessageContact, 100), Ok(Given::MessageContact));
    }

    #[test]
    fn the_contact_is_messaged_at_most_once_per_gap() {
        let mut e = Emergency::new(1_000);
        assert_eq!(
            e.ask(Asked::MessageContact, 5_000),
            Ok(Given::MessageContact)
        );
        assert_eq!(
            e.ask(Asked::MessageContact, 5_400),
            Err(EmergencyError::ContactMessageTooSoon { wait_ms: 600 })
        );
        assert_eq!(
            e.ask(Asked::MessageContact, 5_999),
            Err(EmergencyError::ContactMessageTooSoon { wait_ms: 1 })
        );
        assert_eq!(
            e.ask(Asked::MessageContact, 6_000),
            Ok(Given::MessageContact)
        );
        // the other three are never rate-limited
        assert_eq!(e.ask(Asked::LoudAlert, 6_001), Ok(Given::LoudAlert));
        assert_eq!(e.ask(Asked::LoudAlert, 6_001), Ok(Given::LoudAlert));
    }

    #[test]
    fn a_clock_that_goes_backwards_changes_nothing() {
        let mut e = Emergency::new(1_000);
        e.ask(Asked::MessageContact, 10_000).unwrap();
        assert_eq!(
            e.ask(Asked::LoudAlert, 9_999),
            Err(EmergencyError::ClockWentBackwards)
        );
        assert_eq!(e.log().count(), 1);
        assert_eq!(e.ask(Asked::LoudAlert, 10_000), Ok(Given::LoudAlert));
    }

    #[test]
    fn every_ask_is_logged_and_only_the_last_100_are_kept() {
        let mut e = Emergency::new(1_000);
        e.ask(Asked::LoudAlert, 1).unwrap();
        let _ = e.ask(Asked::Other(Action::Delete), 2);
        let seen: Vec<Entry> = e.log().copied().collect();
        assert_eq!(
            seen,
            vec![
                Entry {
                    at_ms: 1,
                    given: Some(Given::LoudAlert)
                },
                Entry {
                    at_ms: 2,
                    given: None
                },
            ]
        );
        for t in 3..300u64 {
            e.ask(Asked::LoudAlert, t).unwrap();
        }
        assert_eq!(e.log().count(), LOG_MAX);
        assert_eq!(e.log().next().unwrap().at_ms, 200);
        assert_eq!(e.log().last().unwrap().at_ms, 299);
    }
}
