//! Who may put a save copy back, and when (D-196). The owner allows three: himself in SUL after a confirmation,
//! J.A.R.V.I.S. when he asks by voice (with the voice lock), and the coding AI only to undo its own patch.
//!
//! Every restore first makes a fresh copy of the current save, so a restore can itself be undone; that is a step for the
//! caller, not something this function can show.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Owner,
    Jarvis,
    CodingAi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Same,
    /// Both versions are known and they differ.
    Differs,
    /// One of them is not known; SUL cannot tell.
    Unknown,
}

/// Compares a copy's save version with the build's. Blank text counts as not known.
pub fn compare_versions(save: Option<&str>, build: Option<&str>) -> Version {
    fn known(v: Option<&str>) -> Option<&str> {
        v.map(str::trim).filter(|t| !t.is_empty())
    }
    match (known(save), known(build)) {
        (Some(a), Some(b)) if a == b => Version::Same,
        (Some(_), Some(_)) => Version::Differs,
        _ => Version::Unknown,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub who: Who,
    /// The copy belongs to this game.
    pub same_game: bool,
    /// Every file of the copy matched its manifest.
    pub copy_verified: bool,
    pub game_running: bool,
    /// The owner confirmed in SUL's window.
    pub confirmed: bool,
    pub voice_lock_passed: bool,
    /// The owner asked J.A.R.V.I.S. by voice.
    pub asked_by_voice: bool,
    pub version: Version,
    /// The owner saw the version warning and chose to go on.
    pub version_ack: bool,
    /// The copy is the one taken just before the coding AI's own patch of this run.
    pub own_patch_copy: bool,
    pub patch_broke_save: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    WrongGame,
    CopyNotVerified,
    GameRunning,
    /// J.A.R.V.I.S. never restores on its own.
    NotAsked,
    /// The coding AI may only undo its own patch, and only if that patch broke the save.
    NotItsPatch,
    /// The coding AI never decides across versions.
    VersionDiffers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Go {
        /// The owner is told afterwards (when the coding AI acted).
        tell_owner: bool,
    },
    /// Show the confirmation, with the version warning inside it when `version_warning` is true.
    NeedConfirmation {
        version_warning: bool,
    },
    NeedVoiceLock,
    Refuse(Refusal),
}

pub fn decide(r: Request) -> Verdict {
    if !r.same_game {
        return Verdict::Refuse(Refusal::WrongGame);
    }
    if !r.copy_verified {
        return Verdict::Refuse(Refusal::CopyNotVerified);
    }
    if r.game_running {
        return Verdict::Refuse(Refusal::GameRunning);
    }
    let differs = r.version == Version::Differs;
    match r.who {
        Who::Owner => {
            if !r.confirmed || (differs && !r.version_ack) {
                return Verdict::NeedConfirmation {
                    version_warning: differs,
                };
            }
        }
        Who::Jarvis => {
            if !r.asked_by_voice {
                return Verdict::Refuse(Refusal::NotAsked);
            }
            if !r.voice_lock_passed {
                return Verdict::NeedVoiceLock;
            }
            if differs && !r.version_ack {
                return Verdict::NeedConfirmation {
                    version_warning: true,
                };
            }
        }
        Who::CodingAi => {
            if !(r.own_patch_copy && r.patch_broke_save) {
                return Verdict::Refuse(Refusal::NotItsPatch);
            }
            if differs {
                return Verdict::Refuse(Refusal::VersionDiffers);
            }
        }
    }
    Verdict::Go {
        tell_owner: r.who == Who::CodingAi,
    }
}

/// "Undo my last session": the newest copy taken at or before the moment the session started (ties go to the larger id).
/// Copies are `(id, taken_at)`. None when no copy is that old.
pub fn undo_target(copies: &[(u64, i64)], session_start: i64) -> Option<u64> {
    copies
        .iter()
        .filter(|(_, t)| *t <= session_start)
        .max_by_key(|(id, t)| (*t, *id))
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(who: Who) -> Request {
        Request {
            who,
            same_game: true,
            copy_verified: true,
            game_running: false,
            confirmed: false,
            voice_lock_passed: false,
            asked_by_voice: false,
            version: Version::Same,
            version_ack: false,
            own_patch_copy: false,
            patch_broke_save: false,
        }
    }

    fn owner_ok() -> Request {
        Request {
            confirmed: true,
            ..base(Who::Owner)
        }
    }

    fn jarvis_ok() -> Request {
        Request {
            asked_by_voice: true,
            voice_lock_passed: true,
            ..base(Who::Jarvis)
        }
    }

    fn coder_ok() -> Request {
        Request {
            own_patch_copy: true,
            patch_broke_save: true,
            ..base(Who::CodingAi)
        }
    }

    #[test]
    fn versions_compare() {
        assert_eq!(compare_versions(Some("1.4"), Some("1.4")), Version::Same);
        assert_eq!(compare_versions(Some(" 1.4 "), Some("1.4")), Version::Same);
        assert_eq!(compare_versions(Some("1.4"), Some("1.5")), Version::Differs);
        assert_eq!(
            compare_versions(Some("1.4"), Some("1.4.0")),
            Version::Differs
        );
        assert_eq!(compare_versions(None, Some("1.4")), Version::Unknown);
        assert_eq!(compare_versions(Some("1.4"), None), Version::Unknown);
        assert_eq!(compare_versions(None, None), Version::Unknown);
        assert_eq!(compare_versions(Some("  "), Some("1.4")), Version::Unknown);
        assert_eq!(compare_versions(Some("1.4"), Some("")), Version::Unknown);
    }

    #[test]
    fn the_owner_needs_a_confirmation() {
        assert_eq!(
            decide(base(Who::Owner)),
            Verdict::NeedConfirmation {
                version_warning: false
            }
        );
        assert_eq!(decide(owner_ok()), Verdict::Go { tell_owner: false });
    }

    #[test]
    fn a_version_difference_needs_the_owners_choice() {
        let r = Request {
            version: Version::Differs,
            ..owner_ok()
        };
        assert_eq!(
            decide(r),
            Verdict::NeedConfirmation {
                version_warning: true
            }
        );
        let r = Request {
            version_ack: true,
            ..r
        };
        assert_eq!(decide(r), Verdict::Go { tell_owner: false });
        // not knowing a version only needs the ordinary confirmation
        let u = Request {
            version: Version::Unknown,
            ..owner_ok()
        };
        assert_eq!(decide(u), Verdict::Go { tell_owner: false });
    }

    #[test]
    fn the_warning_flag_is_set_even_before_the_first_confirmation() {
        let r = Request {
            version: Version::Differs,
            ..base(Who::Owner)
        };
        assert_eq!(
            decide(r),
            Verdict::NeedConfirmation {
                version_warning: true
            }
        );
    }

    #[test]
    fn jarvis_steps_in_order() {
        assert_eq!(
            decide(base(Who::Jarvis)),
            Verdict::Refuse(Refusal::NotAsked)
        );
        let asked = Request {
            asked_by_voice: true,
            ..base(Who::Jarvis)
        };
        assert_eq!(decide(asked), Verdict::NeedVoiceLock);
        assert_eq!(decide(jarvis_ok()), Verdict::Go { tell_owner: false });
        // a voice lock without being asked is still a refusal
        let lock_only = Request {
            voice_lock_passed: true,
            ..base(Who::Jarvis)
        };
        assert_eq!(decide(lock_only), Verdict::Refuse(Refusal::NotAsked));
        let differs = Request {
            version: Version::Differs,
            ..jarvis_ok()
        };
        assert_eq!(
            decide(differs),
            Verdict::NeedConfirmation {
                version_warning: true
            }
        );
        let acked = Request {
            version_ack: true,
            ..differs
        };
        assert_eq!(decide(acked), Verdict::Go { tell_owner: false });
    }

    #[test]
    fn jarvis_does_not_need_the_owners_window_confirmation() {
        let r = Request {
            confirmed: false,
            ..jarvis_ok()
        };
        assert_eq!(decide(r), Verdict::Go { tell_owner: false });
    }

    #[test]
    fn the_coding_ai_only_undoes_its_own_broken_patch() {
        assert_eq!(decide(coder_ok()), Verdict::Go { tell_owner: true });
        for r in [
            Request {
                own_patch_copy: false,
                ..coder_ok()
            },
            Request {
                patch_broke_save: false,
                ..coder_ok()
            },
            base(Who::CodingAi),
        ] {
            assert_eq!(decide(r), Verdict::Refuse(Refusal::NotItsPatch));
        }
        // confirmations of the owner do not widen what it may do
        let r = Request {
            confirmed: true,
            voice_lock_passed: true,
            asked_by_voice: true,
            ..base(Who::CodingAi)
        };
        assert_eq!(decide(r), Verdict::Refuse(Refusal::NotItsPatch));
    }

    #[test]
    fn the_coding_ai_never_decides_across_versions() {
        let r = Request {
            version: Version::Differs,
            version_ack: true,
            ..coder_ok()
        };
        assert_eq!(decide(r), Verdict::Refuse(Refusal::VersionDiffers));
        let u = Request {
            version: Version::Unknown,
            ..coder_ok()
        };
        assert_eq!(decide(u), Verdict::Go { tell_owner: true });
    }

    #[test]
    fn refusals_come_first_and_in_order_for_everyone() {
        for who in [Who::Owner, Who::Jarvis, Who::CodingAi] {
            let all_ok = match who {
                Who::Owner => owner_ok(),
                Who::Jarvis => jarvis_ok(),
                Who::CodingAi => coder_ok(),
            };
            assert!(matches!(decide(all_ok), Verdict::Go { .. }), "{who:?}");
            let running = Request {
                game_running: true,
                ..all_ok
            };
            assert_eq!(decide(running), Verdict::Refuse(Refusal::GameRunning));
            let damaged = Request {
                copy_verified: false,
                ..running
            };
            assert_eq!(decide(damaged), Verdict::Refuse(Refusal::CopyNotVerified));
            let other = Request {
                same_game: false,
                ..damaged
            };
            assert_eq!(decide(other), Verdict::Refuse(Refusal::WrongGame));
        }
    }

    #[test]
    fn undo_picks_the_newest_copy_from_before_the_session() {
        let copies = [(1, 100), (2, 200), (3, 300), (4, 400)];
        assert_eq!(undo_target(&copies, 350), Some(3));
        assert_eq!(undo_target(&copies, 300), Some(3)); // at the start counts
        assert_eq!(undo_target(&copies, 299), Some(2));
        assert_eq!(undo_target(&copies, 99), None);
        assert_eq!(undo_target(&[], 500), None);
        assert_eq!(undo_target(&copies, 10_000), Some(4));
    }

    #[test]
    fn undo_breaks_ties_by_id_and_ignores_order() {
        let copies = [(9, 200), (5, 200), (7, 100)];
        assert_eq!(undo_target(&copies, 200), Some(9));
        let rev = [(7, 100), (5, 200), (9, 200)];
        assert_eq!(undo_target(&rev, 200), Some(9));
    }

    #[test]
    fn undo_picks_the_newest_by_time_not_by_number() {
        assert_eq!(undo_target(&[(5, 100), (3, 200)], 300), Some(3));
        assert_eq!(undo_target(&[(3, 200), (5, 100)], 300), Some(3));
        assert_eq!(undo_target(&[(3, 200), (7, 200)], 300), Some(7));
        assert_eq!(undo_target(&[(7, 200), (3, 200)], 300), Some(7));
    }
}
