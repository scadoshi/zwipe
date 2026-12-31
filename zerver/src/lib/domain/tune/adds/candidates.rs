//! The list of cards a deck could add, built in code before any model is asked.
//!
//! A commander with play data behind it gets [`mix`]'s list: the cards its other decks play
//! and this one doesn't, by play rate, with places kept for each count [`needs`] says the deck
//! is short on. A commander with none, or too few decks, gets [`by_rank`]'s list, which goes
//! by EDHREC rank alone.

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;

use regex::Regex;
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::card_faces::CardFace;
use zwipe_core::domain::deck::TargetKind;

use crate::domain::tune::adds::roles;
use crate::domain::tune::brief::{self, Brief, BriefCard, Play, target_name};
use crate::domain::tune::notes::creature_types;
use crate::domain::tune::shortlist::{MIN_CARD_DECKS, THIN_DECKS};
use crate::domain::tune::text::{self, Pattern, compile};

/// A card fewer than 3 in 100 of the commander's decks play isn't offered on play data alone.
pub const MIN_RATE: f64 = 0.03;
/// The share of the list kept for what the deck is short on.
const NEED_SHARE: f64 = 0.25;
/// How deep into the whole pool's EDHREC ranking the filler for a short count looks.
pub const FILLER_DEPTH: usize = 6000;
/// Days a card shown as an add on a deck stays out of that deck's later lists, counted from
/// the run that showed it.
pub const SHOWN_REST_DAYS: i32 = 7;
/// Days a card the player removed from a deck stays out of that deck's lists, counted from
/// the removal. The deck's card search holds a removed card out as long.
pub const REMOVED_REST_DAYS: i32 = 30;
/// How deep into the ranking of the cards inside the deck's colors [`by_rank`] looks.
pub const RANKED_DEPTH: usize = 4000;
/// Creatures in 100 cards that a deck tagged for creatures usually runs, a rule of thumb.
const CREATURES_PER_100: f64 = 25.0;
/// A tagged theme with fewer cards than this rarely shows up in a game.
const THIN_THEME: usize = 10;
/// The strategy tags that lean on creatures.
const CREATURE_TAGS: [&str; 7] = [
    "aggro",
    "tribal",
    "attack_triggers",
    "etb",
    "clone",
    "blink",
    "tokens",
];
/// The roles a strategy tag can be thin on.
const THEME_ROLES: [&str; 13] = [
    "tokens",
    "burn",
    "energy",
    "counters",
    "lifegain",
    "sacrifice",
    "mill",
    "blink",
    "draw",
    "counterspell",
    "copy",
    "recursion",
    "aggression",
];
/// Every role tag the app counts with.
const ROLE_NAMES: [&str; 26] = [
    "aggression",
    "tokens",
    "ramp",
    "removal",
    "burn",
    "anthem",
    "sacrifice",
    "evasion",
    "lifegain",
    "protection",
    "pump",
    "card_advantage",
    "counters",
    "draw",
    "drain",
    "stax",
    "untap",
    "wipe",
    "copy",
    "tutor",
    "recursion",
    "counterspell",
    "energy",
    "blink",
    "mill",
    "graveyard_hate",
];

/// A basic land type named in rules text.
static BASIC_TYPE: Pattern =
    Pattern::new(|| compile(r"\b(Plains|Island|Swamp|Mountain|Forest)s?\b"));
/// A color of spells or of the player's own permanents named in rules text.
static COLOR_OF_SPELLS: Pattern = Pattern::new(|| {
    compile(
        r"(?i)\b(white|blue|black|red|green) (?:spells|creatures you control|permanents you control)",
    )
});

/// A card the deck doesn't hold, as the card catalog knows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolCard {
    /// The card, with the role tags its own words bear out.
    pub card: BriefCard,
    /// The role tags the app gives it, borne out or not.
    pub app_roles: Vec<String>,
    /// Its EDHREC rank. Lower is played more.
    pub rank: i32,
    /// Its place by rank among every card a Commander deck may play, from 1.
    pub place: usize,
}

