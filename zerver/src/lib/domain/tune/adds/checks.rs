//! The code's checks on what the model picked, and the adds a run comes back with.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::Value;
use zwipe_core::domain::deck::TargetKind;
use zwipe_core::http::contracts::tune::TuneChart;

use crate::domain::tune::adds::candidates::{self, Candidate};
use crate::domain::tune::adds::five::{self, Passed};
use crate::domain::tune::adds::prompt::{self, PICKS, SHOWN};
use crate::domain::tune::brief::{Brief, target_name};
use crate::domain::tune::models::CheckedCut;
use crate::domain::tune::prompt::{MAX_CHARTS, MIN_REASON_CHARS};
use crate::domain::tune::text::{self, Pattern, compile, found};
use crate::domain::tune::{checks, notes};

/// Fewest letters a word of a reason needs to count when the reason is tested for reading
/// the card back.
const MIN_WORD_CHARS: usize = 4;

/// Fewest counted words a first sentence needs before it can be called the card read back.
const MIN_WORDS: usize = 3;

/// Common words that say nothing about a card, left out of that test.
const STOP: [&str; 31] = [
    "this", "that", "with", "from", "your", "have", "will", "when", "each", "into", "them", "they",
    "then", "than", "what", "which", "their", "there", "would", "could", "deck", "card", "cards",
    "gives", "give", "more", "most", "also", "every", "turn", "turns",
];

/// A first sentence that says something about the deck.
static ABOUT_THE_DECK: Pattern = Pattern::new(|| {
    compile(r"(?i)\b(target|commander|short|under|already|your|gap|you have|you run|deck|here)\b")
});

/// The reason code writes for a place it fills with a card the commander's decks play.
const OFTEN_RUN: &str = "Players who build this commander often run this card.";

/// A proposal's answer as it arrives. Every field is optional, so a malformed pick is dropped
/// by the checks instead of failing the run.
#[derive(Debug, Default, Deserialize)]
struct RawAnswer {
    #[serde(default)]
    plan: Option<String>,
    #[serde(default)]
    adds: Vec<RawAdd>,
}

/// One pick as a proposal gives it.
#[derive(Debug, Default, Deserialize)]
struct RawAdd {
    #[serde(default)]
    candidate: Option<i64>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    card_text: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    metrics: Vec<Value>,
}

impl RawAdd {
    /// The name the pick gives, trimmed and lowercased.
    fn key(&self) -> String {
        self.name
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase()
    }
}

/// One add a run can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Add {
    /// The candidate's place in the list, from 0.
    pub place: usize,
    /// The card, the reason and its charts, as a run stores them.
    pub add: CheckedCut,
    /// The under-target counts the card would raise.
    pub fills: Vec<TargetKind>,
    /// Whether code wrote the reason, for a place the model's picks left empty.
    pub written_in_code: bool,
}

/// The picks of one answer that held up.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Checked {
    /// The deck's plan as the model read it.
    pub plan: String,
    /// The picks that passed, in the model's order.
    pub passed: Vec<Add>,
    /// How many picks the answer held, passed or not.
    pub proposed: usize,
    /// What the checks dropped or flagged, and why.
    pub notes: Vec<String>,
}

/// The adds a run comes back with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chosen {
    /// The deck's plan as the model read it.
    pub plan: String,
    /// The adds to show, at most [`SHOWN`], in the order shown.
    pub adds: Vec<Add>,
    /// How many of them the model picked. The rest were filled in by code.
    pub by_model: usize,
    /// What the checks and the caps dropped, flagged or held back, and why.
    pub notes: Vec<String>,
}

/// The first sentence of `reason`: up to the first full stop, question mark or exclamation
/// mark that a space follows.
fn first_sentence(reason: &str) -> &str {
    let mut marks = reason.char_indices().peekable();
    while let Some((at, mark)) = marks.next() {
        let ends = matches!(mark, '.' | '!' | '?')
            && marks.peek().is_some_and(|(_, next)| next.is_whitespace());
        if ends {
            return reason
                .get(..at.saturating_add(mark.len_utf8()))
                .unwrap_or(reason);
        }
    }
    reason
}

