//! Turning hits into a pass or a failure report.

use std::collections::BTreeSet;
use std::fmt;

use crate::hit::Hit;

/// A rule broken somewhere in the repo: the rule, then what to fix.
#[derive(Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Violation(String);

/// A test that returns `Err` prints the error's `Debug`, so it shows the
/// report as written rather than as an escaped string.
impl fmt::Debug for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The report: the rule, then one `path:line: found` line per hit.
fn report(rule: &str, hits: &[Hit]) -> Violation {
    let lines: Vec<String> = hits
        .iter()
        .map(|hit| format!("{}:{}: {}", hit.path, hit.line, hit.found))
        .collect();
    listing(rule, &lines)
}

/// The rule, then one indented line per offender.
fn listing(rule: &str, offenders: &[String]) -> Violation {
    let mut text = rule.to_string();
    for offender in offenders {
        text.push_str("\n  ");
        text.push_str(offender);
    }
    Violation(text)
}

/// Passes when there are no offenders: findings that aren't source lines,
/// such as manifest entries or file names.
///
/// # Errors
///
/// A [`Violation`] listing every offender.
pub fn none(rule: &str, offenders: &[String]) -> Result<(), Violation> {
    if offenders.is_empty() {
        Ok(())
    } else {
        Err(listing(rule, offenders))
    }
}

/// Passes when there are no hits.
///
/// # Errors
///
/// A [`Violation`] listing every hit, sorted.
pub fn clean(rule: &str, mut hits: Vec<Hit>) -> Result<(), Violation> {
    hits.sort();
    if hits.is_empty() {
        Ok(())
    } else {
        Err(report(rule, &hits))
    }
}

/// Passes when every hit is in a file listed in `known` and every listed file
/// still has a hit, so the list only shrinks.
///
/// # Errors
///
/// A [`Violation`] listing hits in unlisted files, or else the listed files
/// that no longer break the rule.
pub fn known(rule: &str, mut hits: Vec<Hit>, known: &[&str]) -> Result<(), Violation> {
    hits.sort();
    let new: Vec<Hit> = hits
        .iter()
        .filter(|hit| !known.contains(&hit.path.as_str()))
        .cloned()
        .collect();
    clean(rule, new)?;
    let offending: BTreeSet<&str> = hits.iter().map(|hit| hit.path.as_str()).collect();
    let fixed: Vec<&str> = known
        .iter()
        .copied()
        .filter(|path| !offending.contains(path))
        .collect();
    if fixed.is_empty() {
        Ok(())
    } else {
        Err(Violation(format!(
            "these files no longer break the rule; delete them from KNOWN: {fixed:?}\nRule: {rule}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(path: &str, line: usize) -> Hit {
        Hit {
            path: path.to_string(),
            line,
            found: "x".to_string(),
        }
    }

    #[test]
    fn clean_passes_on_no_hits() {
        assert_eq!(clean("rule", Vec::new()), Ok(()));
    }

    #[test]
    fn clean_reports_every_hit_sorted() {
        let Err(violation) = clean("rule", vec![hit("b.rs", 1), hit("a.rs", 9), hit("a.rs", 2)])
        else {
            panic!("hits fail");
        };
        assert_eq!(
            violation.to_string(),
            "rule\n  a.rs:2: x\n  a.rs:9: x\n  b.rs:1: x"
        );
        assert_eq!(format!("{violation:?}"), violation.to_string());
    }

    #[test]
    fn none_lists_each_offender() {
        assert_eq!(none("rule", &[]), Ok(()));
        let Err(violation) = none("rule", &["a".to_string(), "b".to_string()]) else {
            panic!("offenders fail");
        };
        assert_eq!(violation.to_string(), "rule\n  a\n  b");
    }

    #[test]
    fn known_passes_when_hits_and_list_agree() {
        assert_eq!(
            known("rule", vec![hit("a.rs", 1), hit("a.rs", 2)], &["a.rs"]),
            Ok(())
        );
    }

    #[test]
    fn known_fails_on_a_hit_outside_the_list() {
        let result = known("rule", vec![hit("a.rs", 1), hit("b.rs", 3)], &["a.rs"]);
        let Err(violation) = result else {
            panic!("an unlisted file fails");
        };
        assert_eq!(violation.to_string(), "rule\n  b.rs:3: x");
    }

    #[test]
    fn known_fails_on_a_listed_file_that_stopped_offending() {
        let result = known("rule", vec![hit("a.rs", 1)], &["a.rs", "fixed.rs"]);
        let Err(violation) = result else {
            panic!("a stale entry fails");
        };
        assert!(
            violation.to_string().contains("[\"fixed.rs\"]"),
            "{violation}"
        );
    }
}
