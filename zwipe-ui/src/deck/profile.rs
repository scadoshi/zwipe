//! What a deck's page says about it beside its stats: how many cards it holds ([`card_count`]) and
//! the warnings a shared deck shows read only ([`shared_warnings`]).

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::validate_deck::{DeckCommandZone, validate_deck};
use zwipe_core::domain::deck::{Board, DeckName, DeckProfile, DeckWarning, TargetsOff};
use zwipe_core::http::contracts::deck::HttpSharedDeck;

/// The deck's card count: `metrics`' total, command zone included, once the deck has
/// landed; before that `profile`'s mainboard count plus a card for each filled command-zone slot,
/// so the count reads the same from the first frame as after the deck lands.
#[must_use]
pub fn card_count(profile: &DeckProfile, metrics: Option<&DeckMetrics>) -> usize {
    if let Some(metrics) = metrics {
        return metrics.total_cards;
    }
    let mainboard = usize::try_from(profile.card_count).unwrap_or(0);
    let zone = [
        profile.commander_id,
        profile.partner_commander_id,
        profile.background_id,
        profile.signature_spell_id,
    ]
    .iter()
    .flatten()
    .count();
    mainboard.saturating_add(zone)
}

/// The warnings a shared deck raises, as the owner's deck raises them: its format's rules over
/// its entries and command zone. A name the rules can't hold raises none.
#[must_use]
pub fn shared_warnings(deck: &HttpSharedDeck) -> Vec<DeckWarning> {
    let Ok(name) = DeckName::new(deck.name.clone()) else {
        return Vec::new();
    };
    let card_count: i64 = deck
        .entries
        .iter()
        .filter(|e| e.deck_card.board == Board::Deck)
        .map(|e| i64::from(*e.deck_card.quantity))
        .fold(0, i64::saturating_add);
    let id = |card: &Option<Card>| card.as_ref().map(|c| c.scryfall_data.id);
    let label = |card: &Option<Card>| card.as_ref().map(|c| c.scryfall_data.name.clone());
    let profile = DeckProfile {
        id: Uuid::nil(),
        name,
        commander_id: id(&deck.commander),
        partner_commander_id: id(&deck.partner_commander),
        background_id: id(&deck.background),
        signature_spell_id: id(&deck.signature_spell),
        format: deck.format,
        tags: deck.tags.clone(),
        power_level: deck.power_level,
        other_tags: deck.other_tags.clone(),
        oracle_tags: deck.oracle_tags.clone(),
        land_target: deck.land_target,
        ramp_target: None,
        draw_target: None,
        removal_target: None,
        wipe_target: None,
        targets_off: TargetsOff::default(),
        price_target: deck.price_target,
        price_target_currency: deck.price_target_currency,
        share_token: None,
        user_id: Uuid::nil(),
        card_count,
        commander_name: label(&deck.commander),
        partner_commander_name: label(&deck.partner_commander),
        background_name: label(&deck.background),
        signature_spell_name: label(&deck.signature_spell),
        color_identity: Vec::new(),
        commander_art_url: None,
        partner_commander_art_url: None,
        background_art_url: None,
        signature_spell_art_url: None,
        updated_at: None,
        total_price_usd: None,
        total_price_eur: None,
        total_price_tix: None,
    };
    let zone = DeckCommandZone {
        commander: deck.commander.as_ref(),
        partner_commander: deck.partner_commander.as_ref(),
        background: deck.background.as_ref(),
        signature_spell: deck.signature_spell.as_ref(),
    };
    validate_deck(&profile, &deck.entries, &zone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    /// A shared Commander deck holding `cards` on its main board, with `commander` in its zone.
    fn shared(cards: Vec<Card>, commander: Option<&Card>) -> HttpSharedDeck {
        let held = test_support::deck(test_support::deck_profile("Goblins"), cards);
        serde_json::from_value(serde_json::json!({
            "name": "Goblins",
            "format": "commander",
            "commander": commander,
            "partner_commander": null,
            "background": null,
            "signature_spell": null,
            "entries": held.entries,
            "owner": "scotty",
        }))
        .unwrap()
    }

    #[test]
    fn a_shared_deck_raises_the_warnings_its_owner_sees() {
        let deck = shared(vec![test_support::card("Goblin Guide")], None);
        let warnings = shared_warnings(&deck);
        assert!(
            warnings.iter().any(|w| w.to_string().contains("100")),
            "a one-card Commander deck is under its count: {warnings:?}"
        );
    }
}
