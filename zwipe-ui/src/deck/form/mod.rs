//! The deck form's rules, ported from the app's `deck_fields.rs`, `format_select.rs`, `create.rs` and `edit.rs`: the form's values with Create's request and Edit's sparse update, the knock-on clears and which slots show (`values`), the card targets (`targets`), the price box, the format details, the oracle tag seeding, and the four command-zone searches.

mod left_zones;
mod targets;
mod values;

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::legalities::LegalityKind;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::error::InvalidCardCriteria;
use zwipe_core::domain::card::search_card::commander_eligibility::{
    self, PARTNER_VARIANT_PREFIX, PartnerKind, partner_kind,
};
use zwipe_core::domain::deck::{Format, MAX_DECK_ORACLE_TAGS};

pub use self::left_zones::LeftZones;
pub use self::targets::{CardTarget, TargetCounts, TargetPicks};
pub use self::values::{Cascade, FormValues, clears_mates, shows};
pub use crate::deck::command_zone::Slot;
use crate::filter::fields::parse_number;
use crate::timing;

/// Which way a stepper button moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// One less.
    Down,
    /// One more.
    Up,
}

/// Whether `c` may be typed into the price box: digits and dots only, as the app's filter keeps.
#[must_use]
pub fn price_char(c: char) -> bool {
    c.is_ascii_digit() || c == '.'
}

/// The budget the price box holds: a number above zero, else none. Two dots fail to parse and count as none, as in the app.
#[must_use]
pub fn parse_price(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|v| *v > 0.0)
}

/// The line under a price box, the filter's or the deck form's, while its text is not a number.
pub const BAD_PRICE: &str = "Enter a price like 2.50";

/// What is wrong with `text` typed in the price box: [`BAD_PRICE`] when it is not a number, `None`
/// when it is one or the box is empty. Zero is a number, though it sets no target.
#[must_use]
pub fn price_error(text: &str) -> Option<&'static str> {
    parse_number(text).is_err().then_some(BAD_PRICE)
}

/// A stored price target as the box shows it: `50.0` as `50`.
#[must_use]
pub fn price_text(price: f64) -> String {
    format!("{price}")
}

/// The format picker's "Cards" line: the size, then singleton or four copies.
#[must_use]
pub fn size_text(format: Format) -> String {
    let copies = if format.copy_max() == 1 {
        "singleton"
    } else {
        "up to 4 copies"
    };
    let count = match (format.min_cards(), format.max_cards()) {
        (Some(a), Some(b)) if a == b => format!("{a} cards"),
        (Some(a), Some(b)) => format!("{a} to {b} cards"),
        (Some(a), None) => format!("{a}+ cards"),
        _ => "Any size".to_owned(),
    };
    format!("{count}, {copies}")
}

/// What the format's command zone holds.
#[must_use]
pub fn command_zone_text(format: Format) -> &'static str {
    if format.has_signature_spell() {
        "Planeswalker commander + signature spell"
    } else if format == Format::PauperCommander {
        "1 uncommon creature commander"
    } else if format.has_commander() {
        if format.supports_partner() {
            "1 legendary commander (partners & backgrounds OK)"
        } else {
            "1 legendary commander"
        }
    } else {
        "None"
    }
}

/// The format picker's details for `format`, one line each.
#[must_use]
pub fn format_details(format: Format) -> Vec<String> {
    let mut lines = vec![
        format!("Pool: {}", format.card_pool()),
        format!("Cards: {}", size_text(format)),
        format!("Life: {}", format.starting_life()),
    ];
    if format.has_commander() || format.has_signature_spell() {
        lines.push(format!("Command zone: {}", command_zone_text(format)));
    }
    if let Some(damage) = format.commander_damage() {
        lines.push(format!("Commander damage: {damage}"));
    }
    lines
}