/// One printing of a card as the card catalog stores it, with where it stands by rank.
#[derive(Debug, Clone, PartialEq)]
pub struct Printing {
    /// The printing's id.
    pub id: Uuid,
    /// The card's name, both faces of a two-faced card.
    pub name: String,
    /// Its mana cost, where the card itself and not its faces carries one.
    pub mana_cost: Option<String>,
    /// Its mana value.
    pub mana_value: f64,
    /// Its type line.
    pub type_line: Option<String>,
    /// Its rules text, where the card itself and not its faces carries it.
    pub oracle_text: Option<String>,
    /// Its faces, for a card with more than one.
    pub faces: Vec<CardFace>,
    /// Its printed power.
    pub power: Option<String>,
    /// Its printed toughness.
    pub toughness: Option<String>,
    /// Its printed loyalty.
    pub loyalty: Option<String>,
    /// The role tags the app gives it.
    pub roles: Vec<String>,
    /// Its EDHREC rank.
    pub rank: i32,
    /// Its place by rank among every card a Commander deck may play, from 1.
    pub place: usize,
}

/// The printed size of a card or of one face: a planeswalker's loyalty, or the power and
/// toughness of a creature or a Vehicle. Empty for anything else.
fn size_of(
    type_line: &str,
    power: Option<&str>,
    toughness: Option<&str>,
    loyalty: Option<&str>,
) -> String {
    let kind = type_line.split('—').next().unwrap_or_default();
    match (loyalty, power.zip(toughness)) {
        (Some(loyalty), _) if kind.contains("Planeswalker") => format!("loyalty {loyalty}"),
        (_, Some((power, toughness)))
            if kind.contains("Creature") || type_line.contains("Vehicle") =>
        {
            format!("{power}/{toughness}")
        }
        _ => String::new(),
    }
}

impl Printing {
    /// The size a candidate's line shows: the card's own, or each face's after its name for a
    /// card that carries its sizes on its faces. `None` for a card with none.
    fn size(&self) -> Option<String> {
        let whole = self.power.is_none() && self.loyalty.is_none() && !self.faces.is_empty();
        let size = if whole {
            let sized = self.faces.iter().filter_map(|face| {
                let size = size_of(
                    face.type_line.as_deref().unwrap_or_default(),
                    face.power.as_deref(),
                    face.toughness.as_deref(),
                    face.loyalty.as_deref(),
                );
                (!size.is_empty()).then(|| format!("{}: {size}", face.name))
            });
            sized.collect::<Vec<String>>().join(" // ")
        } else {
            size_of(
                self.type_line.as_deref().unwrap_or_default(),
                self.power.as_deref(),
                self.toughness.as_deref(),
                self.loyalty.as_deref(),
            )
        };
        (!size.is_empty()).then_some(size)
    }
}

impl From<Printing> for PoolCard {
    /// The pool card of a printing: its text as a brief prints it, the role tags its words
    /// bear out on the card and every tag the app gives it beside them.
    fn from(printing: Printing) -> Self {
        let (cost, type_line, text) = brief::printed_from(
            printing.mana_cost.as_deref(),
            printing.type_line.as_deref(),
            printing.oracle_text.as_deref(),
            &printing.faces,
        );
        let size = printing.size();
        let (checked, _) = roles::checked_roles(&printing.roles, &text);
        Self {
            card: BriefCard {
                scryfall_data_id: printing.id,
                name: printing.name,
                cost,
                mana_value: printing.mana_value,
                type_line,
                text,
                roles: checked,
                quantity: 1,
                played_in_percent: None,
                play: None,
                size,
            },
            app_roles: printing.roles,
            rank: printing.rank,
            place: printing.place,
        }
    }
}

/// One card on the list a model picks from.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// The card, with its play data when the commander has some.
    pub card: BriefCard,
    /// Its EDHREC rank.
    pub rank: i32,
    /// Which part of the list it came in with.
    pub why: String,
}

/// What a card must be to help with a [`Need`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// One that raises this count.
    Target(TargetKind),
    /// A creature of the deck's own types or one that fits a tag.
    Creature,
    /// One with this role tag.
    Role(String),
}

/// Something the deck is measurably short on.
#[derive(Debug, Clone, PartialEq)]
pub struct Need {
    /// The name the list's log and the candidate's `why` call it by.
    pub id: String,
    /// The fact with its numbers, as the model is told it.
    pub fact: String,
    /// How bad it is. Higher takes more of the kept places.
    pub severity: f64,
    /// How many cards short the deck is.
    pub short: usize,
    /// What would help.
    pub wanted: Wanted,
}

/// The role tag a target counts.
#[must_use]
pub fn target_role(kind: TargetKind) -> Option<&'static str> {
    match kind {
        TargetKind::Lands => None,
        TargetKind::Ramp => Some("ramp"),
        TargetKind::Draw => Some("draw"),
        TargetKind::Removal => Some("removal"),
        TargetKind::Wipes => Some("wipe"),
    }
}

