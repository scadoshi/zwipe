//! Near-identical cards: nonland cards that are the same card but for their colors, decided as
//! one group with a fixed order, so a run names the same one every time and never two.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use crate::domain::tune::brief::{Brief, BriefCard};
use crate::domain::tune::text::{self, Pattern};

/// The colors in their usual order, each with its word.
const COLORS: [(char, &str); 5] = [
    ('W', "white"),
    ('U', "blue"),
    ('B', "black"),
    ('R', "red"),
    ('G', "green"),
];

/// A colored mana symbol of one color.
static COLOR_SYMBOL: Pattern = LazyLock::new(|| text::compile(r"\{([WUBRG])\}"));
/// A color word or a basic land type.
static COLOR_WORD: Pattern = LazyLock::new(|| {
    text::compile(
        r"(?i)\b(white|blue|black|red|green|plains|islands?|swamps?|mountains?|forests?)\b",
    )
});
/// A run of whitespace.
static SPACES: Pattern = LazyLock::new(|| text::compile(r"\s+"));

/// A group of near-identical cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// What the group's cards are called together, in the plural.
    pub label: String,
    /// The group's cards in the order to cut them.
    pub order: Vec<String>,
    /// The ground for that order, in words.
    pub why: String,
}

impl Group {
    /// The only member a run may cut.
    #[must_use]
    pub fn first(&self) -> &str {
        self.order.first().map_or("", String::as_str)
    }

    /// The group note for the member named `name`, or `None` for any other card.
    #[must_use]
    pub fn note(&self, name: &str) -> Option<String> {
        let (first, rest) = self.order.split_first()?;
        self.order.iter().any(|member| member == name).then(|| {
            format!(
                "group note: one of {} near-identical {} in this deck ({}). The app's order for cutting them: {first} first, then {}. The ground for that order: {}. Cut at most one, and only {first}",
                self.order.len(),
                self.label,
                self.order.join(", "),
                rest.join(", then "),
                self.why
            )
        })
    }
}

/// Every colored mana symbol in `text`, as letters, hybrid and Phyrexian ones included.
fn letters(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars()
        .filter(|letter| COLORS.iter().any(|(color, _)| color == letter))
}

/// The colors of the plain colored symbols in `text`.
fn symbols(text: &str) -> BTreeSet<char> {
    COLOR_SYMBOL.as_ref().map_or_default(|symbol| {
        symbol
            .captures_iter(text)
            .filter_map(|found| found.get(1)?.as_str().chars().next())
            .collect()
    })
}

/// What a card is once its colors are taken out: its type line, its cost and its text with
/// every color symbol, color word and basic land type made the same.
fn shape(card: &BriefCard) -> (String, String, String) {
    let blank = |text: &str| {
        COLOR_SYMBOL.as_ref().map_or_else(
            || text.to_owned(),
            |symbol| symbol.replace_all(text, "{c}").into_owned(),
        )
    };
    let rules = text::without_reminders(&card.text).replace(&card.name, "~");
    let rules = blank(&rules);
    let rules = COLOR_WORD.as_ref().map_or_else(
        || rules.clone(),
        |word| word.replace_all(&rules, "color").into_owned(),
    );
    let rules = SPACES.as_ref().map_or_else(
        || rules.clone(),
        |spaces| spaces.replace_all(&rules, " ").into_owned(),
    );
    (
        card.type_line.clone(),
        blank(&card.cost),
        rules.trim().to_lowercase(),
    )
}

/// What two cards of one group share: three texts that must all match.
type Shape = (String, String, String);

