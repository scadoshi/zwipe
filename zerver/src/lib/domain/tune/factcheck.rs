//! A reason's checkable claims, compared in code with what the brief holds. No model call.
//!
//! Each rule reads one kind of claim out of the reason's words: what the card costs, that it is
//! the deck's most expensive, a role count or a usual number, plenty of a role the deck is short
//! of, the card's power and toughness, the commander's cost, the card's type, an effect or
//! keyword its text lacks, the color of mana it makes, a card the deck doesn't hold, how many
//! colors the deck is, and words for things a player never sees. A reason that fails a rule is
//! dropped before any check is asked about it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::domain::tune::brief::{Brief, BriefCard, target_name};
use crate::domain::tune::text_facts::whole;
use crate::domain::tune::{notes, text};

/// The numbers a reason may spell out, by their value.
const WORDS: [&str; 21] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];

/// A card type as a reason names it, and as a type line writes it.
const TYPE_WORDS: [(&str, &str); 11] = [
    ("creature", "Creature"),
    ("instant", "Instant"),
    ("sorcery", "Sorcery"),
    ("enchantment", "Enchantment"),
    ("artifact", "Artifact"),
    ("aura", "Aura"),
    ("equipment", "Equipment"),
    ("planeswalker", "Planeswalker"),
    ("saga", "Saga"),
    ("vehicle", "Vehicle"),
    ("land", "Land"),
];

/// A role as a reason names it: the target it has, if any, and the card roles counted under it.
const ROLE_WORDS: [(&str, Option<&str>, &[&str]); 17] = [
    ("ramp", Some("ramp"), &["ramp"]),
    ("mana rocks", None, &[]),
    ("draw", Some("draw"), &["draw", "card_advantage"]),
    ("card draw", Some("draw"), &["draw", "card_advantage"]),
    ("card advantage", Some("draw"), &["card_advantage", "draw"]),
    ("card-advantage", Some("draw"), &["card_advantage", "draw"]),
    ("removal", Some("removal"), &["removal"]),
    ("wipe", Some("wipes"), &["wipe"]),
    ("wipes", Some("wipes"), &["wipe"]),
    ("board wipes", Some("wipes"), &["wipe"]),
    ("sweepers", Some("wipes"), &["wipe"]),
    ("wraths", Some("wipes"), &["wipe"]),
    ("token makers", None, &["tokens"]),
    ("tutors", None, &["tutor"]),
    ("recursion", None, &["recursion"]),
    ("counterspells", None, &["counterspell"]),
    ("protection", None, &["protection"]),
];

/// A color's name and its mana symbol.
const COLORS: [(&str, char); 5] = [
    ("white", 'W'),
    ("blue", 'U'),
    ("black", 'B'),
    ("red", 'R'),
    ("green", 'G'),
];

/// A card type a reason counts, and the type the deck's numbers count it under.
const COUNTED_TYPES: [(&str, &str); 5] = [
    ("creatures", "Creature"),
    ("lands", "Land"),
    ("instants", "Instant"),
    ("sorceries", "Sorcery"),
    ("planeswalkers", "Planeswalker"),
];

/// What may not follow a card type for the words to be about the card's own type.
const NOT_A_TYPE_CLAIM: [&str; 17] = [
    " spell",
    " card",
    " type",
    " token",
    " deck",
    " theme",
    " plan",
    " count",
    " removal",
    " ramp",
    " recursion",
    " synergy",
    " synergies",
    " based",
    " matters",
    " heavy",
    " tutor",
];

/// Words that open a sentence capitalized and aren't part of the card name after them.
const OPENERS: [&str; 26] = [
    "Unlike", "With", "Without", "Like", "While", "Even", "And", "But", "Your", "Both", "Since",
    "Compared", "Beside", "Besides", "If", "When", "Because", "As", "Once", "Though", "Although",
    "Running", "Or", "So", "Between", "Next",
];

/// Words that turn a claim about an effect into its absence.
const ABSENCE: [&str; 6] = ["lack", "lacks", "lacking", "no", "without", "missing"];

/// What may follow an effect for the words to be about the deck.
const DECK_WORDS: [&str; 12] = [
    "deck",
    "decks",
    "theme",
    "themes",
    "strategy",
    "strategies",
    "build",
    "builds",
    "themed deck",
    "focused deck",
    "based deck",
    "heavy deck",
];

/// How a claim opens when the word is the card's own, whatever follows it.
const POSSESSIVE: [&str; 3] = ["its ", "this card's ", "the card's "];

/// How far back a claim looks for words that make it about another card.
const OTHER_CARD_REACH: usize = 40;

/// An effect or keyword a reason may say the card has: its name, the words that say so after
/// [`OWN`], other ways to say so, and what in the card's text proves it.
const EFFECTS: [(&str, &str, &str, &str); 10] = [
    (
        "mill",
        r"(?:self-)?mill\b",
        r"|\bthis (?:self-)?mills\b|\bit (?:self-)?mills\b",
        r"(?i)\bmills?\b|library into[^.]*graveyard|into (?:your|their|its owner's|that player's) graveyard",
    ),
    (
        "loot",
        r"loot(?:er|ing)?\b",
        r"|\bit loots\b",
        r"(?i)draw[^.]*discard|discard[^.]*draw|\bconnive|\bloot",
    ),
    ("flying", r"(?:fl[iy]er|flying)\b", "", r"(?i)\bflying\b"),
    ("lifelink", r"lifelink(?:er)?\b", "", r"(?i)\blifelink\b"),
    (
        "deathtouch",
        r"deathtouch(?:er)?\b",
        "",
        r"(?i)\bdeathtouch\b",
    ),
    ("haste", r"haste\b", "", r"(?i)\bhaste\b"),
    ("trample", r"trampl(?:e|er)\b", "", r"(?i)\btrample\b"),
    (
        "counterspell",
        r"counterspell\b",
        "",
        r"(?i)\bcounter (?:target|that|it|up to|all|each)\b",
    ),
    (
        "lifegain",
        r"life ?gain\b",
        "",
        r"(?i)\bgains? [^.]*life\b|\blifelink\b",
    ),
    (
        "tutor",
        r"tutor(?:ing)?\b",
        "",
        r"(?i)\bsearch (?:your|their) library\b",
    ),
];

/// A claim the brief contradicts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The rule that caught it.
    pub rule: &'static str,
    /// What the reason says.
    pub what: String,
    /// What the brief holds.
    pub fact: String,
}

