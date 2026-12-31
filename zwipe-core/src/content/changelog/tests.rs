use std::collections::HashSet;
use std::fs;
use std::path::Path;

use super::*;

fn every_release() -> impl Iterator<Item = &'static Release> {
    UPCOMING.iter().chain(RELEASES)
}

fn every_entry() -> impl Iterator<Item = (Version, &'static str)> {
    every_release().flat_map(|release| {
        release
            .entries
            .iter()
            .map(move |entry| (release.version, *entry))
    })
}

/// An entry is a phrase, not a sentence: no period, no exclamation, no
/// trailing ellipsis.
#[test]
fn no_entry_ends_with_a_period() {
    let offenders: Vec<_> = every_entry()
        .filter(|(_, entry)| entry.ends_with(['.', '!', '\u{2026}']))
        .collect();
    assert!(offenders.is_empty(), "{offenders:#?}");
}

/// Examples belong in the guides. An entry says what changed and stops.
#[test]
fn no_entry_gives_an_example() {
    // Shipped entries are history and stay as written.
    const SHIPPED: &[&str] = &[
        "A deck's total price follows a commander's printing change at once, including to a printing with no price, on the web and in the app",
        "Card names show while you swipe, including alternate art and non-English printings",
    ];
    let offenders: Vec<_> = every_entry()
        .filter(|(_, entry)| !SHIPPED.contains(entry))
        .filter(|(_, entry)| {
            entry.contains(" like ")
                || entry.contains("e.g.")
                || entry.contains("for example")
                || entry.contains("such as")
                || entry.contains("i.e.")
                || entry.contains(" including ")
        })
        .collect();
    assert!(offenders.is_empty(), "{offenders:#?}");
}

/// An entry is one phrase: no second sentence after a period.
#[test]
fn no_entry_has_a_second_sentence() {
    let offenders: Vec<_> = every_entry()
        .filter(|(_, entry)| {
            entry
                .match_indices(". ")
                .any(|(at, _)| entry[at + 2..].starts_with(|c: char| c.is_uppercase()))
        })
        .collect();
    assert!(offenders.is_empty(), "{offenders:#?}");
}

/// Every shipped release has a real date and nothing upcoming has one.
#[test]
fn only_shipped_releases_have_dates() {
    let undated: Vec<_> = RELEASES
        .iter()
        .filter(|release| release.date.is_none())
        .map(|release| release.version)
        .collect();
    assert!(undated.is_empty(), "{undated:#?}");
    assert!(UPCOMING.iter().all(|release| release.date.is_none()));
}

/// RELEASES is newest first; two releases may share a day.
#[test]
fn releases_are_newest_first_by_date() {
    let out_of_order: Vec<_> = RELEASES
        .windows(2)
        .filter_map(|pair| match pair {
            [newer, older] if newer.date < older.date => Some((newer.version, older.version)),
            _ => None,
        })
        .collect();
    assert!(out_of_order.is_empty(), "{out_of_order:#?}");
}

/// RELEASES is strictly newest first by version.
#[test]
fn releases_are_newest_first_by_version() {
    let out_of_order: Vec<_> = RELEASES
        .windows(2)
        .filter_map(|pair| match pair {
            [newer, older] if newer.version <= older.version => {
                Some((newer.version, older.version))
            }
            _ => None,
        })
        .collect();
    assert!(out_of_order.is_empty(), "{out_of_order:#?}");
}

/// Every upcoming version is newer than the latest shipped one.
#[test]
fn upcoming_is_newer_than_the_latest_release() {
    let latest = RELEASES.first().map(|release| release.version);
    let stale: Vec<_> = UPCOMING
        .iter()
        .map(|release| release.version)
        .filter(|version| Some(*version) <= latest)
        .collect();
    assert!(stale.is_empty(), "{stale:#?}");
}

