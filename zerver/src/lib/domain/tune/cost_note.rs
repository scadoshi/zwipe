//! How a card is usually paid for when that isn't its printed mana cost.
//!
//! A model reading `{8}{R}` calls the card nine mana whatever its next line says, so the ways
//! around a printed cost are found here and handed over as one line.

use std::sync::LazyLock;

use regex::{Captures, Regex};

/// What every note opens with.
const PREFIX: &str = "cost note: not always its printed cost. ";

/// A keyword on a line of its own, alone or in a comma list, up to the keyword.
const KEYWORD_LINE: &str = r"(?mi)^(?:[\w' ]+, )*";

/// One way around a printed cost: the text that shows it and the words that say it.
struct Pattern {
    /// Finds the wording on the card.
    found_by: Regex,
    /// Says the cost in plain words, from what was found.
    said_as: fn(&Captures<'_>) -> String,
}

/// Writes a pattern's note from what it matched.
type Note = fn(&Captures<'_>) -> String;

/// The capture group `at` as text, empty when it took no part in the match.
fn group<'text>(found: &Captures<'text>, at: usize) -> &'text str {
    found.get(at).map_or("", |group| group.as_str())
}

/// Every pattern, in the order their notes are listed.
static PATTERNS: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    let sources: [(String, Note); 7] = [
        (format!(r"{KEYWORD_LINE}affinity for (\w+)"), |found| {
            format!("affinity: costs 1 less for each of your {}", group(found, 1))
        }),
        (format!(r"{KEYWORD_LINE}improvise\b"), |_| {
            "improvise: your artifacts can be tapped to help pay".to_owned()
        }),
        (format!(r"{KEYWORD_LINE}convoke\b"), |_| {
            "convoke: your creatures can be tapped to help pay".to_owned()
        }),
        (format!(r"{KEYWORD_LINE}delve\b"), |_| {
            "delve: cards in your graveyard can help pay".to_owned()
        }),
        (
            r"(?i)this spell costs (\{[^ ]+\}) less to cast (for each [^.]+|if [^.]+)".to_owned(),
            |found| format!("costs {} less {}", group(found, 1), group(found, 2)),
        ),
        (
            r"(?mi)^(evoke|prototype|foretell|plot|suspend|madness|dash|blitz|bestow|morph|disguise|warp|emerge)[ —]*(\{[^ \n]+\})"
                .to_owned(),
            |found| {
                format!(
                    "{}: can also be cast for {}",
                    group(found, 1).to_lowercase(),
                    group(found, 2)
                )
            },
        ),
        (
            r"(?i)rather than pay this spell's mana cost|cast this spell without paying its mana cost"
                .to_owned(),
            |_| "can be cast without paying its mana cost when its own condition is met".to_owned(),
        ),
    ];
    sources
        .into_iter()
        .filter_map(|(source, said_as)| {
            Regex::new(&source)
                .ok()
                .map(|found_by| Pattern { found_by, said_as })
        })
        .collect()
});

/// Reminder text, which repeats a keyword in other words.
static REMINDER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\([^)]*\)").ok());

/// One line on how the card with rules text `text` is really paid for, or `None` when its
/// printed cost is the whole story. Each way is listed once, in a fixed order.
#[must_use]
pub fn cost_note(text: &str) -> Option<String> {
    let plain = REMINDER
        .as_ref()
        .map_or_else(|| text.into(), |reminder| reminder.replace_all(text, ""));
    let mut notes: Vec<String> = Vec::new();
    for pattern in PATTERNS.iter() {
        if let Some(found) = pattern.found_by.captures(&plain) {
            let note = (pattern.said_as)(&found);
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
    }
    (!notes.is_empty()).then(|| format!("{PREFIX}{}", notes.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str) -> String {
        cost_note(text).unwrap_or_default()
    }

    #[test]
    fn every_pattern_compiles() {
        assert_eq!(PATTERNS.len(), 7);
        assert!(REMINDER.is_some());
    }

    #[test]
    fn affinity_names_what_it_counts() {
        assert_eq!(
            note(
                "Affinity for artifacts (This spell costs {1} less to cast for each artifact you control.)\nFlying"
            ),
            format!("{PREFIX}affinity: costs 1 less for each of your artifacts")
        );
    }

    #[test]
    fn improvise_convoke_and_delve_each_get_their_line() {
        assert_eq!(
            note("Improvise\nDraw three cards."),
            format!("{PREFIX}improvise: your artifacts can be tapped to help pay")
        );
        assert_eq!(
            note("Flash, convoke\nDestroy target creature."),
            format!("{PREFIX}convoke: your creatures can be tapped to help pay")
        );
        assert_eq!(
            note(
                "Delve (Each card you exile from your graveyard while casting this spell pays for {1}.)\nDraw three cards."
            ),
            format!("{PREFIX}delve: cards in your graveyard can help pay")
        );
    }

    #[test]
    fn a_keyword_inside_a_sentence_is_not_a_cost() {
        assert_eq!(cost_note("Creature spells you cast have convoke."), None);
        assert_eq!(cost_note("Flying\nWhen this enters, draw a card."), None);
    }

    #[test]
    fn costs_less_carries_its_amount_and_condition() {
        assert_eq!(
            note("This spell costs {1} less to cast for each creature you control.\nTrample"),
            format!("{PREFIX}costs {{1}} less for each creature you control")
        );
        assert_eq!(
            note(
                "This spell costs {2} less to cast if it targets a tapped creature.\nDestroy target creature."
            ),
            format!("{PREFIX}costs {{2}} less if it targets a tapped creature")
        );
    }

    #[test]
    fn an_alternative_cost_keyword_names_its_cost() {
        assert_eq!(
            note("Flying\nEvoke {1}{U}"),
            format!("{PREFIX}evoke: can also be cast for {{1}}{{U}}")
        );
        assert_eq!(
            note("Foretell {1}{W} (During your turn, you may pay {2} and exile this card.)"),
            format!("{PREFIX}foretell: can also be cast for {{1}}{{W}}")
        );
        assert_eq!(
            note("Prototype {2}{B} — 3/2"),
            format!("{PREFIX}prototype: can also be cast for {{2}}{{B}}")
        );
        assert_eq!(
            note("Emerge—{6}{G}"),
            format!("{PREFIX}emerge: can also be cast for {{6}}{{G}}")
        );
    }

    #[test]
    fn a_free_cast_is_noted() {
        assert_eq!(
            note(
                "If you control a commander, you may cast this spell without paying its mana cost."
            ),
            format!(
                "{PREFIX}can be cast without paying its mana cost when its own condition is met"
            )
        );
        assert_eq!(
            note(
                "You may exile a blue card from your hand rather than pay this spell's mana cost."
            ),
            format!(
                "{PREFIX}can be cast without paying its mana cost when its own condition is met"
            )
        );
    }

    #[test]
    fn reminder_text_adds_nothing_and_several_ways_join_in_order() {
        assert_eq!(
            note(
                "Affinity for artifacts (This spell costs {1} less to cast for each artifact you control.)\nImprovise"
            ),
            format!(
                "{PREFIX}affinity: costs 1 less for each of your artifacts; improvise: your artifacts can be tapped to help pay"
            )
        );
    }
}
