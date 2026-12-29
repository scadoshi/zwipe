//! What a card's text says mechanically, as fact lines: the deck's own count of whatever the
//! card counts or rewards, the parts of it that are a choice, and who an "each opponent" effect
//! falls on. Also the deck's highest mana values, said once for the whole deck.

use std::sync::LazyLock;

use regex::{Match, Regex};

use crate::domain::tune::abilities;
use crate::domain::tune::brief::{Brief, BriefCard};
use crate::domain::tune::text::{self, Pattern};

/// Fewest of a thing in the deck for its count to be worth a line.
pub const COUNT_MIN: u32 = 8;

/// Fewest creatures for a card that counts creatures to carry the deck's count.
const CREATURE_COUNT_MIN: u32 = 20;

/// Most cards the highest mana values line names.
pub const MOST_DEAREST: usize = 6;

/// The place, counted from the dearest card, whose mana value is the least the highest mana
/// values line names.
pub const DEAREST_PLACES: usize = 3;

/// The role slug of a card that makes tokens.
const TOKENS_ROLE: &str = "tokens";

/// A thing a card's text can count or reward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    /// Legendary creatures.
    LegendaryCreature,
    /// Artifacts.
    Artifact,
    /// Enchantments.
    Enchantment,
    /// Instants and sorceries.
    InstantOrSorcery,
    /// Spells that aren't creatures.
    NoncreatureSpell,
    /// Creatures.
    Creature,
    /// Planeswalkers.
    Planeswalker,
    /// Equipment.
    Equipment,
    /// Vehicles.
    Vehicle,
    /// Cards that make tokens.
    TokenMaker,
}

impl Counted {
    /// Every counted thing, in the order a card's text is read for them.
    pub const ALL: [Self; 10] = [
        Self::LegendaryCreature,
        Self::Artifact,
        Self::Enchantment,
        Self::InstantOrSorcery,
        Self::NoncreatureSpell,
        Self::Creature,
        Self::Planeswalker,
        Self::Equipment,
        Self::Vehicle,
        Self::TokenMaker,
    ];

    /// The thing in the plural, as a fact line names it.
    fn plural(self) -> &'static str {
        match self {
            Self::LegendaryCreature => "legendary creatures",
            Self::Artifact => "artifacts",
            Self::Enchantment => "enchantments",
            Self::InstantOrSorcery => "instants and sorceries",
            Self::NoncreatureSpell => "noncreature spells",
            Self::Creature => "creatures",
            Self::Planeswalker => "planeswalkers",
            Self::Equipment => "Equipment",
            Self::Vehicle => "Vehicles",
            Self::TokenMaker => "cards that make tokens",
        }
    }

    /// The text that counts or rewards the thing.
    fn source(self) -> &'static str {
        match self {
            Self::LegendaryCreature => r"(?i)\blegendary creatures?\b",
            Self::Artifact => {
                r"(?i)\b(?:for each|number of|whenever (?:an?|another|one or more)|three or more|if you control (?:an?|\w+ or more)) (?:other )?(?:nontoken )?artifacts?\b|\bartifacts? (?:and/or|and|or) enchantments? you control\b|\bmetalcraft\b|\baffinity for artifacts\b|\bwhenever you cast an artifact spell"
            }
            Self::Enchantment => {
                r"(?i)\b(?:for each|number of|whenever (?:an?|another|one or more)) (?:other )?(?:nontoken )?(?:Aura|enchantment)s?\b|\bartifacts? (?:and/or|and|or) enchantments? you control\b|\bconstellation\b|\bwhenever you cast an enchantment spell"
            }
            Self::InstantOrSorcery => {
                r"(?i)\binstant (?:or|and) sorcery\b|\binstants? and sorcer(?:y|ies)\b|\bmagecraft\b"
            }
            Self::NoncreatureSpell => {
                r"(?i)\bwhenever you cast a noncreature spell\b|\bnoncreature spells? you cast\b|\bprowess\b"
            }
            Self::Creature => {
                r"(?i)\b(?:for each|number of) (?:other )?(?:attacking )?creatures? you control\b|\bwhenever you cast a creature spell\b|\bcreature spells you cast\b|\bwhenever (?:a|another) (?:nontoken )?creature (?:you control )?enters\b"
            }
            Self::Planeswalker => {
                r"(?i)\bloyalty abilit|\bplaneswalkers? you control\b|\bfor each planeswalker\b"
            }
            Self::Equipment => {
                r"(?i)\b(?:for each|number of|whenever an?) Equipment\b|\bequipped creatures? you control\b"
            }
            Self::Vehicle => {
                r"(?i)\bVehicles? you control\b|\bfor each Vehicle\b|\bwhenever (?:a|another) Vehicle\b"
            }
            Self::TokenMaker => {
                r"(?i)\bfor each (?:creature )?token you control\b|\bif you created a token this turn\b|\bwhenever (?:you create|one or more) (?:a |creature )?tokens?\b|\btokens? you control\b|\bcreature tokens? (?:you control|enters?)\b|\bpopulate\b"
            }
        }
    }

    /// What may not follow the text for it to count: a legendary creature card or spell is a
    /// card in hand, and a creature entering under an opponent isn't the deck's.
    fn not_before(self) -> &'static [&'static str] {
        match self {
            Self::LegendaryCreature => &[" card", " spell"],
            Self::Creature => &[" under an opponent"],
            Self::Artifact
            | Self::Enchantment
            | Self::InstantOrSorcery
            | Self::NoncreatureSpell
            | Self::Planeswalker
            | Self::Equipment
            | Self::Vehicle
            | Self::TokenMaker => &[],
        }
    }

    /// Whether a card with this type line and these roles is one of the thing.
    fn is(self, type_line: &str, roles: &[String]) -> bool {
        let types = text::card_types(text::front(type_line));
        match self {
            Self::LegendaryCreature => types.contains("Legendary") && types.contains("Creature"),
            Self::Artifact => types.contains("Artifact"),
            Self::Enchantment => types.contains("Enchantment"),
            Self::InstantOrSorcery => types.contains("Instant") || types.contains("Sorcery"),
            Self::NoncreatureSpell => !types.contains("Creature") && !types.contains("Land"),
            Self::Creature => types.contains("Creature"),
            Self::Planeswalker => types.contains("Planeswalker"),
            // Read before the dash, where a subtype never is, so neither is ever counted: the
            // measured prompt had no Equipment or Vehicle count.
            Self::Equipment => types.contains("Equipment"),
            Self::Vehicle => types.contains("Vehicle"),
            Self::TokenMaker => roles.iter().any(|role| role == TOKENS_ROLE),
        }
    }
}

