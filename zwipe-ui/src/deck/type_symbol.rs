//! Magic's own symbol for each card type a deck's Types line counts, as mana-font draws it, with
//! the word its hint names it by.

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
}
