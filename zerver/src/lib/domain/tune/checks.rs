//! Keeps the cuts of a model's answer that hold up against the deck, and notes why each other
//! one was dropped or flagged. A proposal's cuts go through a [`Screen`], and each one left is
//! shown only when its own check's [`verdict`] is a pass.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use zwipe_core::domain::card::scryfall_data::is_basic_land_type_line;
use zwipe_core::domain::deck::{TargetKind, TargetRole};
use zwipe_core::http::contracts::tune::TuneChart;

use crate::domain::tune::brief::{Brief, BriefCard, Read, TargetSource};
use crate::domain::tune::factcheck::{self, DeckFacts};
use crate::domain::tune::groups::{self, Group};
use crate::domain::tune::models::{CheckedAnswer, CheckedCut};
use crate::domain::tune::notes::{self, Facts};
use crate::domain::tune::prompt::{
    self, MAX_CANDIDATES, MAX_CHARTS, MAX_DEFAULT_TARGET_CUTS, MIN_REASON_CHARS, VERDICT_PASS,
};
use crate::domain::tune::text;
use crate::domain::tune::text::Pattern;

/// The numbers a reason may spell out as words, by their value.
const NUMBER_WORDS: [&str; 13] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve",
];

/// A number as it is written: digits, with or without a decimal part.
static NUMBER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").ok());

/// A proposal's answer as it arrives. Every field is optional, so a malformed cut is
/// dropped by the checks instead of failing the run.
#[derive(Debug, Default, Deserialize)]
struct RawAnswer {
    #[serde(default)]
    plan: Option<String>,
    #[serde(default)]
    cuts: Vec<RawCut>,
}

/// One cut as a proposal gives it.
#[derive(Debug, Default, Deserialize)]
struct RawCut {
    #[serde(default)]
    card: Option<i64>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    metrics: Vec<Value>,
    #[serde(default)]
    rests_on_default_target: Option<bool>,
    #[serde(default)]
    card_text: Option<String>,
}

/// Cards no run offers as a cut, lowercased. Where a commander's play data ranks the deck its
/// keep score already protects them; this covers a deck read whole.
const NEVER_CUT: [&str; 2] = ["sol ring", "command tower"];

/// A reason that argues for keeping its own card, apart from "keep it", which [`says_keep`]
/// reads with what stands around it.
static SAYS_KEEP: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)\bkeep this\b|\bwould (?:normally |usually )?keep\b|\bweak cut\b|\bnot a weak card\b|\b(?:only cut it|cut it only) if\b|\bis (?:excellent|one of the strongest)\b|\bstrong card[- ]advantage spell, so\b",
    )
});

/// "Keep it", wherever a reason says it.
static KEEP_IT: Pattern = LazyLock::new(|| text::compile(r"(?i)\bkeep it\b"));

/// What "keep it" goes on to when it is about a permanent staying in play, not the card
/// staying in the deck.
const KEEPS_IN_PLAY: [&str; 4] = [" around", " on the", " alive", " out"];

/// Fewest characters, once [`quotable`], a copied clause needs to prove anything.
const MIN_QUOTE_CHARS: usize = 6;

/// An ability's number as a brief writes it before the ability.
static ABILITY_NUMBER: Pattern = LazyLock::new(|| text::compile(r"\(\d+\)\s*"));

/// Whether `reason` says to keep the card it is given for.
fn says_keep(reason: &str) -> bool {
    let keep_it = KEEP_IT.as_ref().is_some_and(|keep_it| {
        keep_it.find_iter(reason).any(|found| {
            let before = reason.get(..found.start()).unwrap_or_default();
            let after = reason.get(found.end()..).unwrap_or_default().to_lowercase();
            !before.to_lowercase().ends_with("to ")
                && !KEEPS_IN_PLAY.iter().any(|next| after.starts_with(next))
        })
    });
    keep_it || text::found(&SAYS_KEEP, reason)
}

/// `words` as a copied clause is compared: curly quotes and long dashes made plain, ability
/// numbers, full stops and double quotes dropped, runs of space made one, lowercased.
fn quotable(words: &str) -> String {
    let plain: String = words
        .chars()
        .map(|character| match character {
            '’' => '\'',
            '“' | '”' => '"',
            '−' | '—' | '–' => '-',
            other => other,
        })
        .collect();
    let plain = ABILITY_NUMBER.as_ref().map_or_else(
        || plain.clone(),
        |number| number.replace_all(&plain, "").into_owned(),
    );
    plain
        .replace(['.', '"'], "")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .to_lowercase()
}

/// Whether `quote` is a clause of `card`'s rules text of [`MIN_QUOTE_CHARS`] characters or
/// more. A card with no text has nothing to quote, so any quote stands.
pub(crate) fn is_quoted(card: &BriefCard, quote: &str) -> bool {
    let text = quotable(&card.text);
    let quote = quotable(quote);
    text.is_empty() || (quote.chars().count() >= MIN_QUOTE_CHARS && text.contains(&quote))
}

