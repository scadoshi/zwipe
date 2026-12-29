//! Hard flags: ways a deck uses a card that the code can prove from rules text and counts,
//! written as fact lines above the card. A model reading the deck tends to miss each of these
//! and then cut the card for doing nothing here.

use std::sync::LazyLock;

use regex::Regex;

use crate::domain::tune::brief::{Brief, BriefCard, BriefCommander};
use crate::domain::tune::notes;
use crate::domain::tune::text::{self, Pattern};

/// The five colors: mana symbol, color word and basic land type.
const COLORS: [(char, &str, &str); 5] = [
    ('W', "white", "Plains"),
    ('U', "blue", "Island"),
    ('B', "black", "Swamp"),
    ('R', "red", "Mountain"),
    ('G', "green", "Forest"),
];

/// Creature types whose plural is not the type with `s` or `es`.
const IRREGULAR: [(&str, &str); 12] = [
    ("Elf", "Elves"),
    ("Dwarf", "Dwarves"),
    ("Wolf", "Wolves"),
    ("Werewolf", "Werewolves"),
    ("Thief", "Thieves"),
    ("Ally", "Allies"),
    ("Mercenary", "Mercenaries"),
    ("Fungus", "Fungi"),
    ("Fairy", "Fairies"),
    ("Harpy", "Harpies"),
    ("Pegasus", "Pegasi"),
    ("Octopus", "Octopuses"),
];

/// Subtypes a creature's type line can carry that are not creature types.
const NOT_CREATURE_TYPES: [&str; 12] = [
    "Equipment",
    "Vehicle",
    "Aura",
    "Saga",
    "Food",
    "Treasure",
    "Clue",
    "Shrine",
    "Class",
    "Room",
    "Time",
    "Fortification",
];

