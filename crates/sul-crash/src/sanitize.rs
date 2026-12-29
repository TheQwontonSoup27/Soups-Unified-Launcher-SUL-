//! Share-safe text: the rule table of P6 (decision 0013, D-160).
//!
//! A diagnostics bundle is meant to be handed to someone else (Ch. 12 §2.9: "user-shareable, no PII, redaction applied to
//! paths"). The spec stopped at paths. This module is the rest: it takes text and returns the same text with the things that
//! identify a person or open an account taken out, and **counts** what it took out, by rule, without ever keeping it.
//!
//! | Rule              | What goes                                                                   | Replaced by              |
//! |-------------------|-----------------------------------------------------------------------------|--------------------------|
//! | `webhook_url`     | a Discord webhook address (`sul_core::logging::redact_webhooks`, the one place that knows) | `[REDACTED]` |
//! | `url_credentials` | `user:password@` inside `scheme://...`                                      | `<redacted:credentials>` |
//! | `token`           | known token shapes, JWTs, long mixed-case secrets, `?key=` in a web address, and values after `password=`, `token:`, `Authorization: Bearer` and the like | `<redacted:token>` |
//! | `email`           | an e-mail address                                                           | `<redacted:email>`       |
//! | `user_path`       | the account name in `C:\Users\<name>\`, `/Users/<name>/`, `/home/<name>/`   | `<user>`                 |
//! | `user_name`       | the account name the caller says belongs to this machine, anywhere          | `<user>`                 |
//! | `machine_name`    | the computer name the caller says belongs to this machine, anywhere         | `<machine>`              |
//! | `steam_id`        | a SteamID64, `[U:1:n]` or `STEAM_0:x:n`                                     | `<redacted:steamid>`     |
//! | `ipv6` / `ipv4`   | an address (loopback and `0.0.0.0` are kept: they identify nothing)         | `<redacted:ip>`          |
//!
//! **No new dependency.** The scanners are written by hand over ASCII bytes (every delimiter and every character a rule
//! looks for is ASCII, so a match always starts and ends on a character boundary and non-ASCII text passes through
//! untouched). Each is one pass; nothing backtracks, so a hostile 100 MB line costs time in proportion to its length.
//!
//! **The properties the tests pin.** Output never contains what was removed. Running the redactor on its own output changes
//! nothing (idempotent: a bundle can be redacted twice, or by two layers, and be the same). A `Hits` value only counts; it
//! cannot be turned back into text. Hashes (SHA-256, BLAKE3, GUIDs, as the product logs many), version numbers, times,
//! token *counts* and `Add::add`-style Rust paths are left alone.
//!
//! **What this does not do** (the preview before sharing exists because of this list):
//! - It reads text. It cannot read a minidump, an image or a model file; those are the bundle's *opaque* entries, which are
//!   never sent unless the person says so.
//! - It knows what a secret *looks like*, not what it *is*. A secret of an unusual shape, in a line with no `password=`
//!   next to it, passes. A pure hex string is never touched (so no hash is lost), including a 32-character hex API key
//!   that carries no `key=` label.
//! - The account and machine names are only the ones the caller supplies (see [`Identity::from_environment`]); other people's
//!   names are found only in `Users\<name>` form. A name with more than three words, or a name that is also an everyday word,
//!   is caught less well.
//! - Four dotted numbers each at most 255 are taken for an IPv4 address even when they are a version; real version strings
//!   usually have a build number above 255 and are kept.
//! - IPv6 needs a decimal digit in it, so a word made only of the letters a–f joined by `::` is never one.
//! - MAC addresses, serial numbers and other hardware ids are not on the list (the bundle carries none by design).

use serde::Serialize;
use std::collections::BTreeMap;

/// One rule of the table. The order of [`Rule::ALL`] is the order they run in, and it matters: the widest, most certain
/// shapes go first so a later rule never sees half of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    WebhookUrl,
    UrlCredentials,
    Token,
    Email,
    UserPath,
    UserName,
    MachineName,
    SteamId,
    Ipv6,
    Ipv4,
}

impl Rule {
    pub const ALL: [Rule; 10] = [
        Self::WebhookUrl,
        Self::UrlCredentials,
        Self::Token,
        Self::Email,
        Self::UserPath,
        Self::UserName,
        Self::MachineName,
        Self::SteamId,
        Self::Ipv6,
        Self::Ipv4,
    ];

    /// The name shown in the preview.
    pub const fn label(self) -> &'static str {
        match self {
            Self::WebhookUrl => "webhook_url",
            Self::UrlCredentials => "url_credentials",
            Self::Token => "token",
            Self::Email => "email",
            Self::UserPath => "user_path",
            Self::UserName => "user_name",
            Self::MachineName => "machine_name",
            Self::SteamId => "steam_id",
            Self::Ipv6 => "ipv6",
            Self::Ipv4 => "ipv4",
        }
    }

    /// What replaces a match. The user-name placeholders keep the path readable (`C:\Users\<user>\AppData`).
    pub const fn placeholder(self) -> &'static str {
        match self {
            Self::WebhookUrl => "[REDACTED]",
            Self::UrlCredentials => "<redacted:credentials>",
            Self::Token => "<redacted:token>",
            Self::Email => "<redacted:email>",
            Self::UserPath | Self::UserName => "<user>",
            Self::MachineName => "<machine>",
            Self::SteamId => "<redacted:steamid>",
            Self::Ipv6 | Self::Ipv4 => "<redacted:ip>",
        }
    }
}

