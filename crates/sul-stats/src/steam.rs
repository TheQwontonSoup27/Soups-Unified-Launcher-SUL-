//! Reading the two answers of Steam's web service that SUL uses (the shapes are from the documented field names and
//! from memory of real answers; they must be checked against a real answer on the owner's PC).

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("not JSON")]
    NotJson,
    /// Steam sent an empty answer: the profile's game details are probably private.
    #[error("Steam sent no games")]
    Empty,
    #[error("unexpected shape: {0}")]
    Malformed(&'static str),
}

/// One owned game (`GetOwnedGames`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owned {
    pub appid: u32,
    pub name: Option<String>,
    pub minutes_total: u32,
    pub minutes_2w: u32,
    /// Unix seconds; `None` when Steam sends 0 or nothing.
    pub last_played: Option<u64>,
}

fn small(v: &Value, key: &str) -> Result<u32, ParseError> {
    match v.get(key) {
        None => Ok(0),
        Some(x) => x
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(ParseError::Malformed(
                "a number is not a whole number that fits",
            )),
    }
}

/// Read a `GetOwnedGames` answer, sorted by app id.
pub fn parse_owned(text: &str) -> Result<Vec<Owned>, ParseError> {
    let v: Value = serde_json::from_str(text).map_err(|_| ParseError::NotJson)?;
    let resp = v
        .get("response")
        .and_then(Value::as_object)
        .ok_or(ParseError::Malformed("no response"))?;
    let Some(games) = resp.get("games") else {
        return match resp.get("game_count").and_then(Value::as_u64) {
            Some(0) => Ok(Vec::new()),
            _ => Err(ParseError::Empty),
        };
    };
    let games = games
        .as_array()
        .ok_or(ParseError::Malformed("games is not a list"))?;
    let mut out = Vec::with_capacity(games.len());
    for g in games {
        let appid = small(g, "appid")?;
        if appid == 0 {
            return Err(ParseError::Malformed("a game without an app id"));
        }
        out.push(Owned {
            appid,
            name: g.get("name").and_then(Value::as_str).map(str::to_string),
            minutes_total: small(g, "playtime_forever")?,
            minutes_2w: small(g, "playtime_2weeks")?,
            last_played: g
                .get("rtime_last_played")
                .and_then(Value::as_u64)
                .filter(|&t| t > 0),
        });
    }
    out.sort_by_key(|o| o.appid);
    if out.windows(2).any(|w| w[0].appid == w[1].appid) {
        return Err(ParseError::Malformed("the same app id twice"));
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlocked {
    pub apiname: String,
    pub when: Option<u64>,
}

/// How far along one game's achievements are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub unlocked: u32,
    pub total: u32,
    /// The newest unlocks that have a time, newest first, at most five.
    pub latest: Vec<Unlocked>,
}

impl Progress {
    /// Whole percent, rounded down; 0 when the game has none.
    pub fn percent(&self) -> u32 {
        if self.total == 0 {
            0
        } else {
            (u64::from(self.unlocked) * 100 / u64::from(self.total)) as u32
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AchError {
    /// The profile's game details are private.
    #[error("the profile is not public")]
    NotPublic,
    #[error("the game has no achievements")]
    NoAchievements,
    #[error("Steam said: {0}")]
    Steam(String),
    #[error("unexpected shape: {0}")]
    Malformed(&'static str),
}

/// Read a `GetPlayerAchievements` answer.
pub fn parse_achievements(text: &str) -> Result<Progress, AchError> {
    let v: Value = serde_json::from_str(text).map_err(|_| AchError::Malformed("not JSON"))?;
    let ps = v
        .get("playerstats")
        .and_then(Value::as_object)
        .ok_or(AchError::Malformed("no playerstats"))?;
    if ps.get("success").and_then(Value::as_bool) != Some(true) {
        let msg = ps.get("error").and_then(Value::as_str).unwrap_or("");
        let low = msg.to_ascii_lowercase();
        return Err(if low.contains("not public") {
            AchError::NotPublic
        } else if low.contains("no stats") {
            AchError::NoAchievements
        } else {
            AchError::Steam(msg.chars().take(80).collect())
        });
    }
    let Some(list) = ps.get("achievements") else {
        return Err(AchError::NoAchievements);
    };
    let list = list
        .as_array()
        .ok_or(AchError::Malformed("achievements is not a list"))?;
    let mut got: Vec<Unlocked> = Vec::new();
    let mut unlocked = 0u32;
    for a in list {
        if a.get("achieved").and_then(Value::as_u64) == Some(1) {
            unlocked += 1;
            if let Some(name) = a.get("apiname").and_then(Value::as_str) {
                got.push(Unlocked {
                    apiname: name.to_string(),
                    when: a
                        .get("unlocktime")
                        .and_then(Value::as_u64)
                        .filter(|&t| t > 0),
                });
            }
        }
    }
    let mut timed: Vec<Unlocked> = got.into_iter().filter(|u| u.when.is_some()).collect();
    timed.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| a.apiname.cmp(&b.apiname)));
    timed.truncate(5);
    Ok(Progress {
        unlocked,
        total: u32::try_from(list.len()).unwrap_or(u32::MAX),
        latest: timed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNED: &str = r#"{"response":{"game_count":3,"games":[
        {"appid":553850,"name":"HELLDIVERS 2","playtime_forever":6000,"playtime_2weeks":120,"rtime_last_played":1760000000},
        {"appid":105600,"name":"Terraria","playtime_forever":30,"rtime_last_played":0},
        {"appid":440,"playtime_forever":0}]}}"#;

    #[test]
    fn owned_games_are_read_and_sorted_by_app_id() {
        let g = parse_owned(OWNED).unwrap();
        assert_eq!(
            g.iter().map(|o| o.appid).collect::<Vec<_>>(),
            [440, 105600, 553850]
        );
        let hd = &g[2];
        assert_eq!(hd.name.as_deref(), Some("HELLDIVERS 2"));
        assert_eq!((hd.minutes_total, hd.minutes_2w), (6000, 120));
        assert_eq!(hd.last_played, Some(1_760_000_000));
    }

    #[test]
    fn missing_fields_are_zero_and_a_zero_time_is_none() {
        let g = parse_owned(OWNED).unwrap();
        assert_eq!(g[1].minutes_2w, 0);
        assert_eq!(g[1].last_played, None);
        assert_eq!(g[0].name, None);
        assert_eq!(g[0].minutes_total, 0);
    }

    #[test]
    fn an_empty_answer_means_private_but_a_count_of_zero_is_an_empty_library() {
        assert_eq!(parse_owned(r#"{"response":{}}"#), Err(ParseError::Empty));
        assert_eq!(parse_owned(r#"{"response":{"game_count":0}}"#), Ok(vec![]));
        assert_eq!(
            parse_owned(r#"{"response":{"game_count":0,"games":[]}}"#),
            Ok(vec![])
        );
        assert_eq!(
            parse_owned(r#"{"response":{"game_count":5}}"#),
            Err(ParseError::Empty)
        );
    }

    #[test]
    fn bad_answers_are_refused_with_a_reason() {
        assert_eq!(parse_owned("<html>"), Err(ParseError::NotJson));
        assert!(matches!(parse_owned("{}"), Err(ParseError::Malformed(_))));
        assert!(matches!(
            parse_owned(r#"{"response":{"games":{}}}"#),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(
            parse_owned(r#"{"response":{"games":[{"playtime_forever":5}]}}"#),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(
            parse_owned(r#"{"response":{"games":[{"appid":0}]}}"#),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(
            parse_owned(r#"{"response":{"games":[{"appid":1,"playtime_forever":-5}]}}"#),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(
            parse_owned(r#"{"response":{"games":[{"appid":1,"playtime_forever":4294967296}]}}"#),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(
            parse_owned(r#"{"response":{"games":[{"appid":7},{"appid":7}]}}"#),
            Err(ParseError::Malformed(_))
        ));
    }

    const ACH: &str = r#"{"playerstats":{"steamID":"1","gameName":"X","success":true,"achievements":[
        {"apiname":"A","achieved":1,"unlocktime":100},
        {"apiname":"B","achieved":0,"unlocktime":0},
        {"apiname":"C","achieved":1,"unlocktime":300},
        {"apiname":"D","achieved":1,"unlocktime":200},
        {"apiname":"E","achieved":1,"unlocktime":0}]}}"#;

    #[test]
    fn achievements_are_counted_and_the_latest_are_newest_first() {
        let p = parse_achievements(ACH).unwrap();
        assert_eq!((p.unlocked, p.total), (4, 5));
        assert_eq!(p.percent(), 80);
        let names: Vec<_> = p.latest.iter().map(|u| u.apiname.as_str()).collect();
        assert_eq!(names, ["C", "D", "A"]);
    }

    #[test]
    fn at_most_five_latest_are_kept() {
        let items: Vec<String> = (1..=8)
            .map(|i| {
                format!(
                    r#"{{"apiname":"N{i}","achieved":1,"unlocktime":{}}}"#,
                    i * 10
                )
            })
            .collect();
        let text = format!(
            r#"{{"playerstats":{{"success":true,"achievements":[{}]}}}}"#,
            items.join(",")
        );
        let p = parse_achievements(&text).unwrap();
        assert_eq!(p.latest.len(), 5);
        assert_eq!(p.latest[0].apiname, "N8");
        assert_eq!(p.latest[4].apiname, "N4");
    }

    #[test]
    fn unlocks_in_the_same_second_are_ordered_by_name() {
        let text = r#"{"playerstats":{"success":true,"achievements":[
            {"apiname":"B","achieved":1,"unlocktime":500},
            {"apiname":"A","achieved":1,"unlocktime":500}]}}"#;
        let p = parse_achievements(text).unwrap();
        let names: Vec<_> = p.latest.iter().map(|u| u.apiname.as_str()).collect();
        assert_eq!(names, ["A", "B"]);
    }

    #[test]
    fn percent_rounds_down_and_handles_none() {
        let p = Progress {
            unlocked: 1,
            total: 3,
            latest: vec![],
        };
        assert_eq!(p.percent(), 33);
        let p = Progress {
            unlocked: 0,
            total: 0,
            latest: vec![],
        };
        assert_eq!(p.percent(), 0);
        let p = Progress {
            unlocked: 7,
            total: 7,
            latest: vec![],
        };
        assert_eq!(p.percent(), 100);
    }

    #[test]
    fn steam_errors_are_told_apart() {
        let err = |m: &str| {
            parse_achievements(&format!(
                r#"{{"playerstats":{{"error":"{m}","success":false}}}}"#
            ))
        };
        assert_eq!(err("Profile is not public"), Err(AchError::NotPublic));
        assert_eq!(
            err("Requested app has no stats"),
            Err(AchError::NoAchievements)
        );
        assert_eq!(
            err("Something else"),
            Err(AchError::Steam("Something else".into()))
        );
        let long = "x".repeat(300);
        match err(&long) {
            Err(AchError::Steam(s)) => assert_eq!(s.len(), 80),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_game_with_no_list_has_no_achievements_and_bad_shapes_are_refused() {
        assert_eq!(
            parse_achievements(r#"{"playerstats":{"success":true}}"#),
            Err(AchError::NoAchievements)
        );
        assert!(matches!(
            parse_achievements("nope"),
            Err(AchError::Malformed(_))
        ));
        assert!(matches!(
            parse_achievements("{}"),
            Err(AchError::Malformed(_))
        ));
        assert!(matches!(
            parse_achievements(r#"{"playerstats":{"success":true,"achievements":5}}"#),
            Err(AchError::Malformed(_))
        ));
        assert_eq!(
            parse_achievements(r#"{"playerstats":{"success":false}}"#),
            Err(AchError::Steam(String::new()))
        );
    }
}
