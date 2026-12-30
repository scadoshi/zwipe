//! The in-memory card predicate.
//!
//! Mirrors the SQL adapter's filtering logic exactly, so the same criteria
//! applied against a local collection agree with a server-side search.

use crate::domain::card::Card;
use crate::domain::card::scryfall_data::legalities::LegalityKind;
use crate::domain::card::search_card::card_filter::criteria::CardCriteria;
use crate::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use crate::domain::card::search_card::{card_filter, commander_eligibility};
use crate::domain::deck::Format;

/// Layouts representing cards playable in Magic formats.
///
/// Unknown layouts **default to hidden** (safe behavior); new Scryfall layouts
/// won't appear in results until explicitly whitelisted here. A layout belongs
/// in this list or in [`HIDDEN_LAYOUTS`].
pub const PLAYABLE_LAYOUTS: &[&str] = &[
    "normal",
    "split",
    "flip",
    "transform",
    "modal_dfc",
    "meld",
    "reversible_card",
    "leveler",
    "saga",
    "adventure",
    "mutate",
    "prototype",
    "battle",
    "class",
    "case",
    "prepare",
];

/// Layouts that are not cards a deck can hold, kept out of results on purpose.
///
/// With [`PLAYABLE_LAYOUTS`] this is every layout Scryfall serves. `zcripts/metrics/zervice.sql`
/// holds the same two lists and names any layout in the card table that is in neither, so a new one
/// shows up there until it is sorted here.
pub const HIDDEN_LAYOUTS: &[&str] = &[
    "art_series",
    "augment",
    "double_faced_token",
    "emblem",
    "front_card",
    "host",
    "planar",
    "scheme",
    "token",
    "vanguard",
];