/// The game's creature types. A type printed on one of the deck's own creatures counts as well,
/// so a type newer than this list is still found in the deck that plays it.
const CREATURE_TYPES: [&str; 304] = [
    "Advisor",
    "Aetherborn",
    "Alien",
    "Ally",
    "Angel",
    "Antelope",
    "Ape",
    "Archer",
    "Archon",
    "Armadillo",
    "Army",
    "Artificer",
    "Assassin",
    "Assembly-Worker",
    "Astartes",
    "Atog",
    "Aurochs",
    "Avatar",
    "Azra",
    "Badger",
    "Balloon",
    "Barbarian",
    "Bard",
    "Basilisk",
    "Bat",
    "Bear",
    "Beast",
    "Beaver",
    "Beeble",
    "Beholder",
    "Berserker",
    "Bird",
    "Blinkmoth",
    "Boar",
    "Bringer",
    "Brushwagg",
    "Camarid",
    "Camel",
    "Capybara",
    "Caribou",
    "Carrier",
    "Cat",
    "Centaur",
    "Child",
    "Chimera",
    "Citizen",
    "Cleric",
    "Clown",
    "Cockatrice",
    "Construct",
    "Coward",
    "Coyote",
    "Crab",
    "Crocodile",
    "Custodes",
    "Cyberman",
    "Cyclops",
    "Dalek",
    "Dauthi",
    "Demigod",
    "Demon",
    "Deserter",
    "Detective",
    "Devil",
    "Dinosaur",
    "Djinn",
    "Doctor",
    "Dog",
    "Dragon",
    "Drake",
    "Dreadnought",
    "Drix",
    "Drone",
    "Druid",
    "Dryad",
    "Dwarf",
    "Efreet",
    "Egg",
    "Elder",
    "Eldrazi",
    "Elemental",
    "Elephant",
    "Elf",
    "Elk",
    "Employee",
    "Eye",
    "Faerie",
    "Ferret",
    "Fish",
    "Flagbearer",
    "Fox",
    "Fractal",
    "Frog",
    "Fungus",
    "Gamer",
    "Gargoyle",
    "Germ",
    "Giant",
    "Gith",
    "Glimmer",
    "Gnoll",
    "Gnome",
    "Goat",
    "Goblin",
    "God",
    "Golem",
    "Gorgon",
    "Graveborn",
    "Gremlin",
    "Griffin",
    "Guest",
    "Hag",
    "Halfling",
    "Hamster",
    "Harpy",
    "Hellion",
    "Hero",
    "Hippo",
    "Hippogriff",
    "Homarid",
    "Homunculus",
    "Horror",
    "Horse",
    "Human",
    "Hydra",
    "Hyena",
    "Illusion",
    "Imp",
    "Incarnation",
    "Inkling",
    "Inquisitor",
    "Insect",
    "Jackal",
    "Jellyfish",
    "Juggernaut",
    "Kavu",
    "Kirin",
    "Kithkin",
    "Knight",
    "Kobold",
    "Kor",
    "Kraken",
    "Lamia",
    "Lammasu",
    "Leech",
    "Leviathan",
    "Lhurgoyf",
    "Licid",
    "Lizard",
    "Llama",
    "Lord",
    "Manticore",
    "Masticore",
    "Mercenary",
    "Merfolk",
    "Metathran",
    "Minion",
    "Minotaur",
    "Mite",
    "Mole",
    "Monger",
    "Mongoose",
    "Monk",
    "Monkey",
    "Moonfolk",
    "Mount",
    "Mouse",
    "Mutant",
    "Myr",
    "Mystic",
    "Nautilus",
    "Necron",
    "Nephilim",
    "Nightmare",
    "Nightstalker",
    "Ninja",
    "Noble",
    "Noggle",
    "Nomad",
    "Nymph",
    "Octopus",
    "Ogre",
    "Ooze",
    "Orb",
    "Orc",
    "Orgg",
    "Otter",
    "Ouphe",
    "Ox",
    "Oyster",
    "Pangolin",
    "Peasant",
    "Pegasus",
    "Pentavite",
    "Performer",
    "Pest",
    "Phelddagrif",
    "Phoenix",
    "Phyrexian",
    "Pilot",
    "Pincher",
    "Pirate",
    "Plant",
    "Porcupine",
    "Possum",
    "Praetor",
    "Primarch",
    "Prism",
    "Processor",
    "Rabbit",
    "Raccoon",
    "Ranger",
    "Rat",
    "Rebel",
    "Reflection",
    "Rhino",
    "Rigger",
    "Robot",
    "Rogue",
    "Sable",
    "Salamander",
    "Samurai",
    "Sand",
    "Saproling",
    "Satyr",
    "Scarecrow",
    "Scientist",
    "Scion",
    "Scorpion",
    "Scout",
    "Sculpture",
    "Seal",
    "Serf",
    "Serpent",
    "Servo",
    "Shade",
    "Shaman",
    "Shapeshifter",
    "Shark",
    "Sheep",
    "Siren",
    "Skeleton",
    "Skunk",
    "Slith",
    "Sliver",
    "Sloth",
    "Slug",
    "Snail",
    "Snake",
    "Soldier",
    "Soltari",
    "Spawn",
    "Specter",
    "Spellshaper",
    "Sphinx",
    "Spider",
    "Spike",
    "Spirit",
    "Splinter",
    "Sponge",
    "Squid",
    "Squirrel",
    "Starfish",
    "Surrakar",
    "Survivor",
    "Symbiote",
    "Synth",
    "Tentacle",
    "Tetravite",
    "Thalakos",
    "Thopter",
    "Thrull",
    "Tiefling",
    "Toy",
    "Treefolk",
    "Trilobite",
    "Triskelavite",
    "Troll",
    "Turtle",
    "Tyranid",
    "Unicorn",
    "Vampire",
    "Varmint",
    "Vedalken",
    "Villain",
    "Volver",
    "Wall",
    "Walrus",
    "Warlock",
    "Warrior",
    "Weasel",
    "Weird",
    "Werewolf",
    "Whale",
    "Wizard",
    "Wolf",
    "Wolverine",
    "Wombat",
    "Worm",
    "Wraith",
    "Wurm",
    "Yeti",
    "Zombie",
    "Zubera",
];

/// What a keyword an Equipment or Aura grants is called in a commander fact, by the words that
/// grant it.
const GRANTS: [(&str, &str); 6] = [
    (r"(?i)\bhexproof", "hexproof"),
    (r"(?i)\bshroud", "shroud"),
    (r"(?i)\bindestructible", "indestructible"),
    (r"(?i)\bprotection from", "protection"),
    (r"(?i)\bward\b", "ward"),
    (r"(?i)\bhaste", "haste"),
];

