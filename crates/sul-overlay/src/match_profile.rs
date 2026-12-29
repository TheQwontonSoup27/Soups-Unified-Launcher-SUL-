//! A per-game match profile: what on the screen starts and ends a match (D-192).
use crate::ocr_template::{Template, game_ok};
use serde::Deserialize;

pub const MAX_TRIGGERS: usize = 8;

/// "Read this text in this box": the screen text that means something happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    pub region: String,
    pub contains: String,
}

impl Trigger {
    /// True when `region` is this trigger's box and the text read there holds
    /// the wanted words, ignoring case.
    pub fn matches(&self, region: &str, read: &str) -> bool {
        region == self.region && read.to_lowercase().contains(&self.contains.to_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub game: String,
    pub lead_up_s: u16,
    pub post_roll_s: u16,
    pub max_minutes: u16,
    pub start: Vec<Trigger>,
    pub end: Vec<Trigger>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    #[error("the profile is not valid TOML or has a wrong or unknown field: {0}")]
    NotToml(String),
    #[error("only profile version 1 is understood")]
    WrongVersion,
    #[error("the game name is 1 to 64 characters with no control characters")]
    BadGame,
    #[error("the lead-up is 0 to 60 seconds")]
    BadLeadUp,
    #[error("the time kept after the end is 0 to 60 seconds")]
    BadPostRoll,
    #[error("the longest match is 1 to 240 minutes")]
    BadMaxMinutes,
    #[error("a profile needs at least one start trigger")]
    NoStart,
    #[error("a profile needs at least one end trigger")]
    NoEnd,
    #[error("a profile holds at most 8 start and 8 end triggers")]
    TooManyTriggers,
    #[error("region name `{0}` is not 1 to 48 letters, digits or underscores")]
    BadRegionName(String),
    #[error("a trigger's words are 1 to 64 characters with no control characters")]
    BadText,
    #[error("the profile names region `{0}`, which the game's template does not have")]
    UnknownRegion(String),
}

fn five() -> u16 {
    5
}
fn ten() -> u16 {
    10
}
fn ninety() -> u16 {
    90
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrigger {
    region: String,
    contains: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    version: u32,
    game: String,
    #[serde(default = "five")]
    lead_up_s: u16,
    #[serde(default = "ten")]
    post_roll_s: u16,
    #[serde(default = "ninety")]
    max_minutes: u16,
    #[serde(default)]
    start: Vec<RawTrigger>,
    #[serde(default)]
    end: Vec<RawTrigger>,
}

fn triggers(raw: Vec<RawTrigger>) -> Result<Vec<Trigger>, ProfileError> {
    let mut out = Vec::new();
    for t in raw {
        let name_ok = (1..=48).contains(&t.region.len())
            && t.region
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !name_ok {
            return Err(ProfileError::BadRegionName(t.region));
        }
        let n = t.contains.chars().count();
        if !(1..=64).contains(&n) || t.contains.chars().any(char::is_control) {
            return Err(ProfileError::BadText);
        }
        out.push(Trigger {
            region: t.region,
            contains: t.contains,
        });
    }
    Ok(out)
}

pub fn parse(text: &str) -> Result<Profile, ProfileError> {
    let raw: Raw = toml::from_str(text).map_err(|e| ProfileError::NotToml(e.to_string()))?;
    if raw.version != 1 {
        return Err(ProfileError::WrongVersion);
    }
    if !game_ok(&raw.game) {
        return Err(ProfileError::BadGame);
    }
    if raw.lead_up_s > 60 {
        return Err(ProfileError::BadLeadUp);
    }
    if raw.post_roll_s > 60 {
        return Err(ProfileError::BadPostRoll);
    }
    if !(1..=240).contains(&raw.max_minutes) {
        return Err(ProfileError::BadMaxMinutes);
    }
    if raw.start.is_empty() {
        return Err(ProfileError::NoStart);
    }
    if raw.end.is_empty() {
        return Err(ProfileError::NoEnd);
    }
    if raw.start.len() > MAX_TRIGGERS || raw.end.len() > MAX_TRIGGERS {
        return Err(ProfileError::TooManyTriggers);
    }
    Ok(Profile {
        game: raw.game,
        lead_up_s: raw.lead_up_s,
        post_roll_s: raw.post_roll_s,
        max_minutes: raw.max_minutes,
        start: triggers(raw.start)?,
        end: triggers(raw.end)?,
    })
}

impl Profile {
    /// Every trigger must name a box the game's OCR template has.
    pub fn check_against(&self, template: &Template) -> Result<(), ProfileError> {
        for t in self.start.iter().chain(self.end.iter()) {
            if !template.regions.iter().any(|r| r.name == t.region) {
                return Err(ProfileError::UnknownRegion(t.region.clone()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr_template;

    const OK: &str = "version = 1\ngame = \"Example Game\"\nlead_up_s = 7\npost_roll_s = 12\nmax_minutes = 60\n\n[[start]]\nregion = \"start_box\"\ncontains = \"Example Start Text\"\n\n[[end]]\nregion = \"end_box\"\ncontains = \"example end text\"\n";
    const TEMPLATE: &str = "version = 1\ngame = \"Example Game\"\n[[region]]\nname = \"start_box\"\nx = 0\ny = 0\nw = 100\nh = 100\n[[region]]\nname = \"end_box\"\nx = 200\ny = 0\nw = 100\nh = 100\n";

    #[test]
    fn the_sample_parses() {
        let p = parse(OK).unwrap();
        assert_eq!(
            (p.game.as_str(), p.lead_up_s, p.post_roll_s, p.max_minutes),
            ("Example Game", 7, 12, 60)
        );
        assert_eq!(
            p.start,
            vec![Trigger {
                region: "start_box".into(),
                contains: "Example Start Text".into()
            }]
        );
        assert_eq!(p.end.len(), 1);
    }

    #[test]
    fn missing_numbers_take_the_defaults() {
        let min = "version = 1\ngame = \"G\"\n[[start]]\nregion = \"a\"\ncontains = \"x\"\n[[end]]\nregion = \"b\"\ncontains = \"y\"\n";
        let p = parse(min).unwrap();
        assert_eq!((p.lead_up_s, p.post_roll_s, p.max_minutes), (5, 10, 90));
    }

    #[test]
    fn numbers_at_their_edges() {
        for (k, good, bad, err) in [
            (
                "lead_up_s = 7",
                "lead_up_s = 60",
                "lead_up_s = 61",
                ProfileError::BadLeadUp,
            ),
            (
                "post_roll_s = 12",
                "post_roll_s = 60",
                "post_roll_s = 61",
                ProfileError::BadPostRoll,
            ),
            (
                "max_minutes = 60",
                "max_minutes = 240",
                "max_minutes = 241",
                ProfileError::BadMaxMinutes,
            ),
        ] {
            assert!(parse(&OK.replace(k, good)).is_ok(), "{good}");
            assert_eq!(parse(&OK.replace(k, bad)), Err(err), "{bad}");
        }
        assert!(parse(&OK.replace("lead_up_s = 7", "lead_up_s = 0")).is_ok());
        assert!(parse(&OK.replace("post_roll_s = 12", "post_roll_s = 0")).is_ok());
        assert!(parse(&OK.replace("max_minutes = 60", "max_minutes = 1")).is_ok());
        assert_eq!(
            parse(&OK.replace("max_minutes = 60", "max_minutes = 0")),
            Err(ProfileError::BadMaxMinutes)
        );
    }

    #[test]
    fn each_other_rule_has_its_own_refusal() {
        assert!(matches!(parse("not toml ["), Err(ProfileError::NotToml(_))));
        assert_eq!(
            parse(&OK.replace("version = 1", "version = 2")),
            Err(ProfileError::WrongVersion)
        );
        assert_eq!(
            parse(&OK.replace("game = \"Example Game\"", "game = \"\"")),
            Err(ProfileError::BadGame)
        );
        assert!(matches!(
            parse(&OK.replace("version = 1", "version = 1\nextra = 1")),
            Err(ProfileError::NotToml(_))
        ));
        assert!(matches!(
            parse(&OK.replace("contains = \"example end text\"", "contains = \"x\"\nz = 1")),
            Err(ProfileError::NotToml(_))
        ));
        assert!(matches!(
            parse(&OK.replace("lead_up_s = 7", "lead_up_s = -1")),
            Err(ProfileError::NotToml(_))
        ));
        let no_start = "version = 1\ngame = \"G\"\n[[end]]\nregion = \"b\"\ncontains = \"y\"\n";
        let no_end = "version = 1\ngame = \"G\"\n[[start]]\nregion = \"a\"\ncontains = \"x\"\n";
        assert_eq!(parse(no_start), Err(ProfileError::NoStart));
        assert_eq!(parse(no_end), Err(ProfileError::NoEnd));
        assert_eq!(
            parse(&OK.replace("region = \"start_box\"", "region = \"a b\"")),
            Err(ProfileError::BadRegionName("a b".into()))
        );
        assert_eq!(
            parse(&OK.replace("contains = \"Example Start Text\"", "contains = \"\"")),
            Err(ProfileError::BadText)
        );
        let long = "x".repeat(65);
        assert_eq!(
            parse(&OK.replace("Example Start Text", &long)),
            Err(ProfileError::BadText)
        );
        assert!(parse(&OK.replace("Example Start Text", &"x".repeat(64))).is_ok());
    }

    #[test]
    fn eight_triggers_are_fine_nine_are_refused() {
        let trig = |kind: &str, n: usize| -> String {
            (0..n)
                .map(|i| format!("[[{kind}]]\nregion = \"r{i}\"\ncontains = \"w{i}\"\n"))
                .collect()
        };
        let file = |s: usize, e: usize| {
            format!(
                "version = 1\ngame = \"G\"\n{}{}",
                trig("start", s),
                trig("end", e)
            )
        };
        assert!(parse(&file(8, 8)).is_ok());
        assert_eq!(parse(&file(9, 1)), Err(ProfileError::TooManyTriggers));
        assert_eq!(parse(&file(1, 9)), Err(ProfileError::TooManyTriggers));
    }

    #[test]
    fn matching_ignores_case_and_needs_the_right_box() {
        let p = parse(OK).unwrap();
        let t = &p.start[0];
        assert!(t.matches("start_box", "xx EXAMPLE start TEXT yy"));
        assert!(!t.matches("end_box", "example start text"));
        assert!(!t.matches("start_box", "example start"));
    }

    #[test]
    fn it_checks_against_the_template() {
        let template = ocr_template::parse(TEMPLATE).unwrap();
        assert_eq!(parse(OK).unwrap().check_against(&template), Ok(()));
        let other = parse(&OK.replace("end_box", "gone_box")).unwrap();
        assert_eq!(
            other.check_against(&template),
            Err(ProfileError::UnknownRegion("gone_box".into()))
        );
    }
}
