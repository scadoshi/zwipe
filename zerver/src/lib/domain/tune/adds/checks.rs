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
use crate::domain::tune::text::{Pattern, compile, found};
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

/// The adds an answer still arriving has to show so far.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Arriving {
    /// The adds to show, at most [`SHOWN`], in the order shown.
    pub adds: Vec<Add>,
    /// How many picks the answer held, passed or not.
    pub proposed: usize,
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

/// The charts a pick names, or `None` when it names one that doesn't exist. No more than
/// [`MAX_CHARTS`] stand, and the targets chart only for a card that raises a short count.
fn charts(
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
            let Some(charts) = charts(pick, name, &fills, &mut notes) else {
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
        passed.retain(|kept| self.is_borne_out(&raw, kept, &mut notes));
        Checked {
            plan: raw.plan.unwrap_or_default().trim().to_owned(),
            passed,
            proposed: raw.adds.len(),
            notes,
        }
    }

    /// Whether the clause a kept pick copied is on its card and its reason claims only what
    /// the card does, noting why when not. The clause is read from the last pick of `raw` that
    /// names the card.
    fn is_borne_out(&self, raw: &RawAnswer, kept: &Add, notes: &mut Vec<String>) -> bool {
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
    }

    /// The adds a run can show for `answer` while more of it is still arriving: the first
    /// [`SHOWN`] picks that pass and stay under the caps, in the model's order. A pick the caps
    /// hold back is left out, and no place is filled. Picks added to the end of `answer` only
    /// add to the end of this.
    #[must_use]
    pub fn arriving(&self, answer: &Value) -> Arriving {
        let Checked {
            passed, proposed, ..
        } = self.check(answer);
        let five = five::under_caps(&self.read(&passed), &self.commander_types());
        let adds = five
            .shown
            .iter()
            .filter_map(|place| passed.get(*place).cloned())
            .collect();
        Arriving { adds, proposed }
    }

    /// The creature types of the deck's commanders.
    fn commander_types(&self) -> Vec<&str> {
        self.brief
            .commanders
            .iter()
            .flat_map(|card| notes::subtypes(&card.type_line))
            .collect()
    }

    /// `passed` as the choice of the five reads it.
    fn read(&self, passed: &[Add]) -> Vec<Passed> {
        passed
            .iter()
            .map(|kept| Passed {
                name: kept.add.name.clone(),
                type_line: self
                    .candidates
                    .get(kept.place)
                    .map_or_default(|listed| listed.card.type_line.clone()),
                fills: kept.fills.clone(),
            })
            .collect()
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
        let five = five::five(&self.read(&passed), &self.commander_types());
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
                || candidates::front_is_land(&card.type_line)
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::domain::tune::adds::candidates::tests::fixture_candidates;
    use crate::domain::tune::brief::tests::{fixture_brief, test_card};

    /// A reason that passes every check for any card: it is about the deck, quotes no number
    /// and claims no count.
    const REASON: &str =
        "Your commander doubles its attack trigger, so it does more in every combat here.";

    /// The prototype's isshin list with three lands after it.
    fn candidates() -> Vec<Candidate> {
        let mut list: Vec<Candidate> = fixture_candidates("isshin")
            .into_iter()
            .map(|(candidate, _)| candidate)
            .collect();
        for name in ["Test Land A", "Test Land B", "Test Land C"] {
            list.push(Candidate {
                card: test_card(
                    name,
                    "",
                    "Land",
                    "This land enters tapped unless you control a Mountain.",
                    &[],
                ),
                rank: 1,
                why: "test".to_owned(),
            });
        }
        list
    }

    /// A pick of the candidate `name` with `reason`, its number right and its quote the
    /// longest line of the card.
    fn pick(list: &[Candidate], name: &str, reason: &str) -> Value {
        let (place, candidate) = list
            .iter()
            .enumerate()
            .find(|(_, candidate)| candidate.card.name == name)
            .unwrap_or_else(|| panic!("{name} is not a candidate"));
        let quote = candidate
            .card
            .text
            .lines()
            .max_by_key(|line| line.len())
            .unwrap_or_default();
        json!({
            "candidate": prompt::number_of(place),
            "name": name,
            "card_text": quote,
            "reason": reason,
            "metrics": [],
        })
    }

    /// An answer picking each of `names` with [`REASON`].
    fn answer(list: &[Candidate], names: &[&str]) -> Value {
        let adds: Vec<Value> = names.iter().map(|name| pick(list, name, REASON)).collect();
        json!({ "plan": "Attack with everything.", "adds": adds })
    }

    fn names(adds: &[Add]) -> Vec<&str> {
        adds.iter().map(|add| add.add.name.as_str()).collect()
    }

    #[test]
    fn five_come_out_in_the_models_order_when_enough_pass() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "");
        let picked = [
            "Lightning Greaves",
            "Night's Whisper",
            "Ruinous Ultimatum",
            "Fellwar Stone",
            "Skyknight Vanguard",
            "Path to Exile",
            "Mardu Ascendancy",
            "Reconnaissance",
        ];
        let checked = screen.check(&answer(&list, &picked));
        assert_eq!(names(&checked.passed), picked, "{:?}", checked.notes);
        assert_eq!(checked.proposed, PICKS);
        assert_eq!(checked.notes, Vec::<String>::new());

        let chosen = screen.choose(&answer(&list, &picked));
        assert_eq!(chosen.plan, "Attack with everything.");
        assert_eq!(names(&chosen.adds), &picked[..SHOWN]);
        assert_eq!(chosen.by_model, SHOWN);
        assert!(chosen.adds.iter().all(|add| !add.written_in_code));
        assert_eq!(chosen.adds[0].add.reason, REASON);
        assert_eq!(chosen.adds[1].fills, [TargetKind::Draw]);
        assert_eq!(
            chosen.notes,
            [
                "not shown, past the first five: Path to Exile",
                "not shown, past the first five: Mardu Ascendancy",
                "not shown, past the first five: Reconnaissance",
            ]
        );
    }

    #[test]
    fn a_pick_outside_the_candidates_is_dropped() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "");
        let mut made_up = pick(&list, "Lightning Greaves", REASON);
        made_up["name"] = json!("Sol Ring");
        let mut wrong_number = pick(&list, "Fellwar Stone", REASON);
        wrong_number["candidate"] = json!(201);
        let checked = screen.check(&json!({ "adds": [made_up, wrong_number] }));
        assert_eq!(names(&checked.passed), ["Fellwar Stone"]);
        assert_eq!(checked.proposed, 2);
        assert_eq!(
            checked.notes,
            [
                "dropped: candidate 215 named \"Sol Ring\", which is not a candidate",
                "fixed: said candidate 201 but named Fellwar Stone (228)",
            ]
        );
    }

    #[test]
    fn a_number_the_data_does_not_hold_is_dropped() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "Seen in 6402 lists.");
        let invented = "Your commander makes this trigger twice, which is 9731 damage a turn.";
        let given = "Your commander makes this trigger twice, and 6402 lists agree on it.";
        let checked = screen.check(&json!({ "adds": [
            pick(&list, "Lightning Greaves", invented),
            pick(&list, "Fellwar Stone", given),
        ] }));
        assert_eq!(names(&checked.passed), ["Fellwar Stone"]);
        assert_eq!(
            checked.notes,
            ["dropped: Lightning Greaves quotes a number we did not give: 9731"]
        );
        // The same number is unknown to a run whose prompt never showed it.
        let bare = Screen::new(&brief, &list, "");
        let checked = bare.check(&json!({ "adds": [pick(&list, "Fellwar Stone", given)] }));
        assert_eq!(names(&checked.passed), Vec::<&str>::new());
    }

    #[test]
    fn a_quote_not_on_the_card_is_dropped() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "");
        let mut misquoted = pick(&list, "Lightning Greaves", REASON);
        misquoted["card_text"] = json!("Equipped creature has hexproof and indestructible.");
        let mut unquoted = pick(&list, "Path to Exile", REASON);
        unquoted.as_object_mut().unwrap().remove("card_text");
        let checked = screen.check(&json!({ "adds": [
            misquoted,
            unquoted,
            pick(&list, "Fellwar Stone", REASON),
        ] }));
        assert_eq!(names(&checked.passed), ["Fellwar Stone"]);
        assert_eq!(
            checked.notes,
            [
                "quote dropped: Lightning Greaves: \"Equipped creature has hexproof and \
                 indestructible.\" is not in its text",
                "quote dropped: Path to Exile: \"\" is not in its text",
            ]
        );
    }

    #[test]
    fn a_count_claimed_without_a_fills_line_is_dropped() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "");
        let claim = "This raises your draw count while your commander doubles its trigger.";
        let checked = screen.check(&json!({ "adds": [
            pick(&list, "Lightning Greaves", claim),
            pick(&list, "Night's Whisper", claim),
        ] }));
        assert_eq!(names(&checked.passed), ["Night's Whisper"]);
        assert_eq!(
            checked.notes,
            [
                "claim dropped: Lightning Greaves says the draw count goes up, and the card has no \
              fills line for draw"
            ]
        );
    }

    #[test]
    fn a_play_share_quoted_is_dropped() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "In 41% of decks.");
        let checked = screen.check(&json!({ "adds": [
            pick(&list, "Lightning Greaves", "It is in 41% of lists and your commander wants haste."),
            pick(&list, "Fellwar Stone", "A staple that your commander is glad to see early on."),
            pick(&list, "Path to Exile", REASON),
        ] }));
        assert_eq!(names(&checked.passed), ["Path to Exile"]);
        assert_eq!(
            checked.notes,
            [
                "claim dropped: Lightning Greaves quotes the play share or says other decks play it",
                "claim dropped: Fellwar Stone quotes the play share or says other decks play it",
            ]
        );
    }

    #[test]
    fn the_caps_hold() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "");
        let rest = ["Lightning Greaves", "Fellwar Stone", "Path to Exile"];
        let cases = [
            (
                ["Test Land A", "Test Land B", "Test Land C"],
                "held back, a third land: Test Land C",
            ),
            (
                ["Night's Whisper", "Phyrexian Arena", "Tectonic Giant"],
                "held back, a third card for draw: Tectonic Giant",
            ),
            (
                [
                    "Skyknight Vanguard",
                    "Voice of Victory",
                    "Myrel, Shield of Argive",
                ],
                "held back, a third card sharing the commander's creature type: Myrel, Shield of \
                 Argive",
            ),
        ];
        for (three, note) in cases {
            let picked = [&three[..], &rest[..]].concat();
            let chosen = screen.choose(&answer(&list, &picked));
            let shown = [&three[..2], &rest[..]].concat();
            assert_eq!(names(&chosen.adds), shown, "{note}");
            assert_eq!(chosen.by_model, SHOWN, "{note}");
            assert!(
                chosen.notes.iter().any(|made| made == note),
                "{:?}",
                chosen.notes
            );
        }
    }

    #[test]
    fn a_pick_shown_while_the_answer_arrives_keeps_its_place_to_the_end() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "");
        let cases: [&[&str]; 2] = [
            &[
                "Test Land A",
                "Test Land B",
                "Test Land C",
                "Lightning Greaves",
                "Fellwar Stone",
                "Path to Exile",
            ],
            &[
                "Test Land A",
                "Test Land B",
                "Test Land C",
                "Lightning Greaves",
            ],
        ];
        for picked in cases {
            let mut shown: Vec<String> = Vec::new();
            for arrived in 1..=picked.len() {
                let arriving = screen.arriving(&answer(&list, &picked[..arrived]));
                let now: Vec<String> = names(&arriving.adds)
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                assert_eq!(arriving.proposed, arrived);
                assert_eq!(
                    now.get(..shown.len()),
                    Some(shown.as_slice()),
                    "after {arrived} picks nothing shown has moved or gone"
                );
                assert!(
                    !now.iter().any(|name| name == "Test Land C"),
                    "a third land is held back, not shown: {now:?}"
                );
                shown = now;
            }
            let chosen = screen.choose(&answer(&list, picked));
            let ended = names(&chosen.adds);
            assert_eq!(
                ended.get(..shown.len()),
                Some(
                    shown
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .as_slice()
                ),
                "the end only fills the places after what was shown"
            );
        }
    }

    #[test]
    fn a_held_back_pick_fills_a_place_the_caps_leave_empty() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let screen = Screen::new(&brief, &list, "");
        let picked = [
            "Night's Whisper",
            "Phyrexian Arena",
            "Tectonic Giant",
            "Lightning Greaves",
        ];
        let chosen = screen.choose(&answer(&list, &picked));
        assert_eq!(
            names(&chosen.adds),
            [
                "Night's Whisper",
                "Phyrexian Arena",
                "Lightning Greaves",
                "Tectonic Giant",
                "Commissar Severina Raine",
            ]
        );
        assert_eq!(chosen.by_model, 4);
        let filled = &chosen.adds[4];
        assert!(filled.written_in_code);
        assert_eq!(filled.place, 0);
        assert_eq!(
            filled.add.reason,
            "This raises your draw count: you have 4 against a target of 10."
        );
        assert_eq!(filled.add.charts, [TuneChart::CardTargets]);
        assert_eq!(
            chosen.notes,
            [
                "asked for 8 picks, got 4",
                "held back, a third card for draw: Tectonic Giant",
            ]
        );
    }

    #[test]
    fn an_empty_answer_comes_back_with_the_prototypes_five() {
        let brief = fixture_brief("isshin");
        let list = candidates();
        let chosen = Screen::new(&brief, &list, "").choose(&json!({}));
        assert_eq!(
            names(&chosen.adds),
            [
                "Commissar Severina Raine",
                "Zurgo Stormrender",
                "Breena, the Demagogue",
                "Audacious Thief",
                "Tectonic Giant",
            ]
        );
        assert_eq!(chosen.by_model, 0);
        assert!(chosen.adds.iter().all(|add| add.written_in_code));
    }
}