/// `number` to three decimal places.
fn thousandths(number: f64) -> f64 {
    (number * 1000.0).round_ties_even() / 1000.0
}

/// A whole number of cards as a float.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "card counts are far below the size a float holds exactly"
)]
fn float(count: usize) -> f64 {
    count as f64
}

/// A share of places as a whole number of them, halves to the even one.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded, never negative and at most the size of the list"
)]
fn places(share: f64) -> usize {
    share.round_ties_even().max(0.0) as usize
}

/// How many copies `cards` add up to.
fn copies<'a>(cards: impl Iterator<Item = &'a BriefCard>) -> usize {
    cards
        .map(|card| usize::try_from(card.quantity).unwrap_or(usize::MAX))
        .fold(0, usize::saturating_add)
}

/// What the deck is short on that a card could fix, in the order measured: each count under
/// its target, too few creatures for a deck tagged for them, and each tagged theme with few
/// cards behind it.
#[must_use]
pub fn needs(brief: &Brief) -> Vec<Need> {
    let mut out = Vec::new();
    for target in &brief.metrics.card_targets {
        let Ok(want) = usize::try_from(target.target) else {
            continue;
        };
        if target.have >= want {
            continue;
        }
        let short = want.saturating_sub(target.have);
        let name = target_name(target.kind);
        let once = if short == 1 { 0.5 } else { 1.0 };
        let weight = if target.kind == TargetKind::Lands {
            3.0
        } else {
            1.0
        };
        out.push(Need {
            id: format!("target_{name}_under"),
            fact: format!(
                "{name}: the deck has {} against a target of {want}, {short} short.",
                target.have
            ),
            severity: thousandths(float(short) / float(want) * once * weight),
            short,
            wanted: Wanted::Target(target.kind),
        });
    }
    let lean: Vec<&str> = brief
        .tags
        .iter()
        .map(String::as_str)
        .filter(|tag| CREATURE_TAGS.contains(tag))
        .collect();
    let creatures = copies(
        brief
            .cards
            .iter()
            .filter(|card| text::is_creature(&card.type_line)),
    );
    let size = float(brief.size);
    let per_100 = float(creatures) * 100.0 / size.max(1.0);
    if !lean.is_empty() && per_100 < CREATURES_PER_100 - 2.0 {
        out.push(Need {
            id: "creatures_few".to_owned(),
            fact: format!(
                "The deck is tagged {} and has {creatures} creatures in {} cards. Decks built that way usually run 25 or more per 100 cards.",
                lean.join(", "),
                brief.size
            ),
            severity: thousandths((CREATURES_PER_100 - per_100) / CREATURES_PER_100),
            short: places(CREATURES_PER_100 * size / 100.0).saturating_sub(creatures),
            wanted: Wanted::Creature,
        });
    }
    for tag in &brief.tags {
        let role = match tag.as_str() {
            "counterspells" => "counterspell",
            "clone" => "copy",
            "reanimator" => "recursion",
            "aggro" => "aggression",
            other => other,
        };
        let have = role_count(brief, role);
        if THEME_ROLES.contains(&role) && have < THIN_THEME {
            let short = THIN_THEME.saturating_sub(have);
            out.push(Need {
                id: format!("tag_{tag}_thin"),
                fact: format!(
                    "The deck is tagged {tag} and {have} of its cards have the {role} role."
                ),
                severity: thousandths(float(short) / float(THIN_THEME) * 0.5),
                short,
                wanted: Wanted::Role(role.to_owned()),
            });
        }
    }
    out
}

/// How many of the deck's cards have `role`.
fn role_count(brief: &Brief, role: &str) -> usize {
    brief
        .metrics
        .card_roles
        .iter()
        .find(|(name, _)| name == role)
        .map_or(0, |(_, count)| *count)
}

/// The lines that tell the model what the deck is short on.
#[must_use]
pub fn short_block(needs: &[Need]) -> String {
    if needs.is_empty() {
        return "short: nothing; every count the app tracks is at or over its target".to_owned();
    }
    let lines: Vec<String> = needs
        .iter()
        .map(|need| format!("short: {}", need.fact))
        .collect();
    lines.join("\n")
}

/// The color letter of a basic land type or a color word.
fn color_letter(word: &str) -> Option<&'static str> {
    match word.to_lowercase().as_str() {
        "plains" | "white" => Some("W"),
        "island" | "blue" => Some("U"),
        "swamp" | "black" => Some("B"),
        "mountain" | "red" => Some("R"),
        "forest" | "green" => Some("G"),
        _ => None,
    }
}