impl CardCriteria {
    /// True if `card` satisfies every criterion set on `self`.
    ///
    /// Unset criteria (`None`) never exclude a card, so an empty criteria set
    /// matches everything. Parity note: `is_partner` / `is_background` /
    /// `is_signature_spell` are **not** evaluated here; they are command-zone
    /// pool constraints only the server-side search applies.
    #[expect(
        clippy::too_many_lines,
        reason = "one short check per criterion, in field order"
    )]
    #[must_use]
    pub fn matches(&self, card: &Card) -> bool {
        let sd = &card.scryfall_data;
        let cp = &card.card_profile;

        // == text ==
        // A name compares with each run of spaces as one, on both sides.
        let name_holds = |q: &str| {
            card_filter::collapse_spaces(&card_filter::strip_punctuation(&sd.name))
                .to_lowercase()
                .contains(&card_filter::collapse_spaces(q).to_lowercase())
        };
        if let Some(q) = self.name_contains()
            && !name_holds(q)
        {
            return false;
        }

        if let Some(q) = self.name_not_contains()
            && name_holds(q)
        {
            return false;
        }

        if let Some(q) = self.oracle_text_contains() {
            match &sd.oracle_text {
                Some(text)
                    if card_filter::strip_punctuation(text)
                        .to_lowercase()
                        .contains(&q.to_lowercase()) => {}
                _ => return false,
            }
        }

        if let Some(q) = self.oracle_text_not_contains()
            && sd.oracle_text.as_ref().is_some_and(|text| {
                card_filter::strip_punctuation(text)
                    .to_lowercase()
                    .contains(&q.to_lowercase())
            })
        {
            return false;
        }

        if let Some(values) = self.oracle_text_contains_any() {
            let matches = match &sd.oracle_text {
                Some(text) => {
                    let stripped = card_filter::strip_punctuation(text).to_lowercase();
                    values.iter().any(|v| stripped.contains(&v.to_lowercase()))
                }
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.oracle_text_contains_all() {
            let matches = match &sd.oracle_text {
                Some(text) => {
                    let stripped = card_filter::strip_punctuation(text).to_lowercase();
                    values.iter().all(|v| stripped.contains(&v.to_lowercase()))
                }
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.oracle_text_excludes_any() {
            let excluded = match &sd.oracle_text {
                Some(text) => {
                    let stripped = card_filter::strip_punctuation(text).to_lowercase();
                    values.iter().any(|v| stripped.contains(&v.to_lowercase()))
                }
                None => false,
            };
            if excluded {
                return false;
            }
        }

        // == keywords ==
        if let Some(values) = self.keywords_contains_any() {
            let matches = match &sd.keywords {
                Some(kw) => values
                    .iter()
                    .any(|v| kw.iter().any(|k| k.eq_ignore_ascii_case(v))),
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.keywords_contains_all() {
            let matches = match &sd.keywords {
                Some(kw) => values
                    .iter()
                    .all(|v| kw.iter().any(|k| k.eq_ignore_ascii_case(v))),
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.keywords_excludes() {
            let excluded = match &sd.keywords {
                Some(kw) => values
                    .iter()
                    .any(|v| kw.iter().any(|k| k.eq_ignore_ascii_case(v))),
                None => false,
            };
            if excluded {
                return false;
            }
        }

        // == card roles ==
        if let Some(values) = self.card_roles_contains_any() {
            let matches = card
                .card_profile
                .card_roles
                .iter()
                .any(|role| values.iter().any(|v| role.eq_ignore_ascii_case(v)));
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.card_roles_contains_all() {
            let matches = values.iter().all(|v| {
                card.card_profile
                    .card_roles
                    .iter()
                    .any(|role| role.eq_ignore_ascii_case(v))
            });
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.card_roles_excludes() {
            let excluded = card
                .card_profile
                .card_roles
                .iter()
                .any(|role| values.iter().any(|v| role.eq_ignore_ascii_case(v)));
            if excluded {
                return false;
            }
        }

        // == oracle tags ==
        if let Some(values) = self.oracle_tags_contains_any() {
            let matches = card
                .card_profile
                .oracle_tags
                .iter()
                .any(|tag| values.iter().any(|v| tag.eq_ignore_ascii_case(v)));
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.oracle_tags_contains_all() {
            let matches = values.iter().all(|v| {
                card.card_profile
                    .oracle_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case(v))
            });
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.oracle_tags_excludes() {
            let excluded = card
                .card_profile
                .oracle_tags
                .iter()
                .any(|tag| values.iter().any(|v| tag.eq_ignore_ascii_case(v)));
            if excluded {
                return false;
            }
        }

        // == produced mana ==
        if let Some(values) = self.produced_mana_contains_any() {
            let matches = match &sd.produced_mana {
                Some(pm) => values
                    .iter()
                    .any(|v| pm.iter().any(|p| p.eq_ignore_ascii_case(v))),
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.produced_mana_contains_all() {
            let matches = match &sd.produced_mana {
                Some(pm) => values
                    .iter()
                    .all(|v| pm.iter().any(|p| p.eq_ignore_ascii_case(v))),
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.produced_mana_excludes() {
            let excluded = match &sd.produced_mana {
                Some(pm) => values
                    .iter()
                    .any(|v| pm.iter().any(|p| p.eq_ignore_ascii_case(v))),
                None => false,
            };
            if excluded {
                return false;
            }
        }

        if let Some(q) = self.flavor_text_contains() {
            match &sd.flavor_text {
                Some(text)
                    if card_filter::strip_punctuation(text)
                        .to_lowercase()
                        .contains(&q.to_lowercase()) => {}
                _ => return false,
            }
        }

        if let Some(q) = self.flavor_text_not_contains()
            && sd.flavor_text.as_ref().is_some_and(|text| {
                card_filter::strip_punctuation(text)
                    .to_lowercase()
                    .contains(&q.to_lowercase())
            })
        {
            return false;
        }

        if let Some(want_flavor) = self.has_flavor_text() {
            let has = sd.flavor_text.as_ref().is_some_and(|t| !t.is_empty());
            if has != want_flavor {
                return false;
            }
        }

        // == types ==
        if let Some(q) = self.type_line_contains() {
            match &sd.type_line {
                Some(tl)
                    if card_filter::strip_punctuation(tl)
                        .to_lowercase()
                        .contains(&q.to_lowercase()) => {}
                _ => return false,
            }
        }

        if let Some(q) = self.type_line_not_contains()
            && sd.type_line.as_ref().is_some_and(|tl| {
                card_filter::strip_punctuation(tl)
                    .to_lowercase()
                    .contains(&q.to_lowercase())
            })
        {
            return false;
        }

        if let Some(values) = self.type_line_contains_any() {
            let matches = match &sd.type_line {
                Some(tl) => {
                    let stripped = card_filter::strip_punctuation(tl).to_lowercase();
                    values.iter().any(|v| stripped.contains(&v.to_lowercase()))
                }
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(card_types) = self.card_type_contains_any() {
            let matches = match &sd.type_line {
                Some(tl) => {
                    let stripped = card_filter::strip_punctuation(tl).to_lowercase();
                    card_types
                        .iter()
                        .any(|ct| stripped.contains(&ct.to_string().to_lowercase()))
                }
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.type_line_contains_all() {
            let matches = match &sd.type_line {
                Some(tl) => {
                    let stripped = card_filter::strip_punctuation(tl).to_lowercase();
                    values.iter().all(|v| stripped.contains(&v.to_lowercase()))
                }
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(card_types) = self.card_type_contains_all() {
            let matches = match &sd.type_line {
                Some(tl) => card_types
                    .iter()
                    .all(|ct| tl.to_lowercase().contains(&ct.to_string().to_lowercase())),
                None => false,
            };
            if !matches {
                return false;
            }
        }

        if let Some(values) = self.type_line_excludes_any() {
            let excluded = match &sd.type_line {
                Some(tl) => {
                    let stripped = card_filter::strip_punctuation(tl).to_lowercase();
                    values.iter().any(|v| stripped.contains(&v.to_lowercase()))
                }
                None => false,
            };
            if excluded {
                return false;
            }
        }

        if let Some(card_types) = self.card_type_excludes_any() {
            let excluded = match &sd.type_line {
                Some(tl) => {
                    let stripped = card_filter::strip_punctuation(tl).to_lowercase();
                    card_types
                        .iter()
                        .any(|ct| stripped.contains(&ct.to_string().to_lowercase()))
                }
                None => false,
            };
            if excluded {
                return false;
            }
        }

        // == legality (any-of-formats) ==
        if let Some(formats) = self.legalities_contains_any() {
            let is_legal_in_any = formats.iter().any(|format_key| {
                format_key
                    .parse::<Format>()
                    .ok()
                    .and_then(|fmt| sd.legalities.get(&fmt).cloned())
                    .is_some_and(|k| matches!(k, LegalityKind::Legal | LegalityKind::Restricted))
            });
            if !is_legal_in_any {
                return false;
            }
        }

        // == legality (every format) ==
        if let Some(formats) = self.legalities_contains_all() {
            let is_legal_in_all = formats.iter().all(|format_key| {
                format_key
                    .parse::<Format>()
                    .ok()
                    .and_then(|fmt| sd.legalities.get(&fmt).cloned())
                    .is_some_and(|k| matches!(k, LegalityKind::Legal | LegalityKind::Restricted))
            });
            if !is_legal_in_all {
                return false;
            }
        }

        // == commander eligibility ==
        if let Some(format) = self.is_commander_in_format()
            && !commander_eligibility::is_valid_commander(card, format)
        {
            return false;
        }

        // == mana ==
        if let Some(val) = self.cmc_equals()
            && sd.cmc != Some(val)
        {
            return false;
        }

        if let Some((min, max)) = self.cmc_range() {
            let lo = min.min(max);
            let hi = min.max(max);
            match sd.cmc {
                Some(cmc) if cmc >= lo && cmc <= hi => {}
                _ => return false,
            }
        }

        // == price ==
        if self.price_min().is_some() || self.price_max().is_some() {
            let price = match self.price_currency().unwrap_or_default() {
                PriceCurrency::Usd => sd.prices.usd.as_deref(),
                PriceCurrency::Eur => sd.prices.eur.as_deref(),
                PriceCurrency::Tix => sd.prices.tix.as_deref(),
            }
            .and_then(|p| p.parse::<f64>().ok());
            match price {
                // A missing/unparseable price can't be confirmed in budget.
                None => return false,
                Some(p) => {
                    if self.price_min().is_some_and(|min| p < min) {
                        return false;
                    }
                    if self.price_max().is_some_and(|max| p > max) {
                        return false;
                    }
                }
            }
        }

        if let Some(filter_colors) = self.color_identity_equals() {
            let card_ci = &sd.color_identity;
            let set_eq = filter_colors.len() == card_ci.len()
                && filter_colors.iter().all(|c| card_ci.contains(c));
            if !set_eq {
                return false;
            }
        }

        if let Some(filter_colors) = self.color_identity_within()
            && !sd.color_identity.iter().all(|c| filter_colors.contains(c))
        {
            return false;
        }

        // == combat ==
        if let Some(val) = self.power_equals() {
            let parsed = sd.power.as_deref().and_then(|p| p.parse::<i32>().ok());
            if parsed != Some(val) {
                return false;
            }
        }

        if let Some((min, max)) = self.power_range() {
            let lo = min.min(max);
            let hi = min.max(max);
            match sd.power.as_deref().and_then(|p| p.parse::<i32>().ok()) {
                Some(p) if p >= lo && p <= hi => {}
                _ => return false,
            }
        }

        if let Some(val) = self.toughness_equals() {
            let parsed = sd.toughness.as_deref().and_then(|t| t.parse::<i32>().ok());
            if parsed != Some(val) {
                return false;
            }
        }

        if let Some((min, max)) = self.toughness_range() {
            let lo = min.min(max);
            let hi = min.max(max);
            match sd.toughness.as_deref().and_then(|t| t.parse::<i32>().ok()) {
                Some(t) if t >= lo && t <= hi => {}
                _ => return false,
            }
        }

        // == metadata ==
        if let Some(rarities) = self.rarity_equals_any()
            && !rarities.contains(&sd.rarity)
        {
            return false;
        }

        if let Some(rarities) = self.rarity_excludes_any()
            && rarities.contains(&sd.rarity)
        {
            return false;
        }

        // Known divergence from the server: zerver matches set
        // filters against printing_set_names, the card's full printing
        // history; here only the wire card's own printing is visible, so the
        // check stays pick-based. Acceptable for the small in-memory
        // maybeboard pool this path filters.
        if let Some(sets) = self.set_equals_any()
            && !sets.iter().any(|s| s == &sd.set_name)
        {
            return false;
        }

        if let Some(sets) = self.set_excludes_any()
            && sets.iter().any(|s| s == &sd.set_name)
        {
            return false;
        }

        if let Some(artists) = self.artist_equals_any()
            && !artists
                .iter()
                .any(|a| Some(a.as_str()) == sd.artist.as_deref())
        {
            return false;
        }

        if let Some(artists) = self.artist_excludes_any()
            && artists
                .iter()
                .any(|a| Some(a.as_str()) == sd.artist.as_deref())
        {
            return false;
        }

        if let Some(lang) = self.language()
            && sd.lang != lang
        {
            return false;
        }

        // == flags ==

        if let Some(val) = self.is_token()
            && cp.is_token != val
        {
            return false;
        }

        if let Some(want_playable) = self.is_playable() {
            let is_playable = PLAYABLE_LAYOUTS.contains(&sd.layout.as_str());
            if is_playable != want_playable {
                return false;
            }
        }

        if let Some(val) = self.digital()
            && sd.digital != val
        {
            return false;
        }

        if let Some(val) = self.oversized()
            && sd.oversized != val
        {
            return false;
        }

        if let Some(val) = self.promo()
            && sd.promo != val
        {
            return false;
        }

        if let Some(want_warning) = self.content_warning() {
            let has_warning = sd.content_warning == Some(true);
            if has_warning != want_warning {
                return false;
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::card::search_card::card_filter::builder::CardQueryBuilder;
    use crate::test_utils::make_card;

    #[test]
    fn a_creature_with_a_prepared_spell_shows_like_any_card() {
        let mut card = make_card("Abigale, Poet Laureate // Heroic Stanza");
        card.scryfall_data.layout = "prepare".to_owned();
        card.scryfall_data.type_line = Some("Legendary Creature // Sorcery".to_owned());
        let mut builder = CardQueryBuilder::with_name_contains("Abigale");
        builder.set_is_commander_in_format(Format::Commander);
        let query = builder.build().unwrap();
        assert!(query.criteria().matches(&card));
    }

    #[test]
    fn no_layout_is_both_playable_and_hidden() {
        for layout in HIDDEN_LAYOUTS {
            assert!(!PLAYABLE_LAYOUTS.contains(layout), "{layout}");
        }
    }

    #[test]
    fn the_nightly_report_knows_the_layouts_sorted_here() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../zcripts/metrics/zervice.sql"
        );
        let report = std::fs::read_to_string(path).unwrap();
        let list = report
            .split_once("sorted_layouts AS (")
            .and_then(|(_, rest)| rest.split_once(")\n"))
            .map(|(list, _)| list)
            .expect("the report's layouts section");
        let mut listed: Vec<&str> = list.split('\'').skip(1).step_by(2).collect();
        let mut sorted: Vec<&str> = [PLAYABLE_LAYOUTS, HIDDEN_LAYOUTS].concat();
        listed.sort_unstable();
        sorted.sort_unstable();
        assert_eq!(listed, sorted);
    }
}