/// Whether the sentence a player sees first is the card's own words and says nothing about
/// the deck: seven in ten of its counted words are on the card, and it names neither the deck
/// nor a commander.
fn reads_back(reason: &str, candidate: &Candidate, brief: &Brief) -> bool {
    let first = first_sentence(reason.trim());
    let lower = first.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_lowercase() && c != '\'')
        .filter(|word| word.len() >= MIN_WORD_CHARS && !STOP.contains(word))
        .collect();
    let commanders: Vec<String> = brief
        .commanders
        .iter()
        .map(|card| card.name.to_lowercase())
        .collect();
    let names_commander = commanders
        .iter()
        .flat_map(|name| name.split(|c: char| !c.is_ascii_lowercase() && c != '\''))
        .filter(|word| word.len() >= MIN_WORD_CHARS)
        .any(|word| words.contains(&word));
    if words.len() < MIN_WORDS || names_commander || found(&ABOUT_THE_DECK, first) {
        return false;
    }
    let card = &candidate.card;
    let on_card = format!("{} {} {}", card.text, card.type_line, card.name).to_lowercase();
    let hits = words
        .iter()
        .filter(|word| on_card.contains(word.strip_suffix('s').unwrap_or(word)))
        .count();
    hits.saturating_mul(10) >= words.len().saturating_mul(7)
}

/// How many sentences `reason` ends: marks a space or the end of the reason follows.
fn sentences(reason: &str) -> usize {
    let mut marks = reason.chars().peekable();
    let mut count = 0_usize;
    while let Some(mark) = marks.next() {
        let ends =
            matches!(mark, '.' | '!' | '?') && marks.peek().is_none_or(|next| next.is_whitespace());
        count = count.saturating_add(usize::from(ends));
    }
    count
}

/// The checks of one Adds run: its deck, its candidate list and every number the model was
/// shown.
#[derive(Debug, Clone)]
pub struct Screen<'run> {
    /// The deck.
    brief: &'run Brief,
    /// The list the model picks from, in the order it was numbered.
    candidates: &'run [Candidate],
    /// Every number the model was shown, as digits and, up to twelve, as a word.
    shown: BTreeSet<String>,
}

impl<'run> Screen<'run> {
    /// The checks for a run that put `candidates` to the model in `user`, the user message
    /// [`prompt::user`] wrote for them. A reason may quote any number in that message or in
    /// the deck as Cuts shows it.
    #[must_use]
    pub fn new(brief: &'run Brief, candidates: &'run [Candidate], user: &str) -> Self {
        let mut shown = checks::shown_numbers(&brief.render());
        shown.extend(checks::shown_numbers(user));
        Self {
            brief,
            candidates,
            shown,
        }
    }

