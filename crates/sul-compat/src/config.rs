//! The configuration as the validator sees it: a TOML table read by dotted path.
//!
//! The validator reads `config.toml` without a schema of its own, because the module chapters own their sections and most of
//! them are not built yet. A value is looked up by the path the spec writes (`frame_gen.base_fps_gate`), through the keys the
//! rules declare in [`crate::keys`], so a rule cannot read a path nobody registered and a registered path is type-checked
//! before any rule reads it.
//!
//! **A syntax error does not echo the file.** A configuration holds secrets (a webhook address, an API key reference), and a
//! parser's own message quotes the line it failed on; [`ConfigError`] keeps the position and the parser's short reason only.

use crate::keys::{Fallback, Key, Kind};
use toml::{Table, Value};

/// Why a configuration could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    /// 1-based line of the error (0 when the parser gave no position).
    pub line: usize,
    /// 1-based column, counted in characters.
    pub column: usize,
    /// The parser's own short reason ("expected `=`"), never the text of the file.
    pub reason: String,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "config.toml is not valid TOML at line {}, column {}: {}",
            self.line, self.column, self.reason
        )
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    root: Table,
}

impl Config {
    /// A configuration with nothing in it: every key has its default.
    pub fn empty() -> Self {
        Self { root: Table::new() }
    }

    pub fn from_table(root: Table) -> Self {
        Self { root }
    }

    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        match text.parse::<Table>() {
            Ok(root) => Ok(Self { root }),
            Err(e) => {
                let (line, column) = e.span().map_or((0, 0), |span| position(text, span.start));
                Err(ConfigError {
                    line,
                    column,
                    reason: e.message().to_owned(),
                })
            }
        }
    }

    /// The value at a dotted path, if there is one.
    pub fn get(&self, path: &str) -> Option<&Value> {
        let mut parts = path.split('.');
        let mut value = self.root.get(parts.next()?)?;
        for part in parts {
            value = value.as_table()?.get(part)?;
        }
        Some(value)
    }

    /// The keys of the table at `path` (none when it is absent or not a table), in the file's sorted order.
    pub fn keys(&self, path: &str) -> Vec<&str> {
        match self.get_table(path) {
            Some(table) => table.keys().map(String::as_str).collect(),
            None => Vec::new(),
        }
    }

    /// The entries of the table at `path` as `(key, value)`, in sorted order. The key is the file's own, so it may hold a dot
    /// that a [`Config::get`] path cannot reach: use the value here, not a path built from the key.
    pub fn entries(&self, path: &str) -> Vec<(&str, &Value)> {
        match self.get_table(path) {
            Some(table) => table.iter().map(|(k, v)| (k.as_str(), v)).collect(),
            None => Vec::new(),
        }
    }

    fn get_table(&self, path: &str) -> Option<&Table> {
        if path.is_empty() {
            return Some(&self.root);
        }
        self.get(path)?.as_table()
    }

    /// Every leaf under `prefix` as `(dotted path, value)`, in sorted order. A table is not a leaf; an array is.
    pub fn leaves(&self, prefix: &str) -> Vec<(String, &Value)> {
        fn walk<'a>(table: &'a Table, at: &str, out: &mut Vec<(String, &'a Value)>) {
            for (key, value) in table {
                let path = if at.is_empty() {
                    key.clone()
                } else {
                    format!("{at}.{key}")
                };
                match value {
                    Value::Table(inner) => walk(inner, &path, out),
                    other => out.push((path, other)),
                }
            }
        }
        let mut out = Vec::new();
        if let Some(table) = self.get_table(prefix) {
            walk(table, prefix, &mut out);
        }
        out
    }

    /// The value of `key`: what is in the file, else the key's default. `None` when the file does not have it, the key has no
    /// default, or the value is not a boolean (the type pass reports that last case; a rule sees it as nothing to check).
    pub fn flag(&self, key: &Key) -> Option<bool> {
        match self.get(key.path) {
            Some(Value::Boolean(b)) => Some(*b),
            Some(_) => None,
            None => match key.default {
                Fallback::Bool(b) => Some(b),
                _ => None,
            },
        }
    }

    pub fn number(&self, key: &Key) -> Option<i64> {
        match self.get(key.path) {
            Some(Value::Integer(n)) => Some(*n),
            Some(_) => None,
            None => match key.default {
                Fallback::Int(n) => Some(n),
                _ => None,
            },
        }
    }

    pub fn text(&self, key: &Key) -> Option<&str> {
        match self.get(key.path) {
            Some(Value::String(s)) => Some(s.as_str()),
            Some(_) => None,
            None => match key.default {
                Fallback::Text(s) => Some(s),
                _ => None,
            },
        }
    }

    /// Whether the file itself sets `key` (to anything).
    pub fn is_set(&self, key: &Key) -> bool {
        self.get(key.path).is_some()
    }

    /// Whether the value in the file, if there is one, is of the kind the key declares. A key that is not set is fine.
    pub fn kind_problem(&self, key: &Key) -> Option<&'static str> {
        let value = self.get(key.path)?;
        match (key.kind, value) {
            (Kind::Bool, Value::Boolean(_))
            | (Kind::Int, Value::Integer(_))
            | (Kind::Text, Value::String(_)) => None,
            (Kind::OneOf(values), Value::String(s)) => {
                (!values.contains(&s.as_str())).then_some("one of its listed values")
            }
            (Kind::Bool, _) => Some("a boolean"),
            (Kind::Int, _) => Some("an integer"),
            (Kind::Text | Kind::OneOf(_), _) => Some("a string"),
        }
    }

    /// Set the value at a dotted path, making the tables on the way. A value that is in the way and is not a table is
    /// replaced by one: the rules only set leaves of sections the spec defines.
    pub fn set(&mut self, path: &str, value: Value) {
        let parts: Vec<&str> = path.split('.').collect();
        let Some((leaf, tables)) = parts.split_last() else {
            return;
        };
        let mut table = &mut self.root;
        for part in tables {
            let entry = table
                .entry((*part).to_owned())
                .or_insert_with(|| Value::Table(Table::new()));
            if !entry.is_table() {
                *entry = Value::Table(Table::new());
            }
            let Some(next) = entry.as_table_mut() else {
                return;
            };
            table = next;
        }
        table.insert((*leaf).to_owned(), value);
    }
}