/// How many times each rule fired. A count and nothing else: the text that was removed is gone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Hits(BTreeMap<Rule, u32>);

impl Hits {
    pub fn get(&self, rule: Rule) -> u32 {
        self.0.get(&rule).copied().unwrap_or(0)
    }

    pub fn total(&self) -> u32 {
        self.0.values().sum()
    }

    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }

    /// The rules that fired, in table order, with their counts.
    pub fn iter(&self) -> impl Iterator<Item = (Rule, u32)> + '_ {
        Rule::ALL.into_iter().filter_map(|r| {
            let n = self.get(r);
            (n > 0).then_some((r, n))
        })
    }

    pub fn merge(&mut self, other: &Hits) {
        for (rule, n) in &other.0 {
            *self.0.entry(*rule).or_insert(0) += n;
        }
    }

    fn add(&mut self, rule: Rule, n: u32) {
        if n > 0 {
            *self.0.entry(rule).or_insert(0) += n;
        }
    }
}

/// The text after redaction and what it cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redacted {
    pub text: String,
    pub hits: Hits,
}

/// Who this machine belongs to, as the caller knows it. These are matched wherever they appear (whole words, ASCII letters
/// compared without regard to case), not only inside a `Users\` path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Identity {
    pub user_names: Vec<String>,
    pub machine_names: Vec<String>,
}

impl Identity {
    /// What the environment says: `USERNAME`/`USER`/`LOGNAME` and the last part of `USERPROFILE`/`HOME`, `COMPUTERNAME` and
    /// `HOSTNAME`. Safe Rust, no Windows API (the Windows adapter may add the names the API reports).
    pub fn from_environment() -> Self {
        let mut identity = Self::default();
        for key in ["USERNAME", "USER", "LOGNAME"] {
            if let Ok(v) = std::env::var(key) {
                identity.user_names.push(v);
            }
        }
        for key in ["USERPROFILE", "HOME"] {
            if let Ok(v) = std::env::var(key)
                && let Some(last) = v.rsplit(['\\', '/']).find(|s| !s.is_empty())
            {
                identity.user_names.push(last.to_owned());
            }
        }
        for key in ["COMPUTERNAME", "HOSTNAME"] {
            if let Ok(v) = std::env::var(key) {
                identity.machine_names.push(v);
            }
        }
        identity
    }
}

/// The rule table, ready to run.
#[derive(Debug, Clone, Default)]
pub struct Sanitizer {
    users: Vec<String>,
    machines: Vec<String>,
}

/// A name shorter than this is not matched anywhere but in a `Users\` path: a one-letter name would redact every
/// occurrence of the letter.
const MIN_LITERAL: usize = 2;

type Span = (usize, usize);

impl Sanitizer {
    pub fn new(identity: Identity) -> Self {
        let keep = |v: Vec<String>| {
            let mut v: Vec<String> = v
                .into_iter()
                .map(|s| s.trim().to_owned())
                .filter(|s| s.len() >= MIN_LITERAL && !is_system_account(s))
                .collect();
            v.sort();
            v.dedup();
            v
        };
        Self {
            users: keep(identity.user_names),
            machines: keep(identity.machine_names),
        }
    }

    /// `text` with every rule applied, and the counts. The rules run in [`Rule::ALL`] order.
    pub fn redact(&self, text: &str) -> Redacted {
        let mut hits = Hits::default();
        let mut cur = text.to_owned();

        // Webhook addresses: sul-core's masker is the one definition. The number it masked is the growth in `[REDACTED]`.
        let masked = sul_core::logging::redact_webhooks(&cur);
        hits.add(
            Rule::WebhookUrl,
            count_of(&masked, Rule::WebhookUrl.placeholder())
                .saturating_sub(count_of(&cur, Rule::WebhookUrl.placeholder())),
        );
        cur = masked;

        for rule in &Rule::ALL[1..] {
            let spans = match rule {
                Rule::UrlCredentials => url_credentials(&cur),
                Rule::Token => tokens(&cur),
                Rule::Email => emails(&cur),
                Rule::UserPath => user_paths(&cur),
                Rule::UserName => literals(&cur, &self.users),
                Rule::MachineName => literals(&cur, &self.machines),
                Rule::SteamId => steam_ids(&cur),
                Rule::Ipv6 => ipv6(&cur),
                Rule::Ipv4 => ipv4(&cur),
                Rule::WebhookUrl => unreachable!("handled above"),
            };
            if !spans.is_empty() {
                hits.add(*rule, spans.len() as u32);
                cur = replace(&cur, &spans, rule.placeholder());
            }
        }
        Redacted { text: cur, hits }
    }
}

fn count_of(haystack: &str, needle: &str) -> u32 {
    haystack.matches(needle).count() as u32
}