/// Each counted thing's pattern, in [`Counted::ALL`]'s order.
static COUNTED: LazyLock<Vec<(Counted, Regex)>> = LazyLock::new(|| {
    Counted::ALL
        .into_iter()
        .filter_map(|counted| Some((counted, text::compile(counted.source())?)))
        .collect()
});

/// A keyword whose cost is an extra the player may skip, with what the extra buys.
const OPTIONAL_COSTS: [(&str, &str); 15] = [
    ("kicker", "The kicked part is an extra"),
    ("multikicker", "Each kick is an extra"),
    ("buyback", "Getting it back to hand is an extra"),
    ("entwine", "Having both modes is an extra"),
    ("escalate", "Each mode past the first is an extra"),
    ("overload", "Hitting everything is an extra"),
    ("replicate", "Each copy is an extra"),
    ("strive", "Each target past the first is an extra"),
    ("bargain", "The bargained part is an extra"),
    ("casualty", "The copy is an extra"),
    ("offspring", "The token copy is an extra"),
    ("squad", "Each token copy is an extra"),
    ("gift", "The gift and what it unlocks are an extra"),
    ("cleave", "The cleave version is an extra"),
    ("conspire", "The copy is an extra"),
];

/// A line that opens with one of [`OPTIONAL_COSTS`], and the cost after it.
static OPTIONAL_COST: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?mi)^(kicker|multikicker|buyback|entwine|escalate|overload|replicate|strive|bargain|casualty|offspring|squad|gift|cleave|conspire)\b ?—? ?([^\n(]*)",
    )
});

/// A cost or a step the card lets its player skip.
static MAY_COST: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)\byou may (?:pay|sacrifice|discard|exile|return|put|tap|reveal|remove|have)\b[^.\n]*",
    )
});

/// An effect counted once for each of several players.
static EACH_OPPONENT: Pattern = LazyLock::new(|| {
    text::compile(r"(?i)\b(?:for each opponent|each opponent|each other player|for each player)\b")
});

/// A card that asks its player to name a creature type.
static CHOOSES_A_TYPE: Pattern = LazyLock::new(|| text::compile(r"(?i)choose a creature type"));

/// How many of each counted thing the deck holds, every copy and the commanders included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    counts: Vec<(Counted, u32)>,
    /// Whether a commander is a legendary creature.
    legendary_commander: bool,
}

