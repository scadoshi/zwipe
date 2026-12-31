//! What a pick's reason may claim, and which picks a player sees.

use std::sync::LazyLock;

use regex::Regex;
use zwipe_core::domain::deck::TargetKind;

use crate::domain::tune::adds::candidates;
use crate::domain::tune::adds::prompt::SHOWN;
use crate::domain::tune::brief::target_name;
use crate::domain::tune::text::{self, Pattern, compile, found};

/// Most lands among the adds shown.
pub const MAX_LANDS: usize = 2;
/// Most adds shown that raise the same count.
pub const MAX_SAME_TARGET: usize = 2;
/// Most creatures shown that share a creature type with the commander.
pub const MAX_COMMANDER_TYPE: usize = 2;

/// The words a reason calls each count by.
const COUNT_WORDS: [(TargetKind, &str); 5] = [
    (TargetKind::Lands, r"lands?"),
    (TargetKind::Ramp, r"ramp"),
    (TargetKind::Draw, r"(?:card )?draw"),
    (TargetKind::Removal, r"removal"),
    (TargetKind::Wipes, r"(?:board )?wipes?|sweepers?"),
];

/// A reason saying a count goes up, for each count. Read against the reason in lowercase.
static RAISES: LazyLock<Vec<(TargetKind, Option<Regex>)>> = LazyLock::new(|| {
    const GAP: &str = r"(?:count|target|gap|shortfall|short)";
    let raises = |word: &str| {
        compile(&format!(
            r"\b(?:{word}) {GAP}\b|\b{GAP}\w* (?:on|of|in) (?:{word})\b|\bshort (?:on|of) (?:{word})\b|\b(?:raises?|lifts?|adds? to|closes?|fills?|helps?) (?:your |the |that )?(?:{word})\b"
        ))
    };
    COUNT_WORDS
        .iter()
        .map(|(kind, word)| (*kind, raises(word)))
        .collect()
});

/// A reason that quotes the play share or leans on what other decks play.
static SHARE: Pattern = Pattern::new(|| {
    compile(
        r"(?i)\d+ ?%|\bpercent\b|\bother decks\b|\bdecks (?:with|built around|that run) this commander\b|\bmost \w+ decks\b|\bpopular\b|\bstaple\b",
    )
});

/// Why `reason` fails for a candidate that raises `fills`, or `None` when it stands: it says a
/// count goes up that the candidate doesn't raise, or it gives the play share as the reason.
#[must_use]
pub fn failed_claim(reason: &str, fills: &[TargetKind]) -> Option<String> {
    let low = reason.to_lowercase();
    let unfilled = RAISES.iter().find(|(kind, raises)| {
        !fills.contains(kind) && raises.as_ref().is_some_and(|raises| raises.is_match(&low))
    });
    if let Some((kind, _)) = unfilled {
        let key = target_name(*kind);
        return Some(format!(
            "says the {key} count goes up, and the card has no fills line for {key}"
        ));
    }
    found(&SHARE, reason).then(|| "quotes the play share or says other decks play it".to_owned())
}

/// A pick that passed the code's checks, as the choice of the five reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passed {
    /// The candidate's name.
    pub name: String,
    /// Its type line.
    pub type_line: String,
    /// The under-target counts it would raise.
    pub fills: Vec<TargetKind>,
}

/// The picks a player sees.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Five {
    /// Places in the list of passed picks, in the order shown.
    pub shown: Vec<usize>,
    /// What was held back or left over, for the run's notes.
    pub notes: Vec<String>,
}

/// Chooses at most [`SHOWN`] of `passed`, which is in the model's order: the first that pass,
/// skipping a third land, a third card for the same count and a third creature sharing one of
/// `commander_types`. A place the caps would leave empty goes to the first pick held back.
#[must_use]
pub fn five(passed: &[Passed], commander_types: &[&str]) -> Five {
    let mut chosen = under_caps(passed, commander_types);
    let room = SHOWN.saturating_sub(chosen.shown.len());
    let waiting: Vec<usize> = (0..passed.len())
        .filter(|place| !chosen.shown.contains(place))
        .take(room)
        .collect();
    chosen.shown.extend(waiting);
    chosen
}