/// A reason whose point is a count against a target.
static LEANS_ON_TARGET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\btargets?\b|\bthan (?:it|you|the deck|this deck) needs?\b|\bdefault\b|\bover (?:its|your|the) (?:ramp|removal|draw|wipe)",
    )
    .ok()
});

/// A cut that holds up against the deck and waits on its verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The cut as a player would see it.
    pub cut: CheckedCut,
    /// Whether its main point is a count against a target the player never set.
    pub rests_on_default: bool,
}

/// What [`Screen::check`] made of one answer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Screened {
    /// The deck's plan as the model read it.
    pub plan: String,
    /// The cuts that hold up, in the model's order.
    pub candidates: Vec<Candidate>,
    /// What was dropped or flagged, and why.
    pub notes: Vec<String>,
    /// The cards a cap dropped, by name. They are settled: a later answer doesn't get to name
    /// them again.
    pub capped: Vec<String>,
}

impl From<Screened> for CheckedAnswer {
    fn from(screened: Screened) -> Self {
        Self {
            plan: screened.plan,
            cuts: screened
                .candidates
                .into_iter()
                .map(|candidate| candidate.cut)
                .collect(),
            adds: Vec::new(),
            notes: screened.notes,
            read: None,
            failure: None,
        }
    }
}

/// The checks for one deck, with what they need worked out once.
#[derive(Debug, Clone)]
pub struct Screen<'brief> {
    brief: &'brief Brief,
    shown: BTreeSet<String>,
    groups: Vec<Group>,
    /// What the code check of a reason needs of the deck.
    deck: DeckFacts,
    /// What the proposal read on each card, for the code check of a reason.
    facts: Facts,
    /// The only cards a cut may name, for a proposal that was asked about a shortlist.
    candidates: Option<Vec<String>>,
    /// The names in the reasons seen so far that are real cards.
    known: BTreeSet<String>,
}

/// The cuts in a proposal's `answer` that hold up against the deck in `brief`, in the
/// model's order.
///
/// A card is found by its name alone, in any case; a card number that disagrees is noted and
/// ignored. A cut is dropped when it names a card no run cuts or its reason says to keep the
/// card, when its card isn't in the deck (the commander isn't), when the clause it copied isn't
/// on the card, when the brief contradicts a claim of its reason, when the
/// card was already cut, or when its reason is under [`MIN_REASON_CHARS`] characters or one
/// word. Its charts are the ones it names that exist, [`MAX_CHARTS`] at most. A number the
/// model wasn't shown and a dash in a reason are noted, not dropped. At most
/// [`MAX_CANDIDATES`] cuts are kept, each to be checked on its own. An answer that isn't the
/// expected shape keeps nothing.
#[must_use]
pub fn check(brief: &Brief, answer: &Value) -> CheckedAnswer {
    Screen::new(brief).check(answer, &[]).into()
}

impl<'brief> Screen<'brief> {
    /// The checks for the deck in `brief`, for a proposal that read all of it.
    #[must_use]
    pub fn new(brief: &'brief Brief) -> Self {
        Self {
            brief,
            shown: shown_numbers(&prompt::user(brief)),
            groups: groups::groups(brief),
            deck: DeckFacts::of(brief),
            facts: Facts::of(brief),
            candidates: None,
            known: BTreeSet::new(),
        }
    }

    /// The checks for the deck in `brief`, for a proposal that was asked about `candidates`
    /// alone: a cut of any other card is dropped.
    #[must_use]
    pub fn for_shortlist(brief: &'brief Brief, candidates: Vec<String>) -> Self {
        Self {
            shown: shown_numbers(&prompt::shortlist_user(brief, &candidates)),
            facts: Facts::with_text_facts(brief),
            candidates: Some(candidates),
            ..Self::new(brief)
        }
    }

    /// How the proposal these checks are for read the deck.
    #[must_use]
    pub fn read(&self) -> Read {
        if self.candidates.is_some() {
            Read::Shortlist
        } else {
            Read::Full
        }
    }

    /// Takes `names` as real cards' names, for the reasons that name them.
    pub fn learn(&mut self, names: impl IntoIterator<Item = String>) {
        self.known.extend(names);
    }

    /// The names taken as real cards' so far.
    #[must_use]
    pub fn known(&self) -> &BTreeSet<String> {
        &self.known
    }