/// Every pattern the rules read a reason or a card with.
#[derive(Debug)]
struct Patterns {
    symbols: Regex,
    cost_word: Regex,
    cost_digits: Regex,
    other_card: Regex,
    at_mana: Regex,
    mana_for: Regex,
    this_mana: Regex,
    its_mana_cost: Regex,
    costs_to_cast: Regex,
    pay_mana: Regex,
    most_expensive: Regex,
    not_the_top: Regex,
    among_expensive: Regex,
    role_count: Regex,
    loose_count: Regex,
    usual: Regex,
    both_spell_types: Regex,
    type_count: Regex,
    surplus: Regex,
    size: Regex,
    size_moves: Regex,
    commander_cost: Regex,
    own_type: Regex,
    becomes_creature: Regex,
    effects: Vec<(&'static str, Regex, Regex)>,
    adds: Regex,
    color_symbol: Regex,
    any_color: Regex,
    only_makes: Regex,
    makes: Regex,
    card_name: Regex,
    leak: Regex,
    color_count: Regex,
    cheaper: Regex,
    refers_back: Regex,
    only_have: Regex,
    shortage: Regex,
    your_commander: Regex,
    meets: Regex,
}

/// The patterns, compiled on first use. `None` only if a pattern's own text is wrong, which a
/// test rules out.
static PATTERNS: LazyLock<Option<Patterns>> = LazyLock::new(Patterns::compile);

impl Patterns {
    #[expect(
        clippy::too_many_lines,
        reason = "one pattern after another, each a few lines"
    )]
    fn compile() -> Option<Self> {
        let number = format!(r"(?:\d+|{})", WORDS.get(1..)?.join("|"));
        let mut roles: Vec<String> = ROLE_WORDS
            .iter()
            .map(|(word, _, _)| regex::escape(word))
            .collect();
        roles.sort_by_key(|word| std::cmp::Reverse(word.len()));
        let roles = roles.join("|");
        let types: Vec<&str> = TYPE_WORDS.iter().map(|(word, _)| *word).collect();
        let types = types.join("|");
        let own = format!(
            r"(?i)\b(?:its|this card's|the card's|this is an?|it is an?|it's an?|as an?|an? (?:{number})-mana)\s+(?:\w+[- ]){{0,2}}"
        );
        let color = "white|blue|black|red|green";
        let made = "fixes|makes|adds|produces|taps for";
        Some(Self {
            symbols: text::compile(r"(?:\{[^}]+\})+")?,
            cost_word: text::compile(&format!(
                r"(?i)\b(?:costs?|pay|for|cast it for|of) ({number})\b"
            ))?,
            cost_digits: text::compile(r"(?i)\b(?:mana value|costs?) (?:of )?(\d+)")?,
            other_card: text::compile(
                r"(?i)\b(?:than|like|such as|unlike|next to|beside|besides|your other|other|another|cheaper|their|opponent's|its token|token)\b[^.;,]{0,30}$",
            )?,
            at_mana: text::compile(&format!(r"(?i)\bat ({number}) mana\b"))?,
            mana_for: text::compile(&format!(r"(?i)(?:^|[.!?] )({number}) mana (?:for|to|is)\b"))?,
            this_mana: text::compile(&format!(
                r"(?i)\b(this|it is an?|it's an?|an?|as an?|is an?|for an?) ({number})-mana\b"
            ))?,
            its_mana_cost: text::compile(&format!(r"(?i)\bits ({number})-mana cost\b"))?,
            costs_to_cast: text::compile(&format!(
                r"(?i)\b(?:it )?costs ({number})(?: mana)? to cast\b"
            ))?,
            pay_mana: text::compile(&format!(
                r"(?i)\b(?:pay(?:ing)?|spend(?:ing)?) ({number}) mana (?:for|on) (?:it|this)\b"
            ))?,
            most_expensive: text::compile(
                r"(?i)\b(?:your|the|this deck's) (?:single )?(?:most expensive|costliest|priciest) (?:card|spell|play)\b",
            )?,
            not_the_top: text::compile(r"(?i)one of|among|nearly|almost|tied|second|non-|\bx\b")?,
            among_expensive: text::compile(
                r"(?i)\b(?:one of|among) (?:your|the|this deck's) (?:most expensive|costliest|priciest)\b",
            )?,
            role_count: text::compile(&format!(
                r"(?i)\b({number}) (?:other )?({roles})(?: (?:pieces|cards|spells|sources|effects))?\b"
            ))?,
            loose_count: text::compile(
                r"(?i)\b(?:usual|about|around|at least|over|more than|fewer than|under)\b",
            )?,
            usual: text::compile(&format!(r"(?i)\busual ({number})(?: for Commander)?\b"))?,
            both_spell_types: text::compile(&format!(
                r"(?i)\b(?:with|has|have|run|your|own) ({number}) instants and sorceries\b"
            ))?,
            type_count: text::compile(&format!(
                r"(?i)\b(?:with|has|have|run|your|own) ({number}) (?:other )?(creatures|lands|instants|sorceries|planeswalkers)\b"
            ))?,
            surplus: text::compile(
                r"(?i)\b(?:plenty of|more than enough|far more|too much|too many|well over|well past|well above|above the usual|over the usual|so much|a lot of|loads of|no shortage of|overloaded (?:on|with)|flooded with)(?: other| cheap| early| cheaper| extra)? (ramp|mana rocks|card draw|draw|card advantage|removal|board wipes|wipes|sweepers)\b",
            )?,
            size: text::compile(r"(\d+)/(\d+)")?,
            size_moves: text::compile(r"(?i)counter|token|copy|becomes|base power")?,
            commander_cost: text::compile(&format!(
                r"(?i)\b(?:your )?commander (?:already |only |itself )?costs ({number})\b|\b({number})-(?:mana|drop)(?:-capable)? commander\b|\bcommander at ({number}) mana\b"
            ))?,
            own_type: text::compile(&format!(
                r"(?i)\b(?:this|it is an?|it's an?) (?:(?:{number})-mana |cheap |expensive |slow |small |big |narrow |extra |legendary )*({types})\b"
            ))?,
            becomes_creature: text::compile(
                r"(?i)becomes? an? .*creature|is an? .*creature|crew|\bcreature token",
            )?,
            effects: EFFECTS
                .iter()
                .map(|(word, said, also, proof)| {
                    Some((
                        *word,
                        text::compile(&format!("{own}{said}{also}"))?,
                        text::compile(proof)?,
                    ))
                })
                .collect::<Option<Vec<_>>>()?,
            adds: text::compile(r"(?i)\badds? ([^.\n]*)")?,
            color_symbol: text::compile(r"\{([WUBRG])\}")?,
            any_color: text::compile(
                r"(?i)any (?:one )?color|any type|chosen color|that color|commander's color identity|among|could produce",
            )?,
            only_makes: text::compile(&format!(
                r"(?i)\b(?:it|this one|this rock|this) only (?:{made}|gives)(?: you)? ({color})\b"
            ))?,
            makes: text::compile(&format!(
                r"(?i)\b(?:it|this one|this rock|this) (?:only )?(?:{made}) ({color})(?: (?:and|or) ({color}))?\b"
            ))?,
            card_name: text::compile(
                r"\b[A-Z][\w']+(?:,? (?:of|the|to|from|in|and|for|a|an|with|at|on)? ?[A-Z][\w']+)+",
            )?,
            leak: text::compile(
                r"(?i)\bcandidates?\b|\bshortlist\b|\bfact lines?\b|\bthe app\b|\bplay data\b|\b(?:count|aim|commander|choice|cost|mode|group) (?:fact|note)\b",
            )?,
            color_count: text::compile(
                r"(?i)\b(?:an?|your|this) (two|three|four|five)-colou?r(?:ed)? deck\b|\byour deck is (two|three|four|five) colou?rs\b|\byour (two|three|four|five) colou?rs\b",
            )?,
            cheaper: text::compile(
                r"(?im)(?:^|, |// )(?:affinity for|convoke|delve|improvise|undaunted)\b|\bthis spell costs (?:up to )?(?:\{[^}]+\})+ less\b|\bcast this (?:spell|card) without paying\b",
            )?,
            refers_back: text::compile(r"(?i)\b(?:it|its|this)\b")?,
            only_have: text::compile(r"(?i)\b(?:only|just)(?: (?:have|has|run|runs))? $")?,
            shortage: text::compile(
                r"(?i)(?:\b(if|when|whenever|unless|until|once|whether) (?:(?:your|the|this) )?)?\b(?:deck is|you are|you're) (?:already |still |also )?(?:short on|short of|light on|low on|thin on) (?:other )?(ramp|card draw|draw|card advantage|removal|board wipes|wipes|sweepers)\b",
            )?,
            // Lowercase only: "your Commander deck" is the format.
            your_commander: text::compile(r"\b[Yy]our commander\b")?,
            meets: text::compile(
                r"(?i)\b(?:trades? with|blocks?|blocked by|against|kills?|dies to|(?:attacks?|swings?|runs?) into) (?:(?:an?|any|every|each|two|some) )?$",
            )?,
        })
    }
}

/// What the rules need of a whole deck, worked out once.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckFacts {
    /// Every name the deck's cards and commanders go by, lowercased: the whole name, each face,
    /// and the part of a face before a comma.
    names: HashSet<String>,
    /// The nonland cards' mana values, highest first.
    mana_values: Vec<f64>,
    /// Copies by card role slug.
    roles: HashMap<String, usize>,
    /// The targets by name: copies the deck has, then the target.
    targets: Vec<(&'static str, usize, i32)>,
    /// Copies by card type.
    types: HashMap<String, usize>,
    /// Each commander's name and mana value.
    commanders: Vec<(String, i64)>,
    /// How many colors the deck is.
    colors: usize,
}

impl DeckFacts {
    /// The facts of the deck in `brief`.
    #[must_use]
    pub fn of(brief: &Brief) -> Self {
        let mut names = HashSet::new();
        let all = brief
            .cards
            .iter()
            .map(|card| card.name.as_str())
            .chain(brief.commanders.iter().map(|card| card.name.as_str()));
        for name in all {
            let name = name.to_lowercase();
            for face in name.split(" // ") {
                names.insert(face.to_owned());
                names.insert(face.split(',').next().unwrap_or(face).to_owned());
            }
            names.insert(name);
        }
        let mut mana_values: Vec<f64> = brief
            .cards
            .iter()
            .filter(|card| !text::is_land(text::front(&card.type_line)))
            .map(|card| card.mana_value)
            .collect();
        mana_values.sort_by(|a, b| b.total_cmp(a));
        let colors = notes::colors(brief);
        Self {
            names,
            mana_values,
            roles: brief.metrics.card_roles.iter().cloned().collect(),
            targets: brief
                .metrics
                .card_targets
                .iter()
                .map(|target| (target_name(target.kind), target.have, target.target))
                .collect(),
            types: brief.metrics.types.iter().cloned().collect(),
            commanders: brief
                .commanders
                .iter()
                .map(|card| (card.name.clone(), whole(card.mana_value)))
                .collect(),
            colors: if colors == "colorless" {
                0
            } else {
                colors.chars().count()
            },
        }
    }

