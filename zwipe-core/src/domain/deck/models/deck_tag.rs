//! Deck archetype/strategy tags.
//!
//! A deck can be labeled with a small set of these to describe its overall
//! strategy (Aggro, Tokens, Reanimator, …). Distinct from the card-level
//! `CardRole`: these describe a whole deck's game plan, not a single
//! card's role. The set is curated (from EDHREC themes and Archidekt/Moxfield
//! tags) and fixed so tags stay clean and filterable.
//!
//! The list is large on purpose; the picker is a searchable typeahead, so more
//! options cost nothing on screen. Variants are only ever added, never removed
//! or renamed, so stored tags keep parsing.

use std::fmt;
use std::str::FromStr;

use serde::de::IntoDeserializer;
use serde::de::value::{Error as ValueError, StrDeserializer};
use serde::{Deserialize, Serialize};

/// Maximum number of tags a single deck may carry.
pub const MAX_DECK_TAGS: usize = 5;

/// A deck-level archetype or theme tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckTag {
    /// Casts adventure cards for two spells in one.
    Adventures,
    /// Attacks early with cheap creatures to win before opponents stabilize.
    Aggro,
    /// Turns opponents' own attacks and resources against them.
    Aikido,
    /// Wins through a card's alternate victory condition.
    AlternateWincon,
    /// Sacrifices its own creatures for value.
    Aristocrats,
    /// Builds its engine around artifacts and their synergies.
    Artifacts,
    /// Rewards attacking with triggers on each swing.
    AttackTriggers,
    /// Stacks auras onto one creature to make it huge.
    Auras,
    /// Ramps hard and casts huge spells.
    BigMana,
    /// Flickers permanents to reuse their enter-the-battlefield triggers.
    Blink,
    /// Makes Blood tokens to loot through its deck and feed payoffs.
    Blood,
    /// Returns permanents to hand to reset boards and reuse effects.
    Bounce,
    /// Deals direct damage with spells to creatures or players.
    Burn,
    /// Chains free spells off cascade.
    Cascade,
    /// Warps the game with random effects that hit the whole table.
    Chaos,
    /// Chains zero-cost artifacts to draw into a combo finish.
    Cheerios,
    /// Copies the best creatures and permanents on the battlefield.
    Clone,
    /// Investigates for Clue tokens to draw cards and trigger payoffs.
    Clues,
    /// Flips coins and wins off coin-flip payoffs.
    CoinFlips,
    /// Leans on colorless permanents and colorless-matters payoffs.
    Colorless,
    /// Assembles a few cards into a game-ending interaction.
    Combo,
    /// Builds around casting and recasting its commander.
    CommanderMatters,
    /// Answers every threat, then wins late with inevitability.
    Control,
    /// Slashes spell costs to deploy threats far ahead of curve.
    CostReduction,
    /// Grows creatures with +1/+1 counters and counter payoffs.
    Counters,
    /// Holds up counterspells to stop key spells before they resolve.
    Counterspells,
    /// Saddles opponents with Curse enchantments that punish them over time.
    Curses,
    /// Cycles cards to dig and trigger cycling payoffs.
    Cycling,
    /// Pairs deathtouch with pings and forced blocks to trade up.
    Deathtouch,
    /// Holds the line with walls, then turns them into a win.
    Defenders,
    /// Packs heavy colored mana symbols for devotion payoffs.
    Devotion,
    /// Rolls dice and rewards high rolls.
    DiceRolling,
    /// Strips opponents' hands to deny them options.
    Discard,
    /// Collects basic land types for domain-scaling effects.
    Domain,
    /// Draws extra cards to outresource the table.
    Draw,
    /// Ventures through dungeons and takes the initiative for staged payoffs.
    Dungeons,
    /// Builds its engine around enchantments and their synergies.
    Enchantments,
    /// Draws a card whenever it casts an enchantment.
    Enchantress,
    /// Accumulates energy counters and spends them for value.
    Energy,
    /// Suits up creatures with equipment for repeatable buffs.
    Equipment,
    /// Chains enter-the-battlefield effects for repeatable value.
    Etb,
    /// Takes additional combat steps to attack again and again.
    ExtraCombats,
    /// Chains extra turns to pull ahead and close the game.
    ExtraTurns,
    /// Removes opponents' creatures by having its bigger ones fight them.
    Fight,
    /// Holds up instants and flash threats to act on opponents' turns.
    Flash,
    /// Wins in the air with evasive flying creatures.
    Flying,
    /// Makes Food tokens to gain life and feed sacrifice payoffs.
    Food,
    /// Wins fast and folds if the plan is disrupted.
    GlassCannon,
    /// Forces opponents' creatures to attack each other.
    Goad,
    /// Plays the strongest standalone cards over tight synergy.
    GoodStuff,
    /// Floods the board with creatures, then buffs them all at once.
    GoWide,
    /// Uses the graveyard as a resource to recur and reuse cards.
    Graveyard,
    /// Gives every player resources to steer the table.
    GroupHug,
    /// Punishes the whole table with symmetric damage and taxes.
    GroupSlug,
    /// Disrupts opponents with small creatures that tax and deny.
    Hatebears,
    /// Attacks with infect creatures to deal damage as poison counters.
    Infect,
    /// Pays kicker for bigger, scalable spell effects.
    Kicker,
    /// Destroys opponents' lands to deny them mana.
    LandDestruction,
    /// Triggers payoffs each time a land enters the battlefield.
    Landfall,
    /// Treats lands as the engine, ramping and recurring them for value.
    Lands,
    /// Floods the board with legendary permanents and their payoffs.
    LegendsMatter,
    /// Drains opponents' life while padding its own total.
    Lifedrain,
    /// Gains life and turns that life total into payoffs.
    Lifegain,
    /// Discards cards to cast them for their cheaper madness cost.
    Madness,
    /// Plays efficient threats and removal to grind out value.
    Midrange,
    /// Empties opponents' libraries to deck them out.
    Mill,
    /// Takes and keeps the monarch for an extra card each turn.
    Monarch,
    /// Plays creatures face down and flips them for surprise value.
    Morph,
    /// Saddles Mounts to turn on their combat payoffs.
    Mounts,
    /// Rewards playing many colors and gold cards.
    Multicolor,
    /// Stacks mutating creatures into one body that piles up triggers.
    Mutate,
    /// Commits crimes with Assassins, Mercenaries, Pirates, Rogues, and Warlocks.
    Outlaws,
    /// Assembles a full party of Cleric, Rogue, Warrior, and Wizard for payoffs.
    Party,
    /// Walls itself off with deterrents so attacks go elsewhere.
    Pillowfort,
    /// Repeatedly deals 1 damage to pick off creatures and players.
    Ping,
    /// Plots spells early to cast them for free later.
    Plot,
    /// Wins through poison counters from infect and toxic sources.
    Poison,
    /// Makes deals and incentives to steer the multiplayer table.
    Politics,
    /// Rewards high power and pumping its creatures' power.
    PowerMatters,
    /// Makes Powerstone tokens to ramp into artifacts and big spells.
    Powerstones,
    /// Locks opponents out by denying them mana, cards, and actions.
    Prison,
    /// Multiplies every kind of counter it has with proliferate.
    Proliferate,
    /// Accelerates mana to cast big spells ahead of schedule.
    Ramp,
    /// Fills its graveyard with big creatures, then returns them to play cheaply.
    Reanimator,
    /// Leans on efficient single-target removal to answer any threat.
    Removal,
    /// Hands out Role tokens to buff its creatures or shrink theirs.
    Roles,
    /// Unlocks both doors of Room enchantments for value.
    Rooms,
    /// Uses sacrifice outlets to turn permanents into value.
    Sacrifice,
    /// Builds around Sagas and their chapter effects.
    Sagas,
    /// Mills its own library to fuel graveyard payoffs.
    SelfMill,
    /// Stacks Shrine enchantments that scale with each Shrine it controls.
    Shrines,
    /// Builds around snow permanents and their scaling payoffs.
    Snow,
    /// Races to win quickly before opponents set up.
    Speed,
    /// Casts many instants and sorceries with spell payoffs.
    Spellslinger,
    /// Slows the whole table with effects that tax and restrict every player.
    Stax,
    /// Ramps into big, efficient creatures and attacks with them.
    Stompy,
    /// Casts a chain of spells to power up storm finishers.
    Storm,
    /// Deploys many planeswalkers and protects their loyalty.
    Superfriends,
    /// Surveils to fill the graveyard while smoothing its draws.
    Surveil,
    /// Trades efficiently and sets opponents back a turn at a time.
    Tempo,
    /// Steals opponents' creatures, spells, and permanents.
    Theft,
    /// Generates creature tokens to go wide and fuel payoffs.
    Tokens,
    /// Tutors for the right answer to each situation.
    Toolbox,
    /// Rewards high toughness and deals damage equal to it.
    ToughnessMatters,
    /// Attacks with toxic creatures to hand out poison counters.
    Toxic,
    /// Makes Treasure tokens for burst mana and artifact payoffs.
    Treasure,
    /// Fills the deck with one creature type and its lords.
    Tribal,
    /// Goes all-in on one fast plan and ignores everything else.
    Turbo,
    /// Fogs combat every turn until an alternate win arrives.
    TurboFog,
    /// Untaps permanents to reuse their abilities within a turn.
    Untap,
    /// Crews Vehicles for cheap, evasive attackers.
    Vehicles,
    /// Loads one creature with buffs and swings for lethal.
    Voltron,
    /// Plays Werewolves and controls day and night to flip them.
    Werewolves,
    /// Forces every player to discard and redraw a full hand.
    Wheels,
    /// Clears the board with sweepers, then rebuilds first.
    Wipe,
    /// Pours all its mana into X spells that scale with it.
    XSpells,
    /// Curves out cheap, efficient multicolor creatures.
    Zoo,
}