    /// The picks of `answer` that hold up, whole or as far as it has arrived. A pick stands
    /// when it names a candidate, once, with a real reason and charts that exist; quotes no
    /// number the model wasn't shown; doesn't only read the card back; copies a clause that is
    /// on the card; and claims no count the card doesn't raise. The name decides which
    /// candidate a pick means, and a number that disagrees is noted.
    #[must_use]
    pub fn check(&self, answer: &Value) -> Checked {
        let raw: RawAnswer = serde_json::from_value(answer.clone()).unwrap_or_default();
        let mut notes = Vec::new();
        let mut passed: Vec<Add> = Vec::new();
        let mut seen: Vec<usize> = Vec::new();
        for pick in &raw.adds {
            let key = pick.key();
            let said = pick
                .candidate
                .map_or_else(|| "none".to_owned(), |number| number.to_string());
            let Some((place, candidate)) = self
                .candidates
                .iter()
                .enumerate()
                .rev()
                .find(|(_, candidate)| candidate.card.name.to_lowercase() == key)
            else {
                notes.push(format!(
                    "dropped: candidate {said} named {:?}, which is not a candidate",
                    pick.name.as_deref().unwrap_or_default()
                ));
                continue;
            };
            let name = candidate.card.name.as_str();
            let number = prompt::number_of(place);
            if pick.candidate != i64::try_from(number).ok() {
                notes.push(format!(
                    "fixed: said candidate {said} but named {name} ({number})"
                ));
            }
            if seen.contains(&place) {
                notes.push(format!("dropped: {name} picked twice"));
                continue;
            }
            seen.push(place);
            let reason = pick.reason.as_deref().unwrap_or_default().trim();
            if reason.chars().count() < MIN_REASON_CHARS || !reason.contains(' ') {
                notes.push(format!("dropped: {name} has no real reason ({reason:?})"));
                continue;
            }
            let fills = candidates::fills(&candidate.card, self.brief);
            let Some(charts) = self.charts(pick, name, &fills, &mut notes) else {
                continue;
            };
            let (digits, spelled): (Vec<String>, Vec<String>) =
                checks::numbers_not_shown(reason, &self.shown)
                    .into_iter()
                    .partition(|odd| odd.starts_with(|c: char| c.is_ascii_digit()));
            if !digits.is_empty() {
                notes.push(format!(
                    "dropped: {name} quotes a number we did not give: {}",
                    digits.join(", ")
                ));
                continue;
            }
            if !spelled.is_empty() {
                notes.push(format!(
                    "flag: {name} spells a number we did not give: {}",
                    spelled.join(", ")
                ));
            }
            if reads_back(reason, candidate, self.brief) {
                notes.push(format!("dropped: {name} only reads the card back"));
                continue;
            }
            if sentences(reason) > 2 {
                notes.push(format!("flag: {name} runs past two sentences"));
            }
            if reason.contains(['—', '–']) {
                notes.push(format!("flag: {name} has a dash in its reason"));
            }
            passed.push(Add {
                place,
                add: CheckedCut {
                    scryfall_data_id: candidate.card.scryfall_data_id,
                    name: name.to_owned(),
                    reason: reason.to_owned(),
                    charts,
                },
                fills,
                written_in_code: false,
            });
        }
        if passed.len() > PICKS {
            notes.push(format!("trimmed: {} picks to {PICKS}", passed.len()));
            passed.truncate(PICKS);
        }
        // The clause a reason rests on is read from the last pick that names the card.
        passed.retain(|kept| {
            let name = kept.add.name.as_str();
            let quote = raw
                .adds
                .iter()
                .rev()
                .find(|pick| pick.key() == name.to_lowercase())
                .and_then(|pick| pick.card_text.as_deref())
                .unwrap_or_default();
            let card = self.candidates.get(kept.place).map(|listed| &listed.card);
            if !card.is_some_and(|card| checks::is_quoted(card, quote)) {
                notes.push(format!(
                    "quote dropped: {name}: {quote:?} is not in its text"
                ));
                return false;
            }
            if let Some(why) = five::failed_claim(&kept.add.reason, &kept.fills) {
                notes.push(format!("claim dropped: {name} {why}"));
                return false;
            }
            true
        });
        Checked {
            plan: raw.plan.unwrap_or_default().trim().to_owned(),
            passed,
            proposed: raw.adds.len(),
            notes,
        }
    }

