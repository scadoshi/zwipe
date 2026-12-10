//! Oracle tag catalog entry served to clients.
//!
//! Scryfall's community-maintained Oracle Tags (the Tagger project) are ingested
//! into the `oracle_tags` catalog table. This type is
//! the read-side projection the server serves and the client consumes to build the
//! otag filter picker: the slug players filter on plus the human label, definition,
//! and parent slugs for grouping. It is deliberately lighter than the ingest record
//! (no ids, taggings, or aliases), only what a picker needs.

use serde::{Deserialize, Serialize};

use crate::text;

/// One entry in the oracle tag catalog.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OracleTag {
    /// The tag identifier cards are correlated on and filters key on, e.g. `spot-removal`.
    pub slug: String,
    /// Human-readable name, e.g. `Spot Removal`.
    pub label: String,
    /// Plain-language definition of the tag; absent for some tags.
    pub description: Option<String>,
    /// Slugs of this tag's parents in the tag hierarchy (for grouping/curation).
    pub parent_slugs: Vec<String>,
    /// Whether pickers surface this tag before the user searches.
    ///
    /// Stamped by the server from [`CURATED_ORACLE_TAGS`], so retuning the
    /// default grid is a deploy rather than a store train. `#[serde(default)]`
    /// so a client built after this still decodes a response from a server
    /// that predates it, which matters if a deploy is rolled back.
    #[serde(default)]
    pub curated: bool,
}

/// Curated default oracle tags surfaced up front in any otag picker (card filter
/// and deck selection): the 24 original mechanical categories mapped to their
/// best-populated real slug, plus hand-picked functional fills. The full catalog
/// (~4,600) stays reachable via search; a picker renders only the entries its
/// fetched catalog still serves.
pub const CURATED_ORACLE_TAGS: &[&str] = &[
    // the original mechanical categories -> best-populated slug
    "spot-removal",
    "evasion",
    "draw-engine",
    "repeatable-creature-tokens",
    "burn-any",
    "sacrifice-outlet-creature",
    "lifegain",
    "sweeper",
    "protects-creature",
    "combat-trick",
    "ramp",
    "tutor-to-hand",
    "reanimate-creature",
    "anthem",
    "untapper-creature",
    "drain-life",
    "copy-creature",
    "mill-self",
    "hate-graveyard",
    "gives-pp-counters",
    "counterspell",
    // functional fills
    "multi-removal",
    "removal-exile",
    "removal-bounce",
    "cantrip",
    "scry",
    "discard",
    "discard-outlet",
    "opponent-loses-life",
    "mana-sink",
    "pinger",
    "gives-haste",
    "tapper-creature",
    "death-trigger",
    "modal",
    "utility-land",
    "creaturefall",
    "martyr",
    "land-ramp",
    "gives-flying",
    "gives-trample",
    "mana-dork",
    "castable-from-exile",
    "free-cast-another",
    "castable-from-graveyard",
    "damage-prevention",
    "regrowth-creature",
    "mill-opponent",
];

/// Structural / trivia oracle-tag slugs that are noise on a player-facing card
/// display: card-name quirks, vanilla flavor, raw ability templating, mana-value
/// and border/errata metadata. The full tag set still powers filtering and
/// serving; this only trims what we *show* on a card. Conservative by design -
/// better to leak a marginal tag than hide a functional one.
///
/// Public so the server's grouping pass can bind the explicit list into the
/// "other tags" filter SQL (which mirrors [`is_noise_oracle_tag`]'s patterns).
pub const NOISE_ORACLE_TAG_SLUGS: &[&str] = &[
    "activated-ability",
    "triggered-ability",
    "intervening-if-clause",
    "delayed-trigger",
    "reflexive-trigger",
    "cast-trigger-you",
    "cast-on-resolution",
    "unique-type-line",
    "cheaper-than-mv",
    "more-expensive-than-mv",
    "mana-value-matters",
    "unique-mana-cost",
    "potentially-black-border",
    "type-errata",
    "fun-ruling",
    "digital-only-mechanics",
    "noncreature-typal",
    "symmetrical",
    "drawback",
    "single-target-instant-sorcery",
    "group-slug",
    "self-replacement-effect",
    "namesake-spell",
];

/// True if `slug` is structural/trivia noise that should be hidden from
/// player-facing tag displays. See [`NOISE_ORACLE_TAG_SLUGS`]; also filters the
/// card-name (`*-name`) and vanilla (`*-vanilla`) trivia families and
/// `alliteration` / `type-addition-*` by pattern.
#[must_use]
pub fn is_noise_oracle_tag(slug: &str) -> bool {
    slug.ends_with("-vanilla")
        || slug.ends_with("-name")
        || slug == "alliteration"
        || slug.starts_with("type-addition-")
        || NOISE_ORACLE_TAG_SLUGS.contains(&slug)
}