/// `s` with each span (sorted, not overlapping, on character boundaries) replaced.
fn replace(s: &str, spans: &[Span], with: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    for &(start, end) in spans {
        debug_assert!(at <= start && start <= end && end <= s.len());
        out.push_str(&s[at..start]);
        out.push_str(with);
        at = end;
    }
    out.push_str(&s[at..]);
    out
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn prev_is_word(b: &[u8], i: usize) -> bool {
    i > 0 && is_word(b[i - 1])
}

fn next_is_word(b: &[u8], i: usize) -> bool {
    b.get(i).is_some_and(|&c| is_word(c))
}

fn is_system_account(name: &str) -> bool {
    const SYSTEM: [&str; 7] = [
        "public",
        "default",
        "default user",
        "all users",
        "default.migrated",
        "system",
        "localservice",
    ];
    SYSTEM.iter().any(|s| name.eq_ignore_ascii_case(s))
}

// ---------------------------------------------------------------------------------------------------------------------
// url_credentials

/// `scheme://user:password@host`: the `user:password` part. A user name with no password (`ssh://git@host`) is not a secret.
fn url_credentials(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while let Some(found) = s[i..].find("://") {
        let start = i + found + 3;
        let mut end = start;
        while end < b.len()
            && !matches!(b[end], b'/' | b'?' | b'#' | b'"' | b'\'' | b'<' | b'>')
            && !b[end].is_ascii_whitespace()
        {
            end += 1;
        }
        let authority = &s[start..end];
        if let Some(at) = authority.rfind('@') {
            let userinfo = &authority[..at];
            if userinfo.contains(':') {
                spans.push((start, start + at));
            }
        }
        i = end.max(start);
    }
    spans
}

// ---------------------------------------------------------------------------------------------------------------------
// token

/// The words that, followed by `=` or `:`, introduce a secret. Matched without regard to case; the character before must
/// not be a letter or digit (so `access_token` and `client-secret` match and `mytoken` does not).
const SECRET_KEYS: [&str; 14] = [
    "password",
    "passwd",
    "passphrase",
    "pwd",
    "secret",
    "token",
    "apikey",
    "api_key",
    "api-key",
    "access_key",
    "private_key",
    "authorization",
    "bearer",
    "cookie",
];

fn is_token_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'+' | b'/' | b'=' | b'.' | b'~')
}

fn tokens(s: &str) -> Vec<Span> {
    let mut spans = context_secrets(s);
    spans.extend(address_keys(s));
    spans.extend(shaped_tokens(s));
    spans.sort_unstable();
    // The two scans can find the same text; keep the earliest and the widest.
    let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.0 < last.1 => last.1 = last.1.max(span.1),
            _ => merged.push(span),
        }
    }
    merged
}

/// `name = value`, `name: value`, `"name": "value"` and `Bearer value`: the value.
fn context_secrets(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let lower = s.to_ascii_lowercase();
    let mut spans = Vec::new();
    for key in SECRET_KEYS {
        let mut from = 0;
        while let Some(found) = lower[from..].find(key) {
            let at = from + found;
            from = at + key.len();
            if at > 0 && b[at - 1].is_ascii_alphanumeric() {
                continue;
            }
            let mut i = at + key.len();
            if i < b.len() && matches!(b[i], b'"' | b'\'') {
                i += 1;
            }
            let had_gap = i < b.len() && (b[i] == b' ' || b[i] == b'\t');
            while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
                i += 1;
            }
            // `bearer abc` has no `=`; every other key needs one.
            if key == "bearer" && had_gap {
                // fall through: the value starts here
            } else if i < b.len() && matches!(b[i], b'=' | b':') {
                i += 1;
                while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
                    i += 1;
                }
            } else {
                continue;
            }
            if i < b.len() && matches!(b[i], b'"' | b'\'') {
                i += 1;
            }
            // `Authorization: Bearer abc`: the secret is the word after the scheme.
            let (mut start, mut end) = value_run(b, i);
            if end > start && is_auth_scheme(&s[start..end]) {
                let mut j = end;
                while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                    j += 1;
                }
                (start, end) = value_run(b, j);
            }
            let value = &s[start..end];
            if value.is_empty() || value.starts_with('<') {
                continue; // already a placeholder, or nothing there
            }
            // `tokens: 512` is a count, not a secret.
            if key == "token" && value.len() <= 9 && value.bytes().all(|c| c.is_ascii_digit()) {
                continue;
            }
            spans.push((start, end));
            // Do not look inside the value again: `password=password=...` would otherwise cost a pass per occurrence.
            from = from.max(end);
        }
    }
    spans.sort_unstable();
    spans.dedup();
    spans
}

/// The value of a query parameter called exactly `key` (`?key=...` or `&key=...`), which is how Steam's web service takes
/// its key. The plain word is not in [`SECRET_KEYS`]: logs write `key=value` about ordinary settings all the time.
fn address_keys(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let lower = s.to_ascii_lowercase();
    let mut spans = Vec::new();
    for (at, name) in lower.match_indices("key=") {
        if at == 0 || !matches!(b[at - 1], b'?' | b'&') {
            continue;
        }
        let (start, end) = value_run(b, at + name.len());
        // An already replaced value starts with `<`, where `value_run` stops: nothing is taken twice.
        if end > start {
            spans.push((start, end));
        }
    }
    spans
}

fn is_auth_scheme(word: &str) -> bool {
    ["bearer", "basic", "token", "digest"]
        .iter()
        .any(|w| word.eq_ignore_ascii_case(w))
}

/// The run of value characters starting at `i`: up to a space, quote, comma, semicolon, ampersand or closing bracket.
fn value_run(b: &[u8], i: usize) -> Span {
    let mut end = i;
    while end < b.len()
        && !b[end].is_ascii_whitespace()
        && !matches!(
            b[end],
            b'"' | b'\'' | b',' | b';' | b'&' | b')' | b'}' | b']' | b'<' | b'>'
        )
    {
        end += 1;
    }
    (i, end)
}