impl Counts {
    /// The counts of the deck in `brief`. A commander counts once.
    #[must_use]
    pub fn of(brief: &Brief) -> Self {
        let counts = Counted::ALL
            .into_iter()
            .map(|counted| {
                let cards = brief
                    .cards
                    .iter()
                    .filter(|card| counted.is(&card.type_line, &card.roles))
                    .map(|card| card.quantity)
                    .fold(0_u32, u32::saturating_add);
                let commanders = brief
                    .commanders
                    .iter()
                    .filter(|commander| counted.is(&commander.type_line, &commander.roles))
                    .count();
                (
                    counted,
                    cards.saturating_add(u32::try_from(commanders).unwrap_or(u32::MAX)),
                )
            })
            .collect();
        Self {
            counts,
            legendary_commander: brief
                .commanders
                .iter()
                .any(|commander| Counted::LegendaryCreature.is(&commander.type_line, &[])),
        }
    }

    /// How many of `counted` the deck holds.
    #[must_use]
    pub fn get(&self, counted: Counted) -> u32 {
        self.counts
            .iter()
            .find(|(known, _)| *known == counted)
            .map_or(0, |(_, count)| *count)
    }
}

/// The first match of `pattern` in `text` that none of `not_before` follows.
fn find_unless_followed<'text>(
    pattern: &Regex,
    text: &'text str,
    not_before: &[&str],
) -> Option<Match<'text>> {
    pattern.find_iter(text).find(|found| {
        let after = text.get(found.end()..).unwrap_or_default().to_lowercase();
        not_before.iter().all(|next| !after.starts_with(next))
    })
}

/// The text facts for `card` in a deck with `counts`, whose creature types are `types`, most
/// common first. In order: a count fact for the narrowest thing the card counts that the deck
/// has [`COUNT_MIN`] of, a count fact for the type the player would name, a choice note for a
/// keyword cost or a "you may" part, and a multiplayer note.
#[must_use]
pub fn text_facts(card: &BriefCard, counts: &Counts, types: &[(String, u32)]) -> Vec<String> {
    let plain = text::plain(&card.name, &card.text);
    let mut facts = Vec::new();

    let mut said: Option<(Counted, u32, usize)> = None;
    for (counted, pattern) in COUNTED.iter() {
        let have = counts.get(*counted);
        let enough =
            have >= COUNT_MIN && !(*counted == Counted::Creature && have < CREATURE_COUNT_MIN);
        let Some(found) = find_unless_followed(pattern, &plain, counted.not_before()) else {
            continue;
        };
        if !enough {
            continue;
        }
        // The narrower thing wins: creatures only when nothing else is counted, then the
        // larger count, then the one read first.
        let rank = |counted: Counted, have: u32| (counted != Counted::Creature, have);
        if said.is_none_or(|(best, most, _)| rank(*counted, have) > rank(best, most)) {
            said = Some((*counted, have, found.start()));
        }
    }
    if let Some((counted, have, at)) = said {
        let more = if counted == Counted::LegendaryCreature && counts.legendary_commander {
            ", your commander among them"
        } else {
            ""
        };
        let what = counted.plural();
        facts.push(format!(
            "count fact: this card counts or rewards {what} (\"{}\"), and this deck has {have} {what}{more}. Whether that is many is for you to weigh, but do not call it few or rare without this number in view",
            abilities::sentence(&plain, at)
        ));
    }

    let creatures = counts.get(Counted::Creature);
    if text::found(&CHOOSES_A_TYPE, &plain)
        && creatures > 0
        && let Some((name, count)) = types.first()
        && *count >= COUNT_MIN
    {
        facts.push(format!(
            "count fact: you would name {name}: {count} of this deck's {} creatures have the type {name}, commander included, so a one-type limit leaves few of them out",
            creatures.max(*count)
        ));
    }

    let optional = OPTIONAL_COST
        .as_ref()
        .and_then(|optional| optional.captures(&plain));
    let may = MAY_COST.as_ref().and_then(|may| may.find(&plain));
    if let Some(optional) = optional {
        let keyword = optional
            .get(1)
            .map_or("", |found| found.as_str())
            .to_lowercase();
        let cost = optional.get(2).map_or("", |found| found.as_str()).trim();
        let extra = OPTIONAL_COSTS
            .iter()
            .find(|(known, _)| *known == keyword)
            .map_or("", |(_, extra)| extra);
        let cost = if cost.is_empty() {
            String::new()
        } else {
            format!(" {cost}")
        };
        facts.push(format!(
            "choice note: {keyword}{cost} is optional. {extra} you pay for only when you want it; without it the card costs its printed cost and still does the rest of its text"
        ));
    } else if let Some(may) = may {
        facts.push(format!(
            "choice note: \"{}\" says \"you may\", so that part is your choice each time and never forced on you",
            abilities::sentence(&plain, may.start())
        ));
    }

    let each = EACH_OPPONENT.as_ref().and_then(|each| each.find(&plain));
    if let Some(each) = each
        && !text::is_land(text::front(&card.type_line))
    {
        let words = each.as_str().to_lowercase();
        let whose = if words == "for each player" {
            "every player, you included"
        } else {
            "your opponents and not you"
        };
        facts.push(format!(
            "multiplayer note: \"{words}\" means {whose}. Commander starts with three opponents, so read \"{}\" as counted three times, not once",
            abilities::sentence(&plain, each.start())
        ));
    }
    facts
}

