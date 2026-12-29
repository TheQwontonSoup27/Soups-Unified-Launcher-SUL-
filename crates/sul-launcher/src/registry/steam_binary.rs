//! How Steam writes its binary files: blocks in blocks, and in them values, each with its sort and its key.

/// Bytes that are read one after the other. `None` when there are not enough.
pub(super) struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (these, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(these)
    }

    pub fn number(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    /// Text ends with a zero.
    pub fn text(&mut self) -> Option<&'a [u8]> {
        let end = self.0.iter().position(|b| *b == 0)?;
        let text = self.take(end);
        self.take(1)?;
        text
    }
}

/// The two sorts of values that SUL reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Value<'a> {
    Text(&'a [u8]),
    Number(u32),
}

/// Files of different age hold a number where others hold a text.
impl Value<'_> {
    pub fn text(self) -> String {
        match self {
            Self::Text(text) => String::from_utf8_lossy(text).trim().to_owned(),
            Self::Number(number) => number.to_string(),
        }
    }

    /// 0 for a text that is no number.
    pub fn number(self) -> u32 {
        match self {
            Self::Text(text) => {
                let text = std::str::from_utf8(text).ok();
                text.and_then(|text| text.parse().ok()).unwrap_or(0)
            }
            Self::Number(number) => number,
        }
    }
}

/// Shows every text and every whole number, with the names of the blocks it is in, the outermost first, and its own key. `key` reads
/// a key: some files hold the word itself, some its place in a list. `None` when the bytes are laid out in another way or end too
/// early; what was shown until then is not to be trusted.
pub(super) fn each<'a>(
    mut bytes: Bytes<'a>,
    mut key: impl FnMut(&mut Bytes<'a>) -> Option<&'a [u8]>,
    mut show: impl FnMut(&[&'a [u8]], &'a [u8], Value<'a>),
) -> Option<()> {
    let mut blocks = Vec::new();
    loop {
        let sort = bytes.take(1)?[0];
        if sort == 8 {
            // A block ends. The last one is the end of it all.
            if blocks.pop().is_none() {
                return Some(());
            }
            continue;
        }
        let key = key(&mut bytes)?;
        match sort {
            0 => blocks.push(key),
            1 => show(&blocks, key, Value::Text(bytes.text()?)),
            2 => show(&blocks, key, Value::Number(bytes.number()?)),
            3 | 4 | 6 => _ = bytes.take(4)?,
            7 | 10 => _ = bytes.take(8)?,
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bytes, each};

    /// Every text and number, as "block/block/key = value".
    fn shown(bytes: &[u8]) -> Option<Vec<String>> {
        let mut shown = Vec::new();
        each(Bytes(bytes), Bytes::text, |blocks, key, value| {
            let path = [blocks, &[key]].concat().join(&b'/');
            let path = String::from_utf8_lossy(&path).into_owned();
            shown.push(format!("{path} = {} {}", value.text(), value.number()));
        })?;
        Some(shown)
    }

    #[test]
    fn values_come_with_their_blocks_and_other_sorts_are_passed_over() {
        let bytes = [
            &b"\x00soup\x00\x01name\x00 Hot \x00"[..],
            b"\x00bowl\x00\x02size\x00\x05\x01\x00\x00\x08",
            b"\x03a\x001234\x04b\x001234\x06c\x001234\x07d\x0012345678\x0ae\x0012345678",
            b"\x01spoons\x0012\x00\x08\x08",
        ];
        let expected = [
            "soup/name = Hot 0",
            "soup/bowl/size = 261 261",
            "soup/spoons = 12 12",
        ];
        assert_eq!(shown(&bytes.concat()).unwrap(), expected);
    }

    #[test]
    fn a_sort_nobody_knows_and_an_early_end_give_nothing() {
        assert_eq!(shown(b"\x01a\x00b\x00\x08").unwrap().len(), 1);
        assert_eq!(shown(b"\x01a\x00b\x00\x09c\x00\x08"), None);
        assert_eq!(shown(b"\x01a\x00b\x00"), None);
        assert_eq!(shown(b""), None);
    }
}