/// Runs of token characters that have the shape of a credential on their own.
fn shaped_tokens(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !is_token_char(b[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && is_token_char(b[i]) {
            i += 1;
        }
        // A trailing dot or slash belongs to the sentence or the path, not the secret.
        let mut end = i;
        while end > start && matches!(b[end - 1], b'.' | b'/') {
            end -= 1;
        }
        if end > start && looks_like_token(&s[start..end]) {
            spans.push((start, end));
        }
    }
    spans
}

fn looks_like_token(run: &str) -> bool {
    let b = run.as_bytes();
    let all = |pred: fn(u8) -> bool| b.iter().all(|&c| pred(c));
    let alnum = |c: u8| c.is_ascii_alphanumeric();
    let urlsafe = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-');

    // Prefixes of well-known credentials, with the length that makes a false match unlikely.
    for (prefix, min_rest, pred) in [
        ("ghp_", 20usize, alnum as fn(u8) -> bool),
        ("gho_", 20, alnum),
        ("ghu_", 20, alnum),
        ("ghs_", 20, alnum),
        ("ghr_", 20, alnum),
        ("github_pat_", 20, urlsafe),
        ("glpat-", 20, urlsafe),
        ("xoxb-", 10, urlsafe),
        ("xoxa-", 10, urlsafe),
        ("xoxp-", 10, urlsafe),
        ("xoxr-", 10, urlsafe),
        ("xoxs-", 10, urlsafe),
        ("sk-", 20, urlsafe),
        ("hf_", 30, alnum),
        ("AIza", 35, urlsafe),
    ] {
        if let Some(rest) = run.strip_prefix(prefix)
            && rest.len() >= min_rest
            && rest.bytes().all(pred)
        {
            return true;
        }
    }
    // AWS access key ids.
    if b.len() == 20
        && (run.starts_with("AKIA") || run.starts_with("ASIA"))
        && all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return true;
    }
    // A JSON web token: three base64url parts, the first starting `eyJ` (a base64 `{"`).
    if run.starts_with("eyJ") && b.len() >= 30 {
        let parts: Vec<&str> = run.split('.').collect();
        if parts.len() == 3
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.bytes().all(urlsafe))
        {
            return true;
        }
    }
    // A Discord bot token: `<id, 24-26 chars>.<6>.<27 or more>`.
    let parts: Vec<&str> = run.split('.').collect();
    if parts.len() == 3
        && (24..=26).contains(&parts[0].len())
        && matches!(parts[0].as_bytes()[0], b'M' | b'N')
        && parts[1].len() == 6
        && parts[2].len() >= 27
        && parts.iter().all(|p| p.bytes().all(urlsafe))
    {
        return true;
    }
    // Generic: a long run of mixed-case letters and digits with no dots or paths. A pure hex string (a hash, a GUID) is
    // never one, and neither is anything with no upper-case, lower-case or digit.
    if b.len() >= 40
        && b.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'+' | b'=' | b'/'))
        && b.iter().any(u8::is_ascii_uppercase)
        && b.iter().any(u8::is_ascii_lowercase)
        && b.iter().any(u8::is_ascii_digit)
        && !b.iter().all(|c| c.is_ascii_hexdigit() || *c == b'-')
    {
        return true;
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------------
// email

fn emails(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let local = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'%' | b'+' | b'-');
    let domain = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-');
    let mut spans: Vec<Span> = Vec::new();
    let mut floor = 0;
    for (at, _) in s.match_indices('@') {
        if at < floor {
            continue;
        }
        let mut start = at;
        while start > floor && local(b[start - 1]) {
            start -= 1;
        }
        let mut end = at + 1;
        while end < b.len() && domain(b[end]) {
            end += 1;
        }
        // Trailing dots and hyphens are the sentence's, not the address's.
        while end > at + 1 && matches!(b[end - 1], b'.' | b'-') {
            end -= 1;
        }
        let host = &s[at + 1..end];
        let tld = host.rsplit('.').next().unwrap_or("");
        let ok = start < at
            && host.contains('.')
            && !host.starts_with('.')
            && tld.len() >= 2
            && tld.bytes().all(|c| c.is_ascii_alphabetic());
        if ok {
            spans.push((start, end));
            floor = end;
        }
    }
    spans
}

// ---------------------------------------------------------------------------------------------------------------------
// user_path

fn is_sep(c: u8) -> bool {
    c == b'\\' || c == b'/'
}

/// The account name in `...\Users\<name>\...`, `/Users/<name>/` and `/home/<name>/`.
fn user_paths(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let lower = s.to_ascii_lowercase();
    let mut spans: Vec<Span> = Vec::new();
    for dir in ["users", "home"] {
        let mut from = 0;
        while let Some(found) = lower[from..].find(dir) {
            let at = from + found;
            from = at + dir.len();
            let name_start = at + dir.len() + 1;
            if at == 0 || !is_sep(b[at - 1]) || b.get(at + dir.len()).is_none_or(|&c| !is_sep(c)) {
                continue;
            }
            // `home` is a Unix directory: only count it when it is at the root (`/home/`), not `C:\Games\home\x`.
            if dir == "home" && !(at == 1 && b[0] == b'/') {
                continue;
            }
            if name_start >= b.len() {
                continue;
            }
            if let Some((start, end)) = path_name(s, name_start) {
                let name = &s[start..end];
                if !name.is_empty()
                    && !is_system_account(name)
                    && !name.starts_with('<')
                    && !name.starts_with('%')
                {
                    spans.push((start, end));
                }
            }
        }
    }
    spans.sort_unstable();
    spans.dedup();
    // Two directories cannot give overlapping names; a defensive pass keeps the invariant `replace` relies on.
    let mut clean: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        if clean.last().is_none_or(|l| span.0 >= l.1) {
            clean.push(span);
        }
    }
    clean
}

