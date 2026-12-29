//! Commander ability facts: cards that make a commander's own ability happen again, by
//! untapping it, sending it out and back, doubling its enters trigger, or copying it or its
//! ability. Read from rules text alone, so each pattern is narrow and says what it found.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::domain::tune::brief::Brief;
use crate::domain::tune::flags;
use crate::domain::tune::text::{self, Pattern};

/// The words that may stand between "target" and the kind of permanent.
const ADJECTIVES: &str = r"(?:non\w+ |legendary |artifact |attacking |tapped |other |another )*";
/// The kinds of permanent a card's words name. A match is dropped when "card" follows, which
/// names a card in another zone.
const NOUN: &str = r"(permanent|creature|artifact|vehicle)s?";
/// Longest quote of a card's line in a fact, in characters.
const LONGEST_QUOTE: usize = 230;

/// An activated ability: a cost, a colon, an effect.
static ACTIVATED: Pattern = LazyLock::new(|| {
    text::compile(
        r#"^(?:[A-Z][\w' ]* — )?(?:\{[^}]+\}|Sacrifice|Pay|Discard|Exile|Remove|Tap|Put)[^:"]*: "#,
    )
});
/// An effect that only adds mana.
static ADDS_MANA: Pattern = LazyLock::new(|| text::compile(r"(?i)^add \{"));
/// A trigger on the card itself entering.
static ENTERS: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)\bwhen(?:ever)? (?:~|this creature|this artifact|this vehicle)(?: or [^,.]*?)? enters\b",
    )
});
/// A trigger on the card itself leaving.
static LEAVES: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)\bwhen(?:ever)? (?:~|this creature|this artifact)(?: or [^,.]*?)? (?:dies|leaves the battlefield|is put into a graveyard)",
    )
});
/// Any triggered ability.
static TRIGGER: Pattern = LazyLock::new(|| {
    text::compile(r"(?i)^(?:[A-Z][\w' ]* — )?(?:when|whenever|at the beginning)\b")
});
/// An ability that only works on its controller's own turn.
static OWN_TURN_ONLY: Pattern = LazyLock::new(|| {
    text::compile(r"(?i)activate only as a sorcery|activate only during your turn|\battacking\b")
});
/// An untap that happens on every other player's turn.
static OTHER_TURNS: Pattern =
    LazyLock::new(|| text::compile(r"(?i)during each other player's untap step"));
/// Words that put an effect on an opponent's permanents.
static THEIRS: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)an opponent controls|you don't control|target opponent controls|your opponents control",
    )
});
/// A copy that gets around the legend rule.
static NOT_LEGENDARY: Pattern = LazyLock::new(|| {
    text::compile(r"(?i)(?:isn't|is not|not|aren't) legendary|legend rule\W+doesn't apply")
});
/// The kinds of permanent an enters-doubler names.
static DOUBLED_KINDS: Pattern =
    LazyLock::new(|| text::compile(r"permanent|creature|artifact|legendary"));

