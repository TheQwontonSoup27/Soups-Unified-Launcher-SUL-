//! `sul-ipc dump`: the newest messages of a ring as JSON lines (Ch. 7 §2.4: "`sul-ipc dump --stream <name> --last <N>`").
//!
//! The first line describes the ring; each following line is one message, oldest first. Nothing is consumed and no end is
//! taken ([`crate::peek`]), so it is safe against a running pair.
//!
//! **Content is hidden by default.** A token ring carries what the model is saying and a control ring carries commands, and
//! `sul-ipc dump` output is what a person pastes into a bug report. So a line holds the position, state, timestamp and
//! length, plus a `kind` that the *caller's* decoder supplies (for `sul-wire` frames, the variant name), and bytes only when
//! the caller asks for [`Content::Hex`], with a limit. This crate does not know the message schema: the decoder is a closure.
//!
//! Every string that reaches the output is written through [`json_string`], so a decoder (or a stream name, or anything
//! else) cannot break the line structure whatever bytes it holds.

use crate::error::IpcError;
use crate::region::Region;
use crate::ring::{Peeked, peek};
use crate::supervise::health;
use core::fmt::Write as _;
use sul_ipc_types::SlotState;

/// Whether message bytes are written out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Metadata only. The default for anything a person might share.
    Hidden,
    /// Up to `max_bytes` of each message, in hex. A longer message is cut and says so (`"hex_truncated": true`).
    Hex { max_bytes: usize },
}

/// Writes `text` as a JSON string literal, quotes included. Control characters and `"` and `\` are escaped; everything else
/// is valid UTF-8 already (a `&str`) and goes through as it is.
pub fn json_string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn state_name(state: SlotState) -> &'static str {
    match state {
        SlotState::Empty => "empty",
        SlotState::Writing => "writing",
        SlotState::Full => "full",
        SlotState::Reading => "reading",
        SlotState::Free => "free",
    }
}

fn hex(bytes: &[u8], out: &mut String) {
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
}

/// The newest `last` messages of the ring in `region` as JSON lines (each line ends in `\n`).
///
/// `describe` gets a message's bytes and returns what to print as its `kind`, or `None` if the bytes are not a message it
/// knows. `now_ns` is the caller's clock reading, for the heartbeat ages on the first line.
pub fn dump<R: Region>(
    region: &R,
    last: usize,
    content: Content,
    now_ns: u64,
    describe: impl Fn(&[u8]) -> Option<String>,
) -> Result<String, IpcError> {
    let seen = health(region, now_ns)?;
    let Peeked {
        slots,
        torn,
        head,
        tail,
        ..
    } = peek(region, last)?;

    let mut out = String::new();
    out.push_str("{\"stream\":");
    json_string(seen.stream.name(), &mut out);
    let _ = writeln!(
        out,
        ",\"generation\":{},\"capacity\":{},\"head\":{head},\"tail\":{tail},\"shown\":{},\"torn\":{torn},\
         \"would_block\":{},\"dropped\":{},\"corrupt\":{},\"producer_held\":{},\"consumer_held\":{},\
         \"producer_age_ns\":{},\"consumer_age_ns\":{}}}",
        seen.generation,
        seen.capacity,
        slots.len(),
        seen.would_block,
        seen.dropped,
        seen.corrupt,
        seen.producer_held,
        seen.consumer_held,
        seen.producer_age_ns()
            .map_or_else(|| "null".to_owned(), |age| age.to_string()),
        seen.consumer_age_ns()
            .map_or_else(|| "null".to_owned(), |age| age.to_string()),
    );

    for slot in &slots {
        let _ = write!(
            out,
            "{{\"position\":{},\"state\":\"{}\",\"timestamp_ns\":{},\"len\":{},\"kind\":",
            slot.position,
            state_name(slot.state),
            slot.timestamp_ns,
            slot.bytes.len(),
        );
        match describe(&slot.bytes) {
            Some(kind) => json_string(&kind, &mut out),
            None => out.push_str("null"),
        }
        if let Content::Hex { max_bytes } = content {
            let shown = &slot.bytes[..slot.bytes.len().min(max_bytes)];
            out.push_str(",\"hex\":\"");
            hex(shown, &mut out);
            out.push('"');
            if shown.len() < slot.bytes.len() {
                out.push_str(",\"hex_truncated\":true");
            }
        }
        out.push_str("}\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escaped(text: &str) -> String {
        let mut out = String::new();
        json_string(text, &mut out);
        out
    }

    #[test]
    fn strings_are_escaped_so_a_line_cannot_be_broken() {
        assert_eq!(escaped("plain"), "\"plain\"");
        assert_eq!(escaped("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(escaped("line1\nline2\r\t"), "\"line1\\nline2\\r\\t\"");
        assert_eq!(escaped("\u{0}\u{1f}\u{7f}"), "\"\\u0000\\u001f\\u007f\"");
        assert_eq!(escaped("héllo ✓"), "\"héllo ✓\"");
        assert_eq!(escaped(""), "\"\"");
        // No raw newline can survive, whatever the input.
        let nasty: String = (0u8..128).map(char::from).collect();
        assert!(!escaped(&nasty).contains('\n'));
        assert!(!escaped(&nasty).contains('\r'));
    }

    #[test]
    fn hex_is_lower_case_pairs() {
        let mut out = String::new();
        hex(&[0x00, 0x0f, 0xa5, 0xff], &mut out);
        assert_eq!(out, "000fa5ff");
    }
}
