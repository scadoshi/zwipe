//! Facts about a card the code can see and a model tends to miss, written as one line each
//! above the card's text: its real cost, its modes, its role's count against the deck's target,
//! and the creature types it shares with the deck.

use std::sync::LazyLock;

use regex::Regex;
use zwipe_core::domain::deck::{TargetKind, TargetRole};

use crate::domain::tune::abilities::{self, CommanderAbilities};
use crate::domain::tune::brief::{Brief, BriefCard, BriefCommander, TargetSource};
use crate::domain::tune::flags::{self, CommanderType, Mono};
use crate::domain::tune::groups::{self, Group};
use crate::domain::tune::text_facts::{self, Counts};
use crate::domain::tune::{aim, cost_note, reminders};

/// Fewest creatures of one type for the deck to count as having that type.
const MIN_OF_A_TYPE: u32 = 4;

/// Highest mana value at which ramp counts as early.
const EARLY_RAMP_MANA_VALUE: f64 = 2.0;

/// A card that lets its player pick among modes.
static MODES: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\bchoose (one|two|three|one or more|one or both|up to \w+)\b ?[—-]").ok()
});

/// A card that asks its player to name a creature type.
static CHOOSES_A_TYPE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)choose a creature type").ok());

/// The subtypes on a type line: the words after its dash.
#[must_use]
pub fn subtypes(type_line: &str) -> Vec<&str> {
    type_line
        .split_once('—')
        .map_or_default(|(_, subtypes)| subtypes.split_whitespace().collect())
}

/// Whether a type line is a creature's: it says Creature before any dash.
fn is_creature(type_line: &str) -> bool {
    type_line
        .split('—')
        .next()
        .is_some_and(|types| types.contains("Creature"))
}

/// The creature types four or more of the deck's creatures have, the command zone
/// included, with how many have each: most first, and among equals the type met first.
#[must_use]
pub fn creature_types(brief: &Brief) -> Vec<(String, u32)> {
    let mut counts: Vec<(String, u32)> = Vec::new();
    let cards = brief
        .cards
        .iter()
        .map(|card| (card.type_line.as_str(), card.quantity));
    let commanders = brief
        .commanders
        .iter()
        .map(|card| (card.type_line.as_str(), 1));
    for (type_line, quantity) in cards.chain(commanders) {
        if !is_creature(type_line) {
            continue;
        }
        for subtype in subtypes(type_line) {
            match counts.iter_mut().find(|(name, _)| name == subtype) {
                Some((_, count)) => *count = count.saturating_add(quantity),
                None => counts.push((subtype.to_owned(), quantity)),
            }
        }
    }
    counts.retain(|(_, count)| *count >= MIN_OF_A_TYPE);
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counts
}

/// The deck's colors in WUBRG order, read from the mana symbols in the command zone's costs
/// and text, or `colorless`.
#[must_use]
pub fn colors(brief: &Brief) -> String {
    let shown: Vec<String> = brief
        .commanders
        .iter()
        .map(|card| format!("{} {}", card.cost, card.text))
        .collect();
    let shown = shown.join(" ");
    let colors: String = ['W', 'U', 'B', 'R', 'G']
        .into_iter()
        .filter(|color| {
            shown.contains(&format!("{{{color}")) || shown.contains(&format!("/{color}}}"))
        })
        .collect();
    if colors.is_empty() {
        "colorless".to_owned()
    } else {
        colors
    }
}

/// What the code works out about a whole deck, once, for its cards' note lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    /// The deck's creature types, as [`creature_types`] gives them.
    pub types: Vec<(String, u32)>,
    /// The deck's one color and its counts, for a deck of one color.
    pub mono: Option<Mono>,
    /// The creature types the commanders' own text names.
    pub commander_types: Vec<CommanderType>,
    /// The commander the plan leans on, when there is one.
    pub leaned_on: Option<BriefCommander>,
    /// What each commander is and which of its abilities a card could reuse.
    pub abilities: Vec<CommanderAbilities>,
    /// The deck's groups of near-identical cards.
    pub groups: Vec<Group>,
    /// How many of the deck's cards make tokens.
    pub token_makers: usize,
    /// What the text facts need, for a prompt that carries them: the deck's count of each
    /// thing a card can count.
    pub counts: Option<Counts>,
    /// The deck's highest mana values as one line, for a prompt that carries the text facts.
    pub highest: Option<String>,
}

impl Facts {
    /// The facts of the deck in `brief`, for a prompt that reads the whole deck.
    #[must_use]
    pub fn of(brief: &Brief) -> Self {
        Self {
            types: creature_types(brief),
            mono: flags::mono(brief),
            commander_types: flags::commander_types(brief),
            leaned_on: flags::leaned_on(brief).cloned(),
            abilities: abilities::commander_abilities(brief),
            groups: groups::groups(brief),
            token_makers: aim::token_makers(brief),
            counts: None,
            highest: None,
        }
    }