    /// Whether the deck or its command zone holds a card that goes by `name`, in any case.
    fn holds(&self, name: &str) -> bool {
        self.names.contains(&name.to_lowercase())
    }

    /// The deck's highest mana value among its nonland cards.
    fn highest(&self) -> f64 {
        self.mana_values.first().copied().unwrap_or(0.0)
    }

    /// What the deck has and aims for in the target named `name`.
    fn target(&self, name: &str) -> Option<(usize, i32)> {
        self.targets
            .iter()
            .find(|(known, _, _)| *known == name)
            .map(|(_, have, target)| (*have, *target))
    }
}

/// The number `word` stands for: digits, or a word up to twenty.
fn number(word: &str) -> Option<i64> {
    let word = word.to_lowercase();
    if !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit()) {
        return word.parse().ok();
    }
    WORDS
        .iter()
        .position(|known| *known == word)
        .and_then(|value| i64::try_from(value).ok())
}

/// The mana value of a cost like `{2}{G}{G}` or `{X}{R}`, and whether it has X.
fn mana_value_of(cost: &str) -> (i64, bool) {
    let mut total = 0_i64;
    let mut has_x = false;
    for symbol in cost.split('{').filter_map(|part| part.split_once('}')) {
        let symbol = symbol.0.to_uppercase();
        if symbol.is_empty() {
            continue;
        }
        if symbol.bytes().all(|byte| byte.is_ascii_digit()) {
            total = total.saturating_add(symbol.parse().unwrap_or(0));
        } else if symbol == "X" {
            has_x = true;
        } else if !matches!(symbol.as_str(), "T" | "Q" | "E" | "S") {
            total = total.saturating_add(1);
        }
    }
    (total, has_x)
}

/// Every amount of mana `card` can truthfully be said to cost, and whether a cost of it has X:
/// its mana value, each face's, every cost printed in its text or `notes`, and those added to
/// the casting cost.
fn costs_on(patterns: &Patterns, card: &BriefCard, notes: &[String]) -> (HashSet<i64>, bool) {
    let (base, mut has_x) = mana_value_of(&card.cost);
    let mut costs: HashSet<i64> = HashSet::from([whole(card.mana_value), base]);
    for face in card.cost.split(" // ") {
        let (value, x) = mana_value_of(face);
        costs.insert(value);
        has_x |= x;
    }
    let mut inner: HashSet<i64> = HashSet::new();
    // The mana a card makes isn't a cost of it.
    let own_text = patterns.adds.replace_all(&card.text, "");
    for source in std::iter::once(own_text.as_ref()).chain(notes.iter().map(String::as_str)) {
        for run in patterns.symbols.find_iter(source) {
            let (value, _) = mana_value_of(run.as_str());
            if value != 0 {
                inner.insert(value);
            }
        }
        for pattern in [&patterns.cost_word, &patterns.cost_digits] {
            inner.extend(
                pattern
                    .captures_iter(source)
                    .filter_map(|found| number(found.get(1)?.as_str())),
            );
        }
    }
    let sums: Vec<i64> = costs
        .iter()
        .flat_map(|cost| inner.iter().map(|more| cost.saturating_add(*more)))
        .collect();
    costs.extend(inner);
    costs.extend(sums);
    (costs, has_x)
}

/// The last `count` characters of `text` before byte `at`.
fn before(text: &str, at: usize, count: usize) -> &str {
    let head = text.get(..at).unwrap_or_default();
    let from = head
        .char_indices()
        .rev()
        .nth(count.saturating_sub(1))
        .map_or(0, |(index, _)| index);
    head.get(from..).unwrap_or_default()
}

/// `text` from byte `at` on.
fn after(text: &str, at: usize) -> &str {
    text.get(at..).unwrap_or_default()
}

/// Whether `text` opens with `prefix`, in any case.
fn opens_with(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

/// Whether `text` opens with the whole word `word`, in any case.
fn opens_with_word(text: &str, word: &str) -> bool {
    opens_with(text, word) && !after(text, word.len()).starts_with(|c: char| c.is_alphanumeric())
}

/// Whether `text` closes with `suffix`, in any case.
fn closes_with(text: &str, suffix: &str) -> bool {
    text.len()
        .checked_sub(suffix.len())
        .and_then(|from| text.get(from..))
        .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
}

/// Whether the sentence `reason` is in at byte `at` last named the commander or another card of
/// the deck, with no "it", "this" or `name` since: what follows is about that card.
fn about_held(patterns: &Patterns, facts: &DeckFacts, reason: &str, at: usize, name: &str) -> bool {
    let head = reason.get(..at).unwrap_or_default();
    let from = [". ", "! ", "? ", "; "]
        .iter()
        .filter_map(|end| head.rfind(end))
        .max()
        .map_or(0, |found| found.saturating_add(2));
    let head = head.get(from..).unwrap_or_default();
    // ASCII only, so a byte offset in it is the same place in `head`.
    let lower = head.to_ascii_lowercase();
    let own = name.to_lowercase();
    let own_names: Vec<&str> = std::iter::once(own.as_str())
        .chain(own.split(" // "))
        .chain(own.split(" // ").filter_map(|face| face.split(',').next()))
        .collect();
    let edge = |next: Option<char>| next.is_none_or(|c| !c.is_alphanumeric());
    let last = facts
        .names
        .iter()
        .map(String::as_str)
        .filter(|held| !own_names.contains(held))
        .chain(std::iter::once("your commander"))
        .flat_map(|held| lower.match_indices(held))
        .filter_map(|(start, held)| {
            let end = start.saturating_add(held.len());
            let named =
                held == "your commander" || after(head, start).starts_with(char::is_uppercase);
            let whole_word = edge(head.get(..start)?.chars().next_back())
                && edge(after(head, end).chars().next());
            (named && whole_word).then_some(end)
        })
        .max();
    last.is_some_and(|end| {
        let since = after(&lower, end);
        !patterns.refers_back.is_match(since) && !own_names.iter().any(|own| since.contains(own))
    })
}

/// Whether `next`, the words after a card type, make it about something other than this card's
/// own type: "creature-heavy", "artifact and enchantment removal".
fn is_no_type_claim(next: &str) -> bool {
    let opens_with_a_type = |text: &str| {
        TYPE_WORDS
            .iter()
            .any(|(word, _)| opens_with_word(text, word))
    };
    next.starts_with('-')
        || opens_with(next, " land")
        || NOT_A_TYPE_CLAIM.iter().any(|not| opens_with(next, not))
        || [" and ", " or "]
            .iter()
            .any(|join| opens_with(next, join) && opens_with_a_type(after(next, join.len())))
}

/// Whether `said`, an effect's claim with `next` after it, is about the card's having it: not
/// "its lack of haste", nor "a lifegain deck".
fn claims_effect(said: &str, next: &str) -> bool {
    let absent = said
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| ABSENCE.iter().any(|not| word.eq_ignore_ascii_case(not)));
    let about_the_deck = !POSSESSIVE.iter().any(|own| opens_with(said, own))
        && next
            .strip_prefix([' ', '-'])
            .is_some_and(|next| DECK_WORDS.iter().any(|word| opens_with_word(next, word)));
    !absent && !about_the_deck
}