/// The deck's highest mana values as one line for its numbers: the nonland cards that cost at
/// least what the one in place [`DEAREST_PLACES`] costs, [`MOST_DEAREST`] names at most, and
/// which value alone is the deck's most expensive. `None` for a deck with no nonland card.
#[must_use]
pub fn highest_mana_values(brief: &Brief) -> Option<String> {
    let mut spells: Vec<&BriefCard> = brief
        .cards
        .iter()
        .filter(|card| !text::is_land(text::front(&card.type_line)))
        .collect();
    spells.sort_by(|a, b| {
        b.mana_value
            .total_cmp(&a.mana_value)
            .then_with(|| a.name.cmp(&b.name))
    });
    let last_place = DEAREST_PLACES
        .saturating_sub(1)
        .min(spells.len().checked_sub(1)?);
    let floor = spells.get(last_place)?.mana_value;
    let top: Vec<&BriefCard> = spells
        .into_iter()
        .filter(|card| card.mana_value >= floor)
        .take(MOST_DEAREST)
        .collect();
    let names: Vec<String> = top
        .iter()
        .map(|card| format!("{} {}", card.name, whole(card.mana_value)))
        .collect();
    Some(format!(
        "highest mana values in the deck: {}. Only a card at {} is the deck's most expensive card",
        names.join(", "),
        whole(top.first()?.mana_value)
    ))
}