/// The oracle tags after the deck tags change: the old seed's tags go, manual picks stay, and the new seed's tags are added while there is room. A tag of both seeds that is no longer picked was taken off, and stays off. Returns the tags and whether any were added.
#[must_use]
pub fn reseed_oracle_tags(
    oracle_tags: &[String],
    old_seed: &[String],
    new_seed: &[String],
) -> (Vec<String>, bool) {
    let mut tags: Vec<String> = oracle_tags
        .iter()
        .filter(|s| !old_seed.contains(s))
        .cloned()
        .collect();
    let mut added = false;
    for slug in new_seed {
        // One the last seed brought in and the user took off stays off.
        if old_seed.contains(slug) && !oracle_tags.contains(slug) {
            continue;
        }
        if !tags.contains(slug) && tags.len() < MAX_DECK_ORACLE_TAGS {
            tags.push(slug.clone());
            added = true;
        }
    }
    (tags, added)
}

/// The type line every Time Lord Doctor carries, which a Doctor's companion partners with.
const TIME_LORD_DOCTOR: &str = "Time Lord Doctor";

/// Asks for `keyword` beside the keywords the filter already asks for.
fn require_keyword(builder: &mut CardQueryBuilder, keyword: &str) {
    let mut all = builder.keywords_contains_all().unwrap_or_default().to_vec();
    if !all.iter().any(|held| held.eq_ignore_ascii_case(keyword)) {
        all.push(keyword.to_owned());
        builder.set_keywords_contains_all(all);
    }
}

/// Narrows a partner search toward the cards `commander` can pair with, by its partner ability; with no commander, toward every card with one. Only fields the user's filter leaves unset are narrowed, except the keywords, which it adds to, and the narrowing only trims the pages: [`legal_partners`] decides.
pub fn narrow_to_partners(builder: &mut CardQueryBuilder, commander: Option<&Card>) {
    let Some(commander) = commander else {
        builder.set_is_partner(true);
        return;
    };
    match partner_kind(commander) {
        Some(PartnerKind::Named(name)) => {
            if builder.name_contains().is_none() {
                builder.set_name_contains(name);
            }
        }
        Some(PartnerKind::Generic) => {
            require_keyword(builder, "Partner");
            if builder.keywords_excludes().is_none() {
                builder.set_keywords_excludes(["Partner with"]);
            }
        }
        Some(PartnerKind::Variant(variant)) => {
            if builder.oracle_text_contains().is_none() {
                builder.set_oracle_text_contains(format!("{PARTNER_VARIANT_PREFIX}{variant}"));
            }
        }
        Some(PartnerKind::DoctorsCompanion) => {
            if builder.type_line_contains().is_none() {
                builder.set_type_line_contains(TIME_LORD_DOCTOR);
            }
        }
        None if is_time_lord_doctor(commander) => {
            require_keyword(builder, "Doctor's companion");
        }
        None => {
            builder.set_is_partner(true);
        }
    }
}

/// `cards` without the ones `commander` cannot pair with, by `validate_deck`'s own rule ([`commander_eligibility::are_valid_partners`]), and without another printing of the commander itself.
#[must_use]
pub fn legal_partners(commander: &Card, cards: Vec<Card>) -> Vec<Card> {
    let own = commander.scryfall_data.oracle_id;
    cards
        .into_iter()
        .filter(|card| {
            (own.is_none() || card.scryfall_data.oracle_id != own)
                && commander_eligibility::are_valid_partners(commander, card)
        })
        .collect()
}

/// Whether `card` is a Time Lord Doctor, the card a Doctor's companion pairs with.
fn is_time_lord_doctor(card: &Card) -> bool {
    card.scryfall_data
        .type_line
        .as_deref()
        .is_some_and(|line| line.contains(TIME_LORD_DOCTOR))
}

/// Narrows `builder` to the cards that can lead a deck in `format`: its commander rules, and
/// legal in it, joined to any legality the builder already asks for, since a commander the format
/// doesn't allow can't lead the deck.
///
/// Pauper Commander asks for Commander's legality in place of its own. Its own is about the 99,
/// which take commons, so most of the uncommon creatures that lead its decks are not legal there;
/// Commander's keeps out the joke cards no format allows. The search can't ask for "not banned", so
/// [`may_lead`] takes the banned ones out of what it finds.
pub fn narrow_to_commanders(builder: &mut CardQueryBuilder, format: Format) {
    builder.set_is_commander_in_format(format);
    let legality = if format == Format::PauperCommander {
        Format::Commander
    } else {
        format
    };
    let mut legal_in: Vec<String> = builder
        .legalities_contains_all()
        .map_or_else(Vec::new, <[String]>::to_vec);
    let key = legality.to_legality_key().to_owned();
    if !legal_in.contains(&key) {
        legal_in.push(key);
    }
    builder.set_legalities_contains_all(legal_in);
}