/// The first [`SHOWN`] of `passed` that the caps let through, in the model's order, with no
/// place given to a pick held back. More picks after `passed` only ever add to the end of
/// what this chooses, so it is what a run can show while its answer is still arriving.
#[must_use]
pub fn under_caps(passed: &[Passed], commander_types: &[&str]) -> Five {
    let mut chosen = Five::default();
    let (mut lands, mut tribe) = (0_usize, 0_usize);
    let mut per_target: Vec<TargetKind> = Vec::new();
    let raised = |per_target: &[TargetKind], kind: TargetKind| {
        per_target.iter().filter(|seen| **seen == kind).count()
    };
    for (place, pick) in passed.iter().enumerate() {
        let name = &pick.name;
        if chosen.shown.len() >= SHOWN {
            chosen
                .notes
                .push(format!("not shown, past the first five: {name}"));
            continue;
        }
        let land = candidates::front_is_land(&pick.type_line);
        let shares = text::is_creature(&pick.type_line)
            && text::subtypes(&pick.type_line)
                .iter()
                .any(|subtype| commander_types.contains(subtype));
        let full = pick
            .fills
            .iter()
            .find(|kind| raised(&per_target, **kind) >= MAX_SAME_TARGET);
        if land && lands >= MAX_LANDS {
            chosen
                .notes
                .push(format!("held back, a third land: {name}"));
        } else if let Some(kind) = full {
            let key = target_name(*kind);
            chosen
                .notes
                .push(format!("held back, a third card for {key}: {name}"));
        } else if shares && tribe >= MAX_COMMANDER_TYPE {
            chosen.notes.push(format!(
                "held back, a third card sharing the commander's creature type: {name}"
            ));
        } else {
            lands = lands.saturating_add(usize::from(land));
            tribe = tribe.saturating_add(usize::from(shares));
            per_target.extend(&pick.fills);
            chosen.shown.push(place);
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(name: &str, type_line: &str, fills: &[TargetKind]) -> Passed {
        Passed {
            name: name.to_owned(),
            type_line: type_line.to_owned(),
            fills: fills.to_vec(),
        }
    }

    fn names(passed: &[Passed], five: &Five) -> Vec<String> {
        five.shown
            .iter()
            .map(|place| passed[*place].name.clone())
            .collect()
    }

    #[test]
    fn a_third_land_count_or_commander_type_is_held_back_for_the_next_pick() {
        let passed = [
            pick("Land 1", "Land", &[TargetKind::Lands]),
            pick("Land 2", "Land", &[TargetKind::Lands]),
            pick("Land 3", "Land", &[]),
            pick("Draw 1", "Sorcery", &[TargetKind::Draw]),
            pick("Draw 2", "Instant", &[TargetKind::Draw]),
            pick("Draw 3", "Enchantment", &[TargetKind::Draw]),
            pick("Plain", "Artifact", &[]),
        ];
        let chosen = five(&passed, &[]);
        assert_eq!(
            names(&passed, &chosen),
            ["Land 1", "Land 2", "Draw 1", "Draw 2", "Plain"]
        );
        assert_eq!(
            chosen.notes,
            [
                "held back, a third land: Land 3",
                "held back, a third card for draw: Draw 3"
            ]
        );

        let tribe = [
            pick("Fish 1", "Creature — Merfolk Wizard", &[]),
            pick("Fish 2", "Legendary Creature — Merfolk", &[]),
            pick("Fish 3", "Creature — Merfolk", &[]),
            pick("Not a creature", "Kindred Instant — Merfolk", &[]),
            pick("Bird", "Creature — Bird", &[]),
            pick("Rock", "Artifact", &[]),
        ];
        let chosen = five(&tribe, &["Merfolk", "Noble"]);
        assert_eq!(
            names(&tribe, &chosen),
            ["Fish 1", "Fish 2", "Not a creature", "Bird", "Rock"]
        );
    }

    #[test]
    fn a_held_back_pick_fills_a_place_the_caps_would_leave_empty() {
        let passed = [
            pick("Land 1", "Land", &[]),
            pick("Land 2", "Land", &[]),
            pick("Land 3", "Land", &[]),
            pick("Rock", "Artifact", &[TargetKind::Ramp]),
            pick("Land 4", "Land", &[]),
        ];
        let chosen = five(&passed, &[]);
        assert_eq!(
            names(&passed, &chosen),
            ["Land 1", "Land 2", "Rock", "Land 3", "Land 4"]
        );
        assert_eq!(five(&passed[..2], &[]).shown, [0, 1]);
    }

    #[test]
    fn a_reason_may_not_raise_a_count_the_card_does_not_fill_or_quote_the_play_share() {
        let no_fill = "This raises your ramp count toward its target.";
        assert_eq!(
            failed_claim(no_fill, &[]).as_deref(),
            Some("says the ramp count goes up, and the card has no fills line for ramp")
        );
        assert_eq!(failed_claim(no_fill, &[TargetKind::Ramp]), None);
        for reason in [
            "You are short on card draw and this refills your hand.",
            "It helps your removal while your commander attacks.",
            "A board wipe count this low leaves you open.",
        ] {
            assert!(failed_claim(reason, &[]).is_some(), "{reason}");
        }
        for reason in [
            "Played in 41% of these decks.",
            "A staple here.",
            "Most Isshin decks run it.",
        ] {
            assert_eq!(
                failed_claim(reason, &[TargetKind::Ramp]).as_deref(),
                Some("quotes the play share or says other decks play it"),
                "{reason}"
            );
        }
        let stands = "Your commander doubles its attack trigger, so you draw two cards.";
        assert_eq!(failed_claim(stands, &[]), None);
    }
}