/// Slug fragments a tag's display name spells its own way: initialisms,
/// counter shorthand and proper nouns. A fragment may span hyphens, and the
/// longest fragment that fits wins.
const NAME_EXCEPTIONS: &[(&str, &str)] = &[
    ("etb", "ETB"),
    ("ltb", "LTB"),
    ("x", "X"),
    ("y", "Y"),
    ("mv", "MV"),
    ("pp", "+1/+1"),
    ("mm", "-1/-1"),
    ("pt", "P/T"),
    ("p-t", "P/T"),
    ("dfc", "DFC"),
    ("mdfc", "MDFC"),
    ("cda", "CDA"),
    ("cr", "CR"),
    ("ip", "IP"),
    ("dnd", "D&D"),
    ("40k", "40K"),
    ("english", "English"),
    ("dominaria", "Dominaria"),
    ("marvel", "Marvel"),
    ("eldrazi", "Eldrazi"),
    ("phyrexian", "Phyrexian"),
    ("phyrexians", "Phyrexians"),
    ("urza", "Urza"),
    ("ajani", "Ajani"),
    ("bolas", "Bolas"),
    ("chandra", "Chandra"),
    ("elspeth", "Elspeth"),
    ("garruk", "Garruk"),
    ("gideon", "Gideon"),
    ("jace", "Jace"),
    ("liliana", "Liliana"),
    ("nissa", "Nissa"),
    ("teferi", "Teferi"),
    ("tezzeret", "Tezzeret"),
    ("ugin", "Ugin"),
    ("vraska", "Vraska"),
];

/// The display name of the tag with this slug: hyphens read as spaces and
/// the first letter capitalized, `repeatable-creature-tokens` showing as
/// `Repeatable creature tokens`.
///
/// Fragments in [`NAME_EXCEPTIONS`] keep their own spelling (`etb` is
/// `ETB`, `pp` is `+1/+1`). Scryfall writes an apostrophe as a hyphen, so a
/// lone `s` joins the word before it as `'s`, and a lone `t` after a word
/// ending in `n` joins it as `'t` (`x-doesn-t-matter` shows as
/// `X doesn't matter`). The slug stays the tag's identity everywhere else.
#[must_use]
pub fn display_name(slug: &str) -> String {
    let lower = slug.to_lowercase();
    let tokens: Vec<&str> = lower.split('-').filter(|t| !t.is_empty()).collect();
    let mut words: Vec<String> = Vec::new();
    let mut rest: &[&str] = &tokens;
    while let Some((&first, tail)) = rest.split_first() {
        if let Some((len, shown)) = exception_at(rest) {
            words.push(shown.to_owned());
            rest = rest.get(len..).unwrap_or_default();
            continue;
        }
        match (first, words.last_mut()) {
            ("s", Some(before)) => before.push_str("'s"),
            ("t", Some(before)) if before.ends_with('n') => before.push_str("'t"),
            _ => words.push(first.to_owned()),
        }
        rest = tail;
    }
    text::into_sentence_case(words.join(" "))
}

/// The longest [`NAME_EXCEPTIONS`] fragment that `tokens` starts with, as
/// how many tokens it spans and how it shows.
fn exception_at(tokens: &[&str]) -> Option<(usize, &'static str)> {
    NAME_EXCEPTIONS
        .iter()
        .filter_map(|&(fragment, shown)| {
            let len = fragment.split('-').count();
            let window = tokens.get(..len)?;
            window
                .iter()
                .copied()
                .eq(fragment.split('-'))
                .then_some((len, shown))
        })
        .max_by_key(|&(len, _)| len)
}

/// How closely a search matches a tag by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameMatch {
    /// The search is the whole slug or the whole display name.
    Exact,
    /// The search is part of the slug or the display name.
    Partial,
}