impl DeckTag {
    /// All deck tag variants, alphabetical.
    #[expect(clippy::too_many_lines, reason = "a list of every variant")]
    #[must_use]
    pub fn all() -> &'static [DeckTag] {
        &[
            Self::Adventures,
            Self::Aggro,
            Self::Aikido,
            Self::AlternateWincon,
            Self::Aristocrats,
            Self::Artifacts,
            Self::AttackTriggers,
            Self::Auras,
            Self::BigMana,
            Self::Blink,
            Self::Blood,
            Self::Bounce,
            Self::Burn,
            Self::Cascade,
            Self::Chaos,
            Self::Cheerios,
            Self::Clone,
            Self::Clues,
            Self::CoinFlips,
            Self::Colorless,
            Self::Combo,
            Self::CommanderMatters,
            Self::Control,
            Self::CostReduction,
            Self::Counters,
            Self::Counterspells,
            Self::Curses,
            Self::Cycling,
            Self::Deathtouch,
            Self::Defenders,
            Self::Devotion,
            Self::DiceRolling,
            Self::Discard,
            Self::Domain,
            Self::Draw,
            Self::Dungeons,
            Self::Enchantments,
            Self::Enchantress,
            Self::Energy,
            Self::Equipment,
            Self::Etb,
            Self::ExtraCombats,
            Self::ExtraTurns,
            Self::Fight,
            Self::Flash,
            Self::Flying,
            Self::Food,
            Self::GlassCannon,
            Self::Goad,
            Self::GoodStuff,
            Self::GoWide,
            Self::Graveyard,
            Self::GroupHug,
            Self::GroupSlug,
            Self::Hatebears,
            Self::Infect,
            Self::Kicker,
            Self::LandDestruction,
            Self::Landfall,
            Self::Lands,
            Self::LegendsMatter,
            Self::Lifedrain,
            Self::Lifegain,
            Self::Madness,
            Self::Midrange,
            Self::Mill,
            Self::Monarch,
            Self::Morph,
            Self::Mounts,
            Self::Multicolor,
            Self::Mutate,
            Self::Outlaws,
            Self::Party,
            Self::Pillowfort,
            Self::Ping,
            Self::Plot,
            Self::Poison,
            Self::Politics,
            Self::PowerMatters,
            Self::Powerstones,
            Self::Prison,
            Self::Proliferate,
            Self::Ramp,
            Self::Reanimator,
            Self::Removal,
            Self::Roles,
            Self::Rooms,
            Self::Sacrifice,
            Self::Sagas,
            Self::SelfMill,
            Self::Shrines,
            Self::Snow,
            Self::Speed,
            Self::Spellslinger,
            Self::Stax,
            Self::Stompy,
            Self::Storm,
            Self::Superfriends,
            Self::Surveil,
            Self::Tempo,
            Self::Theft,
            Self::Tokens,
            Self::Toolbox,
            Self::ToughnessMatters,
            Self::Toxic,
            Self::Treasure,
            Self::Tribal,
            Self::Turbo,
            Self::TurboFog,
            Self::Untap,
            Self::Vehicles,
            Self::Voltron,
            Self::Werewolves,
            Self::Wheels,
            Self::Wipe,
            Self::XSpells,
            Self::Zoo,
        ]
    }

    /// Human-readable display name.
    #[expect(clippy::too_many_lines, reason = "a lookup table, one arm per tag")]
    #[must_use]
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Adventures => "Adventures",
            Self::Aggro => "Aggro",
            Self::Aikido => "Aikido",
            Self::AlternateWincon => "Alternate Win",
            Self::Aristocrats => "Aristocrats",
            Self::Artifacts => "Artifacts",
            Self::AttackTriggers => "Attack Triggers",
            Self::Auras => "Auras",
            Self::BigMana => "Big Mana",
            Self::Blink => "Blink",
            Self::Blood => "Blood",
            Self::Bounce => "Bounce",
            Self::Burn => "Burn",
            Self::Cascade => "Cascade",
            Self::Chaos => "Chaos",
            Self::Cheerios => "Cheerios",
            Self::Clone => "Clone",
            Self::Clues => "Clues",
            Self::CoinFlips => "Coin Flips",
            Self::Colorless => "Colorless",
            Self::Combo => "Combo",
            Self::CommanderMatters => "Commander Matters",
            Self::Control => "Control",
            Self::CostReduction => "Cost Reduction",
            Self::Counters => "+1/+1 Counters",
            Self::Counterspells => "Counterspells",
            Self::Curses => "Curses",
            Self::Cycling => "Cycling",
            Self::Deathtouch => "Deathtouch",
            Self::Defenders => "Defenders",
            Self::Devotion => "Devotion",
            Self::DiceRolling => "Dice Rolling",
            Self::Discard => "Discard",
            Self::Domain => "Domain",
            Self::Draw => "Draw",
            Self::Dungeons => "Dungeons",
            Self::Enchantments => "Enchantments",
            Self::Enchantress => "Enchantress",
            Self::Energy => "Energy",
            Self::Equipment => "Equipment",
            Self::Etb => "ETB",
            Self::ExtraCombats => "Extra Combats",
            Self::ExtraTurns => "Extra Turns",
            Self::Fight => "Fight",
            Self::Flash => "Flash",
            Self::Flying => "Flying",
            Self::Food => "Food",
            Self::GlassCannon => "Glass Cannon",
            Self::Goad => "Goad",
            Self::GoodStuff => "Good Stuff",
            Self::GoWide => "Go Wide",
            Self::Graveyard => "Graveyard",
            Self::GroupHug => "Group Hug",
            Self::GroupSlug => "Group Slug",
            Self::Hatebears => "Hatebears",
            Self::Infect => "Infect",
            Self::Kicker => "Kicker",
            Self::LandDestruction => "Land Destruction",
            Self::Landfall => "Landfall",
            Self::Lands => "Lands Matter",
            Self::LegendsMatter => "Legends Matter",
            Self::Lifedrain => "Lifedrain",
            Self::Lifegain => "Lifegain",
            Self::Madness => "Madness",
            Self::Midrange => "Midrange",
            Self::Mill => "Mill",
            Self::Monarch => "Monarch",
            Self::Morph => "Morph",
            Self::Mounts => "Mounts",
            Self::Multicolor => "Multicolor",
            Self::Mutate => "Mutate",
            Self::Outlaws => "Outlaws",
            Self::Party => "Party",
            Self::Pillowfort => "Pillowfort",
            Self::Ping => "Pingers",
            Self::Plot => "Plot",
            Self::Poison => "Poison",
            Self::Politics => "Politics",
            Self::PowerMatters => "Power Matters",
            Self::Powerstones => "Powerstones",
            Self::Prison => "Prison",
            Self::Proliferate => "Proliferate",
            Self::Ramp => "Ramp",
            Self::Reanimator => "Reanimator",
            Self::Removal => "Removal",
            Self::Roles => "Roles",
            Self::Rooms => "Rooms",
            Self::Sacrifice => "Sacrifice",
            Self::Sagas => "Sagas",
            Self::SelfMill => "Self-Mill",
            Self::Shrines => "Shrines",
            Self::Snow => "Snow",
            Self::Speed => "Speed",
            Self::Spellslinger => "Spellslinger",
            Self::Stax => "Stax",
            Self::Stompy => "Stompy",
            Self::Storm => "Storm",
            Self::Superfriends => "Superfriends",
            Self::Surveil => "Surveil",
            Self::Tempo => "Tempo",
            Self::Theft => "Theft",
            Self::Tokens => "Tokens",
            Self::Toolbox => "Toolbox",
            Self::ToughnessMatters => "Toughness Matters",
            Self::Toxic => "Toxic",
            Self::Treasure => "Treasure",
            Self::Tribal => "Tribal",
            Self::Turbo => "Turbo",
            Self::TurboFog => "Turbo Fog",
            Self::Untap => "Untap",
            Self::Vehicles => "Vehicles",
            Self::Voltron => "Voltron",
            Self::Werewolves => "Werewolves",
            Self::Wheels => "Wheels",
            Self::Wipe => "Board Wipes",
            Self::XSpells => "X Spells",
            Self::Zoo => "Zoo",
        }
    }

    /// One-line, plain-language definition of the strategy, for the tag picker's
    /// hint dialog.
    #[expect(clippy::too_many_lines, reason = "a lookup table, one arm per tag")]
    #[must_use]
    pub fn description(&self) -> &'static str {
        match self {
            Self::Adventures => {
                "Cast creatures' adventure halves first, then the creature later, for two-for-one value"
            }
            Self::Aggro => {
                "Apply early pressure with cheap creatures to win before opponents stabilize"
            }
            Self::Aikido => "Turn opponents' own attacks and resources against them",
            Self::AlternateWincon => "Win through a card's alternate victory condition",
            Self::Aristocrats => {
                "Sacrifice your own creatures for value and incremental life drain"
            }
            Self::Artifacts => "Build the engine around artifacts and their synergies",
            Self::AttackTriggers => "Reward attacking with triggers that snowball each combat",
            Self::Auras => "Stack enchantment auras onto a creature to enlarge it",
            Self::BigMana => "Generate huge mana to power out oversized threats and X spells",
            Self::Blink => {
                "Exile your creatures and bring them right back to reuse their enter-the-battlefield effects"
            }
            Self::Blood => "Make Blood tokens to discard and draw cards and fuel payoffs",
            Self::Bounce => "Return permanents to hand to reset boards and reuse effects",
            Self::Burn => "Deal direct damage with spells to creatures or players",
            Self::Cascade => "Chain free spells off cascade and cost-reduction effects",
            Self::Chaos => "Warp the game with random, symmetric effects that hit the whole table",
            Self::Cheerios => "Chain zero-cost artifacts to draw into a combo finish",
            Self::Clone => "Copy the best creatures and permanents on the battlefield",
            Self::Clues => "Investigate for Clue tokens to draw and trigger payoffs",
            Self::CoinFlips => "Flip coins and lean on coin-flip payoffs to win",
            Self::Colorless => {
                "Lean on colorless and devoid permanents with colorless-matters payoffs"
            }
            Self::Combo => "Assemble two or more cards into a game-ending interaction",
            Self::CommanderMatters => "Reward casting and building around your commander",
            Self::Control => "Counter and remove threats, then win with late-game inevitability",
            Self::CostReduction => "Slash spell costs to deploy threats far ahead of curve",
            Self::Counters => "Grow creatures with +1/+1 counters and counter payoffs",
            Self::Counterspells => "Hold up counterspells to stop key spells before they resolve",
            Self::Curses => "Saddle opponents with Curse enchantments that punish them over time",
            Self::Cycling => "Discard cards to draw and trigger cycling payoffs",
            Self::Deathtouch => {
                "Pair deathtouch with damage-dealing abilities and forced blocks to trade up"
            }
            Self::Defenders => "Hold the line with high-toughness walls, then turn them into a win",
            Self::Devotion => "Reward heavy colored mana symbols with devotion-scaling effects",
            Self::DiceRolling => "Roll dice and reward high rolls with d20 payoffs",
            Self::Discard => "Strip opponents' hands to deny resources and options",
            Self::Domain => "Reward many basic land types with domain-scaling effects",
            Self::Draw => "Refill your hand with extra card draw to outresource the table",
            Self::Dungeons => "Venture through dungeons and take the initiative for staged payoffs",
            Self::Enchantments => "Build the engine around enchantments and their synergies",
            Self::Enchantress => "Draw cards whenever you cast enchantments",
            Self::Energy => "Accumulate energy counters and spend them for value",
            Self::Equipment => "Suit up creatures with equipment for repeatable buffs",
            Self::Etb => "Chain enter-the-battlefield effects for repeatable value",
            Self::ExtraCombats => "Take additional combat steps to attack again and again",
            Self::ExtraTurns => "Chain extra turns to pull ahead and close the game",
            Self::Fight => "Remove opponents' creatures by having your bigger ones fight them",
            Self::Flash => "Hold up instants and flash threats to play on your opponents' turns",
            Self::Flying => "Win in the air with evasive flying creatures",
            Self::Food => "Make Food tokens to gain life and feed sacrifice value",
            Self::GlassCannon => "Win fast with little defense if the plan is disrupted",
            Self::Goad => {
                "Force opponents' creatures to attack each other and profit from the chaos"
            }
            Self::GoodStuff => "Play the strongest standalone cards over tight synergy",
            Self::GoWide => "Flood the board with many creatures, then buff them all at once",
            Self::Graveyard => "Use the graveyard as a resource to recur and reuse cards",
            Self::GroupHug => "Give every player resources to steer politics and the game",
            Self::GroupSlug => "Punish the whole table with symmetric damage and taxes",
            Self::Hatebears => "Disrupt opponents with small creatures that tax and deny",
            Self::Infect => "Attack with infect creatures, dealing damage as poison counters",
            Self::Kicker => "Pay kicker and multikicker for bigger, scalable spell effects",
            Self::LandDestruction => "Destroy opponents' lands to deny mana and tempo",
            Self::Landfall => "Trigger payoffs each time a land enters the battlefield",
            Self::Lands => "Treat lands as the engine, ramping and recurring them for value",
            Self::LegendsMatter => "Flood the board with legendary permanents and their payoffs",
            Self::Lifedrain => "Drain opponents' life while padding your own total",
            Self::Lifegain => "Gain life and turn that life total into payoffs",
            Self::Madness => "Discard cards to cast them for their cheaper madness cost",
            Self::Midrange => "Play efficient threats and removal to grind out value",
            Self::Mill => "Empty opponents' libraries to deck them out",
            Self::Monarch => "Become the monarch for an extra card each turn",
            Self::Morph => "Play creatures face-down and flip them with morph and disguise",
            Self::Mounts => "Saddle Mounts to turn them on for combat payoffs",
            Self::Multicolor => "Reward playing many colors and gold cards",
            Self::Mutate => "Stack mutating creatures into one body that piles up triggers",
            Self::Outlaws => {
                "Commit crimes with Assassins, Mercenaries, Pirates, Rogues, and Warlocks"
            }
            Self::Party => {
                "Assemble a full party of Cleric, Rogue, Warrior, and Wizard for payoffs"
            }
            Self::Pillowfort => "Defend yourself with deterrents so attacks go elsewhere",
            Self::Ping => "Repeatedly deal 1 damage to pick off creatures and players",
            Self::Plot => "Plot spells on earlier turns to cast them for free later",
            Self::Poison => "Win through poison counters from infect and toxic sources",
            Self::Politics => "Make deals and incentives to steer the multiplayer table",
            Self::PowerMatters => "Reward high power and pumping your creatures' power",
            Self::Powerstones => "Make Powerstone tokens to ramp into artifacts and big spells",
            Self::Prison => "Lock opponents out by denying them mana, cards, and actions",
            Self::Proliferate => "Multiply every kind of existing counter with proliferate",
            Self::Ramp => "Accelerate mana to cast big spells ahead of schedule",
            Self::Reanimator => {
                "Fill your graveyard with large creatures, then return them to the battlefield without casting them"
            }
            Self::Removal => "Lean on efficient single-target removal to answer any threat",
            Self::Roles => "Hand out Role tokens to buff your creatures or shrink theirs",
            Self::Rooms => "Build around Room enchantments and unlock both doors for value",
            Self::Sacrifice => "Use sacrifice outlets to turn permanents into value",
            Self::Sagas => "Build around saga enchantments and their chapter effects",
            Self::SelfMill => "Mill your own library to fuel graveyard payoffs",
            Self::Shrines => "Stack Shrine enchantments that scale with each Shrine you control",
            Self::Snow => "Build around snow permanents and their scaling payoffs",
            Self::Speed => "Prioritize winning quickly before opponents set up",
            Self::Spellslinger => "Cast many instants and sorceries with spell payoffs",
            Self::Stax => "Slow the whole table with effects that tax and restrict every player",
            Self::Stompy => "Ramp into big, efficient creatures and attack with them",
            Self::Storm => "Cast a chain of spells to power up storm finishers",
            Self::Superfriends => "Deploy many planeswalkers and protect their loyalty",
            Self::Surveil => "Surveil to fill the graveyard while smoothing your draws",
            Self::Tempo => {
                "Trade efficiently and set opponents back a turn at a time to stay ahead"
            }
            Self::Theft => "Steal opponents' creatures, spells, and permanents",
            Self::Tokens => "Generate creature tokens to go wide and fuel payoffs",
            Self::Toolbox => "Search your library for the right answer from a versatile card pool",
            Self::ToughnessMatters => "Reward high toughness and defensive bodies",
            Self::Toxic => "Deal poison counters in combat with the toxic keyword",
            Self::Treasure => "Make Treasure tokens for extra mana and artifact synergies",
            Self::Tribal => "Build around a single creature type and the cards that boost it",
            Self::Turbo => "Accelerate your game plan to deploy it ahead of schedule",
            Self::TurboFog => "Prevent combat damage every turn and draw cards until you win late",
            Self::Untap => "Untap permanents to reuse abilities and generate value",
            Self::Vehicles => "Crew vehicles for efficient, removal-resistant attackers",
            Self::Voltron => "Pile buffs on one creature to win with commander damage",
            Self::Werewolves => "Flip Werewolves with daybound and nightbound to swing big",
            Self::Wheels => "Force everyone to discard and draw fresh hands",
            Self::Wipe => "Reset the board with mass removal, then rebuild first",
            Self::XSpells => "Pour mana into X spells that scale into the late game",
            Self::Zoo => "Flood the board with efficient, aggressive multicolor creatures",
        }
    }

    /// The oracle-tag slugs this archetype seeds when selected (Phase 3 seed map).
    ///
    /// Free catalog slugs (from the live `oracle_tags` catalog, picked by usage;
    /// the coarse card-role vocabulary guided the choices). Selecting a deck tag
    /// pre-selects these on the deck; the user then adds/removes/searches. Curated
    /// to be tuned over time as usage data and player feedback arrive. Archetypes
    /// too vague or niche to seed usefully return `&[]` (the user picks manually).
    #[expect(clippy::too_many_lines, reason = "a lookup table, one arm per tag")]
    #[must_use]
    pub fn oracle_tag_slugs(&self) -> &'static [&'static str] {
        match self {
            Self::Aggro => &[
                "attack-trigger",
                "attacking-matters",
                "attacking-matters-self",
                "gives-haste",
                "gives-trample",
            ],
            Self::AttackTriggers => &[
                "attack-trigger",
                "attacking-matters",
                "attacking-matters-self",
                "titan-trigger",
                "extra-combat-phase",
            ],
            Self::Aristocrats => &[
                "sacrifice-outlet-creature",
                "death-trigger",
                "drain-life",
                "blood-artist-ability",
                "death-trigger-self",
                "repeatable-sacrifice-outlet",
            ],
            Self::Sacrifice => &[
                "sacrifice-outlet-creature",
                "repeatable-sacrifice-outlet",
                "death-trigger",
                "sacrifice-outlet-artifact",
                "sacrifice-outlet-land",
                "free-sacrifice-outlet",
            ],
            Self::Artifacts => &[
                "repeatable-artifact-tokens",
                "copy-artifact",
                "synergy-artifact",
                "synergy-artifact-creature",
                "affinity-for-artifacts",
                "metalcraft",
            ],
            Self::Auras => &[
                "synergy-aura",
                "french-vanilla-aura",
                "parasitic-aura",
                "vanilla-aura",
                "synergy-modified",
            ],
            Self::Equipment => &[
                "synergy-equipment",
                "french-vanilla-equipment",
                "quick-equip",
                "living-weapon",
                "synergy-modified",
            ],
            Self::Voltron => &[
                "protects-creature",
                "gives-hexproof",
                "gives-indestructible",
                "synergy-equipment",
                "synergy-aura",
                "gives-trample",
            ],
            Self::BigMana => &[
                "mana-sink",
                "bottomless-mana-sink",
                "ramp",
                "land-ramp",
                "mana-increaser",
                "high-x-matters",
            ],
            Self::Ramp => &[
                "ramp",
                "land-ramp",
                "mana-dork",
                "multi-land-ramp",
                "utility-mana-rock",
                "mana-rock",
            ],
            Self::Blink => &[
                "flicker-creature",
                "flicker-slow",
                "flicker-self",
                "flicker-permanent",
            ],
            Self::Etb => &[
                "enters-in-company",
                "flicker-creature",
                "creaturefall",
                "flicker-slow",
            ],
            Self::Burn => &[
                "burn-any",
                "burn-planeswalker",
                "burn-player",
                "burn-creature",
                "pinger",
            ],
            Self::Counters => &[
                "gives-pp-counters",
                "gains-pp-counters",
                "repeatable-pp-counters",
                "pp-counters-matter",
            ],
            Self::Clone => &["copy-creature", "clone", "copy-self", "shapesharing"],
            Self::Control => &["counterspell", "spot-removal", "sweeper", "draw-engine"],
            Self::Counterspells => &[
                "counterspell",
                "counterspell-soft",
                "counterspell-reusable",
                "hate-counterspell",
            ],
            Self::Removal => &[
                "spot-removal",
                "sweeper",
                "removal-fight",
                "repeatable-removal",
                "removal-exile",
                "multi-removal",
            ],
            Self::Wipe => &["sweeper", "sweeper-one-sided"],
            Self::Cycling => &["synergy-cycling"],
            Self::Discard => &[
                "discard",
                "hate-discard",
                "thoughtseize",
                "discard-to-exile",
                "specter-ability",
                "random-discard",
            ],
            Self::Draw => &[
                "draw-engine",
                "pure-draw",
                "cantrip",
                "repeatable-pure-draw",
                "burst-draw",
            ],
            Self::Energy => &["energy-generator", "counter-fuel-energy"],
            Self::ExtraCombats => &["extra-combat-phase"],
            Self::ExtraTurns => &["extra-turn"],
            Self::Fight => &["one-sided-fight", "removal-fight"],
            Self::TurboFog => &["fog", "pseudo-fog", "fog-selective"],
            Self::Food => &["synergy-food", "repeatable-food"],
            Self::GoWide => &["repeatable-creature-tokens", "anthem", "keyword-anthem"],
            Self::Tokens => &[
                "repeatable-creature-tokens",
                "anthem",
                "synergy-token-creature",
                "synergy-token",
            ],
            Self::Graveyard => &[
                "graveyard-fuel",
                "reanimate-creature",
                "regrowth-creature",
                "mill-self",
                "castable-from-graveyard",
                "cards-in-graveyard-matter",
                "reanimate-self",
                "regrowth-self",
            ],
            Self::Reanimator => &[
                "reanimate-creature",
                "reanimate-cast",
                "discard-outlet",
                "mill-self",
                "reanimate-from-any",
                "temporary-reanimation",
                "mass-reanimation",
            ],
            Self::SelfMill => &[
                "mill-self",
                "graveyard-fuel",
                "reanimate-creature",
                "mulch",
                "cards-in-graveyard-matter",
                "threshold",
                "undergrowth",
            ],
            Self::Mill => &["mill-opponent", "mill-any", "mill-each", "mill-exile"],
            Self::GroupHug => &["group-hug", "selective-group-hug"],
            Self::GroupSlug => &[
                "group-slug",
                "burn-player-each",
                "punisher",
                "toll",
                "rhystic",
            ],
            Self::Hatebears => &["hatebear", "tax-attack", "cast-tax", "toll"],
            Self::Landfall => &[
                "landfall",
                "land-ramp",
                "multi-land-ramp",
                "tutor-land-to-battlefield",
                "play-additional-land",
            ],
            Self::Lands => &[
                "landfall",
                "land-ramp",
                "lands-matter",
                "land-count-matters",
                "multi-land-ramp",
                "reanimate-land",
            ],
            Self::Lifegain => &[
                "lifegain",
                "repeatable-lifegain",
                "lifegain-matters",
                "gives-lifelink",
                "gains-lifelink",
            ],
            Self::Lifedrain => &["drain-life", "blood-artist-ability", "life-loss-matters"],
            Self::Monarch => &["monarch-matters"],
            Self::Ping => &["pinger", "combat-neutral-damage-trigger"],
            Self::Spellslinger => &[
                "second-spell-matters",
                "copy-spell",
                "cast-trigger-you",
                "synergy-noncreature",
                "magecraft",
            ],
            Self::Superfriends => &[
                "synergy-planeswalker",
                "protects-planeswalker",
                "pseudo-proliferate",
                "synergy-proliferate",
            ],
            Self::Theft => &[
                "theft-creature",
                "theft-cast",
                "theft-artifact",
                "threaten",
                "theft-permanent",
                "theft-mass",
                "synergy-theft",
            ],
            Self::Treasure => &["repeatable-treasures", "synergy-treasure"],
            Self::Vehicles => &[
                "crew",
                "synergy-vehicle",
                "bring-your-own-crew",
                "alternative-crewing",
                "crewless-vehicle",
            ],
            Self::Untap => &[
                "untapper-creature",
                "untapper-permanent",
                "extra-untap",
                "untaps-self",
                "untapper-land",
            ],
            Self::Wheels => &[
                "wheel-one-sided",
                "wheel-symmetrical",
                "miniwheel",
                "whirlpool",
            ],
            Self::Poison | Self::Toxic | Self::Infect => &[
                "poisonous",
                "synergy-poison",
                "poison-opponents",
                "gives-infect",
            ],
            Self::Toolbox => &[
                "tutor-to-hand",
                "tutor-creature",
                "tutor-to-battlefield",
                "tutor-artifact",
                "tutor-instant",
            ],
            Self::Flying => &["gives-flying", "gains-flying", "synergy-flying"],
            // Everything else seeds nothing by default (too vague/niche); the
            // user picks oracle tags manually. Expand as feedback arrives.
            Self::Adventures
            | Self::Aikido
            | Self::AlternateWincon
            | Self::Blood
            | Self::Bounce
            | Self::Cascade
            | Self::Chaos
            | Self::Cheerios
            | Self::Clues
            | Self::CoinFlips
            | Self::Colorless
            | Self::Combo
            | Self::CommanderMatters
            | Self::CostReduction
            | Self::Curses
            | Self::Deathtouch
            | Self::Defenders
            | Self::Devotion
            | Self::DiceRolling
            | Self::Domain
            | Self::Dungeons
            | Self::Enchantments
            | Self::Enchantress
            | Self::Flash
            | Self::GlassCannon
            | Self::Goad
            | Self::GoodStuff
            | Self::Kicker
            | Self::LandDestruction
            | Self::LegendsMatter
            | Self::Madness
            | Self::Midrange
            | Self::Morph
            | Self::Mounts
            | Self::Multicolor
            | Self::Mutate
            | Self::Outlaws
            | Self::Party
            | Self::Pillowfort
            | Self::Plot
            | Self::Politics
            | Self::PowerMatters
            | Self::Powerstones
            | Self::Prison
            | Self::Proliferate
            | Self::Roles
            | Self::Rooms
            | Self::Sagas
            | Self::Shrines
            | Self::Snow
            | Self::Speed
            | Self::Stax
            | Self::Stompy
            | Self::Storm
            | Self::Surveil
            | Self::Tempo
            | Self::ToughnessMatters
            | Self::Tribal
            | Self::Turbo
            | Self::Werewolves
            | Self::XSpells
            | Self::Zoo => &[],
        }
    }
}