/// The account name starting at `start`. If a separator ends it within three words it is everything up to there (so
/// `John Smith` is one name); otherwise it is the first word, so a sentence after a path is not swallowed.
fn path_name(s: &str, start: usize) -> Option<Span> {
    let b = s.as_bytes();
    let mut i = start;
    let mut spaces = 0;
    while i < b.len() {
        match b[i] {
            c if is_sep(c) => {
                let mut end = i;
                while end > start && b[end - 1] == b' ' {
                    end -= 1;
                }
                return (end > start).then_some((start, end));
            }
            b' ' => {
                spaces += 1;
                if spaces > 2 {
                    break;
                }
            }
            b':' | b'"' | b'\'' | b'<' | b'>' | b'|' | b'?' | b'*' | b'\n' | b'\r' | b'\t' | 0 => {
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let mut end = start;
    while end < b.len()
        && !b[end].is_ascii_whitespace()
        && !matches!(
            b[end],
            b':' | b'"' | b'\'' | b'<' | b'>' | b'|' | b'?' | b'*'
        )
        && !is_sep(b[end])
    {
        end += 1;
    }
    (end > start).then_some((start, end))
}

// ---------------------------------------------------------------------------------------------------------------------
// user_name, machine_name

/// Each of `names`, wherever it appears as a whole word (ASCII letters compared without regard to case).
fn literals(s: &str, names: &[String]) -> Vec<Span> {
    if names.is_empty() {
        return Vec::new();
    }
    let b = s.as_bytes();
    let lower = s.to_ascii_lowercase();
    let mut spans: Vec<Span> = Vec::new();
    for name in names {
        let needle = name.to_ascii_lowercase();
        for (at, _) in lower.match_indices(&needle) {
            let end = at + needle.len();
            if !prev_is_word(b, at) && !next_is_word(b, end) {
                spans.push((at, end));
            }
        }
    }
    spans.sort_unstable();
    // A longer name wins over one inside it; overlapping matches are merged.
    let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.0 < last.1 => last.1 = last.1.max(span.1),
            _ => merged.push(span),
        }
    }
    merged
}

// ---------------------------------------------------------------------------------------------------------------------
// steam_id

fn steam_ids(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let mut spans = Vec::new();
    // SteamID64: exactly 17 digits starting 7656, as a whole word.
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() && !prev_is_word(b, i) {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 17 && s[start..].starts_with("7656") && !next_is_word(b, i) {
                spans.push((start, i));
            }
        } else {
            i += 1;
        }
    }
    // SteamID3 `[U:1:12345678]` and legacy `STEAM_0:1:12345678`.
    for (prefix, close) in [("[U:", Some(b']')), ("STEAM_", None)] {
        for (at, _) in s.match_indices(prefix) {
            let mut j = at + prefix.len();
            let digits_and_colons = |c: u8| c.is_ascii_digit() || c == b':';
            let body = j;
            while j < b.len() && digits_and_colons(b[j]) {
                j += 1;
            }
            let colons = s[body..j].matches(':').count();
            let ok = j > body
                && match close {
                    Some(c) => colons == 1 && b.get(j) == Some(&c),
                    None => colons == 2 && !next_is_word(b, j),
                };
            if ok {
                let end = if close.is_some() { j + 1 } else { j };
                spans.push((at, end));
            }
        }
    }
    spans.sort_unstable();
    spans.dedup();
    let mut clean: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        if clean.last().is_none_or(|l| span.0 >= l.1) {
            clean.push(span);
        }
    }
    clean
}

// ---------------------------------------------------------------------------------------------------------------------
// ipv4, ipv6

fn ipv4(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() || prev_is_word(b, i) || (i > 0 && b[i - 1] == b'.') {
            i += 1;
            continue;
        }
        let start = i;
        let mut octets = Vec::with_capacity(4);
        let mut j = i;
        loop {
            let d = j;
            while j < b.len() && b[j].is_ascii_digit() && j - d < 4 {
                j += 1;
            }
            let len = j - d;
            if len == 0 || len > 3 {
                break;
            }
            octets.push(s[d..j].parse::<u32>().unwrap_or(999));
            if octets.len() == 4
                || b.get(j) != Some(&b'.')
                || !b.get(j + 1).is_some_and(u8::is_ascii_digit)
            {
                break;
            }
            j += 1;
        }
        let whole = octets.len() == 4
            && octets.iter().all(|&o| o <= 255)
            && !next_is_word(b, j)
            && !(b.get(j) == Some(&b'.') && b.get(j + 1).is_some_and(u8::is_ascii_digit));
        if whole && octets[0] != 127 && octets != [0, 0, 0, 0] {
            spans.push((start, j));
        }
        i = j.max(start + 1);
    }
    spans
}