/// The deck's groups of near-identical nonland cards, by their first member's name. Within a
/// group the card whose colors the deck's costs ask for least comes first, and among equals the
/// first by name.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the three kinds of group in turn, each with the wording of its own note"
)]
pub fn groups(brief: &Brief) -> Vec<Group> {
    let costs = brief
        .cards
        .iter()
        .map(|card| (card.cost.as_str(), card.quantity))
        .chain(brief.commanders.iter().map(|card| (card.cost.as_str(), 1)));
    let mut demand = [0_u32; 5];
    for (cost, quantity) in costs {
        for letter in letters(cost) {
            if let Some(count) = COLORS
                .iter()
                .position(|(color, _)| *color == letter)
                .and_then(|at| demand.get_mut(at))
            {
                *count = count.saturating_add(quantity);
            }
        }
    }
    let asked = |color: char| {
        COLORS
            .iter()
            .position(|(known, _)| *known == color)
            .and_then(|at| demand.get(at))
            .copied()
            .unwrap_or(0)
    };
    let made = |card: &BriefCard| symbols(&format!("{}{}", card.text, card.cost));
    let need = |card: &BriefCard| {
        made(card)
            .into_iter()
            .map(asked)
            .fold(0, u32::saturating_add)
    };
    let say = |colors: &BTreeSet<char>| {
        COLORS
            .iter()
            .filter(|(color, _)| colors.contains(color))
            .map(|(color, word)| format!("{word} ({})", asked(*color)))
            .collect::<Vec<String>>()
            .join(" and ")
    };

    let mut shapes: Vec<(Shape, Vec<&BriefCard>)> = Vec::new();
    for card in brief
        .cards
        .iter()
        .filter(|card| !text::is_land(&card.type_line))
    {
        let shape = shape(card);
        match shapes.iter_mut().find(|(known, _)| *known == shape) {
            Some((_, members)) => members.push(card),
            None => shapes.push((shape, vec![card])),
        }
    }
    let mut groups: Vec<Group> = Vec::new();
    for (_, members) in shapes {
        let Some(first_listed) = members.first() else {
            continue;
        };
        if members.len() < 2 {
            continue;
        }
        let mut order = members.clone();
        order.sort_by(|a, b| need(a).cmp(&need(b)).then_with(|| a.name.cmp(&b.name)));
        let Some((first, rest)) = order.split_first() else {
            continue;
        };
        let common = first_listed.name.split_whitespace().find(|word| {
            members
                .iter()
                .all(|member| member.name.split_whitespace().any(|other| other == *word))
                && !matches!(word.to_lowercase().as_str(), "of" | "the")
        });
        let shared = members
            .iter()
            .map(|member| made(member))
            .reduce(|shared, colors| shared.intersection(&colors).copied().collect())
            .unwrap_or_default();
        let mine: BTreeSet<char> = made(first).difference(&shared).copied().collect();
        let theirs: BTreeSet<char> = rest
            .iter()
            .flat_map(|member| made(member))
            .filter(|color| !made(first).contains(color))
            .collect();
        let most_of_mine = mine.iter().copied().map(asked).max();
        let least_of_theirs = theirs.iter().copied().map(asked).min();
        let covers_less =
            matches!((most_of_mine, least_of_theirs), (Some(mine), Some(theirs)) if mine <= theirs);
        let name = first.name.as_str();
        let why = if members.iter().all(|member| need(member) == need(first)) {
            format!(
                "these differ in name only for this deck, so which one goes makes no difference; {name} is named so the answer is the same every time. Give no color reason"
            )
        } else if covers_less && !shared.is_empty() {
            format!(
                "counting the mana symbols in this deck's costs, {name} makes {} where the others make {}, so it covers the color the deck asks for less; the rest of what they make is the same",
                say(&mine),
                say(&theirs)
            )
        } else if covers_less {
            format!(
                "counting the mana symbols in this deck's costs, {name} is the one that does not make {}, the most asked for of these colors; it makes {}",
                say(&theirs),
                say(&mine)
            )
        } else {
            let others: Vec<String> = rest
                .iter()
                .map(|member| format!("{} {}", member.name, need(member)))
                .collect();
            format!(
                "the colors {name} makes cover {} of the mana symbols in this deck's costs, fewer than the others ({})",
                need(first),
                others.join(", ")
            )
        };
        groups.push(Group {
            label: common.map_or_else(
                || "near-identical cards".to_owned(),
                |word| format!("{}s", word.to_lowercase()),
            ),
            order: order.iter().map(|member| member.name.clone()).collect(),
            why,
        });
    }
    groups.sort_by(|a, b| a.first().cmp(b.first()));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tune::brief::tests::{fixture_brief, test_card};

    fn signet(name: &str, first: char, second: char) -> BriefCard {
        test_card(
            name,
            "{2}",
            "Artifact",
            &format!("{{1}}, {{T}}: Add {{{first}}}{{{second}}}."),
            &["ramp"],
        )
    }

    #[test]
    fn every_pattern_compiles() {
        assert!(COLOR_SYMBOL.is_some() && COLOR_WORD.is_some() && SPACES.is_some());
    }

    #[test]
    fn the_signet_whose_colors_the_deck_asks_for_least_goes_first() {
        let mut brief = fixture_brief("isshin");
        brief
            .cards
            .retain(|card| !card.name.ends_with("Signet") && !card.name.ends_with("Talisman"));
        assert!(
            groups(&brief)
                .iter()
                .all(|group| !group.label.contains("signet"))
        );
        brief.cards.push(signet("Orzhov Signet", 'W', 'B'));
        brief.cards.push(signet("Boros Signet", 'R', 'W'));
        brief.cards.push(signet("Rakdos Signet", 'B', 'R'));
        let found = groups(&brief);
        let group = found.iter().find(|group| group.label == "signets").unwrap();
        assert_eq!(group.order.len(), 3);
        let note = group.note("Boros Signet").unwrap();
        assert!(
            note.starts_with("group note: one of 3 near-identical signets in this deck ("),
            "{note}"
        );
        assert!(
            note.ends_with(&format!("Cut at most one, and only {}", group.first())),
            "{note}"
        );
        assert_eq!(group.note("Sol Ring"), None);
    }

    #[test]
    fn cards_that_differ_in_name_only_are_ordered_by_name() {
        let mut brief = fixture_brief("isshin");
        let bear = |name: &str| test_card(name, "{1}{G}", "Creature — Bear", "", &[]);
        brief.cards.push(bear("Grizzly Bears"));
        brief.cards.push(bear("Balduvian Bears"));
        let found = groups(&brief);
        let group = found.iter().find(|group| group.label == "bearss").unwrap();
        assert_eq!(group.order, ["Balduvian Bears", "Grizzly Bears"]);
        assert!(
            group
                .why
                .starts_with("these differ in name only for this deck"),
            "{}",
            group.why
        );
    }
}