/// The claims of `reason` for cutting `card` that the deck's `facts` contradict, one for each
/// rule at most, in the rules' order. `notes` are the card's note lines, and `known` the card
/// names among the reason's [`named_phrases`] that are real cards.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one rule after another over the same reason, each a few lines"
)]
pub fn check_reason(
    facts: &DeckFacts,
    card: &BriefCard,
    reason: &str,
    notes: &[String],
    known: &BTreeSet<String>,
) -> Vec<Failed> {
    let Some(patterns) = PATTERNS.as_ref() else {
        return Vec::new();
    };
    let mut out: Vec<Failed> = Vec::new();
    let mana_value = whole(card.mana_value);
    let (costs, has_x) = costs_on(patterns, card, notes);
    let least_cost = costs.iter().copied().min().unwrap_or(0);
    let name = card.name.as_str();
    let cost_shown = if card.cost.is_empty() {
        "no cost"
    } else {
        card.cost.as_str()
    };
    let all_notes = notes.join(" ");
    let about_another = |at: usize| {
        patterns
            .other_card
            .is_match(before(reason, at, OTHER_CARD_REACH))
    };
    let said = |words: &str| format!("says {:?}", words.trim());

    // What the reason says this card costs. Each claim is the number's place and the words.
    let mut cost_claims: Vec<(usize, &str, &str)> = Vec::new();
    for found in patterns.at_mana.captures_iter(reason) {
        let (Some(all), Some(number)) = (found.get(0), found.get(1)) else {
            continue;
        };
        let lead = before(reason, all.start(), 6);
        let next = after(reason, all.end());
        if closes_with(lead, "cards ")
            || closes_with(lead, "card ")
            || opens_with(next, " the commander")
            || opens_with(next, " your commander")
            || opens_with(next, ", the commander")
            || opens_with(next, ", your commander")
        {
            continue;
        }
        cost_claims.push((all.start(), number.as_str(), all.as_str()));
    }
    for found in patterns.mana_for.captures_iter(reason) {
        if let (Some(all), Some(number)) = (found.get(0), found.get(1)) {
            let words = after(all.as_str(), number.start().saturating_sub(all.start()));
            cost_claims.push((number.start(), number.as_str(), words));
        }
    }
    for found in patterns.this_mana.captures_iter(reason) {
        let (Some(all), Some(lead), Some(number)) = (found.get(0), found.get(1), found.get(2))
        else {
            continue;
        };
        let bare = matches!(lead.as_str().to_lowercase().as_str(), "a" | "an");
        let opens_a_sentence = all.start() == 0 || {
            let lead = before(reason, all.start(), 2);
            lead.ends_with(' ') && lead.starts_with(['.', '!', '?'])
        };
        let next = after(reason, all.end());
        if (bare && !opens_a_sentence) || opens_with(next, " commander") || opens_with(next, "-or-")
        {
            continue;
        }
        cost_claims.push((all.start(), number.as_str(), all.as_str()));
    }
    for pattern in [
        &patterns.its_mana_cost,
        &patterns.costs_to_cast,
        &patterns.pay_mana,
    ] {
        for found in pattern.captures_iter(reason) {
            if let (Some(all), Some(number)) = (found.get(0), found.get(1)) {
                cost_claims.push((all.start(), number.as_str(), all.as_str()));
            }
        }
    }
    for (at, word, words) in cost_claims {
        let Some(claimed) = number(word) else {
            continue;
        };
        if about_another(at) || costs.contains(&claimed) || (has_x && claimed >= least_cost) {
            continue;
        }
        // A card that makes itself cheaper can cost anything up to its mana value.
        if patterns.cheaper.is_match(&card.text) && claimed <= mana_value {
            continue;
        }
        if !patterns.refers_back.is_match(words) && about_held(patterns, facts, reason, at, name) {
            continue;
        }
        out.push(Failed {
            rule: "cost",
            what: said(words),
            fact: format!("{name} has mana value {mana_value} ({cost_shown})"),
        });
        break;
    }

    // The deck's most expensive card.
    let highest = facts.highest();
    let top = patterns.most_expensive.find_iter(reason).find(|found| {
        let next = after(reason, found.end());
        ![
            " in the candidates",
            " among the candidates",
            " of the candidates",
            " you",
            " in the format",
            " in the game",
        ]
        .iter()
        .any(|not| opens_with(next, not))
    });
    if let Some(top) = top {
        let from = top
            .start()
            .saturating_sub(before(reason, top.start(), 25).len());
        let to = top.end().saturating_add(
            after(reason, top.end())
                .chars()
                .take(5)
                .map(char::len_utf8)
                .sum(),
        );
        let around = reason.get(from..to).unwrap_or_default();
        if !patterns.not_the_top.is_match(around) && card.mana_value.trunc() < highest && !has_x {
            out.push(Failed {
                rule: "top",
                what: said(top.as_str()),
                fact: format!(
                    "{name} has mana value {mana_value}; the deck's highest is {}",
                    whole(highest)
                ),
            });
        }
    }
    if let Some(among) = patterns.among_expensive.find(reason)
        && !has_x
        && facts.mana_values.len() > 10
        && facts
            .mana_values
            .get(9)
            .is_some_and(|tenth| card.mana_value.trunc() < *tenth)
    {
        out.push(Failed {
            rule: "top",
            what: said(among.as_str()),
            fact: format!(
                "{name} has mana value {mana_value}; ten or more cards in the deck cost more"
            ),
        });
    }

    // Role counts, usual numbers and type counts.
    for found in patterns.role_count.captures_iter(reason) {
        let (Some(all), Some(count), Some(role)) = (found.get(0), found.get(1), found.get(2))
        else {
            continue;
        };
        if before(reason, all.start(), 1).starts_with(['/', '-', '+']) {
            continue;
        }
        let role = role.as_str().to_lowercase();
        let Some((_, target, roles)) = ROLE_WORDS.iter().find(|(word, _, _)| *word == role) else {
            continue;
        };
        let lead = before(reason, all.start(), 15);
        let Some(claimed) = number(count.as_str()).filter(|claimed| {
            *claimed >= 3 || (*claimed >= 1 && patterns.only_have.is_match(lead))
        }) else {
            continue;
        };
        let mut truth: Vec<i64> = target
            .and_then(|target| facts.target(target))
            .map(|(have, _)| have)
            .into_iter()
            .chain(
                roles
                    .iter()
                    .filter_map(|role| facts.roles.get(*role).copied()),
            )
            .filter_map(|have| i64::try_from(have).ok())
            .collect();
        truth.sort_unstable();
        truth.dedup();
        if truth.is_empty() || patterns.loose_count.is_match(lead) {
            continue;
        }
        let does = roles
            .iter()
            .any(|role| card.roles.iter().any(|mine| mine == role));
        let others = all.as_str().to_lowercase().contains(" other ");
        let listed = |values: &[i64]| {
            values
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<String>>()
                .join(" or ")
        };
        let less_one: Vec<i64> = truth.iter().map(|have| have.saturating_sub(1)).collect();
        let allowed = if others && does { &less_one } else { &truth };
        if allowed.contains(&claimed) {
            continue;
        }
        if others && does && truth.contains(&claimed) {
            out.push(Failed {
                rule: "count",
                what: format!("says {:?}", all.as_str()),
                fact: format!(
                    "the deck's {role} count is {} with this card among them, so {} others",
                    listed(&truth),
                    listed(&less_one)
                ),
            });
        } else if !truth.iter().any(|have| claimed.abs_diff(*have) <= 1) {
            out.push(Failed {
                rule: "count",
                what: format!("says {:?}", all.as_str()),
                fact: format!("the deck's {role} count is {}", listed(&truth)),
            });
        }
    }
    for found in patterns.usual.captures_iter(reason) {
        let (Some(all), Some(count)) = (found.get(0), found.get(1)) else {
            continue;
        };
        let Some(claimed) = number(count.as_str()) else {
            continue;
        };
        let usual = |(_, _, target): &(&str, usize, i32)| i64::from(*target) == claimed;
        if !facts.targets.is_empty() && !facts.targets.iter().any(usual) {
            let numbers: Vec<String> = facts
                .targets
                .iter()
                .map(|(name, _, target)| format!("{name} {target}"))
                .collect();
            out.push(Failed {
                rule: "count",
                what: format!("says {:?}", all.as_str()),
                fact: format!("the usual numbers are {}", numbers.join(", ")),
            });
        }
    }
    let type_count = |name: &str| facts.types.get(name).copied();
    for found in patterns.both_spell_types.captures_iter(reason) {
        let (Some(all), Some(count)) = (found.get(0), found.get(1)) else {
            continue;
        };
        let have = type_count("Instant")
            .unwrap_or(0)
            .saturating_add(type_count("Sorcery").unwrap_or(0));
        let have = i64::try_from(have).unwrap_or(i64::MAX);
        if number(count.as_str()).is_some_and(|claimed| claimed.abs_diff(have) > 2) {
            out.push(Failed {
                rule: "count",
                what: format!("says {:?}", all.as_str()),
                fact: format!("the deck has {have} instants and sorceries"),
            });
        }
    }
    for found in patterns.type_count.captures_iter(reason) {
        let (Some(all), Some(count), Some(kind)) = (found.get(0), found.get(1), found.get(2))
        else {
            continue;
        };
        if opens_with(after(reason, all.end()), " and sorceries") {
            continue;
        }
        let kind = kind.as_str().to_lowercase();
        let have = COUNTED_TYPES
            .iter()
            .find(|(word, _)| *word == kind)
            .and_then(|(_, name)| type_count(name))
            .and_then(|have| i64::try_from(have).ok());
        if let (Some(claimed), Some(have)) = (number(count.as_str()), have)
            && claimed >= 5
            && claimed.abs_diff(have) > 2
        {
            out.push(Failed {
                rule: "count",
                what: format!("says {:?}", all.as_str()),
                fact: format!("the deck has {have} {kind}"),
            });
        }
    }

    // Plenty of a role the deck is under the usual number for.
    for found in patterns.surplus.captures_iter(reason) {
        let (Some(all), Some(role)) = (found.get(0), found.get(1)) else {
            continue;
        };
        let role = role.as_str().to_lowercase();
        let target = ROLE_WORDS
            .iter()
            .find(|(word, _, _)| *word == role)
            .and_then(|(_, target, _)| *target);
        if let Some(target) = target
            && let Some((have, usual)) = facts.target(target)
            && usual != 0
            && i64::try_from(have).unwrap_or(i64::MAX) < i64::from(usual)
        {
            out.push(Failed {
                rule: "surplus",
                what: format!("says {:?}", all.as_str()),
                fact: format!("the deck has {have} {target} against a usual {usual}"),
            });
        }
    }

    // Short of a role the deck has more than its usual number of.
    for found in patterns.shortage.captures_iter(reason) {
        let (Some(all), None, Some(role)) = (found.get(0), found.get(1), found.get(2)) else {
            continue;
        };
        let role = role.as_str().to_lowercase();
        let target = ROLE_WORDS
            .iter()
            .find(|(word, _, _)| *word == role)
            .and_then(|(_, target, _)| *target);
        if let Some(target) = target
            && let Some((have, usual)) = facts.target(target)
            && usual != 0
            && i64::try_from(have).unwrap_or(i64::MAX) > i64::from(usual)
        {
            out.push(Failed {
                rule: "surplus",
                what: format!("says {:?}", all.as_str()),
                fact: format!("the deck has {have} {target} against a usual {usual}"),
            });
        }
    }

    // Power and toughness.
    if let Some(size) = card.size.as_deref().filter(|size| size.contains('/'))
        && !size.contains('*')
        && !patterns.size_moves.is_match(&card.text)
    {
        for found in patterns.size.find_iter(reason) {
            let joins = |c: char| c.is_alphanumeric() || c == '_';
            let lead = before(reason, found.start(), 1);
            let next = after(reason, found.end());
            if lead.starts_with(|c: char| joins(c) || matches!(c, '+' | '-' | '/'))
                || next.starts_with(|c: char| joins(c) || c == '/')
                || before(reason, found.start(), 3).contains(['+', '-'])
                || opens_with(next, " token")
                || patterns.meets.is_match(before(reason, found.start(), 25))
            {
                continue;
            }
            let claimed = found.as_str();
            if claimed != size
                && !card.text.contains(claimed)
                && !all_notes.contains(claimed)
                && !about_another(found.start())
            {
                out.push(Failed {
                    rule: "size",
                    what: format!("says {claimed}"),
                    fact: format!("{name} is {size}"),
                });
            }
        }
    }

    // A commander the deck doesn't have.
    if facts.commanders.is_empty()
        && let Some(found) = patterns.your_commander.find(reason)
    {
        out.push(Failed {
            rule: "commander",
            what: said(found.as_str()),
            fact: "the deck has no commander".to_owned(),
        });
    }

    // The commander's cost.
    let commander_costs: Vec<i64> = facts.commanders.iter().map(|(_, cost)| *cost).collect();
    let together = commander_costs
        .iter()
        .copied()
        .fold(0_i64, i64::saturating_add);
    for found in patterns.commander_cost.captures_iter(reason) {
        let Some(all) = found.get(0) else {
            continue;
        };
        let claimed = (1..=3)
            .find_map(|group| found.get(group))
            .and_then(|word| number(word.as_str()));
        if let Some(claimed) = claimed
            && !commander_costs.is_empty()
            && !commander_costs.contains(&claimed)
            && claimed != together
        {
            let names: Vec<&str> = facts
                .commanders
                .iter()
                .map(|(name, _)| name.as_str())
                .collect();
            let costs: Vec<String> = commander_costs.iter().map(ToString::to_string).collect();
            out.push(Failed {
                rule: "commander",
                what: format!("says {:?}", all.as_str()),
                fact: format!(
                    "the commander ({}) has mana value {}",
                    names.join(", "),
                    costs.join(", ")
                ),
            });
        }
    }

    // What kind of card this is.
    for found in patterns.own_type.captures_iter(reason) {
        let (Some(all), Some(kind)) = (found.get(0), found.get(1)) else {
            continue;
        };
        if is_no_type_claim(after(reason, all.end())) {
            continue;
        }
        let kind = kind.as_str().to_lowercase();
        let Some((_, written)) = TYPE_WORDS.iter().find(|(word, _)| *word == kind) else {
            continue;
        };
        let can_be_a_creature =
            *written == "Creature" && patterns.becomes_creature.is_match(&card.text);
        if !card.type_line.contains(written) && !can_be_a_creature {
            out.push(Failed {
                rule: "type",
                what: format!("says {:?}", all.as_str()),
                fact: format!("{name} is {}", card.type_line),
            });
        }
    }

    // An effect or keyword the card's text does not have.
    for (word, says, proof) in &patterns.effects {
        if let Some(found) = says
            .find_iter(reason)
            .find(|found| claims_effect(found.as_str(), after(reason, found.end())))
            && !proof.is_match(&card.text)
            && !proof.is_match(&all_notes)
        {
            out.push(Failed {
                rule: "word",
                what: said(found.as_str()),
                fact: format!("{name}'s text has no {word}"),
            });
        }
    }

    // What mana it makes.
    let adds: Vec<&str> = patterns
        .adds
        .captures_iter(&card.text)
        .filter_map(|found| Some(found.get(1)?.as_str()))
        .collect();
    if !adds.is_empty() {
        let made: HashSet<char> = adds
            .iter()
            .flat_map(|added| patterns.color_symbol.captures_iter(added))
            .filter_map(|found| found.get(1)?.as_str().chars().next())
            .collect();
        let any = adds.iter().any(|added| patterns.any_color.is_match(added));
        let symbol_of = |color: &str| {
            COLORS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(color))
                .map(|(_, symbol)| *symbol)
        };
        let made_words = || {
            COLORS
                .iter()
                .filter(|(_, symbol)| made.contains(symbol))
                .map(|(name, _)| *name)
                .collect::<Vec<&str>>()
                .join(" and ")
        };
        let only = patterns.only_makes.find_iter(reason).find(|found| {
            let next = after(reason, found.end());
            !opens_with(next, " and ") && !opens_with(next, " or ")
        });
        if let Some(only) = only
            && (any || made.len() > 1)
            && facts.colors != 1
        {
            out.push(Failed {
                rule: "color",
                what: format!("says {:?}", only.as_str()),
                fact: format!(
                    "{name} makes {}",
                    if any {
                        "any color".to_owned()
                    } else {
                        made_words()
                    }
                ),
            });
        }
        if let Some(found) = patterns.makes.captures(reason)
            && !any
            && !made.is_empty()
        {
            let wrong = (1..=2)
                .filter_map(|group| found.get(group))
                .filter_map(|color| symbol_of(color.as_str()))
                .any(|symbol| !made.contains(&symbol));
            if wrong {
                out.push(Failed {
                    rule: "color",
                    what: format!("says {:?}", found.get(0).map_or("", |all| all.as_str())),
                    fact: format!("{name} makes {}", made_words()),
                });
            }
        }
    }

    // A card named that the deck does not hold.
    let own_name = name.to_lowercase();
    for phrase in patterns.card_name.find_iter(reason) {
        let absent = phrase_names(phrase.as_str()).into_iter().find(|named| {
            known.contains(*named)
                && !facts.holds(named)
                && !own_name.contains(&named.to_lowercase())
                && !card.text.to_lowercase().contains(&named.to_lowercase())
        });
        if let Some(absent) = absent {
            out.push(Failed {
                rule: "absent",
                what: format!("names {absent}"),
                fact: format!("{absent} is not in this deck"),
            });
        }
    }

    // Words the player has no way to follow.
    if let Some(leak) = patterns.leak.find(reason) {
        out.push(Failed {
            rule: "leak",
            what: format!("says {:?}", leak.as_str()),
            fact: "the player never sees the candidate list or the app's notes".to_owned(),
        });
    }

    // How many colors the deck is.
    if let Some(found) = patterns.color_count.captures(reason)
        && facts.colors != 0
    {
        let claimed = (1..=3)
            .find_map(|group| found.get(group))
            .and_then(|word| number(word.as_str()));
        if claimed != i64::try_from(facts.colors).ok() {
            out.push(Failed {
                rule: "colors",
                what: format!("says {:?}", found.get(0).map_or("", |all| all.as_str())),
                fact: format!("the deck is {} colors", facts.colors),
            });
        }
    }

    let mut seen: Vec<&str> = Vec::new();
    out.retain(|failed| {
        let first = !seen.contains(&failed.rule);
        seen.push(failed.rule);
        first
    });
    out
}

