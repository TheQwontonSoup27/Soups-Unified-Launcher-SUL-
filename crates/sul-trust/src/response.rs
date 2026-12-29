//! What SUL does when the watchdog reports a changed file (D-194).
//!
//! The watchdog only reports (D-157). This is the caller's rule, in one place. The owner's words: tell him and let him
//! decide; but a known threat he approved before may be set aside by SUL itself, and a severe known threat is set aside
//! at once, even a core file. "Set aside" is the quarantine: a verified copy moved to the safe store, restorable. Nothing
//! here deletes: the type has no such action.
//!
//! A threat is "known" only when it is in the owner's own signed list, which also gives its severity and its kind.

/// How bad a known threat is, from the owner's signed list. Ordered: `Low` < `Medium` < `High` < `Severe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Low,
    Medium,
    High,
    Severe,
}

/// A kind of threat the owner can approve once ("always set this kind aside"): 1 to 32 of `a`-`z`, `0`-`9`, `-`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind(String);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum KindError {
    #[error("a kind is 1 to 32 of a-z, 0-9 and '-'")]
    Bad,
}

impl Kind {
    pub fn new(text: &str) -> Result<Self, KindError> {
        let ok = (1..=32).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if ok {
            Ok(Self(text.to_owned()))
        } else {
            Err(KindError::Bad)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub severity: Severity,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The match in the signed list, if any.
    pub known: Option<Known>,
    /// One of SUL's own program files (the ones SUL cannot run without).
    pub core_file: bool,
}

/// The kinds the owner has approved before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grants(Vec<Kind>);

impl Grants {
    pub fn new(kinds: Vec<Kind>) -> Self {
        Self(kinds)
    }

    fn allows(&self, kind: &Kind) -> bool {
        self.0.contains(kind)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Move it to the safe store (restorable).
    SetAside,
    /// Do nothing yet; ask the owner.
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// Tell the owner now.
    Now,
    /// Tell the owner when the game is closed.
    AfterGame,
    /// Only the log and the Security page.
    Quiet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Response {
    pub action: Action,
    pub notice: Notice,
    /// Put the saved good copy of a core file back after setting it aside, so SUL keeps working.
    pub put_back_good_copy: bool,
}

pub fn decide(change: &Change, grants: &Grants, in_game: bool) -> Response {
    let tell = if in_game {
        Notice::AfterGame
    } else {
        Notice::Now
    };
    let ask = Response {
        action: Action::Ask,
        notice: tell,
        put_back_good_copy: false,
    };
    let Some(known) = &change.known else {
        return ask;
    };
    if known.severity == Severity::Severe {
        return Response {
            action: Action::SetAside,
            notice: tell,
            put_back_good_copy: change.core_file,
        };
    }
    if change.core_file || !grants.allows(&known.kind) {
        return ask;
    }
    Response {
        action: Action::SetAside,
        notice: if known.severity == Severity::High {
            tell
        } else {
            Notice::Quiet
        },
        put_back_good_copy: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(text: &str) -> Kind {
        Kind::new(text).unwrap()
    }

    fn known(severity: Severity) -> Option<Known> {
        Some(Known {
            severity,
            kind: kind("trojan"),
        })
    }

    fn change(known: Option<Known>, core_file: bool) -> Change {
        Change { known, core_file }
    }

    fn granted() -> Grants {
        Grants::new(vec![kind("miner"), kind("trojan")])
    }

    fn r(action: Action, notice: Notice, put_back_good_copy: bool) -> Response {
        Response {
            action,
            notice,
            put_back_good_copy,
        }
    }

    use Action::{Ask, SetAside};
    use Notice::{AfterGame, Now, Quiet};
    use Severity::{High, Low, Medium, Severe};

    #[test]
    fn an_unknown_change_always_asks() {
        for core in [false, true] {
            assert_eq!(
                decide(&change(None, core), &granted(), false),
                r(Ask, Now, false)
            );
            assert_eq!(
                decide(&change(None, core), &granted(), true),
                r(Ask, AfterGame, false)
            );
        }
    }

    #[test]
    fn a_severe_known_threat_is_set_aside_at_once_even_a_core_file_and_even_unapproved() {
        let none = Grants::default();
        assert_eq!(
            decide(&change(known(Severe), false), &none, false),
            r(SetAside, Now, false)
        );
        assert_eq!(
            decide(&change(known(Severe), true), &none, false),
            r(SetAside, Now, true)
        );
        assert_eq!(
            decide(&change(known(Severe), true), &granted(), true),
            r(SetAside, AfterGame, true)
        );
        assert_eq!(
            decide(&change(known(Severe), false), &granted(), true),
            r(SetAside, AfterGame, false)
        );
    }

    #[test]
    fn an_approved_kind_below_severe_is_set_aside_unless_it_is_a_core_file() {
        for (sev, notice_out, notice_in) in [
            (Low, Quiet, Quiet),
            (Medium, Quiet, Quiet),
            (High, Now, AfterGame),
        ] {
            assert_eq!(
                decide(&change(known(sev), false), &granted(), false),
                r(SetAside, notice_out, false),
                "{sev:?}"
            );
            assert_eq!(
                decide(&change(known(sev), false), &granted(), true),
                r(SetAside, notice_in, false),
                "{sev:?} in game"
            );
            assert_eq!(
                decide(&change(known(sev), true), &granted(), false),
                r(Ask, Now, false),
                "{sev:?} core"
            );
            assert_eq!(
                decide(&change(known(sev), true), &granted(), true),
                r(Ask, AfterGame, false),
                "{sev:?} core in game"
            );
        }
    }

    #[test]
    fn an_unapproved_kind_below_severe_asks() {
        let none = Grants::default();
        let other = Grants::new(vec![kind("miner")]);
        for sev in [Low, Medium, High] {
            for grants in [&none, &other] {
                assert_eq!(
                    decide(&change(known(sev), false), grants, false),
                    r(Ask, Now, false),
                    "{sev:?}"
                );
                assert_eq!(
                    decide(&change(known(sev), false), grants, true),
                    r(Ask, AfterGame, false),
                    "{sev:?}"
                );
            }
        }
    }

    #[test]
    fn an_approval_covers_exactly_its_own_kind() {
        let g = Grants::new(vec![kind("trojan")]);
        for (text, set_aside) in [
            ("trojan", true),
            ("trojan-x", false),
            ("troja", false),
            ("rojan", false),
        ] {
            let c = change(
                Some(Known {
                    severity: Medium,
                    kind: kind(text),
                }),
                false,
            );
            let want = if set_aside { SetAside } else { Ask };
            assert_eq!(decide(&c, &g, false).action, want, "{text}");
        }
    }

    #[test]
    fn the_rules_hold_over_every_combination() {
        let sevs = [Low, Medium, High, Severe];
        for known_kind in [false, true] {
            for sev in sevs {
                for approved in [false, true] {
                    for core in [false, true] {
                        for in_game in [false, true] {
                            let c = change(if known_kind { known(sev) } else { None }, core);
                            let g = if approved {
                                granted()
                            } else {
                                Grants::default()
                            };
                            let out = decide(&c, &g, in_game);
                            let label = format!("{known_kind} {sev:?} {approved} {core} {in_game}");
                            if !known_kind {
                                assert_eq!(out.action, Ask, "{label}");
                            }
                            if out.action == Ask {
                                assert_ne!(out.notice, Quiet, "{label}: an ask is never quiet");
                                assert!(!out.put_back_good_copy, "{label}");
                            }
                            if in_game {
                                assert_ne!(out.notice, Now, "{label}: nothing pops up in a game");
                            }
                            if out.put_back_good_copy {
                                assert!(core && out.action == SetAside, "{label}");
                            }
                            if sev == Severe && known_kind {
                                assert_eq!(out.action, SetAside, "{label}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn severity_is_ordered() {
        assert!(Low < Medium && Medium < High && High < Severe);
    }

    #[test]
    fn kinds_have_edges() {
        assert!(Kind::new("a").is_ok());
        assert!(Kind::new(&"a".repeat(32)).is_ok());
        assert!(Kind::new(&"a".repeat(33)).is_err());
        assert!(Kind::new("a-9").is_ok());
        for bad in ["", "A", "a_b", "a b", "é", "a/b"] {
            assert_eq!(Kind::new(bad), Err(KindError::Bad), "{bad}");
        }
    }
}
