//! Aim facts: who a card's effect falls on, for cards a model reads as hurting the deck that
//! holds them when they are pointed at opponents.

use std::sync::LazyLock;

use crate::domain::tune::abilities;
use crate::domain::tune::brief::{Brief, BriefCard};
use crate::domain::tune::text::{self, Pattern};

/// Fewest token makers for a wipe that spares tokens to be worth a line.
pub const MIN_TOKEN_MAKERS: usize = 8;

/// The role slug of a card that makes tokens.
const TOKENS_ROLE: &str = "tokens";

/// An Aura that goes on a player.
static ENCHANTS_A_PLAYER: Pattern = LazyLock::new(|| text::compile(r"(?mi)^enchant player"));

/// A Curse that pays out when its player is attacked.
static WHEN_ATTACKED: Pattern =
    LazyLock::new(|| text::compile(r"(?i)\benchanted player is attacked"));

/// An Aura that goes on a creature.
static ENCHANTS_A_CREATURE: Pattern = LazyLock::new(|| text::compile(r"(?mi)^enchant creature"));

/// Goad, in any form.
static GOADS: Pattern = LazyLock::new(|| text::compile(r"(?i)\bgoad"));

/// A wipe that leaves creature tokens alone.
static SPARES_TOKENS: Pattern =
    LazyLock::new(|| text::compile(r"(?i)\b(?:destroy|exile) (?:all|each) nontoken creatures?"));

/// A commander that makes tokens itself.
static CREATES_TOKENS: Pattern =
    LazyLock::new(|| text::compile(r"(?i)\bcreates? [^.\n]*\btokens?\b"));

/// How many of the deck's cards make tokens: each card with the tokens role, and each commander
/// whose text creates one.
#[must_use]
pub fn token_makers(brief: &Brief) -> usize {
    let cards = brief
        .cards
        .iter()
        .filter(|card| card.roles.iter().any(|role| role == TOKENS_ROLE))
        .count();
    let commanders = brief
        .commanders
        .iter()
        .filter(|commander| text::found(&CREATES_TOKENS, &commander.text))
        .count();
    cards.saturating_add(commanders)
}

/// The aim facts for `card` in a deck with `token_makers` cards that make tokens: a Curse that
/// pays out when its player is attacked or an Aura that goads goes on an opponent, and a wipe
/// that spares tokens leaves the deck's own when it has [`MIN_TOKEN_MAKERS`] makers or more.
#[must_use]
pub fn aim_facts(card: &BriefCard, token_makers: usize) -> Vec<String> {
    let plain = text::plain(&card.name, &card.text);
    let is_aura = text::front(&card.type_line).contains("Aura");
    let mut facts = Vec::new();
    if is_aura && text::found(&ENCHANTS_A_PLAYER, &plain) && text::found(&WHEN_ATTACKED, &plain) {
        facts.push(
            "aim fact: you put this Curse on an opponent, never on yourself. What it does when the enchanted player is attacked happens to them, and your own attacks on that player count"
                .to_owned(),
        );
    } else if is_aura && text::found(&ENCHANTS_A_CREATURE, &plain) && text::found(&GOADS, &plain) {
        facts.push(
            "aim fact: you put this Aura on an opponent's creature. It is that creature which is goaded and has to attack, and it cannot attack you, so the forced attacks fall on your opponents and not on your own creatures"
                .to_owned(),
        );
    }
    let spares = SPARES_TOKENS
        .as_ref()
        .and_then(|spares| spares.find(&plain));
    if let Some(spares) = spares
        && token_makers >= MIN_TOKEN_MAKERS
    {
        facts.push(format!(
            "aim fact: this spares creature tokens (\"{}\"), and this deck has {token_makers} cards that make tokens, so your tokens stay while nontoken creatures go",
            abilities::sentence(&plain, spares.start())
        ));
    }
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No aim fact.
    const NONE: [String; 0] = [];
    use crate::domain::tune::brief::tests::{prototype_brief, test_card};

    fn card(name: &str, type_line: &str, text: &str) -> BriefCard {
        test_card(name, "", type_line, text, &[])
    }

    #[test]
    fn every_pattern_compiles() {
        for pattern in [
            &ENCHANTS_A_PLAYER,
            &WHEN_ATTACKED,
            &ENCHANTS_A_CREATURE,
            &GOADS,
            &SPARES_TOKENS,
            &CREATES_TOKENS,
        ] {
            assert!(pattern.is_some());
        }
    }

    #[test]
    fn an_attack_curse_and_a_goad_aura_go_on_an_opponent() {
        let curse = card(
            "Curse of Opulence",
            "Enchantment — Aura Curse",
            "Enchant player\nWhenever enchanted player is attacked, create a Gold token. Each opponent attacking that player does the same.",
        );
        let facts = aim_facts(&curse, 0);
        assert_eq!(facts.len(), 1);
        assert!(facts[0].starts_with("aim fact: you put this Curse on an opponent"));

        let goad = card(
            "Vengeful Ancestor Aura",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature gets +2/+2 and is goaded.",
        );
        let facts = aim_facts(&goad, 0);
        assert!(facts[0].starts_with("aim fact: you put this Aura on an opponent's creature"));

        let plain_aura = card(
            "Rancor",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature gets +2/+0 and has trample.",
        );
        assert_eq!(aim_facts(&plain_aura, 20), NONE);
        let not_an_aura = card(
            "Disrupt Decorum",
            "Sorcery",
            "Goad all creatures you don't control.",
        );
        assert_eq!(aim_facts(&not_an_aura, 20), NONE);
    }

    #[test]
    fn a_wipe_that_spares_tokens_says_so_only_in_a_deck_that_makes_them() {
        let wipe = card(
            "Divine Reckoning Two",
            "Sorcery",
            "Destroy all nontoken creatures.\nFlashback {5}{W}{W}",
        );
        assert_eq!(aim_facts(&wipe, MIN_TOKEN_MAKERS - 1), NONE);
        assert_eq!(
            aim_facts(&wipe, 9),
            [
                "aim fact: this spares creature tokens (\"Destroy all nontoken creatures.\"), and this deck has 9 cards that make tokens, so your tokens stay while nontoken creatures go"
            ]
        );
    }

    #[test]
    fn token_makers_are_the_cards_with_the_role_and_a_commander_that_creates_one() {
        let mut brief = prototype_brief();
        let with_role = brief
            .cards
            .iter()
            .filter(|card| card.roles.iter().any(|role| role == "tokens"))
            .count();
        assert_eq!(token_makers(&brief), with_role);
        brief.commanders[0].text = "Whenever you attack, create a 1/1 Soldier token.".to_owned();
        assert_eq!(token_makers(&brief), with_role + 1);
    }
}