/// Display as `snake_case` (matches serde serialization).
impl fmt::Display for DeckTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = serde_json::to_string(self).unwrap_or_default();
        // serde_json wraps in quotes, strip them.
        write!(f, "{}", s.trim_matches('"'))
    }
}

/// Error when parsing an unrecognized deck tag string.
#[derive(Debug, thiserror::Error)]
#[error("unknown deck tag: {0}")]
pub struct InvalidDeckTag(pub String);

impl FromStr for DeckTag {
    type Err = InvalidDeckTag;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let text: StrDeserializer<'_, ValueError> = value.into_deserializer();
        Self::deserialize(text).map_err(|_| InvalidDeckTag(value.to_owned()))
    }
}

impl TryFrom<&str> for DeckTag {
    type Error = InvalidDeckTag;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

/// Wire view of a deck tag for the server-delivered deck-tag catalog
/// (`GET /api/deck/tags`). Lets a client render the picker (label + description)
/// and seed oracle tags from the server, so a new deck tag or seed relationship
/// reaches clients on deploy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckTagView {
    /// `snake_case` slug (matches the served tag values).
    pub slug: String,
    /// Human-readable label.
    pub display_name: String,
    /// One-line description shown in the picker.
    pub description: String,
    /// Oracle-tag slugs this tag seeds when selected (the seed map).
    pub seed_otags: Vec<String>,
}