/// A card that asks its player for a color.
static PICKS_A_COLOR: Pattern = LazyLock::new(|| text::compile(r"(?i)choose a color|chosen color"));
/// A card that names basic lands.
static BASIC_LANDS: Pattern = LazyLock::new(|| text::compile(r"(?i)\bbasic lands?\b"));
/// A card that names one basic land.
static BASIC_LAND: Pattern = LazyLock::new(|| text::compile(r"(?i)\bbasic land"));
/// A card that makes lands tap for more.
static EXTRA_MANA: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)additional (?:one )?mana|adds? an additional|adds? one mana of any type that land produced",
    )
});
/// A card that pays off lands sharing one name.
static SAME_NAME: Pattern = LazyLock::new(|| text::compile(r"(?i)lands? with the same name"));
/// A same-name card that makes mana.
static SAME_NAME_MANA: Pattern =
    LazyLock::new(|| text::compile(r"(?i)tapped for mana|adds? (?:an additional|one mana)"));
/// Partner lines on a commander, which name other cards and not creature types.
static PARTNER: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)partner with [^\n(]*|doctor's companion|choose a background|friends forever",
    )
});
/// An Aura that goes on a creature or any permanent.
static ENCHANTS_A_CREATURE: Pattern =
    LazyLock::new(|| text::compile(r"(?i)^enchant (legendary )?(creature|permanent)"));
/// The champion keyword with the type it names.
static CHAMPION: Pattern = LazyLock::new(|| text::compile(r"(?m)^Champion an? ([A-Z][\w-]*)"));

/// A deck of one color, with the counts a color-matters card cares about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mono {
    /// The color's word.
    pub word: &'static str,
    /// The color's basic land type.
    pub basic: &'static str,
    /// Lands with that basic type.
    pub typed: u32,
    /// Basic lands among them.
    pub basics: u32,
    /// Lands in all.
    pub lands: u32,
    /// Creatures in all.
    pub creatures: u32,
    /// Creatures with the color in their cost.
    pub colored: u32,
}

/// A creature type a commander's own text names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommanderType {
    /// The creature type.
    pub name: String,
    /// What the commander does with it, in words.
    pub does: String,
    /// Whether the commander makes tokens of it.
    pub makes: bool,
}

/// The plural of creature type `name` when it is irregular, else the type itself.
fn plural(name: &str) -> &str {
    IRREGULAR
        .iter()
        .find(|(one, _)| *one == name)
        .map_or(name, |(_, many)| many)
}

/// Whether `text` names creature type `name` as a word of its own, in the singular or plural.
#[must_use]
pub fn names_type(text: &str, name: &str) -> bool {
    let pattern = format!(
        r"\b(?:{}(?:s|es)?|{})\b",
        regex::escape(name),
        regex::escape(plural(name))
    );
    Regex::new(&pattern).is_ok_and(|named| named.is_match(text))
}

/// The deck's one color with its counts, or `None` for a deck of any other number of colors.
#[must_use]
pub fn mono(brief: &Brief) -> Option<Mono> {
    let colors = notes::colors(brief);
    let mut letters = colors.chars();
    let (Some(letter), None) = (letters.next(), letters.next()) else {
        return None;
    };
    let (_, word, basic) = COLORS.into_iter().find(|(color, _, _)| *color == letter)?;
    let copies = |keep: &dyn Fn(&BriefCard) -> bool| {
        brief
            .cards
            .iter()
            .filter(|card| keep(card))
            .map(|card| card.quantity)
            .fold(0, u32::saturating_add)
    };
    let is_typed = |card: &BriefCard| {
        text::is_land(&card.type_line) && text::subtypes(&card.type_line).contains(&basic)
    };
    let is_colored = |card: &BriefCard| {
        card.cost.contains(&format!("{{{letter}")) || card.cost.contains(&format!("/{letter}}}"))
    };
    Some(Mono {
        word,
        basic,
        typed: copies(&is_typed),
        basics: copies(&|card| is_typed(card) && card.type_line.starts_with("Basic")),
        lands: copies(&|card| text::is_land(&card.type_line)),
        creatures: copies(&|card| text::is_creature(&card.type_line)),
        colored: copies(&|card| text::is_creature(&card.type_line) && is_colored(card)),
    })
}