/// Untaps permanents. Groups: the adjectives, the kind, the rest of the sentence.
static UNTAP: Pattern = LazyLock::new(|| {
    text::compile(&format!(
        r"(?i)\buntap (?:all|each|target|up to \w+ (?:other |another )?target|any number of target|two target|another target) ({ADJECTIVES}){NOUN}([^.\n]*)"
    ))
});
/// Exiles a permanent and returns it to the battlefield.
static BLINK: Pattern = LazyLock::new(|| {
    text::compile(&format!(
        r"(?i)\bexile (?:all |each |any number of |up to \w+ )?(?:other |another )?(?:target )?({ADJECTIVES}){NOUN}( you control| you own)?[^.\n]*(?:\.|,)?[^.\n]*?\breturn (?:it|that card|them|those cards|the exiled cards?|that permanent|that creature|each of them)[^.\n]* to the battlefield"
    ))
});
/// Returns a permanent of its controller's to hand.
static BOUNCE: Pattern = LazyLock::new(|| {
    text::compile(&format!(
        r"(?i)\breturn (?:up to \w+ |one or two |any number of )?(?:other |another )?(?:target |a |an )?({ADJECTIVES}){NOUN} you (?:control|own)[^.\n]* to (?:its|their) owner's hands?"
    ))
});
/// Makes enters triggers happen an additional time.
static DOUBLE: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)\bif (?:an? )?([\w ]+?) entering(?: the battlefield)?(?: under your control)? causes a triggered ability[^.\n]*triggers an additional time",
    )
});
/// Enters as a copy of a permanent, or becomes one as it enters.
static CLONE: Pattern = LazyLock::new(|| {
    text::compile(&format!(
        r"(?i)\b(?:enters?(?: the battlefield)? as|as [^,.\n]*\benters(?: the battlefield)?, you may have it become) a copy of (?:any|a|an|another|target|up to one) (?:other |target )?({ADJECTIVES}){NOUN}[^.\n]*"
    ))
});
/// Makes a token that is a copy of a permanent.
static TOKEN_COPY: Pattern = LazyLock::new(|| {
    text::compile(&format!(
        r"(?i)\bcreate (?:a|an|x|two|three|that many) tokens? that(?:'s| is| are|'re) (?:a )?cop(?:y|ies) of (?:up to one |another |any number of )?(?:other |another )?(?:target |enchanted |equipped )({ADJECTIVES}){NOUN}[^.\n]*"
    ))
});
/// Copies an ability on the stack. Group: which kinds.
static ABILITY_COPY: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)\bcopy (?:target )?(activated or triggered|triggered or activated|activated|triggered) ability",
    )
});
/// Copies each ability its controller activates.
static ACTIVATE_COPY: Pattern = LazyLock::new(|| {
    text::compile(r"(?i)\bwhenever you activate an ability[^\n]*?\bcopy that ability")
});

/// A way a card reuses a commander's own ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It untaps the commander, whose ability taps it.
    Untap,
    /// It sends the commander out and back, so an enters or leaves trigger happens again.
    Again,
    /// It makes the commander's enters trigger happen twice.
    Double,
    /// It copies the commander.
    Copy,
    /// It copies the commander's ability.
    Ability,
}

/// What one commander is and which of its own abilities a card could reuse. Each ability is the
/// first of its kind on the card, quoted with the commander's short name in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommanderAbilities {
    /// The commander's whole name.
    pub name: String,
    /// The kinds of permanent it is: `permanent`, and any of `creature`, `artifact`,
    /// `legendary` and `vehicle`.
    pub kinds: Vec<&'static str>,
    /// Its first activated ability with a tap in the cost.
    pub tap: Option<String>,
    /// Its first activated ability that does more than add mana.
    pub activated: Option<String>,
    /// Its first trigger on entering.
    pub enters: Option<String>,
    /// Its first trigger on dying or leaving.
    pub leaves: Option<String>,
    /// Its first triggered ability of any kind.
    pub trigger: Option<String>,
    /// Whether its text does more than list keywords.
    pub real: bool,
}

/// The ways a card's text refers to the card itself: its name, its front face's, and that name
/// up to a comma, an " of " or a " the ", and its first word when that is longer than three
/// letters and not "The". Longest first.
fn short_names(name: &str) -> Vec<&str> {
    let front = text::front(name);
    let before = |mark: &str| front.split(mark).next().unwrap_or(front);
    let mut names = vec![name, front, before(","), before(" of "), before(" the ")];
    if let Some(first) = front.split_whitespace().next()
        && first.chars().count() > 3
        && first != "The"
    {
        names.push(first);
    }
    names.retain(|name| !name.is_empty());
    names.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    names.dedup();
    names
}

