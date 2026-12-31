//! The words of a post on Steam.
//!
//! Its makers write with marks in brackets, `[b]` or `[*]`, and in old posts with those of web pages, `<b>` or `<li>`. Only the words and
//! what they are come out here: a heading, a paragraph or a point of a list. Pictures, films and where a link goes stay on Steam. So the
//! page has nothing to load, and nothing in a post can be pressed or run.

use serde::Serialize;

/// One line of a post.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub kind: Kind,
    /// For a point: in how many other points it lies.
    pub depth: u8,
    /// It tells something that not everybody wants to know before they play.
    pub spoiler: bool,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Heading,
    Text,
    Point,
}

/// The marks in brackets. Everything else in brackets is a word, such as a key to press.
const BRACKETS: [&str; 30] = [
    "*",
    "b",
    "i",
    "u",
    "s",
    "strike",
    "p",
    "url",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "list",
    "olist",
    "table",
    "tr",
    "th",
    "td",
    "quote",
    "code",
    "noparse",
    "spoiler",
    "expand",
    "carousel",
    "img",
    "video",
    "previewyoutube",
];
/// The marks of web pages.
const ANGLES: [&str; 37] = [
    "a",
    "b",
    "strong",
    "i",
    "em",
    "u",
    "s",
    "strike",
    "small",
    "big",
    "span",
    "font",
    "center",
    "div",
    "p",
    "br",
    "hr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "table",
    "tbody",
    "tr",
    "th",
    "td",
    "blockquote",
    "img",
    "iframe",
    "video",
    "script",
    "style",
];
/// What stands between two of these is no text.
const NO_TEXT: [&str; 7] = [
    "img",
    "video",
    "previewyoutube",
    "dynamiclink",
    "iframe",
    "script",
    "style",
];
/// Signs that old posts write as `&name;`.
const SIGNS: [(&str, char); 17] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("trade", '™'),
    ("reg", '®'),
    ("copy", '©'),
    ("hellip", '…'),
    ("bull", '•'),
    ("middot", '·'),
    ("ndash", '–'),
    ("mdash", '—'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("ldquo", '“'),
    ("rdquo", '”'),
];
/// The same by a number that only Windows gave them.
const WINDOWS_SIGNS: [(u32, char); 9] = [
    (133, '…'),
    (145, '‘'),
    (146, '’'),
    (147, '“'),
    (148, '”'),
    (149, '•'),
    (150, '–'),
    (151, '—'),
    (153, '™'),
];
/// How far SUL looks for the end of a mark, and for the end of what is no text, in bytes and in letters.
const LONGEST_MARK: usize = 1_000;
const LONGEST_NO_TEXT: usize = 5_000;
/// A bold line with more letters is a paragraph.
const LONGEST_HEADING: usize = 80;
/// Makers in Japan put these before a heading. One of the first three makes a short line a heading.
const HEADING_SIGNS: [char; 7] = ['▼', '■', '◆', '●', '・', '･', ' '];
const DEEPEST: u8 = 5;

pub(crate) fn lines(post: &str) -> Vec<Line> {
    let mut page = Page::default();
    let mut rest = post;
    while let Some(letter) = rest.chars().next() {
        let after = &rest[letter.len_utf8()..];
        rest = match letter {
            // So a bracket is written that begins no mark.
            '\\' if after.starts_with('[') => {
                page.say('[');
                &after[1..]
            }
            '\n' => {
                page.end_line();
                after
            }
            '&' => {
                let (sign, after) = sign(after).unwrap_or(('&', after));
                page.say(sign);
                after
            }
            _ => match mark(rest) {
                Some(mark) => page.take(&mark),
                None => {
                    page.say(letter);
                    after
                }
            },
        };
    }
    page.end_line();
    page.lines
}

struct Mark<'a> {
    name: &'static str,
    /// It ends what another one began.
    ends: bool,
    /// What stands behind it.
    after: &'a str,
}

