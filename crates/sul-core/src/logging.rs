//! Structured JSONL logging with secret redaction. Secrets must never reach logs.

use crate::{Result, error::io};
use serde_json::{Map, Value, json};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Field names (matched anywhere in the name, in any case) whose value is never written. `webhook` is here
/// because a Discord webhook URL carries its own secret: anyone who has it can post to the channel.
const SENSITIVE: &[&str] = &[
    "password",
    "passwd",
    "token",
    "secret",
    "authorization",
    "api_key",
    "apikey",
    "cookie",
    "session",
    "webhook",
];

/// Names (whole, any case) of query parameters in a web address whose value is never written. Steam's web service takes
/// its key in the address, and the message of a failed request usually quotes the whole address (D-193).
const SECRET_PARAMS: &[&str] = &["key", "access_token", "token", "api_key", "apikey"];

const REDACTED: &str = "[REDACTED]";

pub struct Logger {
    path: PathBuf,
    file: Mutex<std::fs::File>,
}

fn is_sensitive(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    SENSITIVE.iter().any(|s| k.contains(s))
}

/// Characters that end a URL inside running text: white space, quotes, brackets and commas. Everything
/// else is taken to belong to the URL, so a trailing `)` or `"` is left alone but a query string is not.
fn is_url_char(c: char) -> bool {
    !(c.is_whitespace()
        || matches!(
            c,
            '"' | '\'' | '`' | '<' | '>' | '(' | ')' | '[' | ']' | '{' | '}' | ','
        ))
}

/// Whether one run of URL characters is a Discord webhook URL (`discord.com`, `discordapp.com`, `ptb.` and
/// `canary.` hosts, any API version). A percent-encoded slash counts as a slash, so a webhook URL passed as
/// the query value of another address is caught too. When in doubt this says yes: a wrongly hidden word
/// costs a little to read, a leaked token cannot be taken back.
fn is_discord_webhook(run: &str) -> bool {
    let plain = run.to_ascii_lowercase().replace("%2f", "/");
    plain.contains("discord") && plain.contains("/webhooks/")
}

/// `run` with the value of every secret query parameter replaced (and unchanged when there is none).
fn mask_query(run: &str) -> String {
    let Some(q) = run.find('?') else {
        return run.to_string();
    };
    let (head, tail) = run.split_at(q + 1);
    let mut out = String::from(head);
    let mut rest = tail;
    loop {
        let end = rest.find(['&', '?']).unwrap_or(rest.len());
        let (part, after) = rest.split_at(end);
        match part.split_once('=') {
            // An empty value has nothing to hide. (It also keeps this rule idempotent: `[` ends an address run, so
            // the `key=` of an already hidden `key=[REDACTED]` is seen as a run of its own.)
            Some((name, value))
                if !value.is_empty()
                    && SECRET_PARAMS.contains(&name.to_ascii_lowercase().as_str()) =>
            {
                out.push_str(name);
                out.push('=');
                out.push_str(REDACTED);
            }
            _ => out.push_str(part),
        }
        match after.chars().next() {
            Some(sep) => {
                out.push(sep);
                rest = &after[1..];
            }
            None => return out,
        }
    }
}

/// `text` with each run of address characters (see [`is_url_char`]) passed through `mask`; everything between is kept.
fn mask_runs(text: &str, mask: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run_start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if is_url_char(c) {
            run_start.get_or_insert(i);
        } else {
            if let Some(start) = run_start.take() {
                out.push_str(&mask(&text[start..i]));
            }
            out.push(c);
        }
    }
    if let Some(start) = run_start {
        out.push_str(&mask(&text[start..]));
    }
    out
}

/// `text` with every Discord webhook URL replaced by `[REDACTED]`; everything around it is kept as it was. For a caller
/// with its own rules for other secrets (`sul-crash`). Logs use [`redact_text`].
pub fn redact_webhooks(text: &str) -> String {
    mask_runs(text, |run| {
        if is_discord_webhook(run) {
            REDACTED.to_owned()
        } else {
            run.to_owned()
        }
    })
}