/// The mono-color fact for `card` in a deck of one color: its text picks a color, or names the
/// deck's color or basic land type, so it applies to the whole deck.
#[must_use]
pub fn mono_note(card: &BriefCard, mono: &Mono) -> Option<String> {
    let plain = text::plain(&card.name, &card.text);
    let picks = text::found(&PICKS_A_COLOR, &plain);
    let says_color = plain.to_lowercase().contains(mono.word)
        && Regex::new(&format!(r"(?i)\b{}\b", mono.word)).is_ok_and(|color| color.is_match(&plain));
    let says_land = plain.contains(mono.basic)
        && Regex::new(&format!(r"\b{}s?\b", mono.basic)).is_ok_and(|land| land.is_match(&plain))
        || text::found(&BASIC_LANDS, &plain);
    if !(picks || says_color || says_land) {
        return None;
    }
    let Mono {
        word,
        basic,
        typed,
        basics,
        lands,
        creatures,
        colored,
    } = mono;
    let mut how = if picks {
        format!("you choose {word}, so its text applies to all of them")
    } else {
        format!("what its text says about {word} or {basic}s applies to all of them")
    };
    if text::found(&EXTRA_MANA, &plain) && (picks || says_land) {
        let from = if text::found(&BASIC_LAND, &plain) {
            basics
        } else {
            typed
        };
        how = format!(
            "{how}. It adds extra mana from about {from} of your {lands} lands, so weigh it as a mana doubler first"
        );
    }
    Some(format!(
        "mono-color fact: this deck is mono-{word} with {typed} {basic}s ({basics} basic) in {lands} lands and {colored} {word} creatures of {creatures}; {how}"
    ))
}

/// The same-name fact for a card that pays off lands sharing one name: how many copies of its
/// most common land the deck runs, when that is two or more.
#[must_use]
pub fn same_name_note(card: &BriefCard, brief: &Brief) -> Option<String> {
    let plain = text::plain(&card.name, &card.text);
    if !text::found(&SAME_NAME, &plain) {
        return None;
    }
    let lands = || {
        brief
            .cards
            .iter()
            .filter(|land| text::is_land(&land.type_line))
    };
    let mut top: Option<&BriefCard> = None;
    for land in lands() {
        if top.is_none_or(|top| land.quantity > top.quantity) {
            top = Some(land);
        }
    }
    let top = top.filter(|top| top.quantity >= 2)?;
    let total = lands()
        .map(|land| land.quantity)
        .fold(0, u32::saturating_add);
    let mut note = format!(
        "same-name fact: the deck runs {} copies of {} among its {total} lands, so this card's same-name text is met by {}",
        top.quantity, top.name, top.name
    );
    if text::found(&SAME_NAME_MANA, &plain) {
        note = format!(
            "{note}. Exile one and the other {} each make one more mana, so weigh it as a mana doubler first",
            top.quantity.saturating_sub(1)
        );
    }
    Some(note)
}

/// The creature types the deck's commanders name in their own text, each with what the
/// commander does with it, in the order the text first names them. A word match against the
/// game's creature types and the deck's own.
#[must_use]
pub fn commander_types(brief: &Brief) -> Vec<CommanderType> {
    let mut vocabulary: Vec<&str> = CREATURE_TYPES.to_vec();
    let printed = brief
        .cards
        .iter()
        .map(|card| card.type_line.as_str())
        .chain(brief.commanders.iter().map(|card| card.type_line.as_str()))
        .filter(|type_line| text::is_creature(type_line));
    for type_line in printed {
        for subtype in text::subtypes(text::front(type_line)) {
            let known = vocabulary.contains(&subtype) || NOT_CREATURE_TYPES.contains(&subtype);
            let is_a_word = subtype.chars().next().is_some_and(char::is_uppercase)
                && subtype.chars().count() > 2;
            if !known && is_a_word {
                vocabulary.push(subtype);
            }
        }
    }
    let mut found: Vec<(usize, CommanderType)> = Vec::new();
    for commander in &brief.commanders {
        let plain = text::plain(&commander.name, &commander.text);
        let plain = PARTNER.as_ref().map_or_else(
            || plain.clone(),
            |partner| partner.replace_all(&plain, "").into_owned(),
        );
        for name in &vocabulary {
            // Most types are nowhere in the text, and a plain search says so without a pattern.
            let may_name = plain.contains(name) || plain.contains(plural(name));
            if !may_name || !names_type(&plain, name) {
                continue;
            }
            let word = regex::escape(name);
            let at = Regex::new(&format!(r"\b{word}"))
                .ok()
                .and_then(|named| named.find(&plain))
                .map_or(usize::MAX, |named| named.start());
            let times = Regex::new(&format!(r"\b{word}"))
                .map_or(0, |named| named.find_iter(&plain).count());
            let makes = Regex::new(&format!(r"(?i)create[^.]*\b{word}\b[^.]*tokens?"))
                .is_ok_and(|makes| makes.is_match(&plain));
            let does = match (makes, times > 1) {
                (true, true) => {
                    format!(
                        "{} makes {name} tokens and counts {}",
                        commander.name,
                        plural(name)
                    )
                }
                (true, false) => format!("{} makes {name} tokens", commander.name),
                (false, _) => format!("{}'s text names {name}", commander.name),
            };
            let named = CommanderType {
                name: (*name).to_owned(),
                does,
                makes,
            };
            match found.iter_mut().find(|(_, known)| known.name == *name) {
                Some((_, known)) => *known = named,
                None => found.push((at, named)),
            }
        }
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, named)| named).collect()
}

