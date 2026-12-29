//! What Windows itself wrote down (Windows only). SUL only reads it.

use std::io;

#[link(name = "wevtapi")]
unsafe extern "system" {
    fn EvtQuery(session: isize, log: *const u16, query: *const u16, flags: u32) -> isize;
    fn EvtNext(
        found: isize,
        room: u32,
        notes: *mut isize,
        milliseconds: u32,
        flags: u32,
        count: *mut u32,
    ) -> i32;
    fn EvtRender(
        context: isize,
        note: isize,
        form: u32,
        size: u32,
        text: *mut u16,
        used: *mut u32,
        properties: *mut u32,
    ) -> i32;
    fn EvtClose(handle: isize) -> i32;
}

/// The name in the query is that of a log, not of a file.
const A_LOG: u32 = 1;
/// As XML.
const XML: u32 = 1;
const INFINITE: u32 = u32::MAX;
const ERROR_NO_MORE_ITEMS: i32 = 259;

/// The programs that ended with an error (1000), and those that were closed because they did not answer any more (1002), in the last
/// ninety days.
const CRASHES: &str = "*[System[Provider[@Name='Application Error' or @Name='Application Hang'] and (EventID=1000 or EventID=1002) \
                       and TimeCreated[timediff(@SystemTime) <= 7776000000]]]";

/// What Windows wrote down about programs that crashed, as XML, the oldest first.
pub fn crash_notes() -> io::Result<Vec<String>> {
    notes("Application", CRASHES)
}

fn notes(log: &str, query: &str) -> io::Result<Vec<String>> {
    let [log, query] = [log, query].map(|t| t.encode_utf16().chain([0]).collect::<Vec<_>>());
    // SAFETY: both texts end with a zero and outlive the call.
    let found = unsafe { EvtQuery(0, log.as_ptr(), query.as_ptr(), A_LOG) };
    if found == 0 {
        return Err(io::Error::last_os_error());
    }
    let found = Handle(found);
    let (mut notes, mut room) = (Vec::new(), Vec::new());
    loop {
        let mut some = [0; 64];
        let mut count = 0;
        // SAFETY: the handle is open, `some` has room for as many handles as it says, and all outlive the call.
        let more = unsafe {
            EvtNext(
                found.0,
                some.len() as u32,
                some.as_mut_ptr(),
                INFINITE,
                0,
                &mut count,
            )
        };
        if more == 0 {
            let error = io::Error::last_os_error();
            return match error.raw_os_error() {
                Some(ERROR_NO_MORE_ITEMS) => Ok(notes),
                _ => Err(error),
            };
        }
        for note in some.into_iter().take(count as usize).map(Handle) {
            notes.push(note.text(&mut room)?);
        }
    }
}

/// Something that Windows opened for SUL: what it found, or one note of that.
struct Handle(isize);

impl Handle {
    /// The note as XML. `room` can be used again for the next one.
    fn text(&self, room: &mut Vec<u16>) -> io::Result<String> {
        loop {
            let size = size_of_val(room.as_slice()) as u32;
            let (mut used, mut properties) = (0, 0);
            // SAFETY: the handle is open, `room` has room for `size` bytes, and all outlive the call.
            let written = unsafe {
                EvtRender(
                    0,
                    self.0,
                    XML,
                    size,
                    room.as_mut_ptr(),
                    &mut used,
                    &mut properties,
                )
            };
            if written != 0 {
                let text = &room[..used as usize / size_of::<u16>()];
                return Ok(String::from_utf16_lossy(text)
                    .trim_end_matches('\0')
                    .to_owned());
            }
            if used <= size {
                return Err(io::Error::last_os_error());
            }
            // There was too little room, and this is how much it takes.
            room.resize((used as usize).div_ceil(size_of::<u16>()), 0);
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Windows gave this handle to SUL, and nothing uses it any more.
        unsafe { EvtClose(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever any program wrote down in the last day. Windows itself does that at every start.
    const LATELY: &str = "*[System[TimeCreated[timediff(@SystemTime) <= 86400000]]]";

    #[test]
    fn it_reads_every_note_of_a_log_the_oldest_first() {
        let notes = notes("System", LATELY).unwrap();
        assert!(!notes.is_empty());
        let number = |note: &String| {
            assert!(note.starts_with("<Event "), "{note:?}");
            assert!(note.ends_with("</Event>"), "{note:?}");
            let (_, rest) = note.split_once("<EventRecordID>").unwrap();
            rest.split_once('<').unwrap().0.parse::<u64>().unwrap()
        };
        let numbers: Vec<_> = notes.iter().map(number).collect();
        assert!(numbers.is_sorted(), "{numbers:?}");
    }

    #[test]
    fn it_asks_for_crashes_in_words_that_windows_understands() {
        for note in crash_notes().unwrap() {
            assert!(note.contains("'Application "), "{note}");
        }
    }

    #[test]
    fn what_windows_cannot_answer_is_an_error() {
        assert!(notes("SUL has no log of its own", LATELY).is_err());
        assert!(notes("System", "not a question").is_err());
    }
}