/// `text` with every Discord webhook URL replaced by `[REDACTED]`, and the value of every secret query parameter in a
/// web address (`?key=...`) likewise; everything around them is kept as it was.
/// Use it on any text that may come to hold such a URL before it is written or shown, such as the message of
/// an error from an HTTP request, which usually quotes the address it failed on.
pub fn redact_text(text: &str) -> String {
    mask_runs(text, |run| {
        if is_discord_webhook(run) {
            REDACTED.to_owned()
        } else {
            mask_query(run)
        }
    })
}

/// A copy of `v` that is safe to write: values under a sensitive field name are replaced, and any Discord
/// webhook URL or secret query value inside any text is masked.
pub fn redact(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut out = Map::new();
            for (k, val) in m {
                out.insert(
                    k.clone(),
                    if is_sensitive(k) {
                        json!(REDACTED)
                    } else {
                        redact(val)
                    },
                );
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(redact).collect()),
        Value::String(s) => Value::String(redact_text(s)),
        other => other.clone(),
    }
}

impl Logger {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(io(p))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(io(path))?;
        Ok(Self {
            path: path.to_path_buf(),
            file: Mutex::new(file),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn log(&self, level: &str, event: &str, fields: Value) -> Result<()> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = json!({
            "ts_unix": ts,
            "level": level,
            "event": redact_text(event),
            "fields": redact(&fields),
        });
        let mut f = self.file.lock().unwrap();
        writeln!(f, "{line}").map_err(io(&self.path))?;
        f.flush().map_err(io(&self.path))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made-up values in the shape Discord uses: a numeric id and a long token of letters, digits, `_` and `-`.
    const ID: &str = "123456789012345678";
    const TOKEN: &str = "aB3_dE-fG7hI9jK1lM5nO7pQ2rS4tU6vW8xY0zA2bC4dE6fG8hI0jK2lM4nO6pQ8rS";

    fn url(host: &str) -> String {
        format!("https://{host}/api/webhooks/{ID}/{TOKEN}")
    }

    #[test]
    fn a_webhook_url_alone_is_replaced() {
        assert_eq!(redact_text(&url("discord.com")), "[REDACTED]");
    }

    #[test]
    fn the_words_around_it_are_kept_exactly() {
        let text = format!("posting to {} failed (status 404)", url("discord.com"));
        assert_eq!(
            redact_text(&text),
            "posting to [REDACTED] failed (status 404)"
        );
        let spaced = format!("a  {}\n\tb", url("discord.com"));
        assert_eq!(redact_text(&spaced), "a  [REDACTED]\n\tb");
    }

    #[test]
    fn every_discord_host_and_api_version_is_caught() {
        for host in [
            "discord.com",
            "discordapp.com",
            "ptb.discord.com",
            "canary.discord.com",
            "DISCORD.COM",
        ] {
            let text = format!("x {} y", url(host));
            assert_eq!(redact_text(&text), "x [REDACTED] y", "{host}");
        }
        let versioned = format!("https://discord.com/api/v10/webhooks/{ID}/{TOKEN}");
        assert_eq!(redact_text(&versioned), "[REDACTED]");
        let no_scheme = format!("discord.com/api/webhooks/{ID}/{TOKEN}");
        assert_eq!(redact_text(&no_scheme), "[REDACTED]");
    }

    #[test]
    fn the_token_in_a_query_string_or_after_thread_options_goes_with_it() {
        let with_query = format!("{}?wait=true&thread_id=42", url("discord.com"));
        assert_eq!(redact_text(&with_query), "[REDACTED]");
    }

    #[test]
    fn a_webhook_url_inside_another_address_is_caught_even_when_percent_encoded() {
        let encoded = format!(
            "https://relay.example/send?to=https%3A%2F%2Fdiscord.com%2Fapi%2Fwebhooks%2F{ID}%2F{TOKEN}"
        );
        let out = redact_text(&encoded);
        assert_eq!(out, "[REDACTED]");
        assert!(!out.contains(TOKEN) && !out.contains(ID));
    }

    #[test]
    fn brackets_quotes_and_commas_end_the_url_and_stay() {
        let u = url("discord.com");
        assert_eq!(redact_text(&format!("({u})")), "([REDACTED])");
        assert_eq!(redact_text(&format!("\"{u}\"")), "\"[REDACTED]\"");
        assert_eq!(
            redact_text(&format!("{{\"url\":\"{u}\",\"ok\":true}}")),
            "{\"url\":\"[REDACTED]\",\"ok\":true}"
        );
        assert_eq!(redact_text(&format!("a,{u},b")), "a,[REDACTED],b");
        assert_eq!(redact_text(&format!("<{u}>")), "<[REDACTED]>");
    }

    #[test]
    fn several_urls_in_one_text_are_all_replaced() {
        let text = format!("{} then {}", url("discord.com"), url("ptb.discord.com"));
        assert_eq!(redact_text(&text), "[REDACTED] then [REDACTED]");
    }

    #[test]
    fn other_addresses_and_ordinary_text_are_left_alone() {
        for same in [
            "",
            "nothing to hide here",
            "https://discord.com/channels/1/2",
            "https://discord.com/api/webhooks",
            "https://example.com/webhooks/5/abc",
            "https://github.com/owner/repo/settings/hooks",
            "Discord webhooks are off",
            "naïve — 日本語 text with symbols ✓",
        ] {
            assert_eq!(redact_text(same), same);
        }
    }

    #[test]
    fn redacting_twice_changes_nothing_more() {
        let once = redact_text(&format!("a {} b", url("discord.com")));
        assert_eq!(redact_text(&once), once);
    }

    #[test]
    fn a_value_under_a_webhook_field_name_is_replaced_whatever_it_holds() {
        let fields = json!({
            "webhook_url": "anything",
            "Webhook": 5,
            "discordWebhook": {"id": ID},
            "nested": {"my_webhook_token": "x", "keep": "this"},
        });
        let out = redact(&fields);
        assert_eq!(out["webhook_url"], REDACTED);
        assert_eq!(out["Webhook"], REDACTED);
        assert_eq!(out["discordWebhook"], REDACTED);
        assert_eq!(out["nested"]["my_webhook_token"], REDACTED);
        assert_eq!(out["nested"]["keep"], "this");
    }

    #[test]
    fn a_webhook_url_is_masked_in_any_text_value_at_any_depth() {
        let u = url("discord.com");
        let fields = json!({
            "message": format!("failed to post to {u}"),
            "list": [format!("see {u}"), 3, null, true],
            "deep": {"a": {"b": [{"c": format!("{u}?wait=true")}]}},
            "count": 7,
            "name": "kept",
        });
        let out = redact(&fields);
        assert_eq!(out["message"], "failed to post to [REDACTED]");
        assert_eq!(out["list"], json!(["see [REDACTED]", 3, null, true]));
        assert_eq!(out["deep"]["a"]["b"][0]["c"], REDACTED);
        assert_eq!(out["count"], 7);
        assert_eq!(out["name"], "kept");
        let text = out.to_string();
        assert!(!text.contains(ID) && !text.contains(TOKEN));
    }

    #[test]
    fn the_event_name_is_masked_too() {
        let dir = std::env::temp_dir().join(format!("sul-log-{}", std::process::id()));
        let path = dir.join("event.jsonl");
        let log = Logger::open(&path).unwrap();
        log.log(
            "error",
            &format!("post failed: {}", url("discord.com")),
            json!({}),
        )
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert!(text.contains("post failed: [REDACTED]"), "{text}");
        assert!(!text.contains(TOKEN) && !text.contains(ID), "{text}");
    }
}

#[cfg(test)]
mod secret_in_an_address {
    use super::*;

    const KEY: &str = "0123456789ABCDEF0123456789ABCDEF";

    fn url(q: &str) -> String {
        format!("https://api.steampowered.com/IPlayerService/GetOwnedGames/v0001/?{q}")
    }

    #[test]
    fn the_key_is_hidden_and_the_steam_id_is_kept() {
        let out = redact_text(&url(&format!("key={KEY}&steamid=76561198000000000")));
        assert!(!out.contains(KEY));
        assert!(out.ends_with("?key=[REDACTED]&steamid=76561198000000000"));
    }

    #[test]
    fn it_is_hidden_first_middle_and_last() {
        for q in [
            format!("key={KEY}&a=1&b=2"),
            format!("a=1&key={KEY}&b=2"),
            format!("a=1&b=2&key={KEY}"),
        ] {
            let out = redact_text(&url(&q));
            assert!(!out.contains(KEY), "{out}");
            assert!(out.contains("key=[REDACTED]"), "{out}");
        }
    }

    #[test]
    fn a_second_question_mark_does_not_hide_a_key() {
        let out = redact_text(&url(&format!("x=1?key={KEY}")));
        assert!(!out.contains(KEY), "{out}");
        assert!(out.ends_with("x=1?key=[REDACTED]"), "{out}");
    }

    #[test]
    fn a_key_before_a_second_question_mark_is_hidden_too() {
        let out = redact_text(&url(&format!("key={KEY}?x=1")));
        assert!(!out.contains(KEY), "{out}");
        assert!(out.ends_with("key=[REDACTED]?x=1"), "{out}");
    }

    #[test]
    fn the_other_secret_names_and_any_case_are_hidden() {
        for name in [
            "KEY",
            "Key",
            "access_token",
            "token",
            "api_key",
            "apikey",
            "API_KEY",
        ] {
            let out = redact_text(&url(&format!("{name}=SECRET123&a=1")));
            assert!(!out.contains("SECRET123"), "{name}: {out}");
            assert!(out.ends_with("&a=1"), "{name}: {out}");
        }
    }

    #[test]
    fn names_that_only_contain_a_secret_word_are_left_alone() {
        let q = "keyboard=us&turkey=2&monkey=3&tokens=4&mykey=5";
        assert_eq!(redact_text(&url(q)), url(q));
    }

    #[test]
    fn an_empty_value_and_a_name_without_equals_are_left_alone() {
        for q in ["key=&a=1", "key&a=1", "a=1&key="] {
            assert_eq!(redact_text(&url(q)), url(q), "{q}");
        }
    }

    #[test]
    fn the_text_around_an_address_in_an_error_message_is_kept() {
        let msg = format!(
            "error sending request for url ({}): connection refused",
            url(&format!("key={KEY}&steamid=1"))
        );
        let out = redact_text(&msg);
        assert!(!out.contains(KEY));
        assert!(out.starts_with("error sending request for url (https://api.steampowered.com"));
        assert!(out.ends_with("key=[REDACTED]&steamid=1): connection refused"));
    }

    #[test]
    fn two_addresses_in_one_text_are_both_hidden() {
        let t = format!(
            "{} and {}",
            url(&format!("key={KEY}")),
            url(&format!("token={KEY}"))
        );
        let out = redact_text(&t);
        assert!(!out.contains(KEY));
        assert_eq!(out.matches("[REDACTED]").count(), 2);
    }

    #[test]
    fn a_webhook_address_is_still_hidden_whole() {
        let t = "see https://discord.com/api/webhooks/123456789012345678/abcDEF?wait=true now";
        assert_eq!(redact_text(t), "see [REDACTED] now");
    }

    #[test]
    fn text_without_a_secret_is_returned_as_it_was_and_redacting_twice_changes_nothing() {
        for t in [
            "",
            "plain words, no address",
            "https://example.com/a?b=1&c=2",
            "https://example.com/path",
            "what? key=value is plain text, not an address query",
        ] {
            assert_eq!(redact_text(t), t, "{t}");
        }
        let once = redact_text(&url(&format!("key={KEY}")));
        assert_eq!(redact_text(&once), once);
    }
}