/// A mana value without its fraction, as a card shows it.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a mana value is a small number; the cast saturates and drops the half of a half-mana card"
)]
pub(crate) fn whole(mana_value: f64) -> i64 {
    mana_value as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No text fact.
    const NONE: [String; 0] = [];
    use crate::domain::tune::brief::tests::{prototype_brief, test_card};

    fn counts(pairs: &[(Counted, u32)]) -> Counts {
        Counts {
            counts: pairs.to_vec(),
            legendary_commander: true,
        }
    }

    fn facts(type_line: &str, text: &str, counts: &Counts) -> Vec<String> {
        text_facts(
            &test_card("Test Card", "{2}", type_line, text, &[]),
            counts,
            &[],
        )
    }

    #[test]
    fn every_pattern_compiles() {
        assert_eq!(COUNTED.len(), Counted::ALL.len());
        for pattern in [&OPTIONAL_COST, &MAY_COST, &EACH_OPPONENT, &CHOOSES_A_TYPE] {
            assert!(pattern.is_some());
        }
    }

    #[test]
    fn a_card_that_counts_something_carries_the_decks_own_count() {
        let deck = counts(&[(Counted::Artifact, 14), (Counted::Creature, 30)]);
        assert_eq!(
            facts(
                "Creature — Construct",
                "Affinity for artifacts\nFlying",
                &deck
            ),
            [
                "count fact: this card counts or rewards artifacts (\"Affinity for artifacts\"), and this deck has 14 artifacts. Whether that is many is for you to weigh, but do not call it few or rare without this number in view"
            ]
        );
        // Under eight of the thing is not news.
        let few = counts(&[(Counted::Artifact, 7)]);
        assert_eq!(
            facts("Artifact", "Metalcraft — {T}: Draw a card.", &few),
            NONE
        );
    }

    #[test]
    fn the_narrower_thing_is_said_and_creatures_only_from_twenty() {
        let deck = counts(&[(Counted::Creature, 30), (Counted::TokenMaker, 9)]);
        let both = facts(
            "Enchantment",
            "Creatures you control get +1/+1 for each creature you control.\nWhenever you create a token, draw a card.",
            &deck,
        );
        assert_eq!(both.len(), 1);
        assert!(both[0].contains("cards that make tokens"), "{both:?}");
        let nineteen = counts(&[(Counted::Creature, 19)]);
        assert_eq!(
            facts(
                "Sorcery",
                "Draw a card for each creature you control.",
                &nineteen
            ),
            NONE
        );
        let twenty = counts(&[(Counted::Creature, 20)]);
        assert_eq!(
            facts(
                "Sorcery",
                "Draw a card for each creature you control.",
                &twenty
            )
            .len(),
            1
        );
    }

    #[test]
    fn a_legendary_creature_card_in_hand_and_a_creature_entering_for_an_opponent_do_not_count() {
        let deck = counts(&[(Counted::LegendaryCreature, 12), (Counted::Creature, 30)]);
        assert_eq!(
            facts(
                "Sorcery",
                "Reveal a legendary creature card from your hand.",
                &deck
            ),
            NONE
        );
        assert_eq!(
            facts(
                "Enchantment",
                "Whenever a creature enters under an opponent's control, you gain 1 life.",
                &deck
            ),
            NONE
        );
        let legends = facts(
            "Artifact",
            "Legendary creatures you control have haste.",
            &deck,
        );
        assert!(
            legends[0].contains("this deck has 12 legendary creatures, your commander among them"),
            "{legends:?}"
        );
    }

    #[test]
    fn a_keyword_cost_is_an_extra_and_a_you_may_part_is_a_choice() {
        let none = counts(&[]);
        assert_eq!(
            facts("Instant", "Kicker {2}{B}\nDestroy target creature.", &none),
            [
                "choice note: kicker {2}{B} is optional. The kicked part is an extra you pay for only when you want it; without it the card costs its printed cost and still does the rest of its text"
            ]
        );
        assert_eq!(
            facts(
                "Creature — Human",
                "When Test Card enters, you may sacrifice a creature. If you do, draw two cards.",
                &none
            ),
            [
                "choice note: \"When ~ enters, you may sacrifice a creature. If you do, draw two cards.\" says \"you may\", so that part is your choice each time and never forced on you"
            ]
        );
    }

    #[test]
    fn each_opponent_is_three_players_and_each_player_includes_you() {
        let none = counts(&[]);
        let drain = facts("Sorcery", "Each opponent loses 2 life.", &none);
        assert_eq!(
            drain,
            [
                "multiplayer note: \"each opponent\" means your opponents and not you. Commander starts with three opponents, so read \"Each opponent loses 2 life.\" as counted three times, not once"
            ]
        );
        let all = facts("Sorcery", "Draw a card for each player.", &none);
        assert!(
            all[0].contains("means every player, you included"),
            "{all:?}"
        );
        assert_eq!(
            facts("Land", "{T}: Each opponent loses 1 life.", &none),
            NONE
        );
    }

    #[test]
    fn the_type_the_player_would_name_comes_with_its_share_of_the_creatures() {
        let deck = counts(&[(Counted::Creature, 24)]);
        let card = test_card(
            "Banner",
            "{3}",
            "Artifact",
            "As Banner enters, choose a creature type.",
            &[],
        );
        let types = [("Samurai".to_owned(), 11)];
        assert_eq!(
            text_facts(&card, &deck, &types),
            [
                "count fact: you would name Samurai: 11 of this deck's 24 creatures have the type Samurai, commander included, so a one-type limit leaves few of them out"
            ]
        );
        assert_eq!(text_facts(&card, &deck, &[("Samurai".to_owned(), 7)]), NONE);
    }

    #[test]
    fn the_highest_mana_values_are_the_top_three_places_with_ties() {
        let mut brief = prototype_brief();
        let card = |name: &str, mana_value: f64| BriefCard {
            mana_value,
            ..test_card(name, "", "Sorcery", "", &[])
        };
        brief.cards = vec![
            card("Two", 2.0),
            card("Seven", 7.0),
            card("Six B", 6.0),
            card("Six A", 6.0),
            card("Five", 5.0),
            BriefCard {
                mana_value: 9.0,
                ..test_card("A Land", "", "Land", "", &[])
            },
        ];
        assert_eq!(
            highest_mana_values(&brief).unwrap(),
            "highest mana values in the deck: Seven 7, Six A 6, Six B 6. Only a card at 7 is the deck's most expensive card"
        );
        brief.cards.clear();
        assert_eq!(highest_mana_values(&brief), None);
    }
}