/// The front face's rules text of the card named `name` without reminder text, with each way
/// the card names itself written as `~`.
fn own_text(name: &str, rules: &str) -> String {
    let front = rules.split("\n//\n").next().unwrap_or(rules);
    let mut own = text::without_reminders(front);
    for short in short_names(name) {
        let Ok(named) = Regex::new(&format!(r"\b{}", regex::escape(short))) else {
            continue;
        };
        let mut replaced = String::with_capacity(own.len());
        let mut copied = 0;
        for found in named.find_iter(&own) {
            let next = own.get(found.end()..).and_then(|rest| rest.chars().next());
            if next.is_some_and(text::joins_a_word) {
                continue;
            }
            replaced.push_str(own.get(copied..found.start()).unwrap_or_default());
            replaced.push('~');
            copied = found.end();
        }
        replaced.push_str(own.get(copied..).unwrap_or_default());
        own = replaced;
    }
    own
}

/// The line of `plain` around byte `at`, for quoting: trimmed, without a leading `~: `, double
/// quotes made single, and cut at a word with `...` when longer than [`LONGEST_QUOTE`].
pub(crate) fn sentence(plain: &str, at: usize) -> String {
    let start = plain
        .get(..at)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |line| line.saturating_add(1));
    let end = plain
        .get(at..)
        .and_then(|after| after.find('\n'))
        .map_or(plain.len(), |line| at.saturating_add(line));
    let line = plain.get(start..end).unwrap_or_default().trim();
    let line = line.strip_prefix("~: ").unwrap_or(line).replace('"', "'");
    if line.chars().count() <= LONGEST_QUOTE {
        return line;
    }
    let head: String = line.chars().take(LONGEST_QUOTE.saturating_sub(3)).collect();
    let head = head
        .rsplit_once(' ')
        .map_or(head.as_str(), |(head, _)| head);
    format!("{head}...")
}

/// What each of the deck's commanders is and which of its own abilities a card could reuse.
#[must_use]
pub fn commander_abilities(brief: &Brief) -> Vec<CommanderAbilities> {
    brief
        .commanders
        .iter()
        .map(|commander| {
            let front = text::front(&commander.type_line);
            let types = text::card_types(front);
            let mut kinds = vec!["permanent"];
            kinds.extend(
                [
                    ("creature", "Creature"),
                    ("artifact", "Artifact"),
                    ("legendary", "Legendary"),
                ]
                .into_iter()
                .filter(|(_, printed)| types.contains(printed))
                .map(|(kind, _)| kind),
            );
            if front.contains("Vehicle") {
                kinds.push("vehicle");
            }
            let own = own_text(&commander.name, &commander.text);
            let lines: Vec<&str> = own
                .split('\n')
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect();
            let activated: Vec<&str> = lines
                .iter()
                .copied()
                .filter(|line| text::found(&ACTIVATED, line))
                .collect();
            let first = |pattern: &Pattern| {
                lines
                    .iter()
                    .copied()
                    .find(|line| text::found(pattern, line))
            };
            let short = text::front(&commander.name)
                .split(',')
                .next()
                .unwrap_or(&commander.name);
            let said = |line: Option<&str>| {
                line.map(|line| {
                    let unquoted = match line.split_once('"') {
                        Some((before, _)) => {
                            let kept = before.rsplit_once(". ").map_or(before, |(kept, _)| kept);
                            format!("{kept}.")
                        }
                        None => line.to_owned(),
                    };
                    unquoted.replace('~', short)
                })
            };
            CommanderAbilities {
                name: commander.name.clone(),
                kinds,
                tap: said(
                    activated
                        .iter()
                        .copied()
                        .find(|line| cost_and_effect(line).0.contains("{T}")),
                ),
                activated: said(
                    activated
                        .iter()
                        .copied()
                        .find(|line| !text::found(&ADDS_MANA, cost_and_effect(line).1)),
                ),
                enters: said(first(&ENTERS)),
                leaves: said(first(&LEAVES)),
                trigger: said(first(&TRIGGER)),
                real: flags::does_more_than_keywords(&lines.join("\n")),
            }
        })
        .collect()
}

