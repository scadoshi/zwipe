//! What the model is told about one candidate: the fact lines above its text.

use std::fmt::Write as _;

use crate::domain::tune::adds::candidates::{self, Candidate};
use crate::domain::tune::brief::{self, Brief, target_name};
use crate::domain::tune::notes::{self, Facts};

/// The synergy from which a card is played far more with this commander than elsewhere.
const FAR_MORE_SYNERGY: f64 = 0.20;

/// How the notes of a card in the deck begin when they make no sense for a card outside it:
/// a role's count as a ground to cut, a group of near-identical cards, copies of one name and
/// the deck card's own play rate.
const DECK_ONLY: [&str; 7] = [
    "ramp count:",
    "draw count:",
    "removal count:",
    "wipe count:",
    "group note",
    "same-name",
    "play fact",
];

/// What a count fact tells a model that is weighing a cut, which a pick has no use for.
const WEIGH_IT: &str = ". Whether that is many is for you to weigh, but do not call it few or rare without this number in view";

/// How the note of a creature type shared with the deck begins on a card in the deck.
const SHARES: &str = "shares a creature type with the deck: ";

/// How it begins on a candidate, which isn't one of the deck's creatures.
const WOULD_SHARE: &str = "would share a creature type with the deck, which has: ";

/// The whole percent of the commander's decks that play a card, a half to the even number.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share of decks is between 0 and 1, so the percent is a small whole number"
)]
fn percent(rate: f64) -> u32 {
    (100.0 * rate).round_ties_even().max(0.0) as u32
}

/// The fact lines of one candidate for the deck in `brief`, whose facts are `facts`: a fills
/// line for each count under its target the card would raise, the play fact where the
/// commander's decks play it, then the notes a card of the deck carries, without the ones that
/// only fit a card already in it.
#[must_use]
pub fn facts_for(candidate: &Candidate, brief: &Brief, facts: &Facts) -> Vec<String> {
    let card = &candidate.card;
    let mut lines = Vec::new();
    for kind in candidates::fills(card, brief) {
        let Some(target) = brief.target(kind) else {
            continue;
        };
        let have = i64::try_from(target.have).unwrap_or(i64::MAX);
        lines.push(format!(
            "fills: {}. The deck has {have} against a target of {}, {} short",
            target_name(kind),
            target.target,
            i64::from(target.target).saturating_sub(have)
        ));
    }
    if let Some(play) = card.play {
        let more = if play.synergy >= FAR_MORE_SYNERGY {
            ", far more often than other decks that could run it"
        } else {
            ""
        };
        lines.push(format!(
            "play fact: played in {}% of decks with this commander{more}",
            percent(candidates::rate(play))
        ));
    }
    for note in notes::notes_for(card, brief, facts) {
        if DECK_ONLY.iter().any(|start| note.starts_with(start)) {
            continue;
        }
        let note = note.replace(WEIGH_IT, "");
        lines.push(match note.strip_prefix(SHARES) {
            Some(types) => format!("{WOULD_SHARE}{types}"),
            None => note,
        });
    }
    lines
}

/// A candidate as the model reads it: its number, name, cost, type, size and roles on one
/// line, its fact lines one to a line, then its rules text.
#[must_use]
pub fn candidate_lines(
    candidate: &Candidate,
    number: usize,
    brief: &Brief,
    facts: &Facts,
) -> String {
    let card = &candidate.card;
    let cost = if card.cost.is_empty() {
        "no cost"
    } else {
        card.cost.as_str()
    };
    let mut lines = format!(
        "candidate {number}: {} | {cost} | {}",
        card.name, card.type_line
    );
    if let Some(size) = &card.size {
        let _ = write!(lines, " | {size}");
    }
    if !card.roles.is_empty() {
        let _ = write!(lines, " | roles: {}", card.roles.join(", "));
    }
    lines.push('\n');
    for fact in facts_for(candidate, brief, facts) {
        lines.push_str(&fact);
        lines.push('\n');
    }
    lines.push_str(&brief::numbered_text(&card.text));
    lines
}
