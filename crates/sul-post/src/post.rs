//! The message for one Discord post: what it may hold, and the JSON that is sent.

use serde_json::{Value, json};

/// Discord allows 2,000 characters; counted in UTF-16 units, which is never fewer than the characters.
pub const CONTENT_MAX: usize = 2000;
/// Until a real upload to his server proves more, no file is bigger than 8 MiB.
pub const DEFAULT_MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// The name shown on every post.
pub const USERNAME: &str = "SUL";
/// Discord's `SUPPRESS_NOTIFICATIONS` message flag (`1 << 12`).
const SUPPRESS_NOTIFICATIONS: u64 = 1 << 12;
const NAME_MAX: usize = 100;

/// One channel per job; each has its own webhook address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Job {
    Clips,
    Recaps,
    Alerts,
    Emergency,
}

impl Job {
    pub const ALL: [Job; 4] = [Job::Clips, Job::Recaps, Job::Alerts, Job::Emergency];

    /// Only clips and recaps may carry a file.
    pub fn takes_file(self) -> bool {
        matches!(self, Job::Clips | Job::Recaps)
    }

    /// Clips and recaps arrive without a notification sound; alerts and the emergency message do not.
    pub fn quiet(self) -> bool {
        matches!(self, Job::Clips | Job::Recaps)
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Job::Clips => &["mp4", "webm", "gif"],
            Job::Recaps => &["png", "jpg", "jpeg", "gif"],
            Job::Alerts | Job::Emergency => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Post {
    pub job: Job,
    pub text: String,
    pub file: Option<File>,
    /// A Discord user id to notify. Only the emergency message may have one.
    pub mention: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_file_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PostError {
    #[error("there is nothing to post")]
    Empty,
    #[error("this kind of post takes no file")]
    FileNotAllowed,
    #[error("the file name is not allowed")]
    BadFileName,
    #[error("the file type is not allowed for this kind of post")]
    BadFileType,
    #[error("the file is empty")]
    EmptyFile,
    #[error("the file is over the size limit")]
    FileTooBig,
    #[error("only the emergency message may notify someone")]
    MentionNotAllowed,
    #[error("that is not a Discord user id")]
    BadMention,
}

/// Insert an invisible space after an `@` that would ping everyone or here, or that starts a `<@` mention.
fn neutralise(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len() + 8);
    let mut last = 0;
    for (i, _) in lower.match_indices('@') {
        let rest = &lower[i + 1..];
        let after_angle = i > 0 && lower.as_bytes()[i - 1] == b'<';
        if rest.starts_with("everyone") || rest.starts_with("here") || after_angle {
            out.push_str(&text[last..=i]);
            out.push('\u{200B}');
            last = i + 1;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Cut `text` to `room` UTF-16 units, ending with `…` when something was cut.
fn fit(text: &str, room: usize) -> String {
    if text.encode_utf16().count() <= room {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let u = c.len_utf16();
        if used + u > room.saturating_sub(1) {
            break;
        }
        out.push(c);
        used += u;
    }
    out.push('…');
    out
}

fn check_file(job: Job, file: &File, limits: &Limits) -> Result<(), PostError> {
    if !job.takes_file() {
        return Err(PostError::FileNotAllowed);
    }
    let name = file.name.as_str();
    let plain = !name.is_empty()
        && name.len() <= NAME_MAX
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !plain {
        return Err(PostError::BadFileName);
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !job.extensions().contains(&ext.as_str()) {
        return Err(PostError::BadFileType);
    }
    if file.bytes == 0 {
        return Err(PostError::EmptyFile);
    }
    if file.bytes > limits.max_file_bytes {
        return Err(PostError::FileTooBig);
    }
    Ok(())
}

/// The JSON body for one post (the `payload_json` part when a file goes with it), or the reason it must not be sent.
pub fn build(post: &Post, limits: &Limits) -> Result<Value, PostError> {
    if let Some(file) = &post.file {
        check_file(post.job, file, limits)?;
    }
    let prefix = match post.mention {
        None => String::new(),
        Some(_) if post.job != Job::Emergency => return Err(PostError::MentionNotAllowed),
        Some(0) => return Err(PostError::BadMention),
        Some(id) => format!("<@{id}> "),
    };
    let room = CONTENT_MAX - prefix.encode_utf16().count();
    let body = fit(neutralise(post.text.trim()).as_str(), room);
    if body.is_empty() && post.file.is_none() {
        return Err(PostError::Empty);
    }
    let mentions = match post.mention {
        Some(id) => json!({ "users": [id.to_string()] }),
        None => json!({ "parse": [] }),
    };
    let mut out = json!({ "username": USERNAME, "allowed_mentions": mentions });
    let content = format!("{prefix}{body}");
    if !content.is_empty() {
        out["content"] = json!(content);
    }
    if post.job.quiet() {
        out["flags"] = json!(SUPPRESS_NOTIFICATIONS);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(job: Job, t: &str) -> Post {
        Post {
            job,
            text: t.into(),
            file: None,
            mention: None,
        }
    }

    fn with_file(job: Job, name: &str, bytes: u64) -> Post {
        Post {
            job,
            text: "hi".into(),
            file: Some(File {
                name: name.into(),
                bytes,
            }),
            mention: None,
        }
    }

    #[test]
    fn a_plain_alert_has_no_pings_and_makes_a_sound() {
        let v = build(&text(Job::Alerts, "Update found"), &Limits::default()).unwrap();
        assert_eq!(v["content"], "Update found");
        assert_eq!(v["username"], "SUL");
        assert_eq!(v["allowed_mentions"], json!({ "parse": [] }));
        assert!(v.get("flags").is_none());
    }

    #[test]
    fn clips_and_recaps_are_quiet_alerts_and_emergency_are_not() {
        for job in [Job::Clips, Job::Recaps] {
            let v = build(&text(job, "x"), &Limits::default()).unwrap();
            assert_eq!(v["flags"], 4096, "{job:?}");
        }
        for job in [Job::Alerts, Job::Emergency] {
            let v = build(&text(job, "x"), &Limits::default()).unwrap();
            assert!(v.get("flags").is_none(), "{job:?}");
        }
    }

    #[test]
    fn empty_or_blank_text_with_no_file_is_refused() {
        assert_eq!(
            build(&text(Job::Alerts, ""), &Limits::default()),
            Err(PostError::Empty)
        );
        assert_eq!(
            build(&text(Job::Alerts, " \n\t "), &Limits::default()),
            Err(PostError::Empty)
        );
    }

    #[test]
    fn a_file_alone_is_enough_and_has_no_content_field() {
        let mut p = with_file(Job::Clips, "clip.mp4", 1000);
        p.text.clear();
        let v = build(&p, &Limits::default()).unwrap();
        assert!(v.get("content").is_none());
    }

    #[test]
    fn everyone_here_and_angle_mentions_are_defused_in_any_case() {
        let v = build(
            &text(Job::Clips, "hey @everyone and @HERE and <@123> <@&9>"),
            &Limits::default(),
        )
        .unwrap();
        let c = v["content"].as_str().unwrap();
        assert!(!c.contains("@everyone") && !c.contains("@HERE"));
        assert!(!c.contains("<@1") && !c.contains("<@&"));
        assert!(c.contains("@\u{200B}everyone") && c.contains("@\u{200B}HERE"));
        assert_eq!(v["allowed_mentions"], json!({ "parse": [] }));
    }

    #[test]
    fn a_ping_word_at_the_very_start_is_defused_too() {
        let v = build(&text(Job::Clips, "@everyone hello"), &Limits::default()).unwrap();
        assert_eq!(v["content"], "@\u{200B}everyone hello");
    }

    #[test]
    fn dashes_underscores_and_digits_are_fine_in_a_file_name() {
        let l = Limits::default();
        assert!(build(&with_file(Job::Clips, "my_clip-2026.12.mp4", 5), &l).is_ok());
    }

    #[test]
    fn an_at_sign_in_an_ordinary_word_is_left_alone() {
        let v = build(
            &text(Job::Alerts, "mail me@home, 5 @ noon"),
            &Limits::default(),
        )
        .unwrap();
        assert_eq!(v["content"], "mail me@home, 5 @ noon");
    }

    #[test]
    fn long_text_is_cut_to_2000_units_and_ends_with_an_ellipsis() {
        let long = "a".repeat(5000);
        let v = build(&text(Job::Recaps, &long), &Limits::default()).unwrap();
        let c = v["content"].as_str().unwrap();
        assert_eq!(c.encode_utf16().count(), 2000);
        assert!(c.ends_with('…'));
        let exact = "b".repeat(2000);
        let v = build(&text(Job::Recaps, &exact), &Limits::default()).unwrap();
        assert_eq!(v["content"], exact.as_str());
    }

    #[test]
    fn two_unit_characters_never_push_the_text_over() {
        let long = "😀".repeat(1500);
        let v = build(&text(Job::Recaps, &long), &Limits::default()).unwrap();
        assert!(v["content"].as_str().unwrap().encode_utf16().count() <= 2000);
    }

    #[test]
    fn only_the_emergency_message_may_notify_and_only_that_one_person() {
        let mut p = text(Job::Emergency, "Help is needed");
        p.mention = Some(1234567890123456789);
        let v = build(&p, &Limits::default()).unwrap();
        assert_eq!(
            v["allowed_mentions"],
            json!({ "users": ["1234567890123456789"] })
        );
        assert!(
            v["content"]
                .as_str()
                .unwrap()
                .starts_with("<@1234567890123456789> ")
        );
        assert!(v.get("flags").is_none());
        for job in [Job::Clips, Job::Recaps, Job::Alerts] {
            let mut q = text(job, "x");
            q.mention = Some(5);
            assert_eq!(
                build(&q, &Limits::default()),
                Err(PostError::MentionNotAllowed)
            );
        }
        p.mention = Some(0);
        assert_eq!(build(&p, &Limits::default()), Err(PostError::BadMention));
    }

    #[test]
    fn the_mention_leaves_room_inside_the_2000() {
        let mut p = text(Job::Emergency, &"z".repeat(3000));
        p.mention = Some(42);
        let v = build(&p, &Limits::default()).unwrap();
        assert_eq!(v["content"].as_str().unwrap().encode_utf16().count(), 2000);
    }

    #[test]
    fn files_are_checked_for_job_name_type_and_size() {
        let l = Limits::default();
        assert!(build(&with_file(Job::Clips, "a.mp4", 8 * 1024 * 1024), &l).is_ok());
        assert_eq!(
            build(&with_file(Job::Clips, "a.mp4", 8 * 1024 * 1024 + 1), &l),
            Err(PostError::FileTooBig)
        );
        assert_eq!(
            build(&with_file(Job::Clips, "a.mp4", 0), &l),
            Err(PostError::EmptyFile)
        );
        assert_eq!(
            build(&with_file(Job::Clips, "a.png", 5), &l),
            Err(PostError::BadFileType)
        );
        assert_eq!(
            build(&with_file(Job::Recaps, "a.mp4", 5), &l),
            Err(PostError::BadFileType)
        );
        assert!(build(&with_file(Job::Recaps, "A.PNG", 5), &l).is_ok());
        assert_eq!(
            build(&with_file(Job::Clips, "noext", 5), &l),
            Err(PostError::BadFileType)
        );
        for job in [Job::Alerts, Job::Emergency] {
            assert_eq!(
                build(&with_file(job, "a.png", 5), &l),
                Err(PostError::FileNotAllowed)
            );
        }
    }

    #[test]
    fn a_raised_limit_is_honoured() {
        let l = Limits {
            max_file_bytes: 20 * 1024 * 1024,
        };
        assert!(build(&with_file(Job::Clips, "a.mp4", 20 * 1024 * 1024), &l).is_ok());
    }

    #[test]
    fn file_names_with_folders_dots_or_odd_characters_are_refused() {
        let l = Limits::default();
        for bad in [
            "..\\x.mp4",
            "a/b.mp4",
            ".hidden.mp4",
            "a b.mp4",
            "é.mp4",
            "",
            &format!("{}.mp4", "a".repeat(100)),
        ] {
            assert_eq!(
                build(&with_file(Job::Clips, bad, 5), &l),
                Err(PostError::BadFileName),
                "{bad}"
            );
        }
        assert!(
            build(
                &with_file(Job::Clips, &format!("{}.mp4", "a".repeat(96)), 5),
                &l
            )
            .is_ok()
        );
    }
}