/// Whether a card is legal here but pointless: its text names basic land types, or a color of
/// spells, and none of them are among `identity`.
#[must_use]
pub fn off_color(text: &str, identity: &[String]) -> bool {
    let none_of_ours = |pattern: &Pattern| {
        let Some(regex) = pattern.as_ref() else {
            return false;
        };
        let named: HashSet<&str> = regex
            .captures_iter(text)
            .filter_map(|found| color_letter(found.get(1)?.as_str()))
            .collect();
        !named.is_empty() && !identity.iter().any(|color| named.contains(color.as_str()))
    };
    none_of_ours(&BASIC_TYPE) || none_of_ours(&COLOR_OF_SPELLS)
}

/// The lowercased names the deck already holds, commanders included, each with its front face.
fn held(brief: &Brief) -> HashSet<String> {
    let names = brief
        .cards
        .iter()
        .map(|card| card.name.as_str())
        .chain(brief.commanders.iter().map(|card| card.name.as_str()));
    names
        .flat_map(|name| [name.to_lowercase(), text::front(name).to_lowercase()])
        .collect()
}

/// Whether the deck holds `name` already.
fn is_held(held: &HashSet<String>, name: &str) -> bool {
    held.contains(&name.to_lowercase()) || held.contains(&text::front(name).to_lowercase())
}

/// A list being put together: each card once, in the order taken.
#[derive(Debug, Default)]
struct Taking {
    chosen: Vec<Candidate>,
    taken: HashSet<String>,
}

impl Taking {
    /// Takes up to `want` cards of `from` that `matches` and aren't taken yet, in order, and
    /// answers how many it took.
    fn take<'a>(
        &mut self,
        from: impl IntoIterator<Item = &'a Candidate>,
        matches: impl Fn(&Candidate) -> bool,
        want: usize,
        why: &str,
    ) -> usize {
        let mut got = 0_usize;
        for candidate in from {
            if got >= want {
                break;
            }
            if !self.taken.contains(&candidate.card.name) && matches(candidate) {
                self.taken.insert(candidate.card.name.clone());
                self.chosen.push(Candidate {
                    why: why.to_owned(),
                    ..candidate.clone()
                });
                got = got.saturating_add(1);
            }
        }
        got
    }
}

/// Whether a card's front face is a land. A two-faced card with a spell on the front and a
/// land on the back (`Instant // Land`) is a spell a deck can add.
pub(crate) fn front_is_land(type_line: &str) -> bool {
    text::is_land(text::front(type_line))
}

/// Whether a candidate is a land.
fn is_land(candidate: &Candidate) -> bool {
    front_is_land(&candidate.card.type_line)
}

/// Whether a candidate that isn't a land has `role`.
fn has_role(candidate: &Candidate, role: &str) -> bool {
    !is_land(candidate) && candidate.card.roles.iter().any(|own| own == role)
}

/// A pool card as a candidate, with `play` when the commander's decks play it.
fn candidate(pool: &PoolCard, play: Option<Play>) -> Candidate {
    let mut card = pool.card.clone();
    card.play = play;
    Candidate {
        card,
        rank: pool.rank,
        why: String::new(),
    }
}

/// The share of the decks that could play a card that do.
pub(crate) fn rate(play: Play) -> f64 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "deck counts are far below the size a float holds exactly"
    )]
    let share = play.num_decks as f64 / (play.potential_decks.max(1)) as f64;
    share
}

/// The list and how it was built.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// The candidates in the order the model sees them.
    pub candidates: Vec<Candidate>,
    /// Lines for whoever reads the run later.
    pub log: Vec<String>,
}