/// The workspace version is the latest release or an upcoming one, so a
/// cut that misses the `Cargo.toml` bump or the changelog move fails.
#[test]
fn workspace_version_is_latest_or_upcoming() {
    let workspace: Version = env!("CARGO_PKG_VERSION")
        .parse()
        .expect("the workspace version parses");
    let known: Vec<_> = UPCOMING
        .iter()
        .chain(RELEASES.first())
        .map(|release| release.version)
        .collect();
    assert!(known.contains(&workspace), "{workspace} not in {known:?}");
}

/// An upcoming version holds ten entries at most, so it can be read at a
/// glance. More go in another patch.
#[test]
fn no_upcoming_version_is_long() {
    let long: Vec<_> = UPCOMING
        .iter()
        .filter(|release| release.entries.len() > 10)
        .map(|release| (release.version, release.entries.len()))
        .collect();
    assert!(long.is_empty(), "over ten entries: {long:#?}");
}

/// An upcoming entry fits on one line of the changelog page, whose column holds about 105
/// characters. Leave the lesser half of a change out rather than joining it on.
#[test]
fn every_upcoming_entry_fits_on_one_line() {
    const LONGEST: usize = 90;
    let long: Vec<_> = UPCOMING
        .iter()
        .flat_map(|release| release.entries)
        .filter(|entry| entry.chars().count() > LONGEST)
        .collect();
    assert!(long.is_empty(), "over {LONGEST} characters: {long:#?}");
}

/// No version appears twice across upcoming and shipped releases.
#[test]
fn all_versions_are_distinct() {
    let mut seen = HashSet::new();
    let mut repeats: Vec<_> = every_release()
        .map(|release| release.version)
        .filter(|version| !seen.insert(*version))
        .collect();
    repeats.sort_unstable();
    assert!(repeats.is_empty(), "{repeats:#?}");
}

/// An entry has words and no em dash.
#[test]
fn no_entry_is_empty_or_uses_an_em_dash() {
    let offenders: Vec<_> = every_entry()
        .filter(|(_, entry)| entry.trim().is_empty() || entry.contains('\u{2014}'))
        .collect();
    assert!(offenders.is_empty(), "{offenders:#?}");
}

#[test]
fn the_mobile_store_version_names_a_shipped_release() {
    assert!(
        RELEASES.iter().any(|r| r.version == MOBILE_STORE_VERSION),
        "{MOBILE_STORE_VERSION} is in RELEASES"
    );
}

/// The floor never passes what both stores offer, or every phone would be
/// told to update to a build it can't get.
#[test]
fn the_client_floor_is_a_store_version_or_older() {
    use crate::version::MIN_CLIENT_VERSION;
    assert!(
        MIN_CLIENT_VERSION <= MOBILE_STORE_VERSION,
        "MIN_CLIENT_VERSION {MIN_CLIENT_VERSION} passes MOBILE_STORE_VERSION {MOBILE_STORE_VERSION}"
    );
}

/// Every release const in `releases/` is listed in RELEASES, so a release
/// added to a file but not to the list fails the build.
#[test]
fn every_release_const_is_listed() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/content/changelog/releases");
    let mut consts = Vec::new();
    for file in fs::read_dir(&dir).expect("the releases folder reads") {
        let path = file.expect("a releases entry reads").path();
        if path.file_name().is_some_and(|name| name == "mod.rs") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("a release file reads");
        consts.extend(
            text.lines()
                .filter_map(|line| line.strip_prefix("pub(crate) const V"))
                .filter_map(|rest| rest.split_once(':'))
                .map(|(name, _)| name.replace('_', ".")),
        );
    }
    let listed: Vec<String> = RELEASES
        .iter()
        .map(|release| release.version.to_string())
        .collect();
    let missing: Vec<_> = consts
        .iter()
        .filter(|version| !listed.contains(version))
        .collect();
    assert!(missing.is_empty(), "not in RELEASES: {missing:#?}");
    assert_eq!(
        consts.len(),
        listed.len(),
        "{} consts in {dir:?}",
        consts.len()
    );
}