/// Whether a commander search for `format` may show `card`: it isn't banned there. Duel Commander
/// marks a card banned only as a commander as restricted, which the search counts as legal.
#[must_use]
pub fn may_lead(card: &Card, format: Format) -> bool {
    match card.scryfall_data.legalities.get(&format) {
        Some(LegalityKind::Banned) => false,
        Some(LegalityKind::Restricted) => format != Format::Duel,
        Some(LegalityKind::Legal | LegalityKind::NotLegal) | None => true,
    }
}

/// `cards` without the ones that [can't lead](may_lead) in `format`.
#[must_use]
pub fn legal_commanders(format: Format, mut cards: Vec<Card>) -> Vec<Card> {
    cards.retain(|card| may_lead(card, format));
    cards
}

/// The typeahead search for `slot`: the name typed, narrowed by the slot's rule while its Filter is on.
///
/// # Errors
///
/// Fails when nothing narrows the search, which the server would refuse.
pub fn search_query(
    slot: Slot,
    name: &str,
    filter_on: bool,
    format: Option<Format>,
    commander: Option<&Card>,
) -> Result<CardQuery, InvalidCardCriteria> {
    let mut builder = match slot {
        Slot::Commander | Slot::SignatureSpell => CardQueryBuilder::with_name_contains(name),
        Slot::Partner | Slot::Background => {
            let mut builder = CardQueryBuilder::new();
            builder.set_name_contains(name);
            builder
        }
    };
    if filter_on {
        match slot {
            Slot::Commander => {
                if let Some(format) = format {
                    narrow_to_commanders(&mut builder, format);
                }
            }
            Slot::Partner => narrow_to_partners(&mut builder, commander),
            Slot::Background => {
                builder.set_is_background(true);
            }
            Slot::SignatureSpell => {
                builder.set_is_signature_spell(true);
                if let Some(commander) = commander {
                    builder
                        .set_color_identity_within(commander.scryfall_data.color_identity.clone());
                }
            }
        }
    }
    builder.set_limit(slot.limit());
    builder.build()
}

/// The swipe picker's page for `slot` from `offset`: the user's `filter` with the slot's rule on top, no tokens, 25 a page, in the server's popularity order unless the filter sets a sort.
///
/// # Errors
///
/// Fails when nothing narrows the search, which cannot happen with the slot rule set.
pub fn swipe_query(
    filter: &CardQueryBuilder,
    slot: Slot,
    format: Option<Format>,
    commander: Option<&Card>,
    offset: u32,
) -> Result<CardQuery, InvalidCardCriteria> {
    let mut builder = filter.clone();
    match slot {
        Slot::Commander => {
            if let Some(format) = format {
                narrow_to_commanders(&mut builder, format);
            }
        }
        Slot::Partner => narrow_to_partners(&mut builder, commander),
        Slot::Background => {
            builder.set_is_background(true);
        }
        Slot::SignatureSpell => {
            builder.set_is_signature_spell(true);
            if let Some(commander) = commander {
                builder.set_color_identity_within(commander.scryfall_data.color_identity.clone());
            }
        }
    }
    builder.set_is_token(false);
    builder.set_limit(timing::PAGE_SIZE);
    builder.set_offset(offset);
    builder.build()
}