/// Text as a tag search compares it: lowercased, hyphens read as spaces,
/// runs of spaces as one and the ends trimmed.
fn fold(text: &str) -> String {
    text.to_lowercase()
        .replace('-', " ")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

/// How `query` matches the tag with this slug, by its slug or its display
/// name ([`display_name`]), ignoring case and reading hyphens and spaces as
/// the same: `spot removal`, `spot-removal` and `Spot Removal` all match
/// `spot-removal` exactly. A blank query matches nothing.
#[must_use]
pub fn name_match(slug: &str, query: &str) -> Option<NameMatch> {
    folded_name_match(&[slug, &display_name(slug)], &fold(query))
}

/// How the folded `query` matches any of `names`, folded in turn.
fn folded_name_match(names: &[&str], query: &str) -> Option<NameMatch> {
    if query.is_empty() {
        return None;
    }
    let names: Vec<String> = names.iter().map(|name| fold(name)).collect();
    if names.iter().any(|name| name == query) {
        Some(NameMatch::Exact)
    } else if names.iter().any(|name| name.contains(query)) {
        Some(NameMatch::Partial)
    } else {
        None
    }
}

/// Ranked, case-insensitive search over the tag catalog, shared by every
/// otag search surface (deck selector, card filter, dictionary): exact
/// matches on the slug, display name or label first, then partial matches
/// on them, then description-only matches, each tier alphabetical by display
/// name. Names match as [`name_match`] does, hyphens and spaces alike. A
/// blank query returns nothing; pickers show their curated/browse views
/// instead. Callers apply their own result cap.
#[must_use]
pub fn search_oracle_tags(tags: &[OracleTag], query: &str) -> Vec<OracleTag> {
    let folded = fold(query);
    if folded.is_empty() {
        return Vec::new();
    }
    let q = query.trim().to_lowercase();
    let mut ranked: Vec<(u8, String, OracleTag)> = tags
        .iter()
        .filter_map(|t| {
            let name = display_name(&t.slug);
            let rank = match folded_name_match(&[&t.slug, &name, &t.label], &folded) {
                Some(NameMatch::Exact) => 0,
                Some(NameMatch::Partial) => 1,
                None if t
                    .description
                    .as_deref()
                    .is_some_and(|d| d.to_lowercase().contains(&q)) =>
                {
                    2
                }
                None => return None,
            };
            Some((rank, name, t.clone()))
        })
        .collect();
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.slug.cmp(&b.2.slug))
    });
    ranked.into_iter().map(|(_, _, t)| t).collect()
}

