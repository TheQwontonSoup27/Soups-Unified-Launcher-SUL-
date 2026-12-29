//! When SUL copies a game's saves (D-196). The owner chose three moments: after a game closes, before any mod, build,
//! update or AI patch, and before each launch; he can also ask for a copy. There is no timer while he plays.

/// Free space that must stay over what a copy needs, in MiB.
pub const SPACE_MARGIN_MIB: u64 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    ModInstall,
    BuildSwitch,
    Update,
    AiPatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    GameClosed,
    BeforeLaunch,
    BeforeChange(Change),
    OnRequest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    /// The per-game switch.
    pub enabled: bool,
    pub game_running: bool,
    /// The saves differ from the newest copy.
    pub changed_since_last: bool,
    pub free_mib: u64,
    pub need_mib: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Copy,
    /// Not while the game runs; ask again when it has closed.
    WaitForGameEnd,
    Skip(SkipWhy),
    /// Not enough room. For a change (mod, build, update, patch) this means the change must not start.
    StopNoSpace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipWhy {
    SwitchedOff,
    /// The newest copy already holds these saves.
    SameAsLast,
}

pub fn decide(moment: Moment, f: Facts) -> Decision {
    if !f.enabled && moment != Moment::OnRequest {
        return Decision::Skip(SkipWhy::SwitchedOff);
    }
    if f.game_running {
        return Decision::WaitForGameEnd;
    }
    if !f.changed_since_last && moment != Moment::OnRequest {
        return Decision::Skip(SkipWhy::SameAsLast);
    }
    if f.free_mib < f.need_mib.saturating_add(SPACE_MARGIN_MIB) {
        return Decision::StopNoSpace;
    }
    Decision::Copy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> Facts {
        Facts {
            enabled: true,
            game_running: false,
            changed_since_last: true,
            free_mib: 10_000,
            need_mib: 100,
        }
    }

    const ALL: [Moment; 7] = [
        Moment::GameClosed,
        Moment::BeforeLaunch,
        Moment::OnRequest,
        Moment::BeforeChange(Change::ModInstall),
        Moment::BeforeChange(Change::BuildSwitch),
        Moment::BeforeChange(Change::Update),
        Moment::BeforeChange(Change::AiPatch),
    ];

    #[test]
    fn every_moment_copies_when_all_is_well() {
        for m in ALL {
            assert_eq!(decide(m, ok()), Decision::Copy, "{m:?}");
        }
    }

    #[test]
    fn switched_off_skips_everything_but_a_request() {
        let f = Facts {
            enabled: false,
            ..ok()
        };
        for m in ALL {
            let want = if m == Moment::OnRequest {
                Decision::Copy
            } else {
                Decision::Skip(SkipWhy::SwitchedOff)
            };
            assert_eq!(decide(m, f), want, "{m:?}");
        }
    }

    #[test]
    fn never_while_the_game_runs() {
        let f = Facts {
            game_running: true,
            ..ok()
        };
        for m in ALL {
            assert_eq!(decide(m, f), Decision::WaitForGameEnd, "{m:?}");
        }
    }

    #[test]
    fn a_running_game_waits_even_when_the_switch_is_off_only_for_a_request() {
        let f = Facts {
            enabled: false,
            game_running: true,
            ..ok()
        };
        assert_eq!(decide(Moment::OnRequest, f), Decision::WaitForGameEnd);
        assert_eq!(
            decide(Moment::GameClosed, f),
            Decision::Skip(SkipWhy::SwitchedOff)
        );
    }

    #[test]
    fn unchanged_saves_are_not_copied_again_unless_asked() {
        let f = Facts {
            changed_since_last: false,
            ..ok()
        };
        for m in ALL {
            let want = if m == Moment::OnRequest {
                Decision::Copy
            } else {
                Decision::Skip(SkipWhy::SameAsLast)
            };
            assert_eq!(decide(m, f), want, "{m:?}");
        }
    }

    #[test]
    fn a_running_game_beats_unchanged() {
        let f = Facts {
            game_running: true,
            changed_since_last: false,
            ..ok()
        };
        assert_eq!(decide(Moment::GameClosed, f), Decision::WaitForGameEnd);
    }

    #[test]
    fn space_boundary() {
        let need = 100;
        let at = Facts {
            free_mib: need + SPACE_MARGIN_MIB,
            need_mib: need,
            ..ok()
        };
        assert_eq!(decide(Moment::GameClosed, at), Decision::Copy);
        let under = Facts {
            free_mib: need + SPACE_MARGIN_MIB - 1,
            need_mib: need,
            ..ok()
        };
        for m in ALL {
            assert_eq!(decide(m, under), Decision::StopNoSpace, "{m:?}");
        }
    }

    #[test]
    fn a_huge_need_does_not_wrap_around() {
        let f = Facts {
            need_mib: u64::MAX,
            free_mib: 5,
            ..ok()
        };
        assert_eq!(decide(Moment::GameClosed, f), Decision::StopNoSpace);
    }

    #[test]
    fn no_space_is_checked_after_unchanged() {
        let f = Facts {
            changed_since_last: false,
            free_mib: 0,
            ..ok()
        };
        assert_eq!(
            decide(Moment::BeforeLaunch, f),
            Decision::Skip(SkipWhy::SameAsLast)
        );
    }

    #[test]
    fn the_space_margin_is_512_mib_exactly() {
        assert_eq!(SPACE_MARGIN_MIB, 512);
        let with = |free_mib, need_mib| Facts {
            free_mib,
            need_mib,
            ..ok()
        };
        assert_eq!(
            decide(Moment::GameClosed, with(611, 100)),
            Decision::StopNoSpace
        );
        assert_eq!(decide(Moment::GameClosed, with(612, 100)), Decision::Copy);
        // a huge need must not wrap around to a small one
        assert_eq!(
            decide(Moment::GameClosed, with(1000, u64::MAX)),
            Decision::StopNoSpace
        );
    }
}