impl DeckTag {
    /// This deck tag as a wire catalog view (slug, labels, seed otags).
    pub fn to_view(&self) -> DeckTagView {
        DeckTagView {
            slug: self.to_string(),
            display_name: self.display_name().to_string(),
            description: self.description().to_string(),
            seed_otags: self
                .oracle_tag_slugs()
                .iter()
                .map(ToString::to_string)
                .collect(),
        }
    }
}

/// Display label for a deck-tag **slug**: the curated `display_name` if the slug is
/// a known `DeckTag`, otherwise the prettified slug. Lets deck-tag display/selection
/// work off server slugs (`DeckProfile.tags`); a server-added tag shows a readable
/// label without a client release, while known tags keep their curated labels.
#[must_use]
pub fn deck_tag_label(slug: &str) -> String {
    DeckTag::try_from(slug).map_or_else(
        |_| prettify_deck_tag_slug(slug),
        |t| t.display_name().to_string(),
    )
}

/// Title-cases a `snake_case`/`kebab-case` slug (`extra_turns` → "Extra Turns").
fn prettify_deck_tag_slug(slug: &str) -> String {
    slug.split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parses raw tag strings into validated tags, dropping duplicates while
/// preserving order. Returns an error on the first unrecognized string. Callers
/// enforce [`MAX_DECK_TAGS`] separately so they can surface their own error.
///
/// # Errors
///
/// Returns [`InvalidDeckTag`] for the first string that is not a tag slug.
pub fn parse_tags(raw: &[String]) -> Result<Vec<DeckTag>, InvalidDeckTag> {
    let mut out: Vec<DeckTag> = Vec::with_capacity(raw.len());
    for s in raw {
        let tag = DeckTag::try_from(s.as_str())?;
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_from_takes_the_text_as_is() {
        assert_eq!(DeckTag::try_from("draw").unwrap(), DeckTag::Draw);
        assert!(
            DeckTag::try_from("\\u0064raw").is_err(),
            "an escaped spelling is not the slug"
        );
        assert!(
            DeckTag::try_from("draw\"").is_err(),
            "a quote is part of the text"
        );
    }

    #[test]
    fn serde_round_trip() {
        for tag in DeckTag::all() {
            let json = serde_json::to_string(tag).unwrap();
            let parsed: DeckTag = serde_json::from_str(&json).unwrap();
            assert_eq!(*tag, parsed);
        }
    }

    #[test]
    fn display_matches_serde() {
        assert_eq!(DeckTag::GroupHug.to_string(), "group_hug");
        assert_eq!(DeckTag::Aggro.to_string(), "aggro");
        assert_eq!(DeckTag::AttackTriggers.to_string(), "attack_triggers");
        assert_eq!(DeckTag::Etb.to_string(), "etb");
    }

    #[test]
    fn try_from_valid() {
        assert_eq!(DeckTag::try_from("group_hug").unwrap(), DeckTag::GroupHug);
        assert_eq!(DeckTag::try_from("clone").unwrap(), DeckTag::Clone);
        assert_eq!(DeckTag::try_from("draw").unwrap(), DeckTag::Draw);
    }

    #[test]
    fn try_from_invalid() {
        assert!(DeckTag::try_from("not_a_tag").is_err());
    }

    #[test]
    fn display_name_non_empty() {
        for tag in DeckTag::all() {
            assert_ne!(tag.display_name(), "");
        }
    }

    #[test]
    fn description_non_empty() {
        for tag in DeckTag::all() {
            assert_ne!(tag.description(), "");
        }
    }

    #[test]
    fn all_variants_have_unique_display_names() {
        let names: std::collections::HashSet<_> =
            DeckTag::all().iter().map(DeckTag::display_name).collect();
        assert_eq!(names.len(), DeckTag::all().len());
    }
}