/// The names a capitalized `phrase` of a reason may hold: the whole phrase, and what stands
/// before its first and after its last " and ", each also without words that only open the
/// sentence ("Unlike", "Next to"). One word left over is too common to be read as a name.
fn phrase_names(phrase: &str) -> Vec<&str> {
    fn trim(name: &str) -> &str {
        name.trim_matches([' ', ','])
    }
    let first = phrase.split(" and ").next().unwrap_or(phrase);
    let last = phrase.rsplit(" and ").next().unwrap_or(phrase);
    let mut names = vec![trim(phrase), trim(first), trim(last)];
    let bare: Vec<&str> = names
        .iter()
        .filter_map(|name| name.split_once(' '))
        .filter(|(opener, _)| OPENERS.contains(opener))
        .map(|(_, rest)| match rest.split_once(' ') {
            Some((joiner, name)) if joiner.starts_with(char::is_lowercase) => name,
            _ => rest,
        })
        .filter(|name| name.contains(' '))
        .collect();
    names.extend(bare);
    names
}

/// Every run of capitalized words in `reason` that could be a card's name, for looking up which
/// are real cards before [`check_reason`] reads the reason.
#[must_use]
pub fn named_phrases(reason: &str) -> Vec<String> {
    let Some(patterns) = PATTERNS.as_ref() else {
        return Vec::new();
    };
    let mut names: Vec<String> = patterns
        .card_name
        .find_iter(reason)
        .flat_map(|phrase| phrase_names(phrase.as_str()))
        .map(ToOwned::to_owned)
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::domain::tune::brief::tests::test_card;

    /// The prototype's code check on stored reasons: each card, its deck's facts, the reason
    /// and the rules the prototype fires on it.
    const CASES: &str = include_str!("../../../../tests/fixtures/tune/factcheck_cases.json");

    #[derive(Deserialize)]
    struct Case {
        card: CaseCard,
        notes: Vec<String>,
        reason: String,
        rules: Vec<String>,
        deck: CaseDeck,
    }

    #[derive(Deserialize)]
    struct CaseCard {
        name: String,
        cost: String,
        mana_value: f64,
        r#type: String,
        text: String,
        roles: Vec<String>,
        size: String,
    }

    #[derive(Deserialize)]
    struct CaseDeck {
        mana_values: Vec<f64>,
        roles: HashMap<String, usize>,
        targets: Vec<(String, usize, i32)>,
        types: HashMap<String, usize>,
        commanders: Vec<(String, i64)>,
        colors: usize,
        held: Vec<String>,
        known: Vec<String>,
    }

    fn target_key(name: &str) -> &'static str {
        ["lands", "ramp", "draw", "removal", "wipes"]
            .into_iter()
            .find(|known| *known == name)
            .unwrap()
    }

    /// A three-color deck with a six-mana commander: 12 ramp against a usual 10, 6 draw against
    /// 10, 2 wipes against 3, 30 creatures, and Big Thing at seven the most expensive card.
    fn deck() -> DeckFacts {
        DeckFacts {
            names: [
                "big thing",
                "sol ring",
                "the boss",
                "krenko, mob boss",
                "krenko",
            ]
            .into_iter()
            .map(ToOwned::to_owned)
            .collect(),
            mana_values: vec![
                7.0, 6.0, 6.0, 5.0, 5.0, 5.0, 4.0, 4.0, 4.0, 4.0, 3.0, 2.0, 1.0,
            ],
            roles: [
                ("ramp", 12),
                ("draw", 4),
                ("card_advantage", 6),
                ("wipe", 2),
                ("tokens", 9),
            ]
            .into_iter()
            .map(|(role, count)| (role.to_owned(), count))
            .collect(),
            targets: vec![
                ("lands", 37, 37),
                ("ramp", 12, 10),
                ("draw", 6, 10),
                ("removal", 8, 8),
                ("wipes", 2, 3),
            ],
            types: [
                ("Creature", 30),
                ("Instant", 8),
                ("Sorcery", 6),
                ("Land", 37),
            ]
            .into_iter()
            .map(|(name, count)| (name.to_owned(), count))
            .collect(),
            commanders: vec![("The Boss".to_owned(), 6)],
            colors: 3,
        }
    }

    fn card(cost: &str, mana_value: f64, type_line: &str, text: &str, roles: &[&str]) -> BriefCard {
        BriefCard {
            mana_value,
            ..test_card("Test Card", cost, type_line, text, roles)
        }
    }

    /// No rule fired.
    const NONE: [&str; 0] = [];

    fn rules(card: &BriefCard, reason: &str) -> Vec<&'static str> {
        rules_knowing(card, reason, &[])
    }

    fn rules_knowing(card: &BriefCard, reason: &str, known: &[&str]) -> Vec<&'static str> {
        let known = known.iter().map(|name| (*name).to_owned()).collect();
        check_reason(&deck(), card, reason, &[], &known)
            .into_iter()
            .map(|failed| failed.rule)
            .collect()
    }

    #[test]
    fn every_pattern_compiles() {
        assert!(PATTERNS.is_some());
    }

    #[test]
    fn the_prototypes_verdicts_on_stored_reasons_are_ours() {
        let cases: Vec<Case> = serde_json::from_str(CASES).unwrap();
        assert!(cases.len() > 100);
        let mut fired = 0;
        for case in cases {
            let facts = DeckFacts {
                names: case
                    .deck
                    .held
                    .iter()
                    .map(|name| name.to_lowercase())
                    .collect(),
                mana_values: case.deck.mana_values,
                roles: case.deck.roles,
                targets: case
                    .deck
                    .targets
                    .iter()
                    .map(|(name, have, target)| (target_key(name), *have, *target))
                    .collect(),
                types: case.deck.types,
                commanders: case.deck.commanders,
                colors: case.deck.colors,
            };
            let card = BriefCard {
                mana_value: case.card.mana_value,
                size: Some(case.card.size).filter(|size| !size.is_empty()),
                ..test_card(
                    &case.card.name,
                    &case.card.cost,
                    &case.card.r#type,
                    &case.card.text,
                    &case
                        .card
                        .roles
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>(),
                )
            };
            let known = case.deck.known.into_iter().collect();
            let ours: Vec<&str> = check_reason(&facts, &card, &case.reason, &case.notes, &known)
                .into_iter()
                .map(|failed| failed.rule)
                .collect();
            assert_eq!(ours, case.rules, "{}: {}", case.card.name, case.reason);
            fired += usize::from(!ours.is_empty());
        }
        assert!(fired >= 30, "{fired} cases fire a rule");
    }

    #[test]
    fn a_cost_the_card_does_not_have_fails_and_any_cost_printed_on_it_holds() {
        let wrath = card(
            "{2}{W}{W}",
            4.0,
            "Sorcery",
            "Destroy all creatures.\nFlashback {5}{W}{W}",
            &["wipe"],
        );
        assert_eq!(
            rules(
                &wrath,
                "At six mana it is slow for what it does in your deck."
            ),
            ["cost"]
        );
        assert_eq!(
            rules(&wrath, "At four mana it is fine, but you rarely need it."),
            NONE
        );
        assert_eq!(
            rules(
                &wrath,
                "At seven mana the flashback is too slow to count on."
            ),
            NONE
        );
        assert_eq!(
            rules(&wrath, "This six-mana sweeper clears your own board too."),
            ["cost"]
        );
        assert_eq!(
            rules(&wrath, "Six mana for a sweeper is a lot in this deck."),
            ["cost"]
        );
        assert_eq!(
            rules(&wrath, "It costs five to cast and clears your own board."),
            ["cost"]
        );
        // A cost said of another card, or of the commander, is not this card's.
        assert_eq!(
            rules(
                &wrath,
                "It is slower than Big Thing at seven mana, and does less."
            ),
            NONE
        );
        assert_eq!(
            rules(&wrath, "With a six-mana commander you want cheaper plays."),
            NONE
        );
        // Mid-sentence "a six-mana" with nothing saying it is this card is left alone.
        assert_eq!(
            rules(
                &wrath,
                "You would rather hold up a six-mana play than cast it."
            ),
            NONE
        );
        // X can be anything from the least cost up.
        let fireball = card("{X}{R}", 1.0, "Sorcery", "Fireball deals X damage.", &[]);
        assert_eq!(
            rules(
                &fireball,
                "At six mana it only deals five damage to one target."
            ),
            NONE
        );
    }

    #[test]
    fn only_the_dearest_card_is_the_most_expensive() {
        let six = card("{4}{G}{G}", 6.0, "Creature — Beast", "Trample", &[]);
        assert_eq!(
            rules(
                &six,
                "This is your most expensive card and it rarely gets cast."
            ),
            ["top"]
        );
        assert_eq!(
            rules(
                &six,
                "This is one of your most expensive cards and rarely gets cast."
            ),
            NONE
        );
        let seven = card("{5}{G}{G}", 7.0, "Creature — Beast", "Trample", &[]);
        assert_eq!(
            rules(
                &seven,
                "This is your most expensive card and it rarely gets cast."
            ),
            NONE
        );
        let three = card("{2}{G}", 3.0, "Creature — Elf", "Reach", &[]);
        assert_eq!(
            rules(&three, "It is among the most expensive plays you have."),
            ["top"]
        );
    }

    #[test]
    fn a_role_count_has_to_be_the_decks_and_other_leaves_the_card_out() {
        let rock = card("{2}", 2.0, "Artifact", "{T}: Add {C}.", &["ramp"]);
        assert_eq!(
            rules(
                &rock,
                "You have 12 ramp pieces, so this one is easy to lose."
            ),
            NONE
        );
        assert_eq!(
            rules(
                &rock,
                "You have 11 other ramp cards that do more than this."
            ),
            NONE
        );
        assert_eq!(
            rules(
                &rock,
                "You have 12 other ramp cards that do more than this."
            ),
            ["count"]
        );
        assert_eq!(
            rules(
                &rock,
                "You have 17 ramp pieces, so this one is easy to lose."
            ),
            ["count"]
        );
        // One off is close enough, and a loose count is not a claim.
        assert_eq!(
            rules(
                &rock,
                "You have 13 ramp pieces, so this one is easy to lose."
            ),
            NONE
        );
        assert_eq!(
            rules(
                &rock,
                "You have more than 20 ramp pieces already in the deck."
            ),
            NONE
        );
        assert_eq!(
            rules(&rock, "That is well past the usual 12 for Commander decks."),
            ["count"]
        );
        assert_eq!(
            rules(&rock, "That is well past the usual 10 for Commander decks."),
            NONE
        );
        assert_eq!(
            rules(
                &rock,
                "A deck with 18 creatures gets little from this card."
            ),
            ["count"]
        );
        assert_eq!(
            rules(
                &rock,
                "A deck with 29 creatures gets little from this card."
            ),
            NONE
        );
        assert_eq!(
            rules(
                &rock,
                "You run 30 instants and sorceries, so it is crowded."
            ),
            ["count"]
        );
    }

    #[test]
    fn plenty_of_a_role_the_deck_is_short_of_fails() {
        let spell = card("{1}{U}", 2.0, "Instant", "Draw two cards.", &["draw"]);
        assert_eq!(
            rules(&spell, "You have plenty of card draw without this one."),
            ["surplus"]
        );
        assert_eq!(
            rules(
                &spell,
                "You have plenty of ramp, and this adds nothing to it."
            ),
            NONE
        );
    }

    #[test]
    fn a_size_has_to_be_the_cards_own() {
        let mut bear = card("{1}{G}", 2.0, "Creature — Bear", "Vigilance", &[]);
        bear.size = Some("2/2".to_owned());
        assert_eq!(
            rules(&bear, "A 4/4 body does little for you at this point."),
            ["size"]
        );
        assert_eq!(
            rules(&bear, "A 2/2 body does little for you at this point."),
            NONE
        );
        assert_eq!(
            rules(&bear, "It gives +1/+1 and that does little for you here."),
            NONE
        );
        bear.text = "Vigilance\nCreate a 3/3 Beast token.".to_owned();
        assert_eq!(
            rules(&bear, "The 3/3 it makes does little for you at this point."),
            NONE
        );
    }

    #[test]
    fn the_commanders_cost_is_the_commanders() {
        let any = card("{1}", 1.0, "Artifact", "", &[]);
        assert_eq!(
            rules(
                &any,
                "Your commander costs four, so this comes down too late."
            ),
            ["commander"]
        );
        assert_eq!(
            rules(
                &any,
                "Your commander costs six, so this comes down too late."
            ),
            NONE
        );
        assert_eq!(
            rules(
                &any,
                "A three-mana commander does not need this kind of help."
            ),
            ["commander"]
        );
    }

    #[test]
    fn the_cards_type_is_the_one_on_its_type_line() {
        let aura = card("{1}{W}", 2.0, "Enchantment — Aura", "Enchant creature", &[]);
        assert_eq!(
            rules(&aura, "This artifact does little once it is on the table."),
            ["type"]
        );
        assert_eq!(
            rules(
                &aura,
                "This enchantment does little once it is on the table."
            ),
            NONE
        );
        assert_eq!(
            rules(
                &aura,
                "This artifact deck has better things to do with two mana."
            ),
            NONE
        );
        let vehicle = card("{2}", 2.0, "Artifact — Vehicle", "Crew 1", &[]);
        assert_eq!(
            rules(
                &vehicle,
                "This creature needs another body before it can attack."
            ),
            NONE
        );
    }

    #[test]
    fn an_effect_the_text_lacks_fails() {
        let bear = card("{1}{G}", 2.0, "Creature — Bear", "Vigilance", &[]);
        assert_eq!(
            rules(
                &bear,
                "Its lifelink is not worth a slot in a deck like this."
            ),
            ["word"]
        );
        assert_eq!(
            rules(&bear, "It is a flier, but too small to matter here."),
            ["word"]
        );
        let looter = card(
            "{1}{U}",
            2.0,
            "Creature — Merfolk",
            "{T}: Draw a card, then discard a card.",
            &[],
        );
        assert_eq!(
            rules(
                &looter,
                "It loots once a turn, which is slow for this deck."
            ),
            NONE
        );
        assert_eq!(
            rules(&bear, "It loots once a turn, which is slow for this deck."),
            ["word"]
        );
    }

    #[test]
    fn the_mana_it_makes_is_what_its_text_adds() {
        let signet = card("{2}", 2.0, "Artifact", "{1}, {T}: Add {W}{B}.", &["ramp"]);
        assert_eq!(
            rules(&signet, "It only makes white, which you need least."),
            ["color"]
        );
        assert_eq!(
            rules(&signet, "It makes green, a color you are not in."),
            ["color"]
        );
        assert_eq!(
            rules(&signet, "It makes white and black, your two best colors."),
            NONE
        );
        let lotus = card(
            "{3}",
            3.0,
            "Artifact",
            "{T}: Add one mana of any color.",
            &["ramp"],
        );
        assert_eq!(
            rules(&lotus, "It only makes red, which you need least."),
            ["color"]
        );
    }

    #[test]
    fn a_real_card_the_deck_does_not_hold_fails() {
        let any = card("{1}", 1.0, "Artifact", "", &[]);
        let reason = "Arcane Signet does this job better than this card does.";
        assert_eq!(named_phrases(reason), ["Arcane Signet"]);
        assert_eq!(rules_knowing(&any, reason, &["Arcane Signet"]), ["absent"]);
        assert_eq!(
            rules(&any, reason),
            NONE,
            "not a card as far as anyone looked"
        );
        let held = "Sol Ring and Big Thing do this job better than this card.";
        assert_eq!(rules_knowing(&any, held, &["Sol Ring", "Big Thing"]), NONE);
        assert_eq!(
            rules_knowing(&any, "Test Card is slow.", &["Test Card"]),
            NONE
        );
    }

    #[test]
    fn a_true_sentence_about_the_deck_or_a_removal_is_no_type_claim() {
        let spell = card("{2}{G}{G}", 4.0, "Sorcery", "Draw a card.", &[]);
        for reason in [
            "In this creature-heavy deck, it sits in your hand.",
            "This enchantment-based deck wants more than this.",
            "This artifact and enchantment removal rarely has a target.",
            "This creature or planeswalker removal rarely has a target.",
            "This creature tutor finds nothing here.",
        ] {
            assert_eq!(rules(&spell, reason), NONE, "{reason}");
        }
        for reason in [
            "This creature is too slow for the deck.",
            "This creature and artifacts like it do little here.",
        ] {
            assert_eq!(rules(&spell, reason), ["type"], "{reason}");
        }
    }

    #[test]
    fn a_lack_or_the_decks_theme_is_no_claim_that_the_card_has_the_word() {
        let spell = card("{2}{G}{G}", 4.0, "Sorcery", "Draw a card.", &[]);
        for reason in [
            "Its lack of haste means it rarely attacks.",
            "This is a lifegain deck, and this does nothing for it.",
        ] {
            assert_eq!(rules(&spell, reason), NONE, "{reason}");
        }
        for reason in [
            "Its haste is wasted here.",
            "Its lack of haste hurts, and its lifelink is too small.",
            "Its lack of haste hurts, and its haste is wasted.",
        ] {
            assert_eq!(rules(&spell, reason), ["word"], "{reason}");
        }
    }

    #[test]
    fn the_cards_own_word_is_a_claim_whatever_follows_it() {
        let spell = card("{2}{G}{G}", 4.0, "Sorcery", "Draw a card.", &[]);
        for reason in [
            "Its lifelink builds a lead you don't need.",
            "This card's trample builds nothing here.",
            "Its lifegain theme is off plan.",
        ] {
            assert_eq!(rules(&spell, reason), ["word"], "{reason}");
        }
        for reason in [
            "This is a lifegain build, and this does nothing for it.",
            "This is a card for lifegain decks.",
        ] {
            assert_eq!(rules(&spell, reason), NONE, "{reason}");
        }
    }

    #[test]
    fn a_deck_named_by_its_theme_or_build_is_no_claim_about_the_card() {
        let spell = card("{2}{G}{G}", 4.0, "Sorcery", "Draw a card.", &[]);
        for reason in [
            "This is a lifegain-themed deck, and this does nothing for it.",
            "This is a lifegain-focused deck, and this does nothing for it.",
            "This is a payoff for lifegain builds, and yours isn't one.",
            "This is a card for lifegain strategies.",
        ] {
            assert_eq!(rules(&spell, reason), NONE, "{reason}");
        }
        assert_eq!(rules(&spell, "This is a lifelink themed card."), ["word"]);
    }

    #[test]
    fn a_card_named_in_the_cards_own_text_is_not_absent() {
        let half = card(
            "{2}{W}{W}",
            4.0,
            "Creature",
            "(Melds with Bruna, the Fading Light.)",
            &[],
        );
        let pair = "It melds with Bruna, the Fading Light, which is not in your deck.";
        let known = ["Bruna, the Fading Light"];
        assert_eq!(rules_knowing(&half, pair, &known), NONE);
        let other = card("{2}{W}{W}", 4.0, "Creature", "", &[]);
        assert_eq!(rules_knowing(&other, pair, &known), ["absent"]);
    }

    #[test]
    fn words_a_player_cannot_follow_and_a_wrong_color_count_fail() {
        let any = card("{1}", 1.0, "Artifact", "", &[]);
        assert_eq!(
            rules(&any, "Of the candidates this does the least for you."),
            ["leak"]
        );
        assert_eq!(
            rules(&any, "The count fact says the deck has few artifacts."),
            ["leak"]
        );
        assert_eq!(
            rules(&any, "In a two-color deck this fixing is not needed."),
            ["colors"]
        );
        assert_eq!(
            rules(&any, "In a three-color deck this fixing is not needed."),
            NONE
        );
    }

    #[test]
    fn a_cost_is_read_against_the_card_it_is_said_of() {
        let signet = card("{2}", 2.0, "Artifact", "{1}, {T}: Add {U}{B}.", &["ramp"]);
        assert_eq!(rules(&signet, "At four mana it is slow."), ["cost"]);
        let golem = card(
            "{7}",
            7.0,
            "Artifact Creature",
            "Affinity for artifacts",
            &[],
        );
        assert_eq!(
            rules(&golem, "It costs two to cast with your artifacts."),
            NONE
        );
        assert_eq!(rules(&golem, "It costs nine to cast."), ["cost"]);
        let two = card("{1}{G}", 2.0, "Sorcery", "Draw a card.", &[]);
        for reason in [
            "Your commander comes down at four mana, so this is late.",
            "At four mana, your commander is the better play.",
            "Big Thing comes down at seven mana and does more.",
        ] {
            assert_eq!(rules(&two, reason), NONE, "{reason}");
        }
        for reason in [
            "Next to Big Thing, this six-mana spell is slow.",
            "Big Thing does more, and Test Card comes down at six mana.",
            "Big Thing does more. At six mana this is slow.",
        ] {
            assert_eq!(rules(&two, reason), ["cost"], "{reason}");
        }
    }

    #[test]
    fn only_a_card_that_is_cheaper_itself_can_cost_less_than_its_mana_value() {
        let reason = "It costs two to cast.";
        for text in [
            "This spell costs {X} less to cast, where X is the number of Elves you control.",
            "Flying, convoke",
            "If you control a commander, you may cast this spell without paying its mana cost.",
        ] {
            assert_eq!(
                rules(&card("{5}", 5.0, "Creature", text, &[]), reason),
                NONE,
                "{text}"
            );
        }
        for text in [
            "Elf spells you cast cost {1} less to cast.",
            "Artifact spells you cast have convoke.",
            "You may cast the exiled card without paying its mana cost.",
        ] {
            assert_eq!(
                rules(&card("{5}", 5.0, "Creature", text, &[]), reason),
                ["cost"],
                "{text}"
            );
        }
    }

    #[test]
    fn a_wrong_count_shortage_commander_or_absent_card_fails_however_it_is_put() {
        let spell = card("{2}{G}{G}", 4.0, "Sorcery", "Draw a card.", &[]);
        let mut facts = deck();
        facts.targets = vec![("draw", 14, 10), ("wipes", 6, 3)];
        facts.roles = [("draw".to_owned(), 14), ("wipe".to_owned(), 6)]
            .into_iter()
            .collect();
        let known = ["Demonic Tutor".to_owned(), "Flash".to_owned()]
            .into_iter()
            .collect();
        let first = |facts: &DeckFacts, reason: &str| {
            check_reason(facts, &spell, reason, &[], &known)
                .first()
                .map(|failed| failed.rule)
        };
        for (reason, rule) in [
            (
                "You only have two board wipes, and this is not one.",
                Some("count"),
            ),
            ("You only have six board wipes.", None),
            (
                "Your deck is short on card draw, and this gives none.",
                Some("surplus"),
            ),
            ("When you are short on card draw, this gives none.", None),
            (
                "Unlike Demonic Tutor, it only finds a land.",
                Some("absent"),
            ),
            (
                "Next to Demonic Tutor, it only finds a land.",
                Some("absent"),
            ),
            ("With Flash, it would be fine.", None),
            ("Next to Flash, it is slow.", None),
            ("Your commander does not need this.", None),
        ] {
            assert_eq!(first(&facts, reason), rule, "{reason}");
        }
        facts.commanders.clear();
        assert_eq!(
            first(&facts, "Your commander does not need this."),
            Some("commander")
        );
        assert_eq!(first(&facts, "Your Commander deck does not need it."), None);
    }

    #[test]
    fn a_size_said_of_another_creature_is_not_the_cards() {
        let mut bear = card("{1}{G}", 2.0, "Creature — Bear", "Vigilance", &[]);
        bear.size = Some("2/1".to_owned());
        for reason in [
            "It trades with any 1/1 token and little else.",
            "It dies to every 1/1 and attacks into a 3/3 badly.",
        ] {
            assert_eq!(rules(&bear, reason), NONE, "{reason}");
        }
        for reason in ["A 4/4 body does little here.", "It turns into a 4/4."] {
            assert_eq!(rules(&bear, reason), ["size"], "{reason}");
        }
    }

    #[test]
    fn a_cost_is_read_off_its_symbols() {
        assert_eq!(mana_value_of("{2}{G}{G}"), (4, false));
        assert_eq!(mana_value_of("{X}{R}"), (1, true));
        assert_eq!(mana_value_of("{1}{W/B}, {T}"), (2, false));
        assert_eq!(mana_value_of(""), (0, false));
        assert_eq!(number("Twelve"), Some(12));
        assert_eq!(number("40"), Some(40));
        assert_eq!(number("many"), None);
    }
}