/// The mark with which `text` begins.
fn mark(text: &str) -> Option<Mark<'_>> {
    let (known, end) = match text.as_bytes().first()? {
        b'[' => (&BRACKETS[..], b']'),
        b'<' => (&ANGLES[..], b'>'),
        _ => return None,
    };
    let inside = &text[1..];
    let (ends, inside) = match inside.strip_prefix('/') {
        Some(inside) => (true, inside),
        None => (false, inside),
    };
    let length = inside.find(|c: char| !c.is_ascii_alphanumeric() && c != '*')?;
    let (word, more) = inside.split_at(length);
    // One capital letter in brackets is a key to press.
    if end == b']' && word.len() == 1 && word.as_bytes()[0].is_ascii_uppercase() {
        return None;
    }
    let mut known = known.iter().chain(&NO_TEXT);
    let name = known.find(|name| name.eq_ignore_ascii_case(word))?;
    let mut more_bytes = more.bytes();
    if !more_bytes
        .next()
        .is_some_and(|b| b == end || b"= /".contains(&b))
    {
        return None;
    }
    let length = more.bytes().take(LONGEST_MARK).position(|b| b == end)?;
    Some(Mark {
        name,
        ends,
        after: &more[length + 1..],
    })
}

/// What stands behind the end of `name`, unless it begins once more before that.
fn behind<'a>(name: &str, text: &'a str) -> Option<&'a str> {
    let marks = text.char_indices().take(LONGEST_NO_TEXT);
    let mut same = marks
        .filter_map(|(at, _)| mark(&text[at..]))
        .filter(|mark| mark.name == name);
    same.next().filter(|mark| mark.ends).map(|mark| mark.after)
}

/// The sign that is written as `&name;` or `&#number;`, and what stands behind it. `text` begins behind the `&`.
fn sign(text: &str) -> Option<(char, &str)> {
    // A wide gap is made of many of these, and some posts leave out the last sign of each.
    if let Some(after) = text.strip_prefix("nbsp") {
        return Some((' ', after.strip_prefix(';').unwrap_or(after)));
    }
    let end = text.bytes().take(10).position(|b| b == b';')?;
    let (name, after) = (&text[..end], &text[end + 1..]);
    let sign = match name.strip_prefix('#') {
        Some(number) => {
            let number = match number.strip_prefix(['x', 'X']) {
                Some(number) => u32::from_str_radix(number, 16).ok()?,
                None => number.parse().ok()?,
            };
            let windows = WINDOWS_SIGNS.iter().find(|(n, _)| *n == number);
            windows.map_or_else(|| char::from_u32(number), |(_, sign)| Some(*sign))?
        }
        None => SIGNS.iter().find(|(n, _)| *n == name)?.1,
    };
    (!sign.is_control()).then_some((sign, after))
}

