//! When an update may install (D-194).
//!
//! The owner's rule: an ordinary update is downloaded and checked, then he is asked, and nothing installs without his go.
//! A high-priority security update installs by itself, but only once the game and the important modules are closed, and he
//! is warned at the time so he knows what to close. Nothing unverified ever installs, and nothing installs during a game.

/// Seconds between reminders while a security update is waiting.
pub const REMIND_EVERY_SECS: u64 = 1_800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Normal,
    HighSecurity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Update {
    /// The signature and the release-ladder check both passed (the caller did them).
    pub verified: bool,
    pub priority: Priority,
}

/// What is open now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Busy {
    pub game: bool,
    /// The editor has a project open.
    pub editor: bool,
    /// A conversation with J.A.R.V.I.S. or the coding AI is open.
    pub ai_conversation: bool,
    pub recording: bool,
    pub mod_install: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Game,
    Editor,
    AiConversation,
    Recording,
    ModInstall,
}

impl Busy {
    /// What is open, in a fixed order, for the warning text.
    pub fn reasons(&self) -> Vec<Reason> {
        [
            (self.game, Reason::Game),
            (self.editor, Reason::Editor),
            (self.ai_conversation, Reason::AiConversation),
            (self.recording, Reason::Recording),
            (self.mod_install, Reason::ModInstall),
        ]
        .into_iter()
        .filter_map(|(open, reason)| open.then_some(reason))
        .collect()
    }
}

/// The owner's answer about an ordinary update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    NotAsked,
    Go,
    NotNow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Do nothing with it.
    Refuse,
    /// Keep it downloaded and wait.
    Wait,
    /// Ask the owner.
    Ask,
    InstallNow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warn {
    None,
    /// A security update is waiting for these to close.
    WaitingFor(Vec<Reason>),
    /// It is installing now.
    Installing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub step: Step,
    pub warn: Warn,
}

fn decision(step: Step, warn: Warn) -> Decision {
    Decision { step, warn }
}

pub fn decide(update: Update, busy: Busy, answer: Answer) -> Decision {
    if !update.verified {
        return decision(Step::Refuse, Warn::None);
    }
    let open = busy.reasons();
    match (update.priority, answer) {
        (Priority::HighSecurity, _) if open.is_empty() => {
            decision(Step::InstallNow, Warn::Installing)
        }
        (Priority::HighSecurity, _) => decision(Step::Wait, Warn::WaitingFor(open)),
        (Priority::Normal, Answer::Go) if open.is_empty() => {
            decision(Step::InstallNow, Warn::Installing)
        }
        (Priority::Normal, Answer::NotAsked) if open.is_empty() => decision(Step::Ask, Warn::None),
        (Priority::Normal, _) => decision(Step::Wait, Warn::None),
    }
}

/// True when a waiting security update should warn again. `last` is the time of the last warning, in seconds.
pub fn should_remind(last: Option<u64>, now: u64) -> bool {
    match last {
        None => true,
        Some(at) => now.saturating_sub(at) >= REMIND_EVERY_SECS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn update(priority: Priority) -> Update {
        Update {
            verified: true,
            priority,
        }
    }

    const IDLE: Busy = Busy {
        game: false,
        editor: false,
        ai_conversation: false,
        recording: false,
        mod_install: false,
    };

    fn only(f: impl FnOnce(&mut Busy)) -> Busy {
        let mut b = IDLE;
        f(&mut b);
        b
    }

    fn each_busy() -> Vec<(Busy, Reason)> {
        vec![
            (only(|b| b.game = true), Reason::Game),
            (only(|b| b.editor = true), Reason::Editor),
            (only(|b| b.ai_conversation = true), Reason::AiConversation),
            (only(|b| b.recording = true), Reason::Recording),
            (only(|b| b.mod_install = true), Reason::ModInstall),
        ]
    }

    #[test]
    fn nothing_unverified_ever_installs() {
        for priority in [Priority::Normal, Priority::HighSecurity] {
            for answer in [Answer::NotAsked, Answer::Go, Answer::NotNow] {
                let u = Update {
                    verified: false,
                    priority,
                };
                let d = decide(u, IDLE, answer);
                assert_eq!(
                    d,
                    Decision {
                        step: Step::Refuse,
                        warn: Warn::None
                    }
                );
            }
        }
    }

    #[test]
    fn an_ordinary_update_asks_when_nothing_is_open_and_never_before() {
        let u = update(Priority::Normal);
        assert_eq!(
            decide(u, IDLE, Answer::NotAsked),
            Decision {
                step: Step::Ask,
                warn: Warn::None
            }
        );
        for (busy, _) in each_busy() {
            assert_eq!(
                decide(u, busy, Answer::NotAsked),
                Decision {
                    step: Step::Wait,
                    warn: Warn::None
                }
            );
        }
    }

    #[test]
    fn an_ordinary_update_installs_only_on_the_owners_go_and_when_nothing_is_open() {
        let u = update(Priority::Normal);
        assert_eq!(
            decide(u, IDLE, Answer::Go),
            Decision {
                step: Step::InstallNow,
                warn: Warn::Installing
            }
        );
        for (busy, _) in each_busy() {
            assert_eq!(
                decide(u, busy, Answer::Go),
                Decision {
                    step: Step::Wait,
                    warn: Warn::None
                }
            );
        }
        // "not now" waits, never nags, never installs
        assert_eq!(
            decide(u, IDLE, Answer::NotNow),
            Decision {
                step: Step::Wait,
                warn: Warn::None
            }
        );
    }

    #[test]
    fn a_security_update_installs_by_itself_when_everything_is_closed() {
        let u = update(Priority::HighSecurity);
        for answer in [Answer::NotAsked, Answer::Go, Answer::NotNow] {
            assert_eq!(
                decide(u, IDLE, answer),
                Decision {
                    step: Step::InstallNow,
                    warn: Warn::Installing
                }
            );
        }
    }

    #[test]
    fn a_security_update_waits_and_names_what_to_close() {
        let u = update(Priority::HighSecurity);
        for (busy, reason) in each_busy() {
            for answer in [Answer::NotAsked, Answer::NotNow] {
                assert_eq!(
                    decide(u, busy, answer),
                    Decision {
                        step: Step::Wait,
                        warn: Warn::WaitingFor(vec![reason])
                    }
                );
            }
        }
        let all = Busy {
            game: true,
            editor: true,
            ai_conversation: true,
            recording: true,
            mod_install: true,
        };
        assert_eq!(
            decide(u, all, Answer::NotAsked).warn,
            Warn::WaitingFor(vec![
                Reason::Game,
                Reason::Editor,
                Reason::AiConversation,
                Reason::Recording,
                Reason::ModInstall
            ])
        );
    }

    #[test]
    fn reminders_come_every_half_hour_and_the_first_warning_is_always_due() {
        assert!(should_remind(None, 0));
        assert!(!should_remind(Some(1_000), 1_000));
        assert!(!should_remind(Some(1_000), 1_000 + REMIND_EVERY_SECS - 1));
        assert!(should_remind(Some(1_000), 1_000 + REMIND_EVERY_SECS));
        // a clock that went backwards does not make a reminder due
        assert!(!should_remind(Some(5_000), 100));
        assert_eq!(REMIND_EVERY_SECS, 1_800);
    }
}