/// Sorts `tags` by display name, then by slug for names that tie.
pub fn sort_by_display_name(tags: &mut [OracleTag]) {
    tags.sort_by_cached_key(|t| (display_name(&t.slug), t.slug.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(slug: &str, label: &str, description: Option<&str>) -> OracleTag {
        OracleTag {
            slug: slug.to_string(),
            label: label.to_string(),
            description: description.map(str::to_string),
            parent_slugs: Vec::new(),
            curated: false,
        }
    }

    /// A response from a server that predates `curated` still decodes. Only
    /// reachable if a deploy is rolled back under a newer client, which is
    /// exactly when a decode error would be worst.
    #[test]
    fn a_tag_without_curated_decodes_as_not_curated() {
        let json = r#"{"slug":"ramp","label":"Ramp","description":null,"parent_slugs":[]}"#;
        let tag: OracleTag = serde_json::from_str(json).unwrap();
        assert_eq!(tag.slug, "ramp");
        assert!(!tag.curated);
    }

    /// The field is additive: a shipped client ignoring it still reads every
    /// other field, which is what keeps 1.10.1 and earlier working.
    #[test]
    fn curated_rides_alongside_the_existing_fields() {
        let tag = OracleTag {
            slug: "ramp".into(),
            label: "Ramp".into(),
            description: None,
            parent_slugs: vec!["mana".into()],
            curated: true,
        };
        let json = serde_json::to_string(&tag).unwrap();
        assert!(json.contains(r#""curated":true"#));
        assert!(json.contains(r#""slug":"ramp""#));
        assert!(json.contains(r#""parent_slugs":["mana"]"#));
    }

    #[test]
    fn search_ranks_exact_then_substring_then_description() {
        let tags = vec![
            tag(
                "board-wipe",
                "Board Wipe",
                Some("Mass removal of permanents."),
            ),
            tag("removal", "Removal", Some("Gets rid of a permanent.")),
            tag(
                "spot-removal",
                "Spot Removal",
                Some("Removes a single target."),
            ),
            tag(
                "counterspell",
                "Counterspell",
                Some("A form of removal on the stack."),
            ),
        ];
        let results = search_oracle_tags(&tags, "removal");
        let slugs: Vec<&str> = results.iter().map(|t| t.slug.as_str()).collect();
        // Exact first, substring matches alphabetical next, description-only last.
        assert_eq!(
            slugs,
            vec!["removal", "spot-removal", "board-wipe", "counterspell"]
        );
    }

    #[test]
    fn search_is_case_insensitive_and_trims() {
        let tags = vec![tag("lifegain", "Lifegain", None)];
        let results = search_oracle_tags(&tags, "  LifeGain ");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].slug, "lifegain");
    }

    #[test]
    fn search_matches_label_exactly() {
        let tags = vec![
            tag("mana-dork", "Mana Dork", None),
            tag("mana-dorks-matter", "Mana Dorks Matter", None),
        ];
        let results = search_oracle_tags(&tags, "mana dork");
        assert_eq!(results[0].slug, "mana-dork");
    }

    #[test]
    fn search_blank_query_returns_nothing() {
        let tags = vec![tag("ramp", "Ramp", None)];
        assert_eq!(search_oracle_tags(&tags, ""), Vec::<OracleTag>::new());
        assert_eq!(search_oracle_tags(&tags, "   "), Vec::<OracleTag>::new());
    }

    #[test]
    fn search_skips_nonmatches() {
        let tags = vec![tag("ramp", "Ramp", Some("Accelerates your mana."))];
        assert_eq!(
            search_oracle_tags(&tags, "graveyard"),
            Vec::<OracleTag>::new()
        );
    }

    #[test]
    fn a_display_name_reads_the_slug_as_words() {
        for (slug, want) in [
            ("repeatable-creature-tokens", "Repeatable creature tokens"),
            ("ramp", "Ramp"),
            ("spot-removal", "Spot removal"),
            ("Draw-Engine", "Draw engine"),
            ("cast-trigger-2", "Cast trigger 2"),
            ("roll-d20", "Roll d20"),
            ("", ""),
        ] {
            assert_eq!(display_name(slug), want, "slug {slug:?}");
        }
    }

    #[test]
    fn a_display_name_keeps_the_exceptions_spelling() {
        for (slug, want) in [
            ("etb-untapper", "ETB untapper"),
            ("prevent-etb", "Prevent ETB"),
            ("high-x-matters", "High X matters"),
            ("cheaper-than-mv", "Cheaper than MV"),
            ("gives-pp-counters", "Gives +1/+1 counters"),
            ("pp-counters-matter", "+1/+1 counters matter"),
            ("gains-mm-counters", "Gains -1/-1 counters"),
            ("unique-p-t", "Unique P/T"),
            ("hate-high-pt", "Hate high P/T"),
            ("synergy-dfc", "Synergy DFC"),
            ("dnd-character", "D&D character"),
            ("40k-model", "40K model"),
            ("synergy-pw-chandra", "Synergy pw Chandra"),
            ("type-addition-phyrexian", "Type addition Phyrexian"),
        ] {
            assert_eq!(display_name(slug), want, "slug {slug:?}");
        }
    }

    #[test]
    fn a_display_name_restores_apostrophes() {
        assert_eq!(display_name("x-doesn-t-matter"), "X doesn't matter");
        assert_eq!(display_name("liliana-s-pact-demon"), "Liliana's pact demon");
        assert_eq!(
            display_name("that-s-how-the-game-works"),
            "That's how the game works"
        );
        assert_eq!(display_name("allied-t-ability"), "Allied t ability");
    }

    #[test]
    fn a_name_matches_by_slug_or_display_name_either_spelling() {
        for query in [
            "spot removal",
            "spot-removal",
            "Spot Removal",
            "  SPOT   removal ",
        ] {
            assert_eq!(
                name_match("spot-removal", query),
                Some(NameMatch::Exact),
                "query {query:?}"
            );
        }
        assert_eq!(
            name_match("spot-removal", "t-rem"),
            Some(NameMatch::Partial)
        );
        assert_eq!(
            name_match("gives-pp-counters", "+1/+1 counters"),
            Some(NameMatch::Partial)
        );
        assert_eq!(
            name_match("gives-pp-counters", "pp counters"),
            Some(NameMatch::Partial)
        );
        assert_eq!(name_match("spot-removal", "ramp"), None);
        assert_eq!(name_match("spot-removal", " - "), None);
        assert_eq!(name_match("spot-removal", ""), None);
    }

    #[test]
    fn search_matches_hyphens_and_spaces_alike() {
        let tags = vec![
            tag("spot-removal", "Spot Removal", None),
            tag("removal-exile", "Removal Exile", None),
        ];
        for query in ["spot removal", "spot-removal", "Spot Removal"] {
            let results = search_oracle_tags(&tags, query);
            assert_eq!(
                results.first().map(|t| t.slug.as_str()),
                Some("spot-removal"),
                "query {query:?}"
            );
        }
        let results = search_oracle_tags(&tags, "removal exile");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn sorting_follows_the_display_name() {
        let mut tags = vec![
            tag("ramp", "Ramp", None),
            tag("pp-counters-matter", "", None),
            tag("anthem", "Anthem", None),
        ];
        sort_by_display_name(&mut tags);
        let slugs: Vec<&str> = tags.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs, ["pp-counters-matter", "anthem", "ramp"]);
    }

    #[test]
    fn noise_is_filtered() {
        for s in [
            "alliteration",
            "french-vanilla",
            "virtual-vanilla",
            "punny-name",
            "single-english-word-name",
            "activated-ability",
            "triggered-ability",
            "type-addition-human",
            "cheaper-than-mv",
        ] {
            assert!(is_noise_oracle_tag(s), "{s} should be noise");
        }
    }

    #[test]
    fn functional_tags_are_kept() {
        for s in [
            "spot-removal",
            "ramp",
            "lifegain",
            "draw-engine",
            "reanimate-creature",
            "mana-dork",
        ] {
            assert!(!is_noise_oracle_tag(s), "{s} should be kept");
        }
    }
}