/// The card among `hits` that is the named partner `mate`: an exact name match ignoring case, else a front-face match.
#[must_use]
pub fn named_partner<'hits>(hits: &'hits [Card], mate: &str) -> Option<&'hits Card> {
    hits.iter()
        .find(|c| c.scryfall_data.name.eq_ignore_ascii_case(mate))
        .or_else(|| {
            hits.iter().find(|c| {
                c.scryfall_data
                    .name
                    .split(" // ")
                    .next()
                    .is_some_and(|front| front.trim().eq_ignore_ascii_case(mate))
            })
        })
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::scryfall_data::legalities::LegalityKind;

    use super::*;
    use crate::test_support::card;

    /// A legendary creature named `name` with these keywords, rules text and type line.
    fn commander(name: &str, keywords: &[&str], text: &str, type_line: &str) -> Card {
        let mut card = card(name);
        let data = &mut card.scryfall_data;
        data.keywords = Some(keywords.iter().map(|k| (*k).to_owned()).collect());
        data.oracle_text = Some(text.to_owned());
        data.type_line = Some(type_line.to_owned());
        card
    }

    fn tymna() -> Card {
        commander(
            "Tymna the Weaver",
            &["Partner"],
            "Lifelink\nPartner",
            "Legendary Creature \u{2014} Human Cleric",
        )
    }

    /// A partner variant as Scryfall serves it: the keyword is plain Partner, and the rules text names the variant.
    fn variant(name: &str, variant: &str) -> Card {
        commander(
            name,
            &["Partner"],
            &format!(
                "Some ability.\nPartner\u{2014}{variant} (You can have two commanders if both have this ability.)"
            ),
            "Legendary Creature \u{2014} Human",
        )
    }

    fn wernog() -> Card {
        variant("Wernog, Rider's Chaplain", "Friends forever")
    }

    /// One plain partner and one of each variant.
    fn variant_pile() -> Vec<Card> {
        vec![
            commander(
                "Thrasios, Triton Hero",
                &["Partner"],
                "Partner (You can have two commanders if both have partner.)",
                "Legendary Creature \u{2014} Merfolk Wizard",
            ),
            variant("Cecily, Haunted Mage", "Friends forever"),
            variant("Donatello, the Brains", "Character select"),
            variant("Atreus, Impulsive Son", "Father & son"),
            variant("Joel, Resolute Survivor", "Survivors"),
        ]
    }

    /// What the server serves for `query` from `cards`, by the criteria's own in-memory mirror of the SQL.
    fn served(query: &CardQuery, cards: Vec<Card>) -> Vec<Card> {
        cards
            .into_iter()
            .filter(|card| query.criteria().matches(card))
            .collect()
    }

    #[test]
    fn tymnas_search_serves_plain_partners_and_her_pile_drops_variants() {
        let tymna = tymna();
        let query = swipe_query(
            &CardQueryBuilder::new(),
            Slot::Partner,
            Some(Format::Commander),
            Some(&tymna),
            0,
        )
        .unwrap();
        let served = served(&query, variant_pile());
        assert!(
            names(&served).contains(&"Thrasios, Triton Hero"),
            "Tymna's search drops plain partners: {:?}",
            names(&served)
        );
        assert_eq!(
            names(&legal_partners(&tymna, served)),
            ["Thrasios, Triton Hero"]
        );
    }

    #[test]
    fn wernogs_search_serves_friends_forever_only() {
        let query = swipe_query(
            &CardQueryBuilder::new(),
            Slot::Partner,
            Some(Format::Commander),
            Some(&wernog()),
            0,
        )
        .unwrap();
        assert_eq!(
            names(&served(&query, variant_pile())),
            ["Cecily, Haunted Mage"]
        );
    }

    #[test]
    fn wernogs_pile_holds_only_friends_forever() {
        assert_eq!(
            names(&legal_partners(&wernog(), variant_pile())),
            ["Cecily, Haunted Mage"]
        );
    }

    #[test]
    fn a_variant_search_narrows_by_its_rules_text() {
        let mut builder = CardQueryBuilder::new();
        narrow_to_partners(&mut builder, Some(&wernog()));
        assert_eq!(
            builder.oracle_text_contains(),
            Some("Partner\u{2014}Friends forever")
        );
    }

    fn names(cards: &[Card]) -> Vec<&str> {
        cards
            .iter()
            .map(|c| c.scryfall_data.name.as_str())
            .collect()
    }

    #[test]
    fn tymna_is_offered_only_plain_partners() {
        let tymna = tymna();
        let mut tymna_again = card("Tymna the Weaver");
        tymna_again.scryfall_data.oracle_id = tymna.scryfall_data.oracle_id;
        tymna_again.scryfall_data.keywords = Some(vec!["Partner".to_owned()]);
        let pile = vec![
            commander(
                "Thrasios, Triton Hero",
                &["Partner"],
                "Partner",
                "Legendary Creature \u{2014} Merfolk Wizard",
            ),
            commander(
                "Pir, Imaginative Rascal",
                &["Partner with", "Partner"],
                "Partner with Toothy, Imaginary Friend (When this creature enters, target player may put Toothy into their hand.)",
                "Legendary Creature \u{2014} Human",
            ),
            commander(
                "Ian Chesterton",
                &["Doctor's companion"],
                "Doctor's companion",
                "Legendary Creature \u{2014} Human Advisor",
            ),
            commander(
                "Will the Wise",
                &["Friends forever"],
                "Friends forever",
                "Legendary Creature \u{2014} Human Wizard",
            ),
            commander(
                "The Prismatic Piper",
                &["Partner"],
                "If The Prismatic Piper is your commander, choose a color before the game begins.\nPartner",
                "Legendary Creature \u{2014} Shapeshifter",
            ),
            tymna_again,
        ];
        assert_eq!(
            names(&legal_partners(&tymna, pile)),
            ["Thrasios, Triton Hero", "The Prismatic Piper"]
        );
    }

    #[test]
    fn each_partner_ability_narrows_the_search_its_own_way() {
        let mut builder = CardQueryBuilder::new();
        narrow_to_partners(&mut builder, Some(&tymna()));
        assert_eq!(
            builder.keywords_excludes(),
            Some(&["Partner with".to_owned()][..])
        );
        assert_eq!(builder.oracle_text_not_contains(), None);
        let pir = commander(
            "Pir, Imaginative Rascal",
            &["Partner with", "Partner"],
            "Partner with Toothy, Imaginary Friend (When this creature enters, target player may put Toothy into their hand.)",
            "Legendary Creature \u{2014} Human",
        );
        let mut builder = CardQueryBuilder::new();
        narrow_to_partners(&mut builder, Some(&pir));
        assert_eq!(builder.name_contains(), Some("Toothy, Imaginary Friend"));
        let doctor = commander(
            "The Fourteenth Doctor",
            &[],
            "",
            "Legendary Creature \u{2014} Time Lord Doctor",
        );
        let mut builder = CardQueryBuilder::new();
        narrow_to_partners(&mut builder, Some(&doctor));
        assert_eq!(
            builder.keywords_contains_all(),
            Some(&["Doctor's companion".to_owned()][..])
        );
        let mut builder = CardQueryBuilder::new();
        narrow_to_partners(&mut builder, None);
        assert_eq!(builder.is_partner(), Some(true));
    }

    #[test]
    fn a_partner_search_keeps_partner_beside_the_filters_keywords() {
        let doctor = commander(
            "The Fourteenth Doctor",
            &[],
            "",
            "Legendary Creature \u{2014} Time Lord Doctor",
        );
        for (first, wanted) in [(tymna(), "Partner"), (doctor, "Doctor's companion")] {
            let mut builder = CardQueryBuilder::new();
            builder.set_keywords_contains_all(["Flying"]);
            narrow_to_partners(&mut builder, Some(&first));
            narrow_to_partners(&mut builder, Some(&first));
            assert_eq!(
                builder.keywords_contains_all(),
                Some(&["Flying".to_owned(), wanted.to_owned()][..])
            );
        }
    }

    #[test]
    fn a_doctor_is_offered_its_companions() {
        let doctor = commander(
            "The Fourteenth Doctor",
            &[],
            "",
            "Legendary Creature \u{2014} Time Lord Doctor",
        );
        let pile = vec![
            commander(
                "Ian Chesterton",
                &["Doctor's companion"],
                "Doctor's companion",
                "Legendary Creature \u{2014} Human Advisor",
            ),
            commander(
                "Thrasios, Triton Hero",
                &["Partner"],
                "Partner",
                "Legendary Creature \u{2014} Merfolk Wizard",
            ),
        ];
        assert_eq!(names(&legal_partners(&doctor, pile)), ["Ian Chesterton"]);
    }

    #[test]
    fn the_price_box_takes_digits_and_dots_and_needs_more_than_zero() {
        let typed: String = "$12.5a0".chars().filter(|&c| price_char(c)).collect();
        assert_eq!(typed, "12.50");
        assert_eq!(parse_price("12.50"), Some(12.5));
        assert_eq!(parse_price("0"), None);
        assert_eq!(parse_price("1.2.3"), None);
        assert_eq!(parse_price(""), None);
        assert_eq!(price_text(50.0), "50");
        assert_eq!(price_text(12.5), "12.5");
    }

    #[test]
    fn format_details_match_the_app() {
        assert_eq!(size_text(Format::Commander), "100 cards, singleton");
        assert_eq!(size_text(Format::Modern), "60+ cards, up to 4 copies");
        let commander = format_details(Format::Commander);
        assert!(commander.contains(&"Life: 40".to_owned()));
        assert!(commander.contains(
            &"Command zone: 1 legendary commander (partners & backgrounds OK)".to_owned()
        ));
        assert!(commander.contains(&"Commander damage: 21".to_owned()));
        assert_eq!(
            command_zone_text(Format::Oathbreaker),
            "Planeswalker commander + signature spell"
        );
        assert_eq!(
            command_zone_text(Format::PauperCommander),
            "1 uncommon creature commander"
        );
        assert!(
            !format_details(Format::Modern)
                .iter()
                .any(|l| l.starts_with("Command zone"))
        );
    }

    #[test]
    fn reseeding_swaps_the_old_seed_for_the_new_and_keeps_manual_picks() {
        let tags = |v: &[&str]| v.iter().map(|&s| s.to_owned()).collect::<Vec<_>>();
        let (got, added) = reseed_oracle_tags(
            &tags(&["ramp", "manual"]),
            &tags(&["ramp"]),
            &tags(&["sac-outlet", "manual"]),
        );
        assert_eq!(got, ["manual", "sac-outlet"]);
        assert!(added);
        let (got, added) = reseed_oracle_tags(&tags(&["a"]), &[], &[]);
        assert_eq!(got, ["a"]);
        assert!(!added);
        let full: Vec<String> = (0..MAX_DECK_ORACLE_TAGS).map(|i| i.to_string()).collect();
        let (got, added) = reseed_oracle_tags(&full, &[], &tags(&["more"]));
        assert_eq!(got.len(), MAX_DECK_ORACLE_TAGS);
        assert!(!added, "no room for the seed");
    }

    #[test]
    fn reseeding_leaves_out_a_seeded_tag_the_user_took_off() {
        let tags = |v: &[&str]| v.iter().map(|&s| s.to_owned()).collect::<Vec<_>>();
        let (got, added) = reseed_oracle_tags(
            &tags(&["ramp"]),
            &tags(&["ramp", "draw"]),
            &tags(&["ramp", "draw", "wipe"]),
        );
        assert_eq!(got, ["ramp", "wipe"]);
        assert!(added);
    }

    /// Meren of Clan Nel Toth as the catalog holds it: a legendary creature legal in Commander and
    /// in neither Brawl.
    fn meren() -> Card {
        let mut meren = card("Meren of Clan Nel Toth");
        meren.scryfall_data.type_line = Some("Legendary Creature — Human Shaman".to_owned());
        meren.scryfall_data.legalities.commander = Some(LegalityKind::Legal);
        meren.scryfall_data.legalities.brawl = Some(LegalityKind::NotLegal);
        meren.scryfall_data.legalities.standardbrawl = Some(LegalityKind::NotLegal);
        meren
    }

    #[test]
    fn a_commander_pick_holds_to_its_format_s_legality() {
        let mut filter = CardQueryBuilder::new();
        filter.set_legalities_contains_all(vec!["commander".to_owned()]);
        let swipe = swipe_query(&filter, Slot::Commander, Some(Format::Brawl), None, 0).unwrap();
        assert_eq!(
            swipe.criteria().legalities_contains_all(),
            Some(["commander".to_owned(), "brawl".to_owned()].as_slice()),
            "the format joins what the user asked for"
        );
        let typed = search_query(
            Slot::Commander,
            "meren",
            true,
            Some(Format::StandardBrawl),
            None,
        )
        .unwrap();
        assert_eq!(
            typed.criteria().legalities_contains_all(),
            Some(["standardbrawl".to_owned()].as_slice())
        );
        let open =
            search_query(Slot::Commander, "meren", false, Some(Format::Brawl), None).unwrap();
        assert_eq!(
            open.criteria().legalities_contains_all(),
            None,
            "with its Filter off the typeahead finds any card"
        );
    }

    #[test]
    fn meren_leads_a_commander_deck_and_not_a_brawl_one() {
        let none = CardQueryBuilder::new();
        for (format, leads) in [
            (Format::Commander, true),
            (Format::Brawl, false),
            (Format::StandardBrawl, false),
        ] {
            let query = swipe_query(&none, Slot::Commander, Some(format), None, 0).unwrap();
            assert_eq!(query.criteria().matches(&meren()), leads, "{format:?}");
        }
    }

    #[test]
    fn each_slot_has_the_apps_search_rules() {
        assert_eq!(
            Slot::ALL.map(Slot::min_chars),
            [3, 1, 1, 3],
            "commander, partner, background, signature spell"
        );
        assert_eq!(Slot::ALL.map(Slot::limit), [5, 10, 10, 5]);
        assert!(search_query(Slot::Commander, "kre", true, Some(Format::Commander), None).is_ok());
        assert!(search_query(Slot::Partner, "a", false, None, None).is_ok());
        assert!(swipe_query(&CardQueryBuilder::new(), Slot::Background, None, None, 25).is_ok());
        assert_eq!(
            Slot::Commander.noun(Some(Format::Oathbreaker)),
            "oathbreaker"
        );
        assert_eq!(Slot::SignatureSpell.noun(None), "signature spell");
    }

    #[test]
    fn the_named_partner_matches_the_name_or_its_front_face() {
        let hits = [card("Other"), card("Pir, Imaginative Rascal // Back")];
        assert_eq!(
            named_partner(&hits, "pir, imaginative rascal").map(|c| c.scryfall_data.name.as_str()),
            Some("Pir, Imaginative Rascal // Back")
        );
        assert!(named_partner(&hits, "Toothy").is_none());
    }

    #[test]
    fn a_card_restricted_in_duel_commander_leads_no_deck_there() {
        let mut edgar = card("Edgar Markov");
        edgar.scryfall_data.legalities.duel = Some(LegalityKind::Restricted);
        edgar.scryfall_data.legalities.vintage = Some(LegalityKind::Restricted);
        assert!(!may_lead(&edgar, Format::Duel));
        assert!(may_lead(&edgar, Format::Commander));
        assert!(
            may_lead(&edgar, Format::Vintage),
            "one copy is allowed there"
        );
    }

    #[test]
    fn a_pauper_commander_pick_asks_for_its_rule_and_commanders_legality() {
        let swipe = swipe_query(
            &CardQueryBuilder::new(),
            Slot::Commander,
            Some(Format::PauperCommander),
            None,
            0,
        )
        .unwrap();
        let typed = search_query(
            Slot::Commander,
            "drake",
            true,
            Some(Format::PauperCommander),
            None,
        )
        .unwrap();
        for query in [swipe, typed] {
            assert_eq!(
                query.criteria().is_commander_in_format(),
                Some(&Format::PauperCommander)
            );
            assert_eq!(
                query.criteria().legalities_contains_all(),
                Some(["commander".to_owned()].as_slice()),
                "its own legality is about the 99"
            );
        }
        let mut filter = CardQueryBuilder::new();
        filter.set_legalities_contains_all(vec!["modern".to_owned()]);
        narrow_to_commanders(&mut filter, Format::PauperCommander);
        assert_eq!(
            filter.legalities_contains_all(),
            Some(["modern".to_owned(), "commander".to_owned()].as_slice()),
            "what the user asked for stays"
        );
    }
}
