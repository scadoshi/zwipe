//! Keeps the cuts of a model's answer that hold up against the deck, and notes why each other
//! one was dropped or flagged. The first pass's cuts go through [`check`], and the ones the
//! second pass then passes come out of [`Verifying`].

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use zwipe_core::domain::deck::{TargetKind, TargetRole};
use zwipe_core::http::contracts::tune::TuneChart;

use crate::domain::tune::brief::{Brief, BriefCard, TargetSource};
use crate::domain::tune::groups::{self, Group};
use crate::domain::tune::models::{CheckedAnswer, CheckedCut};
use crate::domain::tune::prompt::{
    self, MAX_CANDIDATES, MAX_CHARTS, MAX_CUTS, MAX_DEFAULT_TARGET_CUTS, MIN_REASON_CHARS,
    VERDICT_PASS,
};
use crate::domain::tune::text;

/// The numbers a reason may spell out as words, by their value.
const NUMBER_WORDS: [&str; 13] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve",
];

/// A number as it is written: digits, with or without a decimal part.
static NUMBER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").ok());

/// A leading card number, which the second pass sometimes leaves on a name.
static CARD_NUMBER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^#\d+\s+").ok());

/// The first pass's answer as it arrives. Every field is optional, so a malformed cut is
/// dropped by the checks instead of failing the run.
#[derive(Debug, Default, Deserialize)]
struct RawAnswer {
    #[serde(default)]
    plan: Option<String>,
    #[serde(default)]
    cuts: Vec<RawCut>,
}

/// One cut as the first pass gives it.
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
            notes: screened.notes,
        }
    }
}

/// The checks for one deck, with what they need worked out once.
#[derive(Debug, Clone)]
pub struct Screen<'brief> {
    brief: &'brief Brief,
    shown: HashSet<String>,
    groups: Vec<Group>,
}

/// The cuts in the first pass's `answer` that hold up against the deck in `brief`, in the
/// model's order.
///
/// A card is found by its name alone, in any case; a card number that disagrees is noted and
/// ignored. A cut is dropped when its card isn't in the deck (the commander isn't), when the
/// card was already cut, or when its reason is under [`MIN_REASON_CHARS`] characters or one
/// word. Its charts are the ones it names that exist, [`MAX_CHARTS`] at most. A number the
/// model wasn't shown and a dash in a reason are noted, not dropped. At most
/// [`MAX_CANDIDATES`] cuts are kept, for [`Verifying`] to narrow down. An answer that isn't the
/// expected shape keeps nothing.
#[must_use]
pub fn check(brief: &Brief, answer: &Value) -> CheckedAnswer {
    Screen::new(brief).check(answer, &[]).into()
}

impl<'brief> Screen<'brief> {
    /// The checks for the deck in `brief`.
    #[must_use]
    pub fn new(brief: &'brief Brief) -> Self {
        Self {
            brief,
            shown: shown_numbers(brief),
            groups: groups::groups(brief),
        }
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
    #[must_use]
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

/// The second pass's answer as it arrives.
#[derive(Debug, Deserialize)]
struct RawVerdicts {
    cuts: Vec<RawVerdict>,
}

/// One cut's verdict as the second pass gives it.
#[derive(Debug, Deserialize)]
struct RawVerdict {
    name: String,
    verdict: String,
}

/// The second pass's answer isn't a list of verdicts by card name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the verdicts don't parse")]
pub struct UnreadableVerdicts;

/// The second pass under way: the candidate cuts still waiting on a verdict, and the answer
/// made of the ones that have passed so far.
///
/// Verdicts are judged one at a time as they arrive, so a cut can be shown while later ones are
/// still being checked. A verdict's card is matched by name in any case, with any leading card
/// number stripped. A cut that has passed stays passed whatever a later verdict says, and only
/// the first [`MAX_CUTS`] that pass are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verifying {
    waiting: Vec<CheckedCut>,
    passed: CheckedAnswer,
    judged: usize,
}

impl Verifying {
    /// The second pass over the cuts of `checked`, none of them judged yet.
    #[must_use]
    pub fn new(mut checked: CheckedAnswer) -> Self {
        Self {
            waiting: std::mem::take(&mut checked.cuts),
            passed: checked,
            judged: 0,
        }
    }

    /// The verdicts judged so far, readable or not.
    #[must_use]
    pub fn judged(&self) -> usize {
        self.judged
    }

    /// The answer so far: the cuts that have passed, in the order they passed.
    #[must_use]
    pub fn passed(&self) -> &CheckedAnswer {
        &self.passed
    }

    /// Judges one verdict, given as the JSON text of its object, and returns whether it added a
    /// cut to the ones that have passed. Text that isn't a verdict counts as judged and passes
    /// nothing.
    pub fn judge(&mut self, verdict: &str) -> bool {
        self.judged = self.judged.saturating_add(1);
        serde_json::from_str(verdict).is_ok_and(|verdict: RawVerdict| self.apply(&verdict))
    }