/// Signs without a width, and those that turn the direction of what follows.
fn is_unseen(letter: char) -> bool {
    (letter.is_control() && !letter.is_whitespace())
        || matches!(letter, '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// A text on one line, without signs that nobody sees.
pub(crate) fn one_line(text: &str) -> String {
    let seen: String = text.chars().filter(|c| !is_unseen(*c)).collect();
    seen.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Lines of such signs only divide a post.
fn is_drawn(letter: char) -> bool {
    "-–—=_*~•・･ ＝－＿～".contains(letter) || ('\u{2500}'..='\u{25ff}').contains(&letter)
}

/// What stands behind a point that was typed by hand.
fn typed_point(line: &str) -> Option<&str> {
    let point = line.chars().next()?;
    let rest = &line[point.len_utf8()..];
    let next = rest.chars().next()?;
    let is_one = match point {
        '•' | '・' | '･' | '⤷' => true,
        '-' => next == ' ' || next.is_alphabetic(),
        _ => next == ' ' && "–—*·●▪►".contains(point),
    };
    is_one.then(|| rest.trim_start())
}

/// The post so far.
#[derive(Default)]
struct Page {
    lines: Vec<Line>,
    line: String,
    /// Something in this line is not bold.
    plain: bool,
    /// Something in this line is a spoiler.
    tells: bool,
    point: bool,
    heading: bool,
    cell: bool,
    lists: u8,
    bold: u8,
    spoiler: u8,
}

impl Page {
    fn say(&mut self, letter: char) {
        if is_unseen(letter) {
            return;
        }
        if !letter.is_whitespace() {
            self.plain |= self.bold == 0;
            self.tells |= self.spoiler > 0;
        }
        self.line.push(letter);
    }

    /// Gives what is to be read next.
    fn take<'a>(&mut self, mark: &Mark<'a>) -> &'a str {
        let count = |n: u8| {
            if mark.ends {
                n.saturating_sub(1)
            } else {
                n.saturating_add(1)
            }
        };
        match mark.name {
            "b" | "strong" => self.bold = count(self.bold),
            "spoiler" => self.spoiler = count(self.spoiler),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.end_line();
                self.heading = !mark.ends;
            }
            "*" | "li" => {
                self.end_line();
                self.point = !mark.ends;
            }
            "list" | "olist" | "ul" | "ol" => {
                self.end_line();
                self.point = false;
                self.lists = count(self.lists);
            }
            "th" | "td" => {
                self.cell = !mark.ends;
                if self.cell && !self.line.trim().is_empty() {
                    self.line.push_str(" | ");
                }
            }
            "p" | "br" if self.cell => self.line.push(' '),
            "p" | "br" | "hr" | "div" | "center" | "table" | "tr" | "quote" | "blockquote"
            | "expand" | "carousel" => {
                self.end_line();
            }
            name if !mark.ends && NO_TEXT.contains(&name) => {
                return behind(name, mark.after).unwrap_or(mark.after);
            }
            _ => {}
        }
        mark.after
    }

    fn end_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        let plain = std::mem::take(&mut self.plain);
        let spoiler = std::mem::take(&mut self.tells);
        let line = one_line(&line);
        if line.chars().all(is_drawn) {
            return;
        }
        let point = typed_point(&line);
        let heading = line.strip_prefix(&HEADING_SIGNS[..3]).map(str::trim_start);
        let in_brackets = line.starts_with('[') && line.ends_with(']');
        let short = line.chars().count() <= LONGEST_HEADING;
        let (kind, text) = if self.heading {
            (Kind::Heading, line.trim_start_matches(HEADING_SIGNS))
        } else if self.point || point.is_some() {
            (Kind::Point, point.unwrap_or(&line))
        } else if short && (!plain || in_brackets || heading.is_some()) {
            (Kind::Heading, heading.unwrap_or(&line))
        } else {
            (Kind::Text, &*line)
        };
        self.lines.push(Line {
            kind,
            depth: if kind == Kind::Point {
                self.lists.saturating_sub(1).min(DEEPEST)
            } else {
                0
            },
            spoiler,
            text: text.to_owned(),
        });
        self.point = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As one reads it: `# ` before a heading, `- ` before a point, with two spaces for each point around it, and `? ` before a spoiler.
    fn read(post: &str) -> Vec<String> {
        let shown = |line: Line| {
            let before = match line.kind {
                Kind::Heading => "# ".to_owned(),
                Kind::Text => String::new(),
                Kind::Point => "  ".repeat(line.depth.into()) + "- ",
            };
            let spoiler = if line.spoiler { "? " } else { "" };
            format!("{before}{spoiler}{}", line.text)
        };
        lines(post).into_iter().map(shown).collect()
    }

    #[test]
    fn a_post_of_today() {
        let post = r#"[p]\[ KITCHEN ][/p][p][/p][h2]Pots[/h2][p align="start"]We have   news.[/p][list][*][p]Fixed a hole in the pot[/p][/*][*][p]More salt:[/p][list][*][p]Sea salt[/p][/*][/list][/*][*][p]Less pepper[/p][/*][/list][p]Enjoy![/p][hr][/hr]"#;
        assert_eq!(
            read(post),
            [
                "# [ KITCHEN ]",
                "# Pots",
                "We have news.",
                "- Fixed a hole in the pot",
                "- More salt:",
                "  - Sea salt",
                "- Less pepper",
                "Enjoy!",
            ]
        );
    }

    #[test]
    fn a_post_of_yesterday() {
        let post = "The soup is ready.\n\n[b]New:[/b]\n[list]\n[*]A [i]bigger[/i] spoon\n[*][b]Lid:[/b] see [url=https://example.com/a]here[/url]\n[/list]\n[LIST][*]One[/LIST]\n\
            - Typed by hand\n* So as well\n• Or so\n-And so\n・Or that\n-10% salt\n-----\n= = =\n[table][tr][th]Pot[/th][th]Size[/th][/tr][tr][td]Big[/td][td]5[/td][/tr][/table]";
        assert_eq!(
            read(post),
            [
                "The soup is ready.",
                "# New:",
                "- A bigger spoon",
                "- Lid: see here",
                "- One",
                "- Typed by hand",
                "- So as well",
                "- Or so",
                "- And so",
                "- Or that",
                "-10% salt",
                "Pot | Size",
                "Big | 5",
            ]
        );
    }

    #[test]
    fn a_post_from_japan() {
        let long = "a soup so good that everybody who ate it once wants nothing else on any day of the year";
        let post = format!(
            "[p]＝＝＝[/p][p]▼Kitchen[/p][p]・Fixed the lid[/p][p]･ And the pot[/p][p]・[PC] And the spoon[/p][p]⤷It bends[/p][h2]● ■Stew[/h2][h2]･Salt[/h2][h2]・[/h2][p]■ Table[/p][p][b]◆ Plates[/b][/p][p]━━ ━━[/p][p]▼[/p][p]▼ {long}[/p][p]*Lid sold apart[/p]"
        );
        assert_eq!(
            read(&post),
            [
                "# Kitchen",
                "- Fixed the lid",
                "- And the pot",
                "- [PC] And the spoon",
                "- It bends",
                "# Stew",
                "# Salt",
                "# Table",
                "# Plates",
                &format!("▼ {long}"),
                "*Lid sold apart",
            ]
        );
    }

    #[test]
    fn a_post_of_long_ago() {
        let post = " \nUpdates have been released.<br><br><b>Kitchen</b><br>- Fixed the &quot;lid&quot;<br/>&nbsp;&nbsp;- Soup&trade; &amp; Co&#8217;s pot&#x21; &#147;Hot&#148;\
            <ul><li>One</li><li class='x'>Two</li></ul><p>See <a href='https://example.com/'>more</a></p><script>alert(1)</script>AT&T &unknown; &#0;";
        assert_eq!(
            read(post),
            [
                "Updates have been released.",
                "# Kitchen",
                "- Fixed the \"lid\"",
                "- Soup™ & Co’s pot! “Hot”",
                "- One",
                "- Two",
                "See more",
                "AT&T &unknown; &#0;",
            ]
        );
    }

    #[test]
    fn pictures_and_films_stay_out() {
        let post = "[img]{STEAM_CLAN_IMAGE}/1/a.png[/img]Look[previewyoutube=abc;full][/previewyoutube][img src=\"{STEAM_CLAN_IMAGE}/1/b.png\"][/img]\n\
            [video webm=https://example.com/a.webm][/video][dynamiclink href=\"https://example.com\"]\n[/dynamiclink]<img src='https://example.com/c.png'>and see[img]no end\nMore";
        assert_eq!(read(post), ["Look", "and seeno end", "More"]);
    }

    #[test]
    fn what_only_looks_like_a_mark_is_a_word() {
        for words in [
            "Press [E], [A], [B] or [U] to use <name>",
            "[thanks Ann!] We <3 soup, 1 < 2 > 0",
            "Set cl_soup [bool] and C:\\Soup\\new",
            "[ and ] and < and > and [/] and [*",
        ] {
            assert_eq!(read(words), [words]);
        }
    }

    #[test]
    fn what_tells_the_story_says_so() {
        let post = "[p]Fixed [spoiler]the cook[/spoiler] standing still[/p][p]Fixed the pot[/p][spoiler]\n[/spoiler]Bye";
        assert_eq!(
            read(post),
            ["? Fixed the cook standing still", "Fixed the pot", "Bye"]
        );
    }

    #[test]
    fn a_bold_line_is_a_heading_only_when_it_is_short() {
        let long = "word ".repeat(30);
        assert_eq!(
            read(&format!(
                "[b]Kitchen[/b]\n[b]Pots[/b] and pans\n[b]{long}[/b]"
            )),
            ["# Kitchen", "Pots and pans", long.trim()]
        );
    }

    #[test]
    fn signs_that_nobody_sees_are_left_out() {
        assert_eq!(
            read("So\u{200b}up\u{202e} is\u{0} ready\n\u{200b}\n\u{feff}"),
            ["Soup is ready"]
        );
    }

    #[test]
    fn a_post_that_breaks_off_still_ends() {
        for (post, words) in [
            ("[list][*][b", vec!["- [b"]),
            ("[/list][/p][/*]Soup", vec!["Soup"]),
            ("\\", vec!["\\"]),
            ("[url=https://example.com", vec!["[url=https://example.com"]),
            ("<", vec!["<"]),
            ("&", vec!["&"]),
            ("&#99999999999;", vec!["&#99999999999;"]),
            ("&nbsp&nbspPot&nbsp;&nbspLid", vec!["Pot Lid"]),
            ("[list]".repeat(1_000).as_str(), vec![]),
            ("", vec![]),
        ] {
            assert_eq!(read(post), words, "{post:.40}");
        }
        let deep = lines(&("[list][*]a".repeat(1_000)));
        assert_eq!(deep.len(), 1_000);
        assert!(deep.iter().all(|line| line.depth <= 5));
    }
}
