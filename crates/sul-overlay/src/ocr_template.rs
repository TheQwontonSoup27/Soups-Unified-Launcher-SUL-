use crate::layout::{LayoutError, Rect};
use serde::Deserialize;
use std::collections::HashSet;
pub const MAX_REGIONS: usize = 50;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub name: String,
    pub rect: Rect,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub game: String,
    pub regions: Vec<Region>,
}
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("the template is not valid TOML or has a wrong or unknown field: {0}")]
    NotToml(String),
    #[error("only template version 1 is understood")]
    WrongVersion,
    #[error("the game name is 1 to 64 characters with no control characters")]
    BadGame,
    #[error("a template holds at least one region")]
    NoRegions,
    #[error("a template holds at most 50 regions")]
    TooManyRegions,
    #[error("region name `{0}` is not 1 to 48 letters, digits or underscores")]
    BadRegionName(String),
    #[error("region name `{0}` is used twice")]
    DuplicateRegion(String),
    #[error("region `{0}` has a box that is too small or off the window")]
    BadRect(String),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRegion {
    name: String,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    version: u32,
    game: String,
    #[serde(default)]
    region: Vec<RawRegion>,
}
/// A game name is 1 to 64 characters, no control characters, no spaces at the ends.
pub(crate) fn game_ok(g: &str) -> bool {
    !g.is_empty() && g.chars().count() <= 64 && g == g.trim() && !g.chars().any(char::is_control)
}
pub fn parse(text: &str) -> Result<Template, TemplateError> {
    let raw: Raw = toml::from_str(text).map_err(|e| TemplateError::NotToml(e.to_string()))?;
    if raw.version != 1 {
        return Err(TemplateError::WrongVersion);
    }
    if !game_ok(&raw.game) {
        return Err(TemplateError::BadGame);
    }
    if raw.region.is_empty() {
        return Err(TemplateError::NoRegions);
    }
    if raw.region.len() > MAX_REGIONS {
        return Err(TemplateError::TooManyRegions);
    }
    let mut seen = HashSet::new();
    let mut regions = Vec::new();
    for r in raw.region {
        let ok = (1..=48).contains(&r.name.len())
            && r.name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !ok {
            return Err(TemplateError::BadRegionName(r.name));
        }
        if !seen.insert(r.name.clone()) {
            return Err(TemplateError::DuplicateRegion(r.name));
        }
        let rect = Rect::new(r.x, r.y, r.w, r.h).map_err(|e: LayoutError| {
            let _ = e;
            TemplateError::BadRect(r.name.clone())
        })?;
        regions.push(Region { name: r.name, rect });
    }
    Ok(Template {
        game: raw.game,
        regions,
    })
}
#[cfg(test)]
mod t {
    use super::*;
    const OK: &str = "version = 1\ngame = \"Helldivers 2\"\n\n[[region]]\nname = \"mission_end_banner\"\nx = 300\ny = 100\nw = 400\nh = 120\n\n[[region]]\nname = \"kill_feed\"\nx = 700\ny = 50\nw = 280\nh = 300\n";
    #[test]
    fn sample() {
        let t = parse(OK).unwrap();
        assert_eq!(t.game, "Helldivers 2");
        assert_eq!(t.regions.len(), 2);
        assert_eq!(t.regions[0].name, "mission_end_banner");
        assert_eq!(
            t.regions[0].rect,
            Rect {
                x: 300,
                y: 100,
                w: 400,
                h: 120
            }
        );
    }
    #[test]
    fn rejects() {
        let one = |extra: &str| format!("version = 1\ngame = \"G\"\n{extra}");
        let region = |n: &str, x: i64, w: i64| {
            format!("[[region]]\nname = \"{n}\"\nx = {x}\ny = 0\nw = {w}\nh = 100\n")
        };
        assert!(matches!(
            parse("not toml ["),
            Err(TemplateError::NotToml(_))
        ));
        assert_eq!(
            parse(&OK.replace("version = 1", "version = 2")),
            Err(TemplateError::WrongVersion)
        );
        assert!(matches!(
            parse(&OK.replace(
                "game = \"Helldivers 2\"",
                "game = \"Helldivers 2\"\nextra = 1"
            )),
            Err(TemplateError::NotToml(_))
        ));
        assert!(matches!(
            parse(&OK.replace("h = 120", "h = 120\nz = 1")),
            Err(TemplateError::NotToml(_))
        ));
        assert!(matches!(
            parse(&OK.replace("h = 120", "")),
            Err(TemplateError::NotToml(_))
        ));
        assert!(matches!(
            parse(&OK.replace("x = 300", "x = -1")),
            Err(TemplateError::NotToml(_))
        ));
        assert_eq!(
            parse(&OK.replace("game = \"Helldivers 2\"", "game = \"\"")),
            Err(TemplateError::BadGame)
        );
        assert_eq!(
            parse(&OK.replace("game = \"Helldivers 2\"", "game = \" x\"")),
            Err(TemplateError::BadGame)
        );
        assert_eq!(parse(&one("")), Err(TemplateError::NoRegions));
        assert_eq!(
            parse(&one(&region("a b", 0, 100))),
            Err(TemplateError::BadRegionName("a b".into()))
        );
        assert_eq!(
            parse(&one(&format!(
                "{}{}",
                region("a", 0, 100),
                region("a", 0, 100)
            ))),
            Err(TemplateError::DuplicateRegion("a".into()))
        );
        assert_eq!(
            parse(&one(&region("a", 950, 100))),
            Err(TemplateError::BadRect("a".into()))
        );
        assert_eq!(
            parse(&one(&region("a", 0, 19))),
            Err(TemplateError::BadRect("a".into()))
        );
        let many: String = (0..51).map(|i| region(&format!("r{i}"), 0, 100)).collect();
        assert_eq!(parse(&one(&many)), Err(TemplateError::TooManyRegions));
        let fifty: String = (0..50).map(|i| region(&format!("r{i}"), 0, 100)).collect();
        assert_eq!(parse(&one(&fifty)).unwrap().regions.len(), 50);
    }
}