    /// The cuts in `answer` that hold up against the deck, as [`check`] describes, with the
    /// caps counted from `already`: the cuts of an earlier answer that are kept whatever this
    /// one says.
    ///
    /// At most [`MAX_DEFAULT_TARGET_CUTS`] cuts, `already` included, may rest mainly on a count
    /// against a target the player never set; a further one is dropped. A cut rests on one
    /// when its card has a role, or is a land, whose target is the format's default, and
    /// either the model says so or the reason's first sentence leans on a target. The checks
    /// work down the answer in order and each looks only at the cuts before it, so what they
    /// keep of a longer answer starts with what they kept of the same answer cut short.
    ///
    /// Of a group of near-identical cards only its first member may be cut, once, `already`
    /// included; any other member is dropped.
    ///
    /// A cut the caps let through is dropped last when its card isn't one of the candidates
    /// these checks were made for.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one check after another over the same cut, each with its own note"
    )]
    pub fn check(&self, answer: &Value, already: &[Candidate]) -> Screened {
        let brief = self.brief;
        let shown = &self.shown;
        let raw = RawAnswer::deserialize(answer).unwrap_or_default();
        let mut cuts: Vec<Candidate> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let mut capped: Vec<String> = Vec::new();
        let mut cap_notes: Vec<String> = Vec::new();
        let mut on_default = already.iter().filter(|kept| kept.rests_on_default).count();
        let group_of = |name: &str| {
            self.groups
                .iter()
                .find(|group| group.order.iter().any(|member| member == name))
        };
        let mut used: Vec<&str> = already
            .iter()
            .filter_map(|kept| group_of(&kept.cut.name))
            .map(Group::first)
            .collect();

        for cut in &raw.cuts {
            let asked = cut.name.as_deref().unwrap_or_default();
            if NEVER_CUT.contains(&asked.trim().to_lowercase().as_str()) {
                notes.push(format!(
                    "dropped: {} is never offered as a cut",
                    asked.trim()
                ));
                continue;
            }
            if says_keep(cut.reason.as_deref().unwrap_or_default()) {
                notes.push(format!(
                    "dropped: the reason for {} says to keep it",
                    asked.trim()
                ));
                continue;
            }
            let said = cut
                .card
                .map_or_else(|| "?".to_owned(), |card| card.to_string());
            let found = brief
                .cards
                .iter()
                .zip(1_i64..)
                .find(|(card, _)| card.name.to_lowercase() == asked.trim().to_lowercase());
            let Some((card, number)) = found else {
                notes.push(format!(
                    "dropped: #{said} named {asked:?}, which is not in the deck"
                ));
                continue;
            };
            let name = card.name.as_str();
            if is_basic_land_type_line(&card.type_line) {
                notes.push(format!(
                    "dropped: {name} is a basic land, never offered as a cut"
                ));
                continue;
            }
            if self.candidates.is_some()
                && let Some(quote) = cut.card_text.as_deref()
                && !is_quoted(card, quote)
            {
                notes.push(format!(
                    "quote dropped: {name}: {quote:?} is not in its text"
                ));
                continue;
            }
            let failed = factcheck::check_reason(
                &self.deck,
                card,
                cut.reason.as_deref().unwrap_or_default(),
                &notes::notes_for(card, brief, &self.facts),
                &self.known,
            );
            if let Some(failed) = failed.first() {
                notes.push(format!(
                    "code check dropped: {name} ({}): {}; {}",
                    failed.rule, failed.what, failed.fact
                ));
                continue;
            }
            if cut.card != Some(number) {
                notes.push(format!("fixed: said #{said} but named {name} (#{number})"));
            }
            if cuts.iter().any(|kept| kept.cut.name == name)
                || capped.iter().any(|kept| kept == name)
            {
                notes.push(format!("dropped: #{number} {name} named twice"));
                continue;
            }
            let reason = cut.reason.as_deref().unwrap_or_default().trim();
            if reason.chars().count() < MIN_REASON_CHARS || !reason.contains(' ') {
                notes.push(format!("dropped: {name} has no real reason ({reason:?})"));
                continue;
            }
            let mut charts: Vec<TuneChart> = cut
                .metrics
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|metric| {
                    serde_json::from_value(Value::String(metric.to_lowercase())).ok()
                })
                .collect();
            if charts.len() > MAX_CHARTS {
                notes.push(format!("trimmed: {name} named {} metrics", charts.len()));
                charts.truncate(MAX_CHARTS);
            }
            let odd = numbers_not_shown(reason, shown);
            if !odd.is_empty() {
                notes.push(format!(
                    "flag: {name} quotes a number we did not give: {}",
                    odd.join(", ")
                ));
            }
            if reason.contains(['—', '–']) {
                notes.push(format!("flag: {name} has a dash in its reason"));
            }
            let rests_on_default =
                rests_on_default(brief, card, cut.rests_on_default_target, reason);
            let group = group_of(name);
            if let Some(group) = group
                && (name != group.first() || used.contains(&name))
            {
                cap_notes.push(format!(
                    "group rule dropped: {name} (the {} cut is {})",
                    group.label,
                    group.first()
                ));
                capped.push(name.to_owned());
                continue;
            }
            if rests_on_default && on_default >= MAX_DEFAULT_TARGET_CUTS {
                cap_notes.push(format!(
                    "default target rule dropped: {name} (already {MAX_DEFAULT_TARGET_CUTS} cuts rest on a default target)"
                ));
                capped.push(name.to_owned());
                continue;
            }
            on_default = on_default.saturating_add(usize::from(rests_on_default));
            if let Some(group) = group {
                used.push(group.first());
            }
            cuts.push(Candidate {
                cut: CheckedCut {
                    scryfall_data_id: card.scryfall_data_id,
                    name: name.to_owned(),
                    reason: reason.to_owned(),
                    charts,
                },
                rests_on_default,
            });
        }
        notes.append(&mut cap_notes);
        if cuts.len() > MAX_CANDIDATES {
            notes.push(format!("trimmed: {} cuts to {MAX_CANDIDATES}", cuts.len()));
            cuts.truncate(MAX_CANDIDATES);
        }
        if let Some(candidates) = &self.candidates {
            cuts.retain(|kept| {
                let listed = candidates.contains(&kept.cut.name);
                if !listed {
                    notes.push(format!("dropped: {} is not a candidate", kept.cut.name));
                }
                listed
            });
        }
        Screened {
            plan: raw.plan.unwrap_or_default(),
            candidates: cuts,
            notes,
            capped,
        }
    }
}