/// 1-based line and column (in characters) of a byte offset.
fn position(text: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(text.len());
    let before = text.get(..offset).unwrap_or("");
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENABLED: Key = Key::new("a.b.enabled", Kind::Bool, Fallback::Bool(true), "test");
    const COUNT: Key = Key::new("a.count", Kind::Int, Fallback::None, "test");
    const NAME: Key = Key::new("a.name", Kind::Text, Fallback::Text("x"), "test");
    const MODE: Key = Key::new("a.mode", Kind::OneOf(&["p", "q"]), Fallback::None, "test");

    fn cfg(text: &str) -> Config {
        Config::parse(text).expect("valid toml")
    }

    #[test]
    fn dotted_keys_and_tables_are_the_same_thing() {
        let a = cfg("[a.b]\nenabled = false\n");
        let b = cfg("a.b.enabled = false\n");
        let c = cfg("a = { b = { enabled = false } }\n");
        for config in [a, b, c] {
            assert_eq!(config.flag(&ENABLED), Some(false));
        }
    }

    #[test]
    fn a_missing_key_has_its_default_or_nothing() {
        let c = Config::empty();
        assert_eq!(c.flag(&ENABLED), Some(true));
        assert_eq!(c.number(&COUNT), None);
        assert_eq!(c.text(&NAME), Some("x"));
        assert!(!c.is_set(&ENABLED));
        assert!(cfg("a.b.enabled = true").is_set(&ENABLED));
    }

    #[test]
    fn a_value_of_the_wrong_kind_reads_as_nothing_and_is_named_by_the_type_check() {
        let c = cfg("a.b.enabled = \"yes\"\na.count = 2.5\na.name = 7\na.mode = \"z\"\n");
        assert_eq!(
            c.flag(&ENABLED),
            None,
            "not the default: the file says something else"
        );
        assert_eq!(c.number(&COUNT), None);
        assert_eq!(c.text(&NAME), None);
        assert_eq!(c.kind_problem(&ENABLED), Some("a boolean"));
        assert_eq!(c.kind_problem(&COUNT), Some("an integer"));
        assert_eq!(c.kind_problem(&NAME), Some("a string"));
        assert_eq!(c.kind_problem(&MODE), Some("one of its listed values"));
        let ok = cfg("a.b.enabled = true\na.count = 3\na.name = \"y\"\na.mode = \"q\"\n");
        for key in [&ENABLED, &COUNT, &NAME, &MODE] {
            assert_eq!(ok.kind_problem(key), None, "{}", key.path);
        }
        assert_eq!(Config::empty().kind_problem(&ENABLED), None);
    }

    #[test]
    fn a_table_where_a_value_belongs_is_not_a_value() {
        let c = cfg("[a.count]\nx = 1\n");
        assert_eq!(c.number(&COUNT), None);
        assert_eq!(c.kind_problem(&COUNT), Some("an integer"));
        // And a value where a table belongs does not let a deeper path through.
        let d = cfg("a = 5\n");
        assert_eq!(d.get("a.b.enabled"), None);
    }

    #[test]
    fn keys_and_leaves_walk_the_tables_in_sorted_order() {
        let c = cfg(
            "[features]\nz = true\naudio.routing_matrix = false\nbroadcast.capture.game_hook = true\n[other]\nq = 1\n",
        );
        assert_eq!(c.keys("features"), vec!["audio", "broadcast", "z"]);
        let leaves: Vec<String> = c.leaves("features").into_iter().map(|(p, _)| p).collect();
        assert_eq!(
            leaves,
            vec![
                "features.audio.routing_matrix",
                "features.broadcast.capture.game_hook",
                "features.z"
            ]
        );
        assert!(c.keys("nope").is_empty());
        let entries = c.entries("features");
        assert_eq!(
            entries.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            vec!["audio", "broadcast", "z"]
        );
        assert_eq!(entries[2].1, &Value::Boolean(true));
        assert!(c.entries("nope").is_empty() && c.entries("other.q").is_empty());
        // A quoted key with a dot is one key, which `get` cannot reach but `entries` returns.
        let dotted = cfg("[ai.speculative]\n\"a.b_chain\" = [\"none\"]\n");
        assert_eq!(dotted.entries("ai.speculative").len(), 1);
        assert_eq!(dotted.get("ai.speculative.a.b_chain"), None);
        assert!(c.keys("other.q").is_empty(), "a value has no keys");
        assert_eq!(c.leaves("").len(), 4);
    }

    #[test]
    fn set_makes_the_tables_and_replaces_what_is_in_the_way() {
        let mut c = cfg("[music]\nplayback = 5\n");
        c.set("music.playback.gapless", Value::Boolean(false));
        assert_eq!(
            c.get("music.playback.gapless"),
            Some(&Value::Boolean(false))
        );
        c.set("a.b.enabled", Value::Boolean(true));
        assert_eq!(c.flag(&ENABLED), Some(true));
        c.set("a.b.enabled", Value::Boolean(false));
        assert_eq!(c.flag(&ENABLED), Some(false));
    }

    #[test]
    fn a_syntax_error_has_a_position_and_never_the_text_of_the_file() {
        let text = "[webhook]\nurl = \"https://discord.com/api/webhooks/123456789/SECRETSECRET\"\nbroken = = 1\n";
        let err = Config::parse(text).unwrap_err();
        assert_eq!((err.line, err.column > 0), (3, true));
        let shown = format!("{err} {err:?}");
        for secret in ["SECRETSECRET", "webhooks", "discord", "123456789"] {
            assert!(
                !shown.contains(secret),
                "{secret} reached the error: {shown}"
            );
        }
        // The error sits on the line of the break even when an earlier line has multi-byte text.
        let multi = Config::parse("\"é\" = \"ü\"\nx = = 2\n").unwrap_err();
        assert_eq!(multi.line, 2);
    }

    #[test]
    fn position_counts_characters_not_bytes_and_survives_an_offset_past_the_end() {
        // Bytes: a b \n c é(2) = , so the `=` is at byte 6, the third character of line 2.
        assert_eq!(position("ab\ncé=", 6), (2, 3));
        assert_eq!(position("abc", 100), (1, 4));
        assert_eq!(position("", 0), (1, 1));
    }
}