    /// Passes the waiting cut `verdict` names, when it is a pass and there is room.
    fn apply(&mut self, verdict: &RawVerdict) -> bool {
        if !verdict.verdict.eq_ignore_ascii_case(VERDICT_PASS) {
            return false;
        }
        let name = verdict.name.trim();
        let name = CARD_NUMBER
            .as_ref()
            .map_or_else(|| name.into(), |number| number.replace(name, ""))
            .to_lowercase();
        let Some(at) = self
            .waiting
            .iter()
            .position(|cut| cut.name.to_lowercase() == name)
        else {
            return false;
        };
        let cut = self.waiting.remove(at);
        if self.passed.cuts.len() >= MAX_CUTS {
            return false;
        }
        self.passed.cuts.push(cut);
        true
    }

    /// Ends the pass with the model's whole answer, `verdicts`: judges any verdict in it that
    /// wasn't judged as it arrived, and notes each cut that never passed.
    ///
    /// # Errors
    ///
    /// [`UnreadableVerdicts`] when `verdicts` isn't the expected shape. The cuts that passed as
    /// they arrived are still in [`Verifying::passed`]; no other cut is shown unchecked.
    pub fn finish(&mut self, verdicts: &Value) -> Result<CheckedAnswer, UnreadableVerdicts> {
        let raw = RawVerdicts::deserialize(verdicts).map_err(|_| UnreadableVerdicts)?;
        for verdict in raw.cuts.iter().skip(self.judged) {
            self.apply(verdict);
        }
        self.judged = self.judged.max(raw.cuts.len());
        let mut answer = self.passed.clone();
        answer.notes.extend(
            self.waiting
                .iter()
                .map(|cut| format!("verify dropped: {}", cut.name)),
        );
        Ok(answer)
    }
}

/// Every number the model was shown, as digits and, up to twelve, as a word.
fn shown_numbers(brief: &Brief) -> HashSet<String> {
    let prompt = prompt::user(brief);
    let mut shown: HashSet<String> = NUMBER.as_ref().map_or_default(|number| {
        number
            .find_iter(&prompt)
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
fn numbers_not_shown(reason: &str, shown: &HashSet<String>) -> Vec<String> {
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
    use crate::domain::tune::brief::tests::prototype_brief;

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
    fn the_second_pass_keeps_the_first_five_that_pass_in_the_order_they_pass() {
        let brief = prototype_brief();
        let checked = check(&brief, &answer(&first_cuts(&brief, 8)));
        let all: Vec<String> = checked.cuts.iter().map(|cut| cut.name.clone()).collect();
        let verdict =
            |name: &str, verdict: &str| json!({"name": name, "checked": "c", "verdict": verdict});
        let mut verdicts = vec![
            verdict(&all[3], "pass"),
            verdict(&format!("#12 {}", all[0].to_uppercase()), "Pass"),
            verdict(&all[1], "fail"),
            verdict("Black Lotus", "pass"),
            verdict(&all[3], "fail"),
        ];
        verdicts.extend(all.iter().skip(2).map(|name| verdict(name, "pass")));

        let mut streamed = Verifying::new(checked.clone());
        assert_eq!(streamed.passed().cuts.len(), 0);
        let added: Vec<bool> = verdicts
            .iter()
            .map(|verdict| streamed.judge(&verdict.to_string()))
            .collect();
        assert_eq!(
            added,
            [
                true, true, false, false, false, true, false, true, true, false, false
            ],
            "a fail, an unknown card, a repeat and a pass past the fifth add nothing"
        );
        assert_eq!(streamed.judged(), verdicts.len());
        let verified = streamed.finish(&json!({"cuts": verdicts})).unwrap();
        assert_eq!(
            names(&verified),
            [&all[3], &all[0], &all[2], &all[4], &all[5]],
            "a numbered name matches, a fail is dropped, a pass stays passed"
        );
        assert_eq!(verified.notes, [format!("verify dropped: {}", all[1])]);

        let mut at_once = Verifying::new(checked);
        assert_eq!(
            at_once.finish(&json!({"cuts": verdicts})).unwrap(),
            verified,
            "verdicts that never streamed are judged at the end, the same way"
        );
    }

    #[test]
    fn a_cut_without_a_verdict_is_dropped_and_unreadable_verdicts_keep_what_passed() {
        let brief = prototype_brief();
        let checked = check(&brief, &answer(&first_cuts(&brief, 3)));
        let first = checked.cuts[0].name.clone();
        let none = Verifying::new(checked.clone())
            .finish(&json!({"cuts": []}))
            .unwrap();
        assert_eq!(none.cuts.len(), 0);
        assert_eq!(none.notes.len(), 3);
        for verdicts in [json!("pass"), json!({}), json!({"cuts": [{"name": "x"}]})] {
            let mut verifying = Verifying::new(checked.clone());
            assert!(verifying.judge(&json!({"name": first, "verdict": "pass"}).to_string()));
            assert!(!verifying.judge(r#"{"name": "x"}"#), "not a verdict");
            assert_eq!(
                verifying.finish(&verdicts),
                Err(UnreadableVerdicts),
                "{verdicts}"
            );
            assert_eq!(names(verifying.passed()), [&first]);
            assert_eq!(verifying.judged(), 2);
        }
    }

    /// The deck's first four ramp cards as cuts: the first leans on a target in its first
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
        let bear = |name: &str| {
            crate::domain::tune::brief::tests::test_card(name, "{1}{G}", "Creature — Bear", "", &[])
        };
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
}