/// Creature cards of type `name` in the deck, every copy counted, the command zone left out.
#[must_use]
pub fn type_count(brief: &Brief, name: &str) -> u32 {
    brief
        .cards
        .iter()
        .filter(|card| is_a(&card.type_line, name))
        .map(|card| card.quantity)
        .fold(0, u32::saturating_add)
}

/// Whether a type line is a creature's with `name` among its front face's types.
fn is_a(type_line: &str, name: &str) -> bool {
    text::is_creature(type_line) && text::subtypes(text::front(type_line)).contains(&name)
}

/// The commander type facts for `card`, one for each of `types` its text uses or it is itself.
#[must_use]
pub fn commander_type_note(
    card: &BriefCard,
    brief: &Brief,
    types: &[CommanderType],
) -> Option<String> {
    let plain = text::plain(&card.name, &card.text);
    let facts: Vec<String> = types
        .iter()
        .filter_map(|named| {
            let name = named.name.as_str();
            let uses = names_type(&plain, name);
            let is_one = is_a(&card.type_line, name);
            if !(uses || is_one) {
                return None;
            }
            let what = if uses {
                format!("this card's text uses {}", plural(name))
            } else {
                format!("this card is a {name}")
            };
            let also = if uses && is_one { " and it is one itself" } else { "" };
            let feed = if uses && named.makes { ", so the commander's tokens count for it" } else { "" };
            Some(format!(
                "commander type fact: {}; {what}{also}{feed}. The deck has {} {name} creature cards besides any tokens",
                named.does,
                type_count(brief, name)
            ))
        })
        .collect();
    (!facts.is_empty()).then(|| facts.join(" "))
}

/// The commander the deck's plan leans on: the first that is a creature whose own text does
/// more than list keywords.
#[must_use]
pub fn leaned_on(brief: &Brief) -> Option<&BriefCommander> {
    brief.commanders.iter().find(|commander| {
        text::is_creature(&commander.type_line)
            && does_more_than_keywords(&text::plain(&commander.name, &commander.text))
    })
}

/// Whether rules text has a line that is a sentence, not a row of keywords.
pub(crate) fn does_more_than_keywords(plain: &str) -> bool {
    plain
        .split('\n')
        .filter(|line| !line.trim().is_empty())
        .any(|line| line.chars().count() > LONGEST_KEYWORD_LINE || line.contains('.'))
}

/// The longest a line of keywords alone runs, in characters.
const LONGEST_KEYWORD_LINE: usize = 40;

/// The commander fact for an Equipment, or an Aura for a creature that is not removal, that
/// protects `commander` or gives it haste.
#[must_use]
pub fn commander_gear_note(card: &BriefCard, commander: &BriefCommander) -> Option<String> {
    let front = text::front(&card.type_line);
    let equips = front.contains("Equipment");
    let enchants = front.contains("Aura")
        && text::found(&ENCHANTS_A_CREATURE, &card.text)
        && !card.roles.iter().any(|role| role == "removal");
    if !(equips || enchants) {
        return None;
    }
    let plain = text::plain(&card.name, &card.text);
    let gives: Vec<&str> = GRANTS
        .into_iter()
        .filter(|(pattern, _)| Regex::new(pattern).is_ok_and(|grant| grant.is_match(&plain)))
        .map(|(_, label)| label)
        .collect();
    if gives.is_empty() {
        return None;
    }
    let mut why = Vec::new();
    if gives.iter().any(|label| *label != "haste") {
        why.push("keeps it on the battlefield");
    }
    if gives.contains(&"haste") {
        why.push("lets it attack or use a tap ability the turn it comes down");
    }
    Some(format!(
        "commander fact: this {} your commander {} ({} mana, always there to cast from the command zone). It gives {}, which {}",
        if equips { "equips" } else { "enchants" },
        commander.name,
        commander.mana_value.trunc(),
        gives.join(" and "),
        why.join(" and ")
    ))
}