    /// The facts of the deck in `brief` with what a shortlist's prompt adds: the text facts on
    /// each card and the deck's highest mana values.
    #[must_use]
    pub fn with_text_facts(brief: &Brief) -> Self {
        Self {
            counts: Some(Counts::of(brief)),
            highest: text_facts::highest_mana_values(brief),
            ..Self::of(brief)
        }
    }

    /// The deck-level lines of the metrics block, each after a line break: the deck's one
    /// color, the creature types its commanders' text uses, and its highest mana values.
    #[must_use]
    pub fn deck_lines(&self) -> String {
        let mut lines = String::new();
        if let Some(mono) = &self.mono {
            lines = format!(
                "\nmono-color: every colored card is {}; {} of the {} lands are {}s ({} basic)",
                mono.word, mono.typed, mono.lands, mono.basic, mono.basics
            );
        }
        if !self.commander_types.is_empty() {
            let does: Vec<&str> = self
                .commander_types
                .iter()
                .map(|named| named.does.as_str())
                .collect();
            lines = format!(
                "{lines}\ncreature types the commander's own text uses: {}",
                does.join("; ")
            );
        }
        if let Some(highest) = &self.highest {
            lines = format!("{lines}\n{highest}");
        }
        lines
    }
}

/// The note lines for `card` in the deck of `brief`, whose facts are `facts`. In order: the
/// cost note, the mode note, a count against its target for each role that has one, the early
/// ramp note, the creature types the card shares with the deck, the deck's creature types its
/// text names, and the deck's largest type when the card asks for one. Then the fact lines:
/// mono-color, same-name, commander type, commander, champion, commander ability and aim, and
/// where `facts` hold the deck's counts the text facts. Then the keyword reminders, and last the
/// group note of a near-identical card.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one note after another in the order the brief lists them"
)]
pub fn notes_for(card: &BriefCard, brief: &Brief, facts: &Facts) -> Vec<String> {
    let types = facts.types.as_slice();
    let mut notes = Vec::new();
    if !card.cost.is_empty()
        && let Some(note) = cost_note::cost_note(&card.text)
    {
        notes.push(note);
    }
    if MODES
        .as_ref()
        .is_some_and(|modes| modes.is_match(&card.text))
    {
        notes.push(
            "mode note: you choose which modes happen each time; a drawback in one mode is avoided by not choosing it"
                .to_owned(),
        );
    }
    for role in &card.roles {
        let target = TargetRole::ALL
            .into_iter()
            .find(|target| target.card_role().to_string() == *role)
            .and_then(|target| brief.target(TargetKind::from(target)));
        if let Some(target) = target {
            let have = i64::try_from(target.have).unwrap_or(i64::MAX);
            let state = match have.cmp(&i64::from(target.target)) {
                std::cmp::Ordering::Greater => "over target",
                std::cmp::Ordering::Equal => "at target",
                std::cmp::Ordering::Less => "under target",
            };
            notes.push(match target.source {
                TargetSource::Player => format!(
                    "{role} count: the deck has {} against the player's own target of {}, {state}",
                    target.have, target.target
                ),
                TargetSource::Default => format!(
                    "{role} count: the deck has {}. The player set no {role} target; the format default is {}, which is not a reason to cut on its own",
                    target.have, target.target
                ),
            });
        }
    }
    if card.roles.iter().any(|role| role == "ramp")
        && card.mana_value <= EARLY_RAMP_MANA_VALUE
        && !card.type_line.contains("Land")
    {
        notes
            .push("early ramp: at this cost it speeds the deck up from the first turns".to_owned());
    }
    let listed = |found: &[&(String, u32)]| {
        found
            .iter()
            .map(|(name, count)| format!("{count} {name}"))
            .collect::<Vec<String>>()
            .join(", ")
    };
    let own = if is_creature(&card.type_line) {
        subtypes(&card.type_line)
    } else {
        Vec::new()
    };
    let shared: Vec<&(String, u32)> = own
        .iter()
        .filter_map(|subtype| types.iter().find(|(name, _)| name == subtype))
        .collect();
    if !shared.is_empty() {
        notes.push(format!(
            "shares a creature type with the deck: {}",
            listed(&shared)
        ));
    }
    let named: Vec<&(String, u32)> = types
        .iter()
        .filter(|(name, _)| !shared.iter().any(|(mine, _)| mine == name))
        .filter(|(name, _)| names_type(&card.text, name))
        .collect();
    if !named.is_empty() {
        notes.push(format!(
            "its text names a creature type the deck has: {}",
            listed(&named)
        ));
    }
    if let Some((name, count)) = types.first()
        && CHOOSES_A_TYPE
            .as_ref()
            .is_some_and(|chooses| chooses.is_match(&card.text))
    {
        notes.push(format!(
            "you choose the creature type: the deck's largest is {count} {name}"
        ));
    }
    notes.extend(
        facts
            .mono
            .as_ref()
            .and_then(|mono| flags::mono_note(card, mono)),
    );
    notes.extend(flags::same_name_note(card, brief));
    notes.extend(flags::commander_type_note(
        card,
        brief,
        &facts.commander_types,
    ));
    notes.extend(
        facts
            .leaned_on
            .as_ref()
            .and_then(|commander| flags::commander_gear_note(card, commander)),
    );
    notes.extend(flags::champion_note(card, brief, &facts.commander_types));
    notes.extend(
        abilities::ability_facts(&card.name, &card.text, &facts.abilities)
            .into_iter()
            .map(|(_, line)| line),
    );
    notes.extend(aim::aim_facts(card, facts.token_makers));
    if let Some(counts) = &facts.counts {
        notes.extend(text_facts::text_facts(card, counts, &facts.types));
    }
    notes.extend(reminders::reminder_notes(card));
    notes.extend(facts.groups.iter().find_map(|group| group.note(&card.name)));
    notes
}

