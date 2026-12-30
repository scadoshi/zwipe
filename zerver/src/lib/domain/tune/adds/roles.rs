//! Role tags tested against a card's own words.
//!
//! The app tags cards with the jobs it counts. A wipe, draw or ramp tag whose card says nothing
//! of the kind fills no count and isn't shown to the model. The tests lean toward keeping a tag.

use regex::Regex;

use crate::domain::tune::text::{Pattern, compile, found};

/// The role tag of a board wipe.
pub const WIPE: &str = "wipe";
/// The role tag of card draw.
pub const DRAW: &str = "draw";
/// The role tag of ramp.
pub const RAMP: &str = "ramp";

/// A sentence that names every creature, permanent or planeswalker, or every player.
static MASS: Pattern = Pattern::new(|| {
    compile(
        r"(?i)\b(?:all|each|every)\b[^.\n]*\b(?:creatures?|permanents?|planeswalkers?)\b|\bcreatures (?:your opponents|you don't) control get [-−]|\beach (?:player|opponent) sacrifices",
    )
});

/// A sentence that removes or shrinks something.
static ACT: Pattern = Pattern::new(|| {
    compile(
        r"(?i)\b(?:destroy|exile|sacrifice|return|shuffle)s?\b|\bdamage\b|[-−](?:\d+|X)/[-−](?:\d+|X)|[-−]1/[-−]1 counters?|\bloses? all abilities|\bowners?' (?:hands?|librar)",
    )
});

/// A sentence that falls on one player's side only.
static ONE_SIDED: Pattern = Pattern::new(|| {
    compile(
        r"(?i)(?:that player|target player|target opponent|defending player|that opponent) controls",
    )
});

/// Words a card that draws, or stands in for drawing, has.
static DRAWS: Pattern = Pattern::new(|| {
    compile(
        r"(?i)\bdraw|\bcycling\b|\bmonarch\b|\binitiative\b|\binto your hand\b|\byou may (?:play|cast)\b|\bconnive|\binvestigate|\bclue\b",
    )
});

/// Words a card that makes mana, finds lands or cuts costs has.
static RAMPS: Pattern = Pattern::new(|| {
    compile(
        r"(?i)\bmana\b|\badd\b|\b(?:Plains|Island|Swamp|Mountain|Forest)\b|\buntap\b|\badd \{|\blands?\b|\btreasure|\bcosts? [^.\n]*less\b|\bwithout paying",
    )
});

/// Reminder text with no parentheses inside it.
static REMINDER: Pattern = Pattern::new(|| compile(r"\([^()]*\)"));

/// A line that opens with the overload keyword.
static OVERLOAD: Pattern = Pattern::new(|| compile(r"(?mi)^overload\b"));

/// The word an overloaded spell reads as "each".
static TARGET: Pattern = Pattern::new(|| compile(r"(?i)\btarget\b"));

/// `text` with every match of `pattern` replaced by `with`.
fn replaced(pattern: &Pattern, text: &str, with: &str) -> String {
    pattern.as_ref().map_or_else(
        || text.to_owned(),
        |regex: &Regex| regex.replace_all(text, with).into_owned(),
    )
}

/// Whether a card with rules `text` does the job `role` says. Only [`WIPE`], [`DRAW`] and
/// [`RAMP`] are tested; every other tag holds.
///
/// A wipe has one sentence, reminder text aside, that names all of something, acts on it and
/// isn't one player's side only. An overloaded spell is read with "target" as "each" too.
#[must_use]
pub fn role_holds(role: &str, text: &str) -> bool {
    match role {
        WIPE => {
            let mut plain = replaced(&REMINDER, text, "");
            if found(&OVERLOAD, text) {
                let overloaded = replaced(&TARGET, &plain, "each");
                plain.push('\n');
                plain.push_str(&overloaded);
            }
            plain.split_inclusive(['.', '\n']).any(|sentence| {
                found(&MASS, sentence) && found(&ACT, sentence) && !found(&ONE_SIDED, sentence)
            })
        }
        DRAW => found(&DRAWS, text),
        RAMP => found(&RAMPS, text),
        _ => true,
    }
}

/// The tags of `roles` that `text` bears out, then the tags taken away, each in its own order.
#[must_use]
pub fn checked_roles(roles: &[String], text: &str) -> (Vec<String>, Vec<String>) {
    roles
        .iter()
        .cloned()
        .partition(|role| role_holds(role, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wipe_tag_holds_only_for_a_card_that_sweeps_every_side() {
        let holds = [
            "Destroy all creatures. They can't be regenerated.",
            "Each player sacrifices six creatures.",
            "All creatures get -2/-2 until end of turn.",
            "Return target nonland permanent you don't control to its owner's hand.\nOverload {4}{U}{U} (You may cast this spell for its overload cost. If you do, change \"target\" in its text to \"each.\")",
        ];
        for text in holds {
            assert!(role_holds(WIPE, text), "{text}");
        }
        let fails = [
            "Nonbasic lands are Mountains.",
            "Flying\nWhenever this creature deals combat damage to a player, it deals that much damage to each creature that player controls.",
            "Destroy target creature. (Each creature is a permanent.)",
        ];
        for text in fails {
            assert!(!role_holds(WIPE, text), "{text}");
        }
    }

    #[test]
    fn draw_and_ramp_tags_need_a_word_of_the_job_and_other_tags_always_hold() {
        assert!(role_holds(DRAW, "Whenever you attack, investigate."));
        assert!(!role_holds(DRAW, "Flying, vigilance"));
        assert!(role_holds(RAMP, "{T}: Add {C}{C}."));
        assert!(role_holds(
            RAMP,
            "Creature spells you cast cost {1} less to cast."
        ));
        assert!(!role_holds(RAMP, "Flying, vigilance"));
        assert!(role_holds("removal", "Flying, vigilance"));
    }

    #[test]
    fn checked_roles_keep_their_order_and_name_what_was_taken_away() {
        let roles = ["ramp", "wipe", "tokens"].map(str::to_owned);
        let (kept, lost) = checked_roles(&roles, "{T}: Add {G}.");
        assert_eq!(kept, ["ramp", "tokens"]);
        assert_eq!(lost, ["wipe"]);
    }
}