fn ipv6(s: &str) -> Vec<Span> {
    let b = s.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !(b[i].is_ascii_hexdigit() || b[i] == b':') || (prev_is_word(b, i) && b[i] != b':') {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && (b[i].is_ascii_hexdigit() || b[i] == b':') {
            i += 1;
        }
        // `fe80::1%eth0` and `::ffff:1.2.3.4` continue past the hex run; what follows is not part of the address, and the
        // IPv4 tail of the second is found by its own rule.
        let run = &s[start..i];
        if is_ipv6(run) && !next_is_word(b, i) && !prev_is_word(b, start) {
            spans.push((start, i));
        }
    }
    spans
}

fn is_ipv6(run: &str) -> bool {
    if run == "::" || run == "::1" || !run.bytes().any(|c| c.is_ascii_digit()) {
        return false;
    }
    let compressed = run.matches("::").count();
    if compressed > 1 || run.contains(":::") {
        return false;
    }
    let groups: Vec<&str> = run.split(':').filter(|g| !g.is_empty()).collect();
    if groups.is_empty() || groups.len() > 8 || groups.iter().any(|g| g.len() > 4) {
        return false;
    }
    if compressed == 1 {
        // `::1a2b`, `2001:db8::1`, `fe80::`: at least one group, and not just two bare words.
        groups.len() >= 2 || run.starts_with("::") || run.ends_with("::")
    } else {
        run.matches(':').count() == 7 && groups.len() == 8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Sanitizer {
        Sanitizer::new(Identity::default())
    }

    fn named() -> Sanitizer {
        Sanitizer::new(Identity {
            user_names: vec!["Alice Wonder".into(), "alicew".into()],
            machine_names: vec!["ALICE-DESKTOP".into()],
        })
    }

    fn out(s: &Sanitizer, text: &str) -> String {
        s.redact(text).text
    }

    fn hits(s: &Sanitizer, text: &str, rule: Rule) -> u32 {
        s.redact(text).hits.get(rule)
    }

    #[test]
    fn text_with_nothing_to_hide_is_returned_unchanged_and_costs_nothing() {
        let text = "2026-11-28T01:02:03Z INFO sul_core: loaded 12 packs in 340 ms\nvram_budget_mb = 8192\nÜber naïve — ok ✓";
        let r = named().redact(text);
        assert_eq!(r.text, text);
        assert!(r.hits.is_empty());
        assert_eq!(r.hits.iter().count(), 0);
    }

    #[test]
    fn user_paths_lose_the_account_name_and_keep_the_rest() {
        let s = plain();
        for (input, expect) in [
            (
                r"C:\Users\Bob\AppData\Roaming\SUL\crashes",
                r"C:\Users\<user>\AppData\Roaming\SUL\crashes",
            ),
            (r"c:\users\bob\x", r"c:\users\<user>\x"),
            (
                r"D:\Users\Bob Smith\Documents\a.txt",
                r"D:\Users\<user>\Documents\a.txt",
            ),
            ("C:/Users/Bob/x", "C:/Users/<user>/x"),
            (r"\\?\C:\Users\Bob\x", r"\\?\C:\Users\<user>\x"),
            ("/Users/bob/Library", "/Users/<user>/Library"),
            ("/home/bob/.config", "/home/<user>/.config"),
            (
                r"failed to open C:\Users\Bob and then C:\Other\x",
                r"failed to open C:\Users\<user> and then C:\Other\x",
            ),
            (r"opened C:\Users\Bob", r"opened C:\Users\<user>"),
            (r"'C:\Users\Bob'", r"'C:\Users\<user>'"),
        ] {
            assert_eq!(out(&s, input), expect, "input: {input}");
        }
        assert_eq!(
            hits(&s, r"C:\Users\Bob\a and C:\Users\Eve\b", Rule::UserPath),
            2
        );
    }

    #[test]
    fn system_profiles_and_placeholders_in_user_paths_are_left_alone() {
        let s = plain();
        for text in [
            r"C:\Users\Public\Documents",
            r"C:\Users\Default\NTUSER.DAT",
            r"C:\Users\All Users\x",
            r"C:\Users\<user>\x",
            r"C:\Users\%USERNAME%\x",
            r"C:\Games\home\x",
            "the users directory",
            "/usr/home",
        ] {
            assert_eq!(out(&s, text), text);
        }
    }

    #[test]
    fn the_supplied_account_and_machine_names_go_everywhere_not_only_in_paths() {
        let s = named();
        assert_eq!(
            out(&s, "logged in as alicew on ALICE-DESKTOP"),
            "logged in as <user> on <machine>"
        );
        assert_eq!(
            out(&s, "user=Alice Wonder; host=alice-desktop."),
            "user=<user>; host=<machine>."
        );
        // Whole words only: a name inside another word stays.
        assert_eq!(out(&s, "alicewonderland malice"), "alicewonderland malice");
        assert_eq!(hits(&s, "alicew alicew", Rule::UserName), 2);
        // A name too short to match safely is ignored, and so are system names.
        let odd = Sanitizer::new(Identity {
            user_names: vec!["a".into(), "Public".into(), "  ".into()],
            machine_names: vec![],
        });
        assert_eq!(out(&odd, "a Public a"), "a Public a");
    }

    #[test]
    fn webhooks_url_credentials_and_e_mail_addresses_go() {
        let s = plain();
        let hook = format!(
            "https://{}/api/webhooks/123456789012345678/{}",
            "discord.com", "abc_DEF-123"
        );
        let r = s.redact(&format!("posting to {hook} failed"));
        assert_eq!(r.text, "posting to [REDACTED] failed");
        assert_eq!(r.hits.get(Rule::WebhookUrl), 1);
        // An earlier mask is not counted again.
        assert_eq!(s.redact("[REDACTED] stays").hits.get(Rule::WebhookUrl), 0);

        assert_eq!(
            out(&s, "git clone https://bob:hunter2@example.com/repo.git"),
            "git clone https://<redacted:credentials>@example.com/repo.git"
        );
        // A user name alone is no secret: the credentials rule stays silent (the e-mail rule may still take `git@host`, which
        // looks like an address; over-redacting that is harmless).
        assert_eq!(hits(&s, "ssh://git@example.com/x", Rule::UrlCredentials), 0);

        for (input, expect) in [
            (
                "mail bob.smith+sul@example.co.uk now",
                "mail <redacted:email> now",
            ),
            ("(a@b.io)", "(<redacted:email>)"),
            ("See user@example.com.", "See <redacted:email>."),
            (
                "two: a@b.com,c@d.org",
                "two: <redacted:email>,<redacted:email>",
            ),
            (
                "not an address: @home, x@, a@b, a@b.c",
                "not an address: @home, x@, a@b, a@b.c",
            ),
        ] {
            assert_eq!(out(&s, input), expect, "input: {input}");
        }
    }

    #[test]
    fn steam_ids_in_all_three_forms_go_and_other_numbers_stay() {
        let s = plain();
        assert_eq!(
            out(&s, "steamid=76561198012345678 ok"),
            "steamid=<redacted:steamid> ok"
        );
        assert_eq!(
            out(&s, "[U:1:52079950] joined"),
            "<redacted:steamid> joined"
        );
        assert_eq!(
            out(&s, "STEAM_0:1:26039975 joined"),
            "<redacted:steamid> joined"
        );
        for text in [
            "id 12345678901234567",       // 17 digits, wrong start
            "id 765611980123456789",      // 18 digits
            "id 7656119801234567",        // 16 digits
            "frame 76561198012345678abc", // part of a longer word
            "[U:1:abc]",
            "[U:1:2:3]",
        ] {
            assert_eq!(out(&s, text), text);
        }
    }

    #[test]
    fn addresses_go_and_look_alikes_stay() {
        let s = plain();
        assert_eq!(
            out(&s, "peer 192.168.1.20:5000 and 8.8.8.8."),
            "peer <redacted:ip>:5000 and <redacted:ip>."
        );
        assert_eq!(
            out(&s, "addr 2001:db8::1 and fe80::1a2b"),
            "addr <redacted:ip> and <redacted:ip>"
        );
        assert_eq!(
            out(&s, "full 2001:0db8:0000:0000:0000:ff00:0042:8329 end"),
            "full <redacted:ip> end"
        );
        for text in [
            "127.0.0.1 and 0.0.0.0 and ::1 and ::",
            "webview 120.0.2210.91 and v1.2.3.4",
            "version 1.2.3 and 1.2.3.4.5",
            "256.1.1.1 and 1.2.3.4abc",
            "time 12:34:56 and 01:02:03.456",
            "Add::add and Cache::get and std::fmt::Display",
            "a group of five digits is no address: 12345::1 and abcde::1",
            "hash 3a7bd3e2360a3d29eea436fcfb7e44c735d117c42d1c1835420b6b9942dd4f1b",
        ] {
            assert_eq!(out(&s, text), text, "input: {text}");
        }
    }

    #[test]
    fn tokens_go_by_shape_and_by_the_words_before_them() {
        let s = plain();
        let gh = format!("ghp_{}", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8");
        let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVPmB92K27uhbUJU1p1rwW1gFWFOEjXk";
        let discord_bot = format!(
            "{}.{}.{}",
            "MTIzNDU2Nzg5MDEyMzQ1Njc4", "Gabcde", "abcdefghijklmnopqrstuvwxyz1"
        );
        let generic = "Zm9vYmFyQmF6MTIzNDU2Nzg5MEFiQ2RFZkdoSWpLbE1uT3A";
        for secret in [
            gh.as_str(),
            aws.as_str(),
            jwt,
            discord_bot.as_str(),
            generic,
        ] {
            let r = s.redact(&format!("key is {secret} here"));
            assert_eq!(r.text, "key is <redacted:token> here", "secret: {secret}");
            assert_eq!(r.hits.get(Rule::Token), 1);
        }
        for (input, expect) in [
            ("password=hunter2", "password=<redacted:token>"),
            ("PASSWORD: hunter2 next", "PASSWORD: <redacted:token> next"),
            (
                r#"{"api_key": "abc123", "n": 1}"#,
                r#"{"api_key": "<redacted:token>", "n": 1}"#,
            ),
            (
                "https://x.test/a?token=abcdef&user=1",
                "https://x.test/a?token=<redacted:token>&user=1",
            ),
            (
                "Authorization: Bearer abc.def.ghi",
                "Authorization: Bearer <redacted:token>",
            ),
            ("sent bearer abc123xyz", "sent bearer <redacted:token>"),
            (
                "Authorization: Basic dXNlcjpwYXNzd29yZA==",
                "Authorization: Basic <redacted:token>",
            ),
            (
                "Authorization: abcdefgh12345",
                "Authorization: <redacted:token>",
            ),
            ("authorization=abc123def", "authorization=<redacted:token>"),
            (
                "client_secret=0a1b2c3d4e5f60718293a4b5c6d7e8f9",
                "client_secret=<redacted:token>",
            ),
            ("cookie: a=1", "cookie: <redacted:token>"),
        ] {
            assert_eq!(out(&s, input), expect, "input: {input}");
        }
    }

    #[test]
    fn a_steam_key_in_a_web_address_is_taken_even_though_it_is_plain_hex() {
        let s = plain();
        let key = "0123456789ABCDEF0123456789ABCDEF";
        for (before, after) in [("?", "&steamid=1"), ("?a=1&", ""), ("?a=1&", "&b=2")] {
            let text = format!("error for https://x.test/v1/{before}key={key}{after} was refused");
            let r = s.redact(&text);
            assert_eq!(
                r.text,
                format!(
                    "error for https://x.test/v1/{before}key=<redacted:token>{after} was refused"
                ),
            );
            assert_eq!(r.hits.get(Rule::Token), 1);
            assert_eq!(out(&s, &r.text), r.text, "running it twice changes nothing");
        }
        // The word "key" anywhere else introduces nothing: a log says `key=value` about settings all the time.
        for text in ["key=F5", "hotkey=F5", "?monkey=3&turkey=4", "what? key = 5"] {
            assert_eq!(out(&s, text), text);
        }
    }

    #[test]
    fn hashes_counts_ids_and_ordinary_words_are_not_tokens() {
        let s = plain();
        for text in [
            "sha256 3a7bd3e2360a3d29eea436fcfb7e44c735d117c42d1c1835420b6b9942dd4f1b",
            "sha256 3A7BD3E2360A3D29EEA436FCFB7E44C735D117C42D1C1835420B6B9942DD4F1B",
            "guid 123e4567-e89b-12d3-a456-426614174000",
            "tokens: 512",
            "token_count = 4096",
            "max_tokens=2048 mytoken=x",
            "token: 4096",
            "passwords are hard; secretary; the token was valid",
            "Cannot find C:\\Program Files\\SUL\\crates\\sul-core\\src\\lib.rs:1234:56",
            "a_very_long_identifier_name_for_a_function_that_does_a_thing_and_more_stuff",
        ] {
            assert_eq!(out(&s, text), text, "input: {text}");
        }
        // A secret after a label is taken even when it is hex (the label says what it is)...
        assert_eq!(
            out(&s, "secret=3a7bd3e2360a3d29eea436fcfb7e44c7"),
            "secret=<redacted:token>"
        );
        // ...and a long all-digit value after `token` is taken, a short count is not.
        assert_eq!(out(&s, "token=1234567890123"), "token=<redacted:token>");
    }

    #[test]
    fn redaction_is_idempotent_and_never_leaves_what_it_removed() {
        let s = named();
        let hook = format!(
            "https://{}/api/webhooks/123456789012345678/{}",
            "discord.com", "abc_DEF-123"
        );
        let dirty = format!(
            "C:\\Users\\Alice Wonder\\x alicew@example.com 76561198012345678 10.0.0.7 2001:db8::1 password=hunter2 \
             ghp_{} {hook} ALICE-DESKTOP https://u:p@h.test/ Bearer abc123xyz9",
            "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8"
        );
        let once = s.redact(&dirty);
        for secret in [
            "Alice Wonder",
            "alicew",
            "example.com",
            "76561198012345678",
            "10.0.0.7",
            "2001:db8",
            "hunter2",
            "ghp_",
            "webhooks",
            "ALICE-DESKTOP",
            "u:p@",
            "abc123xyz9",
        ] {
            assert!(
                !once.text.contains(secret),
                "{secret} survived: {}",
                once.text
            );
        }
        assert!(once.hits.total() >= 9, "{:?}", once.hits);
        let twice = s.redact(&once.text);
        assert_eq!(twice.text, once.text);
        assert!(
            twice.hits.is_empty(),
            "a second pass found {:?}",
            twice.hits
        );
    }

    #[test]
    fn hits_count_by_rule_and_merge() {
        let s = plain();
        let r = s.redact("a@b.com c@d.org 8.8.8.8");
        let listed: Vec<_> = r.hits.iter().collect();
        assert_eq!(listed, vec![(Rule::Email, 2), (Rule::Ipv4, 1)]);
        let mut total = Hits::default();
        total.merge(&r.hits);
        total.merge(&r.hits);
        assert_eq!(total.get(Rule::Email), 4);
        assert_eq!(total.total(), 6);
        // The counts serialise as plain numbers; there is nowhere for removed text to hide.
        assert_eq!(
            serde_json::to_string(&r.hits).unwrap(),
            r#"{"email":2,"ipv4":1}"#
        );
    }

    #[test]
    fn hostile_input_is_handled_in_one_pass() {
        let s = named();
        // None of these may panic, loop or take long; all are valid UTF-8 with multi-byte characters at the edges.
        for text in [
            "@".repeat(50_000),
            "a@".repeat(25_000),
            "0.".repeat(40_000),
            ":".repeat(50_000),
            "1:".repeat(30_000),
            "password=".repeat(10_000),
            "Users\\".repeat(10_000),
            format!("{}é", "x".repeat(100_000)),
            "ü@ü.ü ü:ü Users\\ü\\ü token=ü".to_owned(),
            String::new(),
        ] {
            let _ = s.redact(&text);
        }
    }

    #[test]
    fn identity_from_the_environment_has_no_empty_names() {
        let id = Identity::from_environment();
        assert!(
            id.user_names
                .iter()
                .chain(&id.machine_names)
                .all(|n| !n.is_empty())
        );
    }
}
