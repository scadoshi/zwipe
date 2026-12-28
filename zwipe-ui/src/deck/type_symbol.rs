//! Magic's own symbol for each card type a deck's Types line counts, as mana-font draws it, with
//! the word its hint names it by. The same symbol leads the type's word where the word is a label.

use zwipe_core::domain::deck::deck_metrics::DeckMetrics;

/// A card type's symbol, in the order a deck counts its types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeSymbol {
    /// A land's mountains.
    Land,
    /// A creature's claw marks.
    Creature,
    /// A planeswalker's spark.
    Planeswalker,
    /// An artifact's chalice.
    Artifact,
    /// An enchantment's sunburst.
    Enchantment,
    /// An instant's bolt.
    Instant,
    /// A sorcery's flame.
    Sorcery,
    /// A card of any other type, such as a battle: the symbol for several types.
    Other,
}

impl TypeSymbol {
    /// Every type, in the order a deck counts them.
    pub const ALL: [Self; 8] = [
        Self::Land,
        Self::Creature,
        Self::Planeswalker,
        Self::Artifact,
        Self::Enchantment,
        Self::Instant,
        Self::Sorcery,
        Self::Other,
    ];

    /// The type's name, singular.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Land => "Land",
            Self::Creature => "Creature",
            Self::Planeswalker => "Planeswalker",
            Self::Artifact => "Artifact",
            Self::Enchantment => "Enchantment",
            Self::Instant => "Instant",
            Self::Sorcery => "Sorcery",
            Self::Other => "Other",
        }
    }

    /// The mana-font classes that draw the symbol.
    #[must_use]
    pub fn class(self) -> &'static str {
        match self {
            Self::Land => "ms ms-land",
            Self::Creature => "ms ms-creature",
            Self::Planeswalker => "ms ms-planeswalker",
            Self::Artifact => "ms ms-artifact",
            Self::Enchantment => "ms ms-enchantment",
            Self::Instant => "ms ms-instant",
            Self::Sorcery => "ms ms-sorcery",
            Self::Other => "ms ms-multiple",
        }
    }

    /// The symbol of the type `word` names, singular (`Creature`) or as a deck's group is headed
    /// (`Creatures`).
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        let word = word.to_ascii_lowercase();
        let singular = DeckMetrics::type_label(&word);
        Self::ALL
            .into_iter()
            .find(|symbol| symbol.name().eq_ignore_ascii_case(singular))
    }

    /// The symbol before the heading of the deck group `key`: a type's while the deck is grouped
    /// `by_type`, and none for any other group, such as the commander's or the tokens'.
    #[must_use]
    pub fn of_group(key: &str, by_type: bool) -> Option<Self> {
        if by_type { Self::named(key) } else { None }
    }

    /// The symbol of each basic type in a card's `type_line`, in the line's order and each once.
    /// Supertypes, subtypes and a type with no symbol of its own have none.
    #[must_use]
    pub fn in_type_line(type_line: &str) -> Vec<Self> {
        let mut symbols = Vec::new();
        for face in type_line.split("//") {
            let types = face.split_once('\u{2014}').map_or(face, |(types, _)| types);
            for symbol in types.split_whitespace().filter_map(Self::named) {
                if symbol != Self::Other && !symbols.contains(&symbol) {
                    symbols.push(symbol);
                }
            }
        }
        symbols
    }

    /// Every type with the cards of it in `metrics`, none included.
    #[must_use]
    pub fn counts(metrics: &DeckMetrics) -> Vec<(Self, usize)> {
        Self::ALL
            .into_iter()
            .map(|symbol| {
                let count = metrics
                    .type_counts
                    .iter()
                    .find(|(label, _)| DeckMetrics::type_label(label) == symbol.name())
                    .map_or(0, |(_, count)| *count);
                (symbol, count)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_a_deck_counts_has_its_symbol() {
        let metrics = DeckMetrics {
            type_counts: [
                "lands",
                "creatures",
                "planeswalkers",
                "artifacts",
                "enchantments",
                "instants",
                "sorceries",
                "other",
            ]
            .into_iter()
            .zip(1..)
            .collect(),
            ..DeckMetrics::from_entries(&[])
        };
        let want: Vec<(TypeSymbol, usize)> = TypeSymbol::ALL.into_iter().zip(1..).collect();
        assert_eq!(TypeSymbol::counts(&metrics), want);
    }

    #[test]
    fn a_group_has_its_type_s_symbol_only_while_grouped_by_type() {
        for symbol in TypeSymbol::ALL {
            assert_eq!(TypeSymbol::named(symbol.name()), Some(symbol));
        }
        let headed = [
            ("Lands", TypeSymbol::Land),
            ("Creatures", TypeSymbol::Creature),
            ("Planeswalkers", TypeSymbol::Planeswalker),
            ("Artifacts", TypeSymbol::Artifact),
            ("Enchantments", TypeSymbol::Enchantment),
            ("Instants", TypeSymbol::Instant),
            ("Sorceries", TypeSymbol::Sorcery),
            ("Other", TypeSymbol::Other),
        ];
        for (key, symbol) in headed {
            assert_eq!(TypeSymbol::of_group(key, true), Some(symbol), "{key}");
            assert_eq!(TypeSymbol::of_group(key, false), None, "{key}");
        }
        for key in ["Commander", "Tokens", "Maybeboard", "Ramp", "3", "WU", ""] {
            assert_eq!(TypeSymbol::of_group(key, true), None, "{key}");
        }
    }

    #[test]
    fn a_type_line_has_a_symbol_for_each_basic_type_in_it() {
        use TypeSymbol::{Artifact, Creature, Enchantment, Instant, Land, Sorcery};
        for (line, want) in [
            (
                "Legendary Artifact Creature \u{2014} Golem",
                vec![Artifact, Creature],
            ),
            ("Instant", vec![Instant]),
            ("Basic Land \u{2014} Island", vec![Land]),
            ("Battle \u{2014} Siege", vec![]),
            ("Kindred Enchantment \u{2014} Goblin", vec![Enchantment]),
            ("Instant // Sorcery", vec![Instant, Sorcery]),
            (
                "Creature \u{2014} Elf // Creature \u{2014} Elf",
                vec![Creature],
            ),
            ("", vec![]),
        ] {
            assert_eq!(TypeSymbol::in_type_line(line), want, "{line}");
        }
    }
}