/// The list a model picks from: `size` cards out of `pool`, which holds cards inside
/// `identity` that a Commander deck may play, best rank first.
///
/// With `plays` from at least [`THIN_DECKS`] decks, the commander's play data comes first,
/// with a quarter of the places kept for what the deck is short on, taken from the play data
/// where it has such a card and by EDHREC rank where it doesn't. Otherwise the list is
/// [`by_rank`]'s.
#[must_use]
pub fn mix<S: BuildHasher>(
    brief: &Brief,
    pool: &[PoolCard],
    plays: &HashMap<String, Play, S>,
    identity: &[String],
    size: usize,
) -> Listed {
    let needs = needs(brief);
    let held = held(brief);
    let decks = brief.commander_decks;
    let mut rows: Vec<Candidate> = Vec::new();
    if decks >= THIN_DECKS {
        for card in pool.iter().filter(|card| !is_held(&held, &card.card.name)) {
            let name = card.card.name.to_lowercase();
            let play = plays
                .get(&name)
                .or_else(|| plays.get(&text::front(&name).to_owned()));
            if let Some(play) = play.filter(|play| play.potential_decks >= MIN_CARD_DECKS) {
                rows.push(candidate(card, Some(*play)));
            }
        }
    }
    if rows.is_empty() {
        let mut listed = by_rank(brief, pool, &needs, identity, size);
        listed.log.insert(
            0,
            format!(
                "no play data for this commander ({decks} decks behind it): the list by EDHREC rank"
            ),
        );
        return listed;
    }
    let play_rate = |row: &Candidate| row.card.play.map_or(0.0, rate);
    rows.sort_by(|a, b| {
        play_rate(b)
            .total_cmp(&play_rate(a))
            .then(a.rank.cmp(&b.rank))
    });
    rows.retain(|row| play_rate(row) >= MIN_RATE);

    let filler: Vec<Candidate> = pool
        .iter()
        .filter(|card| card.place <= FILLER_DEPTH && !is_held(&held, &card.card.name))
        .filter(|card| !off_color(&card.card.text, identity))
        .map(|card| candidate(card, None))
        .collect();
    let mut taking = Taking::default();
    let mut log = Vec::new();
    let mut short: Vec<&Need> = needs
        .iter()
        .filter(|need| !matches!(need.wanted, Wanted::Creature))
        .collect();
    short.sort_by(|a, b| b.severity.total_cmp(&a.severity));
    let room = float(places(float(size) * NEED_SHARE));
    let total = match short.iter().map(|need| need.severity).sum::<f64>() {
        sum if sum > 0.0 => sum,
        _ => 1.0,
    };
    for need in short {
        let share = places(room * need.severity / total).max(3);
        let (want, role) = match &need.wanted {
            Wanted::Target(TargetKind::Lands) => (share.min(need.short.saturating_add(2)), None),
            Wanted::Target(kind) => (share.min(need.short.saturating_add(4)), target_role(*kind)),
            Wanted::Role(role) => (share.min(need.short.saturating_add(4)), Some(role.as_str())),
            Wanted::Creature => continue,
        };
        let matches = |candidate: &Candidate| match role {
            Some(role) => has_role(candidate, role),
            None => is_land(candidate),
        };
        let id = &need.id;
        let mut got = taking.take(&rows, matches, want, &format!("short: {id}, play data"));
        if got < want {
            let rest = want.saturating_sub(got);
            let why = format!("short: {id}, EDHREC rank");
            got = got.saturating_add(taking.take(&filler, matches, rest, &why));
        }
        log.push(format!("{got} for {id} (short by {})", need.short));
    }
    let left = size.saturating_sub(taking.chosen.len());
    let got = taking.take(&rows, |row| !is_land(row), left, "play data (rate)");
    log.push(format!("{got} more by play data"));
    if taking.chosen.len() < size {
        let ranked = by_rank(brief, pool, &needs, identity, size);
        let left = size.saturating_sub(taking.chosen.len());
        let got = taking.take(&ranked.candidates, |row| !is_land(row), left, "ranked list");
        log.push(format!("{got} from the list by EDHREC rank"));
    }
    let lands = taking.chosen.iter().filter(|row| is_land(row)).count();
    Listed {
        candidates: taking.chosen,
        log: vec![
            format!(
                "play data from {decks} decks with this commander, ordered by rate; {}",
                log.join("; ")
            ),
            format!("{lands} lands in the list"),
        ],
    }
}

/// A test of a pool card.
type Test<'a> = Box<dyn Fn(&PoolCard) -> bool + 'a>;

/// How a candidate fits one of the player's strategy tags: by role where the tag is a role,
/// by its words where the tag has a test, and not at all otherwise.
fn tag_test(tag: &str) -> Option<Test<'static>> {
    let role = match tag {
        "counterspells" => "counterspell",
        "clone" => "copy",
        "aggro" => "aggression",
        "reanimator" => "recursion",
        "wipes" => "wipe",
        other => other,
    };
    if ROLE_NAMES.contains(&role) {
        let role = role.to_owned();
        return Some(Box::new(move |card| card.app_roles.contains(&role)));
    }
    let words = match tag {
        "artifacts" => r"(?i)\bartifacts?\b",
        "vehicles" => r"(?i)\bvehicles?\b",
        "attack_triggers" => r"(?i)whenever [^.]*\battacks?\b",
        "etb" => r"(?i)whenever [^.]*\benters\b",
        "spellslinger" => r"(?i)instant or sorcery",
        "commander_matters" => r"(?i)\bcommander\b",
        "lands" => r"(?i)landfall|whenever a land|additional land",
        "enchantments" => r"(?i)\benchantments?\b",
        _ => return None,
    };
    let regex = compile(words)?;
    Some(Box::new(move |card| {
        regex.is_match(&format!("{}\n{}", card.card.type_line, card.card.text))
    }))
}