/// Whether `commander` is the kind of permanent the words `adjectives` and `noun` name. A
/// "non" word rules out a commander that is that kind, and "attacking" rules out every one.
fn fits(adjectives: &str, noun: &str, commander: &CommanderAbilities) -> bool {
    let lower = format!("{adjectives} {noun}").to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.contains(&"attacking") {
        return false;
    }
    words.iter().all(|word| match *word {
        "other" | "another" | "tapped" => true,
        word => match word.strip_prefix("non") {
            Some(kind) => !(commander.kinds.contains(&kind) || word == "nonlegendary"),
            None => commander.kinds.contains(&word),
        },
    })
}

/// Every match of `pattern` in `plain`, left to right. With `noun` the number of the group
/// that holds the kind of permanent, a match whose kind is followed by " card" is passed over
/// and the search goes on one character later.
fn matches<'text>(
    pattern: &Pattern,
    plain: &'text str,
    noun: Option<usize>,
) -> Vec<Captures<'text>> {
    let Some(pattern) = pattern.as_ref() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut from = 0;
    while from <= plain.len() {
        let Some(captures) = pattern.captures_at(plain, from) else {
            break;
        };
        let Some(whole) = captures.get(0) else {
            break;
        };
        let names_a_card = noun
            .and_then(|group| captures.get(group))
            .is_some_and(|kind| {
                let after = plain.get(kind.end()..).unwrap_or_default();
                let after = after.strip_prefix(['s', 'S']).unwrap_or(after);
                after.starts_with(" card")
            });
        let step = |at: usize| {
            plain
                .get(at..)
                .and_then(|rest| rest.chars().next())
                .map_or(1, char::len_utf8)
        };
        if names_a_card {
            from = whole.start().saturating_add(step(whole.start()));
        } else {
            from = if whole.is_empty() {
                whole.end().saturating_add(step(whole.end()))
            } else {
                whole.end()
            };
            found.push(captures);
        }
    }
    found
}

/// Group `number` of `captures` as text, empty when it took no part.
fn group<'text>(captures: &Captures<'text>, number: usize) -> &'text str {
    captures.get(number).map_or("", |group| group.as_str())
}

/// The first `count` characters of `text`.
fn head(text: &str, count: usize) -> &str {
    text.char_indices()
        .nth(count)
        .map_or(text, |(at, _)| text.get(..at).unwrap_or(text))
}

/// An activated ability's `line` as its cost and its effect.
fn cost_and_effect(line: &str) -> (&str, &str) {
    line.split_once(": ").unwrap_or((line, ""))
}