/// Whether `text` names the creature type `name` as a word of its own, alone or with an `s`.
fn names_type(text: &str, name: &str) -> bool {
    Regex::new(&format!(r"\b{}s?\b", regex::escape(name))).is_ok_and(|named| named.is_match(text))
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::domain::tune::brief::tests::prototype_brief;

    fn card(cost: &str, mana_value: f64, type_line: &str, text: &str, roles: &[&str]) -> BriefCard {
        BriefCard {
            scryfall_data_id: Uuid::nil(),
            name: "Test Card".to_owned(),
            cost: cost.to_owned(),
            mana_value,
            type_line: type_line.to_owned(),
            text: text.to_owned(),
            roles: roles.iter().map(ToString::to_string).collect(),
            quantity: 1,
            played_in_percent: None,
            play: None,
            size: None,
        }
    }

    fn notes(card: &BriefCard) -> Vec<String> {
        let brief = prototype_brief();
        notes_for(card, &brief, &Facts::of(&brief))
    }

    #[test]
    fn the_prototype_deck_has_two_creature_types_and_three_colors() {
        let brief = prototype_brief();
        assert_eq!(
            creature_types(&brief),
            [("Human".to_owned(), 11), ("Soldier".to_owned(), 4)]
        );
        assert_eq!(colors(&brief), "WBR");
    }

    #[test]
    fn colors_read_hybrid_symbols_and_the_text_and_fall_back_to_colorless() {
        let mut brief = prototype_brief();
        brief.commanders[0].cost = "{2}{G/U}".to_owned();
        brief.commanders[0].text = "{B/P}: Draw a card.".to_owned();
        assert_eq!(colors(&brief), "UBG");
        brief.commanders[0].cost = "{4}".to_owned();
        brief.commanders[0].text = String::new();
        assert_eq!(colors(&brief), "colorless");
        brief.commanders.clear();
        assert_eq!(colors(&brief), "colorless");
    }

    #[test]
    fn subtypes_are_the_words_after_the_dash() {
        assert_eq!(
            subtypes("Legendary Creature — Human Samurai"),
            ["Human", "Samurai"]
        );
        assert_eq!(subtypes("Instant").len(), 0);
    }

    #[test]
    fn a_type_counts_copies_and_the_commander_and_needs_four() {
        let mut brief = prototype_brief();
        brief.cards.truncate(1);
        brief.cards[0].type_line = "Creature — Samurai Fox".to_owned();
        brief.cards[0].quantity = 3;
        assert_eq!(creature_types(&brief), [("Samurai".to_owned(), 4)]);
        brief.cards[0].type_line = "Kindred Enchantment — Samurai".to_owned();
        assert_eq!(creature_types(&brief).len(), 0, "only creatures count");
    }

    #[test]
    fn a_card_with_nothing_to_note_has_no_notes() {
        let plain = card(
            "{1}{R}",
            2.0,
            "Instant",
            "Deal 3 damage to any target.",
            &["burn"],
        );
        assert_eq!(notes(&plain).len(), 0);
    }

    #[test]
    fn the_cost_note_needs_a_cost() {
        let text = "Convoke\nDraw two cards.";
        assert_eq!(
            notes(&card("{4}{W}", 5.0, "Sorcery", text, &[])),
            [
                "cost note: not always its printed cost. convoke: your creatures can be tapped to help pay"
            ]
        );
        assert_eq!(notes(&card("", 0.0, "Sorcery", text, &[])).len(), 0);
    }

    #[test]
    fn the_mode_note_marks_a_choice_of_modes() {
        let mode_note = "mode note: you choose which modes happen each time; a drawback in one mode is avoided by not choosing it";
        for text in [
            "Choose one —\n• Destroy target artifact.\n• Each player discards a card.",
            "Choose one or both -\n• A\n• B",
            "choose up to two —\n• A\n• B",
        ] {
            assert_eq!(
                notes(&card("{1}{B}", 2.0, "Instant", text, &[])),
                [mode_note],
                "{text}"
            );
        }
        let no_modes = card(
            "{1}{B}",
            2.0,
            "Instant",
            "Choose one of your creatures. It grows.",
            &[],
        );
        assert_eq!(notes(&no_modes).len(), 0);
    }

    #[test]
    fn a_role_with_a_target_carries_its_count() {
        // The prototype deck: ramp 18 of 10, draw 4 of 10, removal 13 of 8, wipes 2 of 3.
        let roles = ["tokens", "draw", "removal", "wipe"];
        assert_eq!(
            notes(&card("{3}{W}", 4.0, "Sorcery", "Text.", &roles)),
            [
                "draw count: the deck has 4. The player set no draw target; the format default is 10, which is not a reason to cut on its own",
                "removal count: the deck has 13. The player set no removal target; the format default is 8, which is not a reason to cut on its own",
                "wipe count: the deck has 2. The player set no wipe target; the format default is 3, which is not a reason to cut on its own",
            ]
        );
        let mut brief = prototype_brief();
        brief
            .metrics
            .card_targets
            .retain(|target| target.kind != TargetKind::Draw);
        let wipes = brief
            .metrics
            .card_targets
            .iter_mut()
            .find(|target| target.kind == TargetKind::Wipes)
            .unwrap();
        wipes.target = 2;
        wipes.source = TargetSource::Player;
        assert_eq!(
            notes_for(
                &card("{3}{W}", 4.0, "Sorcery", "Text.", &["draw", "wipe"]),
                &brief,
                &Facts {
                    types: Vec::new(),
                    ..Facts::of(&brief)
                }
            ),
            ["wipe count: the deck has 2 against the player's own target of 2, at target"],
            "a role whose target is off has no count"
        );
    }

    #[test]
    fn cheap_nonland_ramp_is_early_ramp() {
        let count = "ramp count: the deck has 18. The player set no ramp target; the format default is 10, which is not a reason to cut on its own";
        let early = "early ramp: at this cost it speeds the deck up from the first turns";
        assert_eq!(
            notes(&card("{2}", 2.0, "Artifact", "{T}: Add {C}.", &["ramp"])),
            [count, early]
        );
        assert_eq!(
            notes(&card("{3}", 3.0, "Artifact", "{T}: Add {C}.", &["ramp"])),
            [count]
        );
        assert_eq!(
            notes(&card("", 0.0, "Land", "{T}: Add {C}{C}.", &["ramp"])),
            [count]
        );
    }

    #[test]
    fn a_creature_shares_the_decks_types_and_text_can_name_them() {
        let soldier = card(
            "{W}",
            1.0,
            "Creature — Soldier Human Cat",
            "Other Humans you control get +1/+1.",
            &[],
        );
        assert_eq!(
            notes(&soldier),
            ["shares a creature type with the deck: 4 Soldier, 11 Human"],
            "in the card's own order, and a shared type isn't also named"
        );
        let anthem = card(
            "{1}{W}",
            2.0,
            "Enchantment — Human",
            "Soldiers and Human creatures you control have vigilance. Inhuman acts.",
            &[],
        );
        assert_eq!(
            notes(&anthem),
            ["its text names a creature type the deck has: 11 Human, 4 Soldier"],
            "a subtype on a noncreature isn't shared"
        );
        let unrelated = card(
            "{1}{W}",
            2.0,
            "Creature — Cat",
            "Inhumans and soldiers beware.",
            &[],
        );
        assert_eq!(
            notes(&unrelated).len(),
            0,
            "whole words in the card's own case"
        );
    }

    #[test]
    fn a_card_that_asks_for_a_creature_type_is_told_the_largest() {
        let banner = card(
            "{3}",
            3.0,
            "Artifact",
            "As this enters, choose a creature type.",
            &[],
        );
        assert_eq!(
            notes(&banner),
            ["you choose the creature type: the deck's largest is 11 Human"]
        );
        let brief = prototype_brief();
        let no_types = Facts {
            types: Vec::new(),
            ..Facts::of(&brief)
        };
        assert_eq!(notes_for(&banner, &brief, &no_types).len(), 0);
    }
}