/// The list for a commander with no play data: half of `size` goes to what `needs` says the
/// deck is short on, split by severity, then cards that fit the deck's tags or creature types,
/// then its main roles, then the best-ranked cards left. Every part goes by EDHREC rank, over
/// the [`RANKED_DEPTH`] best-ranked cards of `pool`.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one list built in order, each part reading what the parts before it took"
)]
pub fn by_rank(
    brief: &Brief,
    pool: &[PoolCard],
    needs: &[Need],
    identity: &[String],
    size: usize,
) -> Listed {
    let held = held(brief);
    let cards: Vec<&PoolCard> = pool
        .iter()
        .take(RANKED_DEPTH)
        .filter(|card| !is_held(&held, &card.card.name))
        .filter(|card| !off_color(&card.card.text, identity))
        .collect();
    let types = creature_types(brief);
    let tests: Vec<(String, Test<'_>)> = brief
        .tags
        .iter()
        .filter_map(|tag| Some((format!("tag: {tag}"), tag_test(tag)?)))
        .collect();
    let land = |card: &PoolCard| front_is_land(&card.card.type_line);
    let role = |card: &PoolCard, role: &str| card.app_roles.iter().any(|own| own == role);

    let mut chosen: Vec<Candidate> = Vec::new();
    let mut taken: HashSet<&str> = HashSet::new();
    let mut take = |matches: &dyn Fn(&PoolCard) -> bool, want: usize, why: &str| {
        let mut got = 0_usize;
        for card in &cards {
            if got >= want {
                break;
            }
            if !taken.contains(card.card.name.as_str()) && matches(card) {
                taken.insert(card.card.name.as_str());
                chosen.push(Candidate {
                    why: why.to_owned(),
                    ..candidate(card, None)
                });
                got = got.saturating_add(1);
            }
        }
        got
    };

    let mut log = Vec::new();
    let mut listed = 0_usize;
    let half = size / 2;
    let total: f64 = needs.iter().map(|need| need.severity).sum();
    let mut by_severity: Vec<&Need> = needs.iter().collect();
    by_severity.sort_by(|a, b| b.severity.total_cmp(&a.severity));
    for need in by_severity {
        let mut want = places(float(half) * need.severity / total).max(4);
        match need.wanted {
            Wanted::Target(TargetKind::Lands) => want = want.min(need.short.saturating_add(2)),
            Wanted::Target(_) => {}
            Wanted::Creature | Wanted::Role(_) => want = want.min(need.short.saturating_add(5)),
        }
        want = want.min(half.saturating_sub(listed));
        let own: Vec<&str> = types
            .iter()
            .take(3)
            .map(|(name, _)| name.as_str())
            .collect();
        let matches: Test<'_> = match &need.wanted {
            Wanted::Target(kind) => match target_role(*kind) {
                Some(wanted) => Box::new(move |card| role(card, wanted) && !land(card)),
                None => Box::new(land),
            },
            Wanted::Role(wanted) => Box::new(move |card| role(card, wanted) && !land(card)),
            Wanted::Creature => Box::new(|card| {
                text::is_creature(&card.card.type_line)
                    && (text::subtypes(&card.card.type_line)
                        .iter()
                        .any(|kind| own.contains(kind))
                        || tests.iter().any(|(_, test)| test(card)))
            }),
        };
        let got = take(&*matches, want, &format!("short: {}", need.id));
        listed = listed.saturating_add(got);
        log.push(format!("{got} for {} (short by {})", need.id, need.short));
    }

    let met: Vec<&str> = brief
        .metrics
        .card_targets
        .iter()
        .filter(|target| usize::try_from(target.target).is_ok_and(|want| target.have >= want))
        .filter_map(|target| target_role(target.kind))
        .collect();
    let spare = |card: &PoolCard| !land(card) && !met.iter().any(|met| role(card, met));
    let tribal = brief.tags.iter().any(|tag| tag == "tribal");
    let mut fits: Vec<(String, Test<'_>)> = tests;
    for (kind, _) in types.iter().take(2) {
        let Some(regex) = Regex::new(&format!(r"\b{}s?\b", regex::escape(kind))).ok() else {
            continue;
        };
        fits.push((
            format!("creature type: {kind}"),
            Box::new(move |card| {
                let line = if tribal {
                    format!("{} {}", card.card.type_line, card.card.text)
                } else {
                    card.card.text.clone()
                };
                regex.is_match(&line)
            }),
        ));
    }
    let want = if fits.is_empty() {
        0
    } else {
        size.saturating_sub(listed).saturating_mul(2) / 3
    };
    let mut fit = 0_usize;
    for _ in 0..want {
        if fit >= want || fits.is_empty() {
            break;
        }
        let mut spent = Vec::new();
        for (at, (why, test)) in fits.iter().enumerate() {
            if fit >= want {
                break;
            }
            if take(&|card| spare(card) && test(card), 1, why) == 1 {
                fit = fit.saturating_add(1);
            } else {
                spent.push(at);
            }
        }
        for at in spent.into_iter().rev() {
            drop(fits.remove(at));
        }
    }
    listed = listed.saturating_add(fit);
    log.push(format!("{fit} that fit the deck's tags or creature types"));

    let main_roles: Vec<&str> = brief
        .metrics
        .card_roles
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| !["ramp", "draw", "removal", "wipe"].contains(name))
        .take(3)
        .collect();
    let got = take(
        &|card| spare(card) && main_roles.iter().any(|main| role(card, main)),
        size.saturating_sub(listed) / 2,
        "deck role",
    );
    listed = listed.saturating_add(got);
    log.push(format!(
        "{got} from the deck's main roles ({})",
        main_roles.join(", ")
    ));
    let got = take(&spare, size.saturating_sub(listed), "popular");
    log.push(format!("{got} by popularity"));

    let lands = chosen.iter().filter(|row| is_land(row)).count();
    Listed {
        candidates: chosen,
        log: vec![
            format!("list: {}", log.join("; ")),
            format!("{lands} lands in the list"),
        ],
    }
}