/// Whether a cut of `card` for `reason` rests mainly on a count against a target the player
/// never set: the card has a role, or is a land, whose target is the format's default, and
/// either the model `said` so or the reason's first sentence leans on a target.
fn rests_on_default(brief: &Brief, card: &BriefCard, said: Option<bool>, reason: &str) -> bool {
    let land = text::is_land(&card.type_line).then_some(TargetKind::Lands);
    let roles = TargetRole::ALL
        .into_iter()
        .filter(|target| {
            card.roles
                .iter()
                .any(|role| *role == target.card_role().to_string())
        })
        .map(TargetKind::from);
    let has_default = roles
        .chain(land)
        .filter_map(|kind| brief.target(kind))
        .any(|target| target.source == TargetSource::Default);
    has_default
        && (said == Some(true)
            || LEANS_ON_TARGET
                .as_ref()
                .is_some_and(|leans| leans.is_match(text::first_sentence(reason))))
}

/// A check's answer as it arrives.
#[derive(Debug, Deserialize)]
struct RawVerdict {
    verdict: String,
}

/// What a check's `answer` says of its cut: `Some(true)` for a pass, `Some(false)` for any
/// other verdict, and `None` when the answer holds no verdict. Only a pass shows a cut.
#[must_use]
pub fn verdict(answer: &Value) -> Option<bool> {
    RawVerdict::deserialize(answer)
        .ok()
        .map(|raw| raw.verdict.eq_ignore_ascii_case(VERDICT_PASS))
}

/// Every number in `prompt`, which the model was shown, as digits and, up to twelve, as a
/// word.
pub(crate) fn shown_numbers(prompt: &str) -> BTreeSet<String> {
    let mut shown: BTreeSet<String> = NUMBER.as_ref().map_or_default(|number| {
        number
            .find_iter(prompt)
            .map(|found| found.as_str().to_owned())
            .collect()
    });
    for (value, word) in NUMBER_WORDS.iter().enumerate() {
        if shown.contains(&value.to_string()) {
            shown.insert((*word).to_owned());
        }
    }
    shown
}

