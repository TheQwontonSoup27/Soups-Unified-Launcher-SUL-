//! What can go wrong with a ring, split by who has to do something about it.
//!
//! * **Flow control** ([`IpcError::WouldBlock`], [`IpcError::Empty`]): normal, never a fault. A full ring is the spec's
//!   backpressure (Ch. 7 §2.3: "silent drops are a spec violation").
//! * **The caller's mistake** ([`IpcError::Oversized`], [`IpcError::RoleTaken`]).
//! * **One bad slot** ([`IpcError::Corrupt`]): the slot has been released, the message in it is lost, the ring is fine.
//! * **A dead channel** ([`IpcError::Broken`], [`IpcError::StaleGeneration`], [`IpcError::NotLive`],
//!   [`IpcError::BadSection`]): the ring itself cannot be trusted or has been re-created. These carry the ledger's
//!   `E_IPC_CHANNEL_DEAD` ([`IpcError::code`]); the recovery is the supervisor's ([`crate::supervise`]).

use crate::code::IpcCode;
use sul_ring::RingError;
use thiserror::Error;

/// Which end of a ring an endpoint is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Producer,
    Consumer,
}

impl core::fmt::Display for Role {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Producer => "producer",
            Self::Consumer => "consumer",
        })
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum IpcError {
    /// The ring is full (the spec's `WouldBlock`). The producer retries, or drops the message and counts the loss.
    #[error("ring is full (WouldBlock): retry, or drop the message and count the loss")]
    WouldBlock,
    #[error("ring is empty")]
    Empty,
    #[error("payload exceeds slot capacity ({len} > {max})")]
    Oversized { len: usize, max: usize },
    /// A slot failed its checks. It has been released, so the ring is still usable; the message in it is lost.
    #[error("slot at position {index} is corrupt: {reason}")]
    Corrupt { index: u64, reason: &'static str },
    /// The ring's own state is inconsistent (a position outside what the protocol allows). Nothing was read or written.
    /// The channel is dead until the supervisor re-creates it.
    #[error("ring is broken: {0}")]
    Broken(&'static str),
    /// The memory is not a ring this build can use: header, size or alignment.
    #[error("memory is not a usable ring: {0}")]
    BadSection(&'static str),
    /// The ring was re-created since this endpoint attached. The endpoint must attach again before it does anything else.
    #[error(
        "the ring was re-created (generation {current}); this endpoint is on generation {attached}"
    )]
    StaleGeneration { attached: u64, current: u64 },
    /// The ring is being re-created, or was never set up.
    #[error("the ring is not live")]
    NotLive,
    /// One end of a ring has one holder at a time.
    #[error("the {0} end of this ring is already held")]
    RoleTaken(Role),
}

impl IpcError {
    /// The ledger code for the errors that kill a channel. Flow control, caller mistakes and a single bad slot have none:
    /// the last is the frame layer's `E_WIRE_FRAME_CORRUPT` once the message is read.
    pub fn code(&self) -> Option<IpcCode> {
        match self {
            Self::Broken(_)
            | Self::BadSection(_)
            | Self::StaleGeneration { .. }
            | Self::NotLive => Some(IpcCode::ChannelDead),
            Self::WouldBlock
            | Self::Empty
            | Self::Oversized { .. }
            | Self::Corrupt { .. }
            | Self::RoleTaken(_) => None,
        }
    }

    /// Whether the channel has to be re-created before it can be used again.
    pub fn is_channel_dead(&self) -> bool {
        self.code().is_some()
    }
}

/// Geometry errors from `sul-ring` are the same mistakes seen from this crate.
impl From<RingError> for IpcError {
    fn from(error: RingError) -> Self {
        match error {
            RingError::WouldBlock => Self::WouldBlock,
            RingError::Empty => Self::Empty,
            RingError::Oversized { len, max } => Self::Oversized { len, max },
            RingError::BadGeometry(reason) => Self::BadSection(reason),
            RingError::Corrupt { index, reason } => Self::Corrupt { index, reason },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_errors_keep_their_meaning_and_their_details_when_they_become_ipc_errors() {
        assert_eq!(IpcError::from(RingError::WouldBlock), IpcError::WouldBlock);
        assert_eq!(IpcError::from(RingError::Empty), IpcError::Empty);
        assert_eq!(
            IpcError::from(RingError::Oversized { len: 9, max: 4 }),
            IpcError::Oversized { len: 9, max: 4 }
        );
        assert_eq!(
            IpcError::from(RingError::BadGeometry("why")),
            IpcError::BadSection("why")
        );
        assert_eq!(
            IpcError::from(RingError::Corrupt {
                index: 7,
                reason: "because"
            }),
            IpcError::Corrupt {
                index: 7,
                reason: "because"
            }
        );
    }

    #[test]
    fn only_the_errors_that_kill_a_channel_carry_its_code() {
        let dead = [
            IpcError::Broken("x"),
            IpcError::BadSection("x"),
            IpcError::StaleGeneration {
                attached: 1,
                current: 2,
            },
            IpcError::NotLive,
        ];
        for error in dead {
            assert_eq!(error.code(), Some(IpcCode::ChannelDead), "{error}");
            assert!(error.is_channel_dead());
        }
        let alive = [
            IpcError::WouldBlock,
            IpcError::Empty,
            IpcError::Oversized { len: 2, max: 1 },
            IpcError::Corrupt {
                index: 0,
                reason: "x",
            },
            IpcError::RoleTaken(Role::Producer),
            IpcError::RoleTaken(Role::Consumer),
        ];
        for error in alive {
            assert_eq!(error.code(), None, "{error}");
            assert!(!error.is_channel_dead());
        }
        assert_eq!(Role::Producer.to_string(), "producer");
        assert_eq!(Role::Consumer.to_string(), "consumer");
    }
}