/// The champion fact for a card with champion: what the keyword really asks, and how many
/// other creatures of the named type the deck has.
#[must_use]
pub fn champion_note(card: &BriefCard, brief: &Brief, types: &[CommanderType]) -> Option<String> {
    let found = CHAMPION.as_ref()?.captures(&card.text)?;
    let name = found.get(1)?.as_str();
    let own = u32::from(
        text::is_creature(&card.type_line) && text::subtypes(&card.type_line).contains(&name),
    );
    let others = i64::from(type_count(brief, name)).saturating_sub(i64::from(own));
    let made = types
        .iter()
        .find(|named| named.name == name && named.makes)
        .map_or_default(|named| {
            let makes = named.does.split(" and ").next().unwrap_or(&named.does);
            format!(", and {makes}, which also work")
        });
    Some(format!(
        "champion fact: when this enters you exile another {name} you control and get that card back when this leaves. You never sacrifice a {name} for it; only with no other {name} is this card itself sacrificed. The deck has {others} other {name} creature cards{made}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tune::brief::tests::{fixture_brief, test_card};

    #[test]
    fn every_pattern_compiles() {
        for pattern in [
            &PICKS_A_COLOR,
            &BASIC_LANDS,
            &BASIC_LAND,
            &EXTRA_MANA,
            &SAME_NAME,
            &SAME_NAME_MANA,
            &PARTNER,
            &ENCHANTS_A_CREATURE,
            &CHAMPION,
        ] {
            assert!(pattern.is_some());
        }
        for (pattern, label) in GRANTS {
            assert!(Regex::new(pattern).is_ok(), "{label}");
        }
        let mut sorted = CREATURE_TYPES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            sorted, CREATURE_TYPES,
            "the list is sorted and has no repeats"
        );
    }

    #[test]
    fn a_three_color_deck_has_no_one_color_and_a_one_color_deck_counts_its_lands() {
        assert_eq!(mono(&fixture_brief("isshin")), None);
        let red = mono(&fixture_brief("themberchaud")).unwrap();
        assert_eq!((red.word, red.basic), ("red", "Mountain"));
        assert!(red.basics <= red.typed && red.typed <= red.lands, "{red:?}");
        assert!(red.colored <= red.creatures, "{red:?}");
    }

    fn red() -> Mono {
        Mono {
            word: "red",
            basic: "Mountain",
            typed: 30,
            basics: 28,
            lands: 36,
            creatures: 20,
            colored: 18,
        }
    }

    #[test]
    fn a_card_that_picks_a_color_or_names_the_decks_gets_the_mono_color_fact() {
        let caged = test_card(
            "Caged Sun",
            "{6}",
            "Artifact",
            "As this artifact enters, choose a color.\nCreatures you control of the chosen color get +1/+1.\nWhenever a land's ability causes you to add one or more mana of the chosen color, add an additional one mana of that color.",
            &[],
        );
        assert_eq!(
            mono_note(&caged, &red()).unwrap(),
            "mono-color fact: this deck is mono-red with 30 Mountains (28 basic) in 36 lands and 18 red creatures of 20; you choose red, so its text applies to all of them. It adds extra mana from about 30 of your 36 lands, so weigh it as a mana doubler first"
        );
        let valakut = test_card(
            "Valakut",
            "",
            "Land",
            "Whenever a Mountain you control enters, if you control at least five other Mountains, you may have this land deal 3 damage to any target.",
            &[],
        );
        assert_eq!(
            mono_note(&valakut, &red()).unwrap(),
            "mono-color fact: this deck is mono-red with 30 Mountains (28 basic) in 36 lands and 18 red creatures of 20; what its text says about red or Mountains applies to all of them"
        );
        let extraplanar = test_card(
            "Extraplanar Lens",
            "{3}",
            "Artifact",
            "Imprint — When this artifact enters, you may exile target land you control.\nWhenever a land with the same name as the exiled card is tapped for mana, its controller adds an additional one mana of any type that land produced.",
            &[],
        );
        assert_eq!(
            mono_note(&extraplanar, &red()),
            None,
            "it names no color and no basic land"
        );
        let bolt = test_card(
            "Shock",
            "{R}",
            "Instant",
            "Shock deals 2 damage to any target.",
            &[],
        );
        assert_eq!(mono_note(&bolt, &red()), None);
    }

    #[test]
    fn a_same_name_card_is_told_the_decks_most_common_land() {
        let mut brief = fixture_brief("isshin");
        let lens = test_card(
            "Extraplanar Lens",
            "{3}",
            "Artifact",
            "Whenever a land with the same name as the exiled card is tapped for mana, its controller adds an additional one mana of any type that land produced.",
            &[],
        );
        for card in &mut brief.cards {
            card.quantity = 1;
        }
        assert_eq!(
            same_name_note(&lens, &brief),
            None,
            "no land has two copies"
        );
        let mut snow = test_card(
            "Snow-Covered Mountain",
            "",
            "Basic Snow Land — Mountain",
            "({T}: Add {R}.)",
            &[],
        );
        snow.quantity = 9;
        brief.cards.push(snow);
        let lands: u32 = brief
            .cards
            .iter()
            .filter(|card| text::is_land(&card.type_line))
            .map(|card| card.quantity)
            .sum();
        assert_eq!(
            same_name_note(&lens, &brief).unwrap(),
            format!(
                "same-name fact: the deck runs 9 copies of Snow-Covered Mountain among its {lands} lands, so this card's same-name text is met by Snow-Covered Mountain. Exile one and the other 8 each make one more mana, so weigh it as a mana doubler first"
            )
        );
        let shock = test_card(
            "Shock",
            "{R}",
            "Instant",
            "Shock deals 2 damage to any target.",
            &[],
        );
        assert_eq!(same_name_note(&shock, &brief), None);
    }

    fn namor() -> Brief {
        let mut brief = fixture_brief("isshin");
        brief.commanders = vec![BriefCommander {
            name: "Namor the Sub-Mariner".to_owned(),
            cost: "{1}{U}{U}".to_owned(),
            mana_value: 3.0,
            type_line: "Legendary Creature — Mutant Merfolk Villain".to_owned(),
            text: "Flying\nNamor's power is equal to the number of Merfolk you control.\nWhenever you cast a noncreature spell with one or more blue mana symbols in its mana cost, create that many 1/1 blue Merfolk creature tokens.".to_owned(),
            roles: Vec::new(),
        }];
        brief.cards.truncate(3);
        brief.cards.push(test_card(
            "Merfolk Looter",
            "{1}{U}",
            "Creature — Merfolk Rogue",
            "{T}: Draw a card, then discard a card.",
            &[],
        ));
        brief
    }

    #[test]
    fn a_commander_that_makes_and_counts_a_type_marks_the_cards_that_use_it() {
        let brief = namor();
        let types = commander_types(&brief);
        assert_eq!(
            types,
            [CommanderType {
                name: "Merfolk".to_owned(),
                does: "Namor the Sub-Mariner makes Merfolk tokens and counts Merfolk".to_owned(),
                makes: true
            }]
        );
        let lord = test_card(
            "Lord of Atlantis",
            "{U}{U}",
            "Creature — Merfolk",
            "Other Merfolk get +1/+1 and have islandwalk.",
            &[],
        );
        assert_eq!(
            commander_type_note(&lord, &brief, &types).unwrap(),
            "commander type fact: Namor the Sub-Mariner makes Merfolk tokens and counts Merfolk; this card's text uses Merfolk and it is one itself, so the commander's tokens count for it. The deck has 1 Merfolk creature cards besides any tokens"
        );
        assert_eq!(
            commander_type_note(&brief.cards[3], &brief, &types).unwrap(),
            "commander type fact: Namor the Sub-Mariner makes Merfolk tokens and counts Merfolk; this card is a Merfolk. The deck has 1 Merfolk creature cards besides any tokens"
        );
        let shock = test_card(
            "Shock",
            "{R}",
            "Instant",
            "Shock deals 2 damage to any target.",
            &[],
        );
        assert_eq!(commander_type_note(&shock, &brief, &types), None);
        assert_eq!(
            commander_types(&fixture_brief("isshin")),
            Vec::<CommanderType>::new()
        );
    }

    #[test]
    fn a_commander_that_only_names_a_type_says_so_and_irregular_plurals_are_read() {
        let mut brief = namor();
        brief.commanders[0].name = "Lathril, Blade of the Elves".to_owned();
        brief.commanders[0].text = "Menace\nWhenever Lathril deals combat damage to a player, create that many 1/1 green Elf Warrior creature tokens.\n{T}, Tap ten untapped Elves you control: Each opponent loses 10 life and you gain 10 life.".to_owned();
        let types = commander_types(&brief);
        let names: Vec<&str> = types.iter().map(|named| named.name.as_str()).collect();
        assert_eq!(names, ["Elf", "Warrior"]);
        assert_eq!(
            types[0].does, "Lathril, Blade of the Elves makes Elf tokens",
            "Elves is not Elf twice"
        );
        assert_eq!(
            types[1].does,
            "Lathril, Blade of the Elves makes Warrior tokens"
        );
        brief.commanders[0].text = "Other Zombies you control get +1/+1.".to_owned();
        assert_eq!(
            commander_types(&brief)[0].does,
            "Lathril, Blade of the Elves's text names Zombie"
        );
        assert!(names_type("Elves you control", "Elf"));
        assert!(!names_type("Elvish Mystic", "Elf"));
    }

    #[test]
    fn gear_that_protects_or_hastens_the_commander_gets_the_commander_fact() {
        let brief = namor();
        let commander = leaned_on(&brief).unwrap();
        let boots = test_card(
            "Swiftfoot Boots",
            "{2}",
            "Artifact — Equipment",
            "Equipped creature has hexproof and haste.\nEquip {1}",
            &[],
        );
        assert_eq!(
            commander_gear_note(&boots, commander).unwrap(),
            "commander fact: this equips your commander Namor the Sub-Mariner (3 mana, always there to cast from the command zone). It gives hexproof and haste, which keeps it on the battlefield and lets it attack or use a tap ability the turn it comes down"
        );
        let ward = test_card(
            "Gift of Immortality",
            "{2}{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature has indestructible.",
            &[],
        );
        assert_eq!(
            commander_gear_note(&ward, commander).unwrap(),
            "commander fact: this enchants your commander Namor the Sub-Mariner (3 mana, always there to cast from the command zone). It gives indestructible, which keeps it on the battlefield"
        );
        let pacifism = test_card(
            "Arrest",
            "{2}{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature can't attack or block. It has shroud.",
            &["removal"],
        );
        assert_eq!(
            commander_gear_note(&pacifism, commander),
            None,
            "removal goes on their creatures"
        );
        let sword = test_card(
            "Bonesplitter",
            "{1}",
            "Artifact — Equipment",
            "Equipped creature gets +2/+0.\nEquip {1}",
            &[],
        );
        assert_eq!(commander_gear_note(&sword, commander), None);
        let mut keywords = namor();
        keywords.commanders[0].text = "Flying, vigilance".to_owned();
        assert_eq!(
            leaned_on(&keywords),
            None,
            "a row of keywords is not a plan"
        );
    }

    #[test]
    fn champion_counts_the_other_creatures_of_its_type() {
        let mut brief = namor();
        let types = commander_types(&brief);
        let changeling = test_card(
            "Wanderwine Prophets",
            "{4}{U}{U}",
            "Creature — Merfolk Wizard",
            "Champion a Merfolk (When this enters, sacrifice it unless you exile another Merfolk you control. When this leaves the battlefield, that card returns to the battlefield.)\nWhenever this creature deals combat damage to a player, you may sacrifice a Merfolk. If you do, take an extra turn after this one.",
            &[],
        );
        brief.cards.push(changeling.clone());
        assert_eq!(
            champion_note(&changeling, &brief, &types).unwrap(),
            "champion fact: when this enters you exile another Merfolk you control and get that card back when this leaves. You never sacrifice a Merfolk for it; only with no other Merfolk is this card itself sacrificed. The deck has 1 other Merfolk creature cards, and Namor the Sub-Mariner makes Merfolk tokens, which also work"
        );
        assert_eq!(champion_note(&brief.cards[3], &brief, &types), None);
    }
}