/// The commander ability facts for the card named `name` with rules text `rules`: for each of
/// `commanders`, one line for each [`Kind`] of reuse the card's text shows, in the order
/// untap, again, double, copy, ability.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one block per kind of reuse, each with the wording of its own fact line"
)]
pub fn ability_facts(
    name: &str,
    rules: &str,
    commanders: &[CommanderAbilities],
) -> Vec<(Kind, String)> {
    let plain = text::plain(name, rules);
    let mut facts: Vec<(Kind, String)> = Vec::new();
    for commander in commanders {
        let who = commander.name.as_str();
        let mut found: Vec<(Kind, String)> = Vec::new();
        let mut add = |kind: Kind, line: String| {
            if found.iter().all(|(known, _)| *known != kind) {
                found.push((kind, format!("commander ability fact: {line}")));
            }
        };
        let start = |captures: &Captures<'_>| captures.get(0).map_or(0, |whole| whole.start());
        if let Some(tap) = &commander.tap {
            for untap in matches(&UNTAP, &plain, Some(2)) {
                let rest = group(&untap, 3);
                let yours_too =
                    head(rest, 14).contains("you control") || !text::found(&THEIRS, head(rest, 40));
                let other_turns = text::found(&OTHER_TURNS, group(&untap, 0));
                let wasted = other_turns && text::found(&OWN_TURN_ONLY, tap);
                if fits(group(&untap, 1), group(&untap, 2), commander) && yours_too && !wasted {
                    let when = if other_turns {
                        ", on each other player's turn as well as your own"
                    } else {
                        ""
                    };
                    add(
                        Kind::Untap,
                        format!(
                            "your commander {who} taps for its ability (\"{tap}\"); this card untaps it (\"{}\"), so that ability can be used again{when}",
                            sentence(&plain, start(&untap))
                        ),
                    );
                }
            }
        }
        let has: Vec<String> = [
            ("an enters", &commander.enters),
            ("a leaves", &commander.leaves),
        ]
        .into_iter()
        .filter_map(|(which, line)| {
            line.as_ref()
                .map(|line| format!("{which} ability (\"{line}\")"))
        })
        .collect();
        if !has.is_empty() {
            let has = has.join(" and ");
            for blink in matches(&BLINK, &plain, None) {
                if fits(group(&blink, 1), group(&blink, 2), commander)
                    && !text::found(&THEIRS, group(&blink, 0))
                {
                    add(
                        Kind::Again,
                        format!(
                            "your commander {who} has {has}; this card exiles a permanent and returns it to the battlefield (\"{}\"), so used on your commander it makes that ability happen again",
                            sentence(&plain, start(&blink))
                        ),
                    );
                }
            }
            for bounce in matches(&BOUNCE, &plain, None) {
                if fits(group(&bounce, 1), group(&bounce, 2), commander) {
                    add(
                        Kind::Again,
                        format!(
                            "your commander {who} has {has}; this card returns a permanent of yours to hand (\"{}\"), so used on your commander you cast it again from hand with no commander tax and that ability happens again",
                            sentence(&plain, start(&bounce))
                        ),
                    );
                }
            }
        }
        if let Some(enters) = &commander.enters {
            for double in matches(&DOUBLE, &plain, None) {
                let named = group(&double, 1).to_lowercase();
                let names_its_kind = DOUBLED_KINDS.as_ref().is_some_and(|kinds| {
                    kinds
                        .find_iter(&named)
                        .any(|kind| commander.kinds.contains(&kind.as_str()))
                });
                if names_its_kind {
                    add(
                        Kind::Double,
                        format!(
                            "your commander {who} has an enters ability (\"{enters}\"); this card makes enters abilities trigger an additional time (\"{}\"), so your commander's happens twice",
                            sentence(&plain, start(&double))
                        ),
                    );
                }
            }
        }
        if commander.real {
            for (pattern, clones) in [(&CLONE, true), (&TOKEN_COPY, false)] {
                for copy in matches(pattern, &plain, Some(2)) {
                    if !fits(group(&copy, 1), group(&copy, 2), commander)
                        || text::found(&THEIRS, group(&copy, 0))
                    {
                        continue;
                    }
                    let line = sentence(&plain, start(&copy));
                    if text::found(&NOT_LEGENDARY, &plain) {
                        add(
                            Kind::Copy,
                            format!(
                                "this card can copy your commander {who} and the legend rule does not make you give one up (\"{line}\"), so you keep both and have every ability of {who} twice"
                            ),
                        );
                    } else if let (Some(enters), true) = (&commander.enters, clones) {
                        add(
                            Kind::Copy,
                            format!(
                                "your commander {who} has an enters ability (\"{enters}\"); this card can enter as a copy of it (\"{line}\"), so that ability happens again, after which the legend rule lets you keep only one of the two"
                            ),
                        );
                    }
                }
            }
            for copy in matches(&ABILITY_COPY, &plain, None) {
                let which = group(&copy, 1).to_lowercase();
                let mine = [
                    ("activated", &commander.activated),
                    ("triggered", &commander.trigger),
                ]
                .into_iter()
                .find_map(|(kind, line)| line.as_ref().filter(|_| which.contains(kind)));
                if let Some(mine) = mine {
                    add(
                        Kind::Ability,
                        format!(
                            "your commander {who} has an ability this card can copy (\"{mine}\"); this card copies an ability (\"{}\"), so you get your commander's ability twice",
                            sentence(&plain, start(&copy))
                        ),
                    );
                }
            }
            if let Some(activated) = &commander.activated
                && let Some(copy) = matches(&ACTIVATE_COPY, &plain, None).first()
            {
                add(
                    Kind::Ability,
                    format!(
                        "your commander {who} has an activated ability (\"{activated}\"); this card copies abilities you activate (\"{}\"), so you get your commander's ability twice",
                        sentence(&plain, start(copy))
                    ),
                );
            }
        }
        facts.append(&mut found);
    }
    facts
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::domain::tune::brief::BriefCommander;
    use crate::domain::tune::brief::tests::fixture_brief;

    /// One card in one of the prototype's decks, with the facts the prototype gave it.
    #[derive(Deserialize)]
    struct Case {
        deck: String,
        commanders: Vec<CaseCard>,
        card: CaseCard,
        facts: Vec<String>,
    }

    #[derive(Deserialize)]
    struct CaseCard {
        name: String,
        r#type: String,
        text: String,
    }

    fn facts_for(commanders: &[CaseCard], card: &CaseCard) -> Vec<String> {
        let mut brief = fixture_brief("isshin");
        brief.commanders = commanders
            .iter()
            .map(|card| BriefCommander {
                name: card.name.clone(),
                cost: String::new(),
                mana_value: 0.0,
                type_line: card.r#type.clone(),
                text: card.text.clone(),
                roles: Vec::new(),
            })
            .collect();
        ability_facts(&card.name, &card.text, &commander_abilities(&brief))
            .into_iter()
            .map(|(_, line)| line)
            .collect()
    }

    #[test]
    fn every_pattern_compiles() {
        for pattern in [
            &ACTIVATED,
            &ADDS_MANA,
            &ENTERS,
            &LEAVES,
            &TRIGGER,
            &OWN_TURN_ONLY,
            &OTHER_TURNS,
            &THEIRS,
            &NOT_LEGENDARY,
            &DOUBLED_KINDS,
            &UNTAP,
            &BLINK,
            &BOUNCE,
            &DOUBLE,
            &CLONE,
            &TOKEN_COPY,
            &ABILITY_COPY,
            &ACTIVATE_COPY,
        ] {
            assert!(pattern.is_some());
        }
    }

    #[test]
    fn every_fire_in_the_prototypes_decks_reads_the_same_here() {
        let cases: Vec<Case> = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/tune/ability_cases.json"
        ))
        .unwrap();
        assert!(cases.len() > 40, "{}", cases.len());
        for case in &cases {
            assert_eq!(
                facts_for(&case.commanders, &case.card),
                case.facts,
                "{} in {}",
                case.card.name,
                case.deck
            );
        }
        let fired = |kind: &str| {
            cases
                .iter()
                .flat_map(|case| &case.facts)
                .filter(|fact| fact.contains(kind))
                .count()
        };
        assert!(fired("this card untaps it") >= 3);
        assert!(fired("happen again") + fired("happens again") >= 2);
        assert!(fired("trigger an additional time") >= 1);
        assert!(fired("legend rule") >= 12);
        assert!(fired("commander's ability twice") >= 5);
        assert!(
            cases.iter().any(|case| case.facts.is_empty()),
            "a graveyard return alone is no fact"
        );
    }

    #[test]
    fn a_card_names_itself_by_its_short_names() {
        assert_eq!(
            short_names("Kaust, Eyes of the Glade"),
            [
                "Kaust, Eyes of the Glade",
                "Kaust, Eyes of",
                "Kaust, Eyes",
                "Kaust,",
                "Kaust"
            ]
        );
        assert_eq!(
            own_text(
                "Themberchaud",
                "When Themberchaud enters, he roars. (Loudly.)\n//\nBack: text"
            ),
            "When ~ enters, he roars. "
        );
        assert_eq!(
            own_text("Osgir, the Reconstructor", "Osgir-like things"),
            "Osgir-like things"
        );
    }

    #[test]
    fn a_quote_is_one_line_without_its_own_quotes_and_is_cut_at_a_word() {
        let plain = "Flying\n~: Create a token with \"haste\".\nTrample";
        assert_eq!(
            sentence(plain, plain.find("Create").unwrap()),
            "Create a token with 'haste'."
        );
        let long = format!("Untap {}", "all the things ".repeat(20));
        let quote = sentence(&long, 0);
        assert!(quote.ends_with("..."), "{quote}");
        assert!(quote.chars().count() <= LONGEST_QUOTE, "{quote}");
    }

    #[test]
    fn a_non_word_and_attacking_rule_a_commander_out() {
        let mut brief = fixture_brief("isshin");
        brief.commanders[0].type_line = "Legendary Artifact Creature — Golem".to_owned();
        let commander = &commander_abilities(&brief)[0];
        assert_eq!(
            commander.kinds,
            ["permanent", "creature", "artifact", "legendary"]
        );
        assert!(fits("", "creature", commander));
        assert!(fits("another ", "Artifact", commander));
        assert!(!fits("nonartifact ", "creature", commander));
        assert!(!fits("nonlegendary ", "creature", commander));
        assert!(!fits("attacking ", "creature", commander));
        assert!(!fits("", "vehicle", commander));
    }

    #[test]
    fn an_untap_on_other_players_turns_is_no_use_to_an_ability_for_your_own_turn() {
        let muse = CaseCard {
            name: "Seedborn Muse".to_owned(),
            r#type: "Creature — Spirit".to_owned(),
            text: "Untap all permanents you control during each other player's untap step."
                .to_owned(),
        };
        let commander = |text: &str| {
            vec![CaseCard {
                name: "Kaust, Eyes of the Glade".to_owned(),
                r#type: "Legendary Creature — Dryad Detective".to_owned(),
                text: text.to_owned(),
            }]
        };
        let attacking =
            commander("{T}: Turn target face-down attacking creature you control face up.");
        assert_eq!(facts_for(&attacking, &muse), Vec::<String>::new());
        let any_time = commander("{T}: Draw a card.");
        assert_eq!(
            facts_for(&any_time, &muse),
            [
                "commander ability fact: your commander Kaust, Eyes of the Glade taps for its ability (\"{T}: Draw a card.\"); this card untaps it (\"Untap all permanents you control during each other player's untap step.\"), so that ability can be used again, on each other player's turn as well as your own"
            ]
        );
        let theirs = CaseCard {
            name: "Icy".to_owned(),
            r#type: "Instant".to_owned(),
            text: "Untap target creature an opponent controls and gain control of it.".to_owned(),
        };
        assert_eq!(facts_for(&any_time, &theirs), Vec::<String>::new());
    }

    #[test]
    fn a_card_that_becomes_a_copy_as_it_enters_repeats_an_enters_ability() {
        let mirror = CaseCard {
            name: "Cursed Mirror".to_owned(),
            r#type: "Artifact".to_owned(),
            text: "{T}: Add {R}.\nAs this artifact enters, you may have it become a copy of any creature on the battlefield until end of turn, except it has haste.".to_owned(),
        };
        let commander = vec![CaseCard {
            name: "Themberchaud".to_owned(),
            r#type: "Legendary Creature — Dragon".to_owned(),
            text: "Trample\nWhen Themberchaud enters, he deals X damage to each other creature without flying.".to_owned(),
        }];
        let facts = facts_for(&commander, &mirror);
        assert_eq!(facts.len(), 1, "{facts:?}");
        assert!(
            facts[0].ends_with("after which the legend rule lets you keep only one of the two"),
            "{}",
            facts[0]
        );
        let card = CaseCard {
            name: "Raise".to_owned(),
            r#type: "Sorcery".to_owned(),
            text: "Create a token that's a copy of target creature card in your graveyard."
                .to_owned(),
        };
        assert_eq!(
            facts_for(&commander, &card),
            Vec::<String>::new(),
            "a card in a graveyard is not the commander"
        );
    }
}