/// The under-target counts a candidate would raise, by the tags its own words bear out.
#[must_use]
pub fn fills(card: &BriefCard, brief: &Brief) -> Vec<TargetKind> {
    let land = front_is_land(&card.type_line);
    brief
        .metrics
        .card_targets
        .iter()
        .filter(|target| usize::try_from(target.target).is_ok_and(|want| target.have < want))
        .filter(|target| match target_role(target.kind) {
            Some(role) => !land && card.roles.iter().any(|own| own == role),
            None => land,
        })
        .map(|target| target.kind)
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::domain::tune::brief::tests::{fixture_brief, test_card};
    use crate::domain::tune::text::found;

    #[test]
    fn a_card_is_a_land_when_its_front_face_is() {
        for (type_line, want) in [
            ("Instant // Land", false),
            ("Land // Land", true),
            ("Creature — Elf Druid // Land", false),
            ("Land — Forest // Sorcery", true),
            ("Basic Land — Forest", true),
            ("Instant", false),
        ] {
            assert_eq!(front_is_land(type_line), want, "type line {type_line:?}");
        }
    }

    /// A candidate as the prototype lists it.
    #[derive(Deserialize)]
    struct ProtoCandidate {
        n: usize,
        name: String,
        cost: String,
        mana_value: f64,
        r#type: String,
        text: String,
        roles: Vec<String>,
        size: String,
        rank: i32,
        why: String,
        synergy: Option<f64>,
        num_decks: Option<u64>,
        potential_decks: Option<u64>,
        fills: Vec<String>,
    }

    /// The prototype's list for one deck.
    #[derive(Deserialize)]
    struct ProtoList {
        candidates: Vec<ProtoCandidate>,
    }

    /// The candidates the prototype lists for the fixture deck `name`, in its order, each with
    /// the counts the prototype says it fills.
    pub(crate) fn fixture_candidates(name: &str) -> Vec<(Candidate, Vec<String>)> {
        let json = match name {
            "isshin" => {
                include_str!("../../../../../tests/fixtures/tune/adds_3.isshin.candidates.json")
            }
            "themberchaud" => include_str!(
                "../../../../../tests/fixtures/tune/adds_3.themberchaud.candidates.json"
            ),
            other => panic!("no candidates fixture for {other}"),
        };
        let list: ProtoList = serde_json::from_str(json).unwrap();
        list.candidates
            .into_iter()
            .zip(201_usize..)
            .map(|(row, number)| {
                assert_eq!(row.n, number, "{}", row.name);
                let play = row.num_decks.zip(row.potential_decks).zip(row.synergy).map(
                    |((num_decks, potential_decks), synergy)| Play {
                        num_decks,
                        potential_decks,
                        synergy,
                    },
                );
                let mut card = test_card(&row.name, &row.cost, &row.r#type, &row.text, &[]);
                card.mana_value = row.mana_value;
                card.roles = row.roles;
                card.play = play;
                card.size = (!row.size.is_empty()).then_some(row.size);
                let candidate = Candidate {
                    card,
                    rank: row.rank,
                    why: row.why,
                };
                (candidate, row.fills)
            })
            .collect()
    }

    #[test]
    fn a_candidate_fills_the_counts_the_prototype_says_it_fills() {
        for deck in ["isshin", "themberchaud"] {
            let brief = fixture_brief(deck);
            for (candidate, theirs) in fixture_candidates(deck) {
                let ours: Vec<&str> = fills(&candidate.card, &brief)
                    .into_iter()
                    .map(target_name)
                    .collect();
                assert_eq!(ours, theirs, "{deck}: {}", candidate.card.name);
            }
        }
    }

    #[test]
    fn every_pattern_compiles() {
        assert!(found(&BASIC_TYPE, "Search for a Forest"));
        assert!(found(&COLOR_OF_SPELLS, "Blue spells you cast cost less"));
    }

    #[test]
    fn a_card_that_names_only_other_colors_is_off_color() {
        let red = ["R".to_owned()];
        assert!(off_color("Search your library for a Forest card.", &red));
        assert!(!off_color("Search for a Mountain or Forest card.", &red));
        assert!(off_color("Green spells you cast cost {1} less.", &red));
        assert!(!off_color("Draw a card.", &red));
    }

    #[test]
    fn a_count_under_its_target_is_a_need_scored_by_the_share_missing() {
        let brief = fixture_brief("isshin");
        for need in needs(&brief) {
            let Wanted::Target(kind) = need.wanted else {
                continue;
            };
            let target = brief
                .target(kind)
                .expect("a need names a target the brief has");
            let want = usize::try_from(target.target).expect("a target is not negative");
            assert_eq!(need.short, want - target.have, "{}", need.id);
            assert!(need.severity > 0.0, "{}", need.id);
            assert!(need.fact.contains("short."), "{}", need.fact);
        }
    }

    fn pool_card(name: &str, type_line: &str, roles: &[&str], place: usize) -> PoolCard {
        let card = test_card(name, "", type_line, "", roles);
        PoolCard {
            app_roles: card.roles.clone(),
            card,
            rank: i32::try_from(place).expect("a small place"),
            place,
        }
    }

    #[test]
    fn with_no_play_data_the_list_goes_by_rank_and_never_holds_a_card_of_the_deck() {
        let mut brief = fixture_brief("isshin");
        brief.commander_decks = 0;
        let held = brief.cards.first().expect("a deck has cards").name.clone();
        let mut pool: Vec<PoolCard> = (1..=200)
            .map(|place| pool_card(&format!("Filler {place}"), "Artifact", &[], place))
            .collect();
        pool.insert(0, pool_card(&held, "Artifact", &["ramp"], 0));
        let listed = mix(&brief, &pool, &HashMap::new(), &[], 60);
        assert_eq!(listed.candidates.len(), 60, "{:?}", listed.log);
        assert!(listed.candidates.iter().all(|row| row.card.name != held));
        assert!(
            listed
                .log
                .first()
                .is_some_and(|line| line.starts_with("no play data"))
        );
    }

    #[test]
    fn play_data_orders_the_list_by_rate_and_leaves_out_rarely_played_cards() {
        let mut brief = fixture_brief("isshin");
        brief.commander_decks = 1000;
        brief.metrics.card_targets.clear();
        brief.tags.clear();
        let pool: Vec<PoolCard> = (1..=80)
            .map(|place| pool_card(&format!("Played {place}"), "Enchantment", &[], place))
            .collect();
        let plays: HashMap<String, Play> = (1..=80_u64)
            .map(|place| {
                let play = Play {
                    num_decks: place * 10,
                    potential_decks: 1000,
                    synergy: 0.0,
                };
                (format!("played {place}"), play)
            })
            .collect();
        let listed = mix(&brief, &pool, &plays, &[], 60);
        let names: Vec<&str> = listed
            .candidates
            .iter()
            .map(|row| row.card.name.as_str())
            .collect();
        assert_eq!(names.first(), Some(&"Played 80"), "{:?}", listed.log);
        assert_eq!(names.len(), 60);
        assert!(
            !names.contains(&"Played 2"),
            "a card at 2% is under the floor"
        );
    }
}