    /// The charts a pick names, or `None` when it names one that doesn't exist. No more than
    /// [`MAX_CHARTS`] stand, and the targets chart only for a card that raises a short count.
    fn charts(
        &self,
        pick: &RawAdd,
        name: &str,
        fills: &[TargetKind],
        notes: &mut Vec<String>,
    ) -> Option<Vec<TuneChart>> {
        let named: Vec<String> = pick
            .metrics
            .iter()
            .map(|metric| {
                metric
                    .as_str()
                    .map_or_else(|| metric.to_string(), str::to_lowercase)
            })
            .collect();
        let mut charts: Vec<TuneChart> = Vec::new();
        let mut unknown: Vec<&str> = Vec::new();
        for metric in &named {
            match serde_json::from_value(Value::String(metric.clone())) {
                Ok(chart) => charts.push(chart),
                Err(_) => unknown.push(metric),
            }
        }
        if !unknown.is_empty() {
            notes.push(format!(
                "dropped: {name} named a metric that does not exist: {}",
                unknown.join(", ")
            ));
            return None;
        }
        if charts.len() > MAX_CHARTS {
            notes.push(format!("trimmed: {name} named {} metrics", charts.len()));
            charts.truncate(MAX_CHARTS);
        }
        if fills.is_empty() && charts.contains(&TuneChart::CardTargets) {
            notes.push(format!(
                "trimmed: {name} named the card_targets chart but raises no short count"
            ));
            charts.retain(|chart| *chart != TuneChart::CardTargets);
        }
        Some(charts)
    }

    /// The adds a run shows for a whole `answer`: the first [`SHOWN`] picks that pass, under
    /// the caps on lands, on cards for one count and on creatures of the commander's type; a
    /// place the caps leave empty goes to the first pick they held back; and a place the model
    /// left empty goes to the next candidate in the list's own order that raises a short count
    /// or that the commander's decks play, with a reason written in code.
    #[must_use]
    pub fn choose(&self, answer: &Value) -> Chosen {
        let Checked {
            plan,
            passed,
            proposed,
            mut notes,
        } = self.check(answer);
        if proposed != PICKS {
            notes.push(format!("asked for {PICKS} picks, got {proposed}"));
        }
        let commander_types: Vec<&str> = self
            .brief
            .commanders
            .iter()
            .flat_map(|card| notes::subtypes(&card.type_line))
            .collect();
        let read: Vec<Passed> = passed
            .iter()
            .map(|kept| Passed {
                name: kept.add.name.clone(),
                type_line: self
                    .candidates
                    .get(kept.place)
                    .map(|listed| listed.card.type_line.clone())
                    .unwrap_or_default(),
                fills: kept.fills.clone(),
            })
            .collect();
        let five = five::five(&read, &commander_types);
        notes.extend(five.notes);
        let mut adds: Vec<Add> = five
            .shown
            .iter()
            .filter_map(|place| passed.get(*place).cloned())
            .collect();
        let by_model = adds.len();
        self.fill(&mut adds);
        Chosen {
            plan,
            adds,
            by_model,
            notes,
        }
    }

    /// Fills `adds` up to [`SHOWN`] from the list in its own order, lands left out: a
    /// candidate that raises a short count, with that count as its reason, or one the
    /// commander's decks play.
    fn fill(&self, adds: &mut Vec<Add>) {
        for (place, candidate) in self.candidates.iter().enumerate() {
            if adds.len() >= SHOWN {
                break;
            }
            let card = &candidate.card;
            if adds.iter().any(|shown| shown.add.name == card.name)
                || text::is_land(&card.type_line)
            {
                continue;
            }
            let fills = candidates::fills(card, self.brief);
            let raised = fills
                .first()
                .and_then(|kind| self.brief.target(*kind))
                .map(|target| {
                    format!(
                        "This raises your {} count: you have {} against a target of {}.",
                        target_name(target.kind),
                        target.have,
                        target.target
                    )
                });
            let (reason, charts) = match raised {
                Some(reason) => (reason, vec![TuneChart::CardTargets]),
                None if card.play.is_some() => (OFTEN_RUN.to_owned(), Vec::new()),
                None => continue,
            };
            adds.push(Add {
                place,
                add: CheckedCut {
                    scryfall_data_id: card.scryfall_data_id,
                    name: card.name.clone(),
                    reason,
                    charts,
                },
                fills,
                written_in_code: true,
            });
        }
    }
}
