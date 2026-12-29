//! The corruption warning (D-196): comparing the files of a game's saves between two copies, SUL warns when a file
//! vanishes, turns empty, or loses more than half its size. Only files that were at least `MIN_BEFORE_BYTES` can warn,
//! so tiny files that change size all the time stay quiet.

use std::collections::HashMap;

pub const MIN_BEFORE_BYTES: u64 = 1024;
/// A file warns when its new size is below this share of the old one.
pub const SHRINK_PERCENT: u128 = 50;
pub const MAX_FILES: usize = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFact {
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    Vanished,
    Empty,
    /// The share of the old size that is left, in whole percent.
    Shrank {
        percent_left: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub name: String,
    pub warning: Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HealthError {
    #[error("more than {MAX_FILES} files")]
    TooMany,
    #[error("the file {0:?} is listed twice")]
    Duplicate(String),
}

fn index(list: &[FileFact]) -> Result<HashMap<&str, u64>, HealthError> {
    if list.len() > MAX_FILES {
        return Err(HealthError::TooMany);
    }
    let mut map = HashMap::new();
    for f in list {
        if map.insert(f.name.as_str(), f.bytes).is_some() {
            return Err(HealthError::Duplicate(f.name.clone()));
        }
    }
    Ok(map)
}

/// Findings are sorted by file name.
pub fn compare(before: &[FileFact], after: &[FileFact]) -> Result<Vec<Finding>, HealthError> {
    index(before)?;
    let after = index(after)?;
    let mut out = Vec::new();
    for b in before {
        if b.bytes < MIN_BEFORE_BYTES {
            continue;
        }
        let warning = match after.get(b.name.as_str()).copied() {
            None => Some(Warning::Vanished),
            Some(0) => Some(Warning::Empty),
            Some(a) if u128::from(a) * 100 < u128::from(b.bytes) * SHRINK_PERCENT => {
                Some(Warning::Shrank {
                    percent_left: (u128::from(a) * 100 / u128::from(b.bytes)) as u64,
                })
            }
            Some(_) => None,
        };
        if let Some(warning) = warning {
            out.push(Finding {
                name: b.name.clone(),
                warning,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, bytes: u64) -> FileFact {
        FileFact {
            name: name.into(),
            bytes,
        }
    }

    #[test]
    fn unchanged_or_bigger_is_quiet() {
        let b = [f("a", 5000), f("b", 2000)];
        let a = [f("a", 5000), f("b", 9000), f("c", 10)];
        assert_eq!(compare(&b, &a).unwrap(), vec![]);
    }

    #[test]
    fn a_missing_file_is_flagged() {
        let b = [f("a", 5000)];
        assert_eq!(
            compare(&b, &[]).unwrap(),
            vec![Finding {
                name: "a".into(),
                warning: Warning::Vanished
            }]
        );
    }

    #[test]
    fn an_empty_file_is_flagged_as_empty_not_shrunk() {
        let b = [f("a", 5000)];
        let a = [f("a", 0)];
        assert_eq!(compare(&b, &a).unwrap()[0].warning, Warning::Empty);
    }

    #[test]
    fn half_is_the_line() {
        let b = [f("a", 2000)];
        // exactly half: quiet
        assert_eq!(compare(&b, &[f("a", 1000)]).unwrap(), vec![]);
        // one byte under half: warns with the percent left rounded down
        let w = compare(&b, &[f("a", 999)]).unwrap();
        assert_eq!(w[0].warning, Warning::Shrank { percent_left: 49 });
        // a single byte left
        let w = compare(&b, &[f("a", 1)]).unwrap();
        assert_eq!(w[0].warning, Warning::Shrank { percent_left: 0 });
    }

    #[test]
    fn small_files_stay_quiet() {
        let b = [f("a", MIN_BEFORE_BYTES - 1)];
        assert_eq!(compare(&b, &[f("a", 0)]).unwrap(), vec![]);
        assert_eq!(compare(&b, &[]).unwrap(), vec![]);
        let b = [f("a", MIN_BEFORE_BYTES)];
        assert_eq!(compare(&b, &[f("a", 0)]).unwrap().len(), 1);
        assert_eq!(compare(&b, &[]).unwrap().len(), 1);
    }

    #[test]
    fn findings_are_sorted_by_name() {
        let b = [f("z", 5000), f("a", 5000), f("m", 5000)];
        let names: Vec<_> = compare(&b, &[])
            .unwrap()
            .into_iter()
            .map(|x| x.name)
            .collect();
        assert_eq!(names, ["a", "m", "z"]);
    }

    #[test]
    fn huge_sizes_do_not_overflow() {
        let b = [f("a", u64::MAX)];
        let w = compare(&b, &[f("a", u64::MAX / 4)]).unwrap();
        assert_eq!(w[0].warning, Warning::Shrank { percent_left: 24 });
        assert_eq!(compare(&b, &[f("a", u64::MAX)]).unwrap(), vec![]);
    }

    #[test]
    fn limits_and_duplicates() {
        let many: Vec<_> = (0..MAX_FILES).map(|i| f(&format!("f{i}"), 10)).collect();
        assert!(compare(&many, &many).is_ok());
        let mut more = many.clone();
        more.push(f("extra", 10));
        assert_eq!(compare(&more, &[]), Err(HealthError::TooMany));
        assert_eq!(compare(&[], &more), Err(HealthError::TooMany));
        let dup = [f("a", 1), f("a", 2)];
        assert_eq!(
            compare(&dup, &[]),
            Err(HealthError::Duplicate("a".to_string()))
        );
        assert_eq!(
            compare(&[], &dup),
            Err(HealthError::Duplicate("a".to_string()))
        );
    }

    #[test]
    fn names_match_exactly() {
        let b = [f("Save.dat", 5000)];
        let a = [f("save.dat", 5000)];
        assert_eq!(compare(&b, &a).unwrap()[0].warning, Warning::Vanished);
    }

    #[test]
    fn the_numbers_are_the_ones_on_the_card() {
        assert_eq!(
            (MIN_BEFORE_BYTES, SHRINK_PERCENT, MAX_FILES),
            (1024, 50, 100_000)
        );
    }
}