/// The numbers in `reason` the model wasn't shown: digits, and the words from two to twelve
/// ("one" reads as a pronoun too).
pub(crate) fn numbers_not_shown(reason: &str, shown: &BTreeSet<String>) -> Vec<String> {
    let mut odd: Vec<String> = NUMBER.as_ref().map_or_default(|number| {
        number
            .find_iter(reason)
            .map(|found| found.as_str().to_owned())
            .filter(|found| !shown.contains(found))
            .collect()
    });
    let lower = reason.to_lowercase();
    odd.extend(
        lower
            .split(|c: char| !c.is_ascii_lowercase())
            .filter(|word| NUMBER_WORDS.iter().skip(2).any(|number| number == word))
            .filter(|word| !shown.contains(*word))
            .map(ToOwned::to_owned),
    );
    odd
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::domain::tune::brief::tests::{prototype_brief, ranked_fixture_brief, test_card};
    use crate::domain::tune::shortlist;

    const REASON: &str = "Your attacks give this nothing, so it rarely does anything in this deck.";

    fn cut(card: usize, name: &str, reason: &str, metrics: &[&str]) -> Value {
        json!({"card": card, "name": name, "reason": reason, "metrics": metrics})
    }

    fn answer(cuts: &[Value]) -> Value {
        json!({"plan": "Attack with a wide board.", "cuts": cuts})
    }

    fn names(checked: &CheckedAnswer) -> Vec<&str> {
        checked.cuts.iter().map(|cut| cut.name.as_str()).collect()
    }

    /// The deck's first `count` cards as cuts, each with its own number.
    fn first_cuts(brief: &Brief, count: usize) -> Vec<Value> {
        brief
            .cards
            .iter()
            .zip(1_usize..)
            .filter(|(card, _)| card.name != "Sol Ring")
            .take(count)
            .map(|(card, number)| cut(number, &card.name, REASON, &[]))
            .collect()
    }

    #[test]
    fn a_good_cut_is_kept_with_its_card_plan_and_charts() {
        let brief = prototype_brief();
        let checked = check(
            &brief,
            &answer(&[cut(
                1,
                "curse of opulence ",
                REASON,
                &["Mana_Curve", "card_targets"],
            )]),
        );
        assert_eq!(names(&checked), ["Curse of Opulence"]);
        assert_eq!(checked.plan, "Attack with a wide board.");
        assert_eq!(
            checked.cuts[0].scryfall_data_id,
            brief.cards[0].scryfall_data_id
        );
        assert_eq!(checked.cuts[0].reason, REASON);
        assert_eq!(
            checked.cuts[0].charts,
            [TuneChart::ManaCurve, TuneChart::CardTargets]
        );
        assert_eq!(checked.notes.len(), 0, "{:?}", checked.notes);
    }

    #[test]
    fn the_name_wins_over_a_wrong_card_number() {
        let brief = prototype_brief();
        let checked = check(
            &brief,
            &answer(&[cut(57, "Curse of Opulence", REASON, &[])]),
        );
        assert_eq!(names(&checked), ["Curse of Opulence"]);
        assert_eq!(
            checked.cuts[0].scryfall_data_id,
            brief.cards[0].scryfall_data_id
        );
        assert_eq!(
            checked.notes,
            ["fixed: said #57 but named Curse of Opulence (#1)"]
        );
    }

    #[test]
    fn unknown_cards_repeats_and_the_commander_are_dropped() {
        let brief = prototype_brief();
        let checked = check(
            &brief,
            &answer(&[
                cut(3, "Black Lotus", REASON, &[]),
                cut(1, "Curse of Opulence", REASON, &[]),
                cut(1, "Curse of Opulence", REASON, &[]),
                cut(0, "Isshin, Two Heavens as One", REASON, &[]),
            ]),
        );
        assert_eq!(names(&checked), ["Curse of Opulence"]);
        assert_eq!(
            checked.notes,
            [
                "dropped: #3 named \"Black Lotus\", which is not in the deck",
                "dropped: #1 Curse of Opulence named twice",
                "dropped: #0 named \"Isshin, Two Heavens as One\", which is not in the deck",
            ]
        );
    }

    #[test]
    fn a_short_or_one_word_reason_is_dropped() {
        let brief = prototype_brief();
        for reason in ["Too slow for this deck.", &"x".repeat(60), ""] {
            let checked = check(&brief, &answer(&[cut(1, "Curse of Opulence", reason, &[])]));
            assert_eq!(checked.cuts.len(), 0, "{reason:?}");
            assert!(
                checked.notes[0].contains("has no real reason"),
                "{reason:?}"
            );
        }
    }

    #[test]
    fn charts_are_the_known_ones_and_two_at_most() {
        let brief = prototype_brief();
        let metrics = ["color_pie", "TYPES", "card_roles", "mana_curve"];
        let checked = check(
            &brief,
            &answer(&[cut(1, "Curse of Opulence", REASON, &metrics)]),
        );
        assert_eq!(
            checked.cuts[0].charts,
            [TuneChart::Types, TuneChart::CardRoles]
        );
        assert_eq!(
            checked.notes,
            ["trimmed: Curse of Opulence named 3 metrics"]
        );
    }

    #[test]
    fn at_most_eight_candidates_are_kept() {
        let brief = prototype_brief();
        let checked = check(&brief, &answer(&first_cuts(&brief, 9)));
        assert_eq!(checked.cuts.len(), 8);
        assert_eq!(checked.notes, ["trimmed: 9 cuts to 8"]);
    }

    #[test]
    fn a_number_the_model_was_not_shown_and_a_dash_are_flagged_not_dropped() {
        let brief = prototype_brief();
        let checked = check(
            &brief,
            &answer(&[cut(
                1,
                "Curse of Opulence",
                "You already run 18 ramp cards against a target of 10 — and 4711 other things.",
                &[],
            )]),
        );
        assert_eq!(names(&checked), ["Curse of Opulence"]);
        assert_eq!(
            checked.notes,
            [
                "flag: Curse of Opulence quotes a number we did not give: 4711",
                "flag: Curse of Opulence has a dash in its reason"
            ]
        );
    }

    #[test]
    fn an_answer_of_the_wrong_shape_keeps_nothing() {
        let brief = prototype_brief();
        for answer in [
            json!("no"),
            json!({"cuts": "none"}),
            json!({}),
            json!({"cuts": [7, {}]}),
        ] {
            assert_eq!(check(&brief, &answer).cuts.len(), 0, "{answer}");
        }
    }

    #[test]
    fn only_a_pass_passes_and_an_answer_without_a_verdict_says_nothing() {
        let said =
            |verdict: &str| json!({"fact_lines": "none", "checked": "ok", "verdict": verdict});
        assert_eq!(verdict(&said("pass")), Some(true));
        assert_eq!(verdict(&said("PASS")), Some(true));
        assert_eq!(verdict(&said("fail")), Some(false));
        assert_eq!(verdict(&said("maybe")), Some(false));
        assert_eq!(verdict(&json!({"checked": "ok"})), None);
        assert_eq!(verdict(&json!("pass")), None);
    }

    /// The deck's first four ramp cards that may be cut together, as cuts: the first leans on a target in its first
    /// sentence, the second is flagged by the model, the third leans again, the fourth does
    /// neither.
    fn ramp_cuts(brief: &Brief) -> Vec<Value> {
        const LEANS: &str = "The deck runs more ramp than it needs. This is the slowest of it.";
        let reasons = [
            (LEANS, false),
            (REASON, true),
            (LEANS, false),
            (REASON, false),
        ];
        brief
            .cards
            .iter()
            .zip(1_usize..)
            .filter(|(card, _)| card.roles.iter().any(|role| role == "ramp"))
            // Sol Ring is never cut, and of two Signets only one is.
            .filter(|(card, _)| !["Sol Ring", "Boros Signet"].contains(&card.name.as_str()))
            .zip(reasons)
            .map(|((card, number), (reason, flagged))| {
                json!({"card": number, "name": card.name, "reason": reason, "metrics": [],
                       "rests_on_default_target": flagged})
            })
            .collect()
    }

    #[test]
    fn a_third_cut_that_rests_on_a_default_target_is_dropped() {
        let brief = prototype_brief();
        let cuts = ramp_cuts(&brief);
        assert_eq!(cuts.len(), 4);
        let screened = Screen::new(&brief).check(&answer(&cuts), &[]);
        let rests: Vec<bool> = screened
            .candidates
            .iter()
            .map(|kept| kept.rests_on_default)
            .collect();
        assert_eq!(rests, [true, true, false]);
        let third = cuts[2]["name"].as_str().unwrap();
        assert_eq!(screened.capped, [third]);
        assert_eq!(
            screened.notes,
            [format!(
                "default target rule dropped: {third} (already 2 cuts rest on a default target)"
            )]
        );
        let again = Screen::new(&brief).check(&answer(&cuts[..2]), &screened.candidates[..1]);
        assert_eq!(
            again.candidates.len(),
            1,
            "an earlier answer's cuts count toward the two"
        );
        assert_eq!(again.capped, [cuts[1]["name"].as_str().unwrap()]);
    }

    #[test]
    fn a_count_against_the_players_own_target_is_a_reason_like_any_other() {
        let mut brief = prototype_brief();
        for target in &mut brief.metrics.card_targets {
            target.source = TargetSource::Player;
        }
        let screened = Screen::new(&brief).check(&answer(&ramp_cuts(&brief)), &[]);
        assert_eq!(screened.candidates.len(), 4);
        assert!(
            screened
                .candidates
                .iter()
                .all(|kept| !kept.rests_on_default)
        );
        let brief = prototype_brief();
        let land = brief
            .cards
            .iter()
            .position(|card| text::is_land(&card.type_line))
            .unwrap();
        let cut = json!({"card": land + 1, "name": brief.cards[land].name, "metrics": [],
            "reason": "You are one land over your target, and this one enters tapped every time."});
        let screened = Screen::new(&brief).check(&answer(&[cut]), &[]);
        assert!(
            screened.candidates[0].rests_on_default,
            "a land leans on the land target"
        );
        let other = json!({"card": 1, "name": brief.cards[0].name, "metrics": [],
            "rests_on_default_target": true, "reason": REASON});
        let screened = Screen::new(&brief).check(&answer(&[other]), &[]);
        assert_eq!(
            screened.candidates[0].rests_on_default,
            brief.cards[0]
                .roles
                .iter()
                .any(|role| ["ramp", "draw", "removal", "wipe"].contains(&role.as_str())),
            "the model's word counts only for a card with a default target"
        );
    }

    #[test]
    fn only_the_first_of_a_group_of_near_identical_cards_is_cut_and_only_once() {
        let mut brief = prototype_brief();
        let bear = |name: &str| test_card(name, "{1}{G}", "Creature — Bear", "", &[]);
        brief.cards.push(bear("Grizzly Bears"));
        brief.cards.push(bear("Balduvian Bears"));
        let screen = Screen::new(&brief);
        let cut = |name: &str| json!({"card": 0, "name": name, "reason": REASON, "metrics": []});
        let both = screen.check(
            &answer(&[cut("Grizzly Bears"), cut("Balduvian Bears")]),
            &[],
        );
        let kept: Vec<&str> = both
            .candidates
            .iter()
            .map(|kept| kept.cut.name.as_str())
            .collect();
        assert_eq!(kept, ["Balduvian Bears"]);
        assert_eq!(both.capped, ["Grizzly Bears"]);
        assert!(
            both.notes.contains(
                &"group rule dropped: Grizzly Bears (the bearss cut is Balduvian Bears)".to_owned()
            ),
            "{:?}",
            both.notes
        );
        let again = screen.check(&answer(&[cut("Balduvian Bears")]), &both.candidates);
        assert_eq!(
            again.candidates.len(),
            0,
            "the group's one cut is already taken"
        );
        assert_eq!(again.capped, ["Balduvian Bears"]);
    }

    #[test]
    fn a_cut_whose_reason_says_keep_and_a_card_no_deck_cuts_are_dropped() {
        let brief = prototype_brief();
        let keeps = "This is excellent with your commander, so only cut it if you must.";
        let cuts = [
            cut(4, "Sol Ring", REASON, &[]),
            cut(1, "Curse of Opulence", keeps, &[]),
            cut(2, "Great Train Heist", REASON, &[]),
        ];
        let checked = check(&brief, &answer(&cuts));
        assert_eq!(names(&checked), ["Great Train Heist"]);
        assert_eq!(
            checked.notes,
            [
                "dropped: Sol Ring is never offered as a cut",
                "dropped: the reason for Curse of Opulence says to keep it",
            ]
        );
    }

    #[test]
    fn a_cut_that_names_a_basic_land_is_dropped() {
        let mut brief = prototype_brief();
        let basics = [
            ("Plains", "Basic Land — Plains"),
            ("Snow-Covered Mountain", "Basic Snow Land — Mountain"),
            ("Wastes", "Basic Land"),
        ];
        let mut cuts = Vec::new();
        for (at, (name, type_line)) in (2..).zip(basics) {
            brief.cards[at].name = name.to_owned();
            brief.cards[at].type_line = type_line.to_owned();
            cuts.push(cut(at + 1, name, REASON, &[]));
        }
        cuts.push(cut(2, "Great Train Heist", REASON, &[]));
        let checked = check(&brief, &answer(&cuts));
        assert_eq!(names(&checked), ["Great Train Heist"]);
        assert_eq!(
            checked.notes,
            [
                "dropped: Plains is a basic land, never offered as a cut",
                "dropped: Snow-Covered Mountain is a basic land, never offered as a cut",
                "dropped: Wastes is a basic land, never offered as a cut",
            ]
        );
    }

    #[test]
    fn keep_it_is_about_the_deck_only_when_nothing_says_otherwise() {
        for keeps in [
            "It is strong here, so keep it.",
            "You would normally keep a card like this one.",
            "This is a weak cut, but the deck has little else to lose.",
            "Keep this unless you need the room.",
        ] {
            assert!(says_keep(keeps), "{keeps}");
        }
        for cuts in [
            "You have no way to keep it alive long enough to matter.",
            "It needs two more mana to keep it on the table.",
            "You would need to keep it around for three turns.",
            REASON,
        ] {
            assert!(!says_keep(cuts), "{cuts}");
        }
    }

    fn quoting(card: usize, name: &str, quote: &str) -> Value {
        json!({"card": card, "name": name, "card_text": quote, "reason": REASON, "metrics": []})
    }

    #[test]
    fn a_shortlists_cut_has_to_quote_its_card() {
        let brief = prototype_brief();
        let curse = &brief.cards[0];
        let clause: String = curse.text.chars().skip(8).take(40).collect();
        let candidates = vec![curse.name.clone(), brief.cards[1].name.clone()];
        let screen = Screen::for_shortlist(&brief, candidates);
        assert_eq!(screen.read(), Read::Shortlist);

        let screened = screen.check(&answer(&[quoting(1, &curse.name, &clause)]), &[]);
        assert_eq!(screened.candidates.len(), 1, "{:?}", screened.notes);
        let shouted = clause.to_uppercase().replace(' ', "  ");
        let screened = screen.check(&answer(&[quoting(1, &curse.name, &shouted)]), &[]);
        assert_eq!(
            screened.candidates.len(),
            1,
            "case and spacing are not the card's words"
        );

        for wrong in ["Draw three cards, then discard a card.", "the", ""] {
            let screened = screen.check(&answer(&[quoting(1, &curse.name, wrong)]), &[]);
            assert!(screened.candidates.is_empty(), "{wrong:?}");
            assert_eq!(
                screened.notes,
                [format!(
                    "quote dropped: {}: {wrong:?} is not in its text",
                    curse.name
                )]
            );
        }
        // The whole deck's read asks for no quote and checks none.
        let whole = Screen::new(&brief).check(&answer(&[quoting(1, &curse.name, "x")]), &[]);
        assert_eq!(whole.candidates.len(), 1);
    }

    #[test]
    fn a_quote_is_compared_without_its_punctuation() {
        let card = BriefCard {
            text: "(1) Whenever this creature attacks, it gets +1/+0 — until end of turn.\n(2) “Ward” {2}."
                .to_owned(),
            ..test_card("Card", "{1}", "Creature", "", &[])
        };
        assert!(is_quoted(&card, "it gets +1/+0 - until end of turn"));
        assert!(is_quoted(&card, "Whenever this creature attacks,"));
        assert!(is_quoted(&card, "\"Ward\" {2}"));
        assert!(!is_quoted(&card, "ward"), "too short to prove anything");
        assert!(!is_quoted(&card, "Whenever this creature blocks"));
        let blank = test_card("Vanilla", "{1}", "Creature", "", &[]);
        assert!(is_quoted(&blank, "anything"), "nothing to quote");
    }

    #[test]
    fn a_shortlists_cut_has_to_be_a_candidate() {
        let brief = prototype_brief();
        let listed = brief.cards[1].name.clone();
        let screen = Screen::for_shortlist(&brief, vec![listed.clone()]);
        let quote = |at: usize| brief.cards[at].text.chars().take(30).collect::<String>();
        let cuts = [
            quoting(1, &brief.cards[0].name, &quote(0)),
            quoting(2, &listed, &quote(1)),
        ];
        let screened = screen.check(&answer(&cuts), &[]);
        let kept: Vec<&str> = screened
            .candidates
            .iter()
            .map(|kept| kept.cut.name.as_str())
            .collect();
        assert_eq!(kept, [listed.as_str()]);
        assert_eq!(
            screened.notes,
            [format!(
                "dropped: {} is not a candidate",
                brief.cards[0].name
            )]
        );
    }

    #[test]
    fn a_reason_the_code_can_prove_wrong_drops_its_cut() {
        let brief = prototype_brief();
        let curse = &brief.cards[0];
        let wrong = "At six mana this is far too slow for a deck that wants to attack early.";
        let mut screen = Screen::new(&brief);
        let screened = screen.check(&answer(&[cut(1, &curse.name, wrong, &[])]), &[]);
        assert_eq!(screened.candidates.len(), 0);
        assert_eq!(screened.notes.len(), 1);
        assert!(
            screened.notes[0].starts_with(&format!("code check dropped: {} (cost): ", curse.name)),
            "{:?}",
            screened.notes
        );

        let names_another = "Arcane Sanctum does this job better than this card ever will.";
        let cuts = [cut(1, &curse.name, names_another, &[])];
        assert_eq!(screen.check(&answer(&cuts), &[]).candidates.len(), 1);
        screen.learn(["Arcane Sanctum".to_owned()]);
        assert!(screen.known().contains("Arcane Sanctum"));
        let screened = screen.check(&answer(&cuts), &[]);
        assert!(screened.candidates.is_empty(), "a real card the deck lacks");
        assert!(
            screened.notes[0].contains("(absent)"),
            "{:?}",
            screened.notes
        );
    }

    #[test]
    fn the_checks_keep_of_a_longer_answer_what_they_kept_of_a_shorter() {
        let brief = ranked_fixture_brief("isshin");
        let candidates = shortlist::candidates(&brief, shortlist::SIZE).unwrap();
        let screen = Screen::for_shortlist(&brief, candidates);
        let cuts: Vec<Value> = brief
            .cards
            .iter()
            .zip(1_usize..)
            .filter(|(card, _)| !card.type_line.contains("Land"))
            .step_by(3)
            .take(14)
            .map(|(card, number)| {
                let quote: String = card.text.chars().take(24).collect();
                quoting(number, &card.name, &quote)
            })
            .collect();
        let mut before: Vec<String> = Vec::new();
        for upto in 0..=cuts.len() {
            let screened = screen.check(&answer(&cuts[..upto]), &[]);
            let kept: Vec<String> = screened
                .candidates
                .into_iter()
                .map(|kept| kept.cut.name)
                .collect();
            assert!(
                kept.starts_with(&before),
                "{upto}: {kept:?} after {before:?}"
            );
            before = kept;
        }
    }
}
