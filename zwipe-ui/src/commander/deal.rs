//! The merged commander ranking as both clients ask for it: Commanders' Suggested list and every
//! commander swipe deal pages of `POST /api/commander/deal`.
//!
//! The server filters and ranks; the client only pages. A next page leaves out the commanders
//! already dealt rather than counting an offset, since a left swipe hides a commander for a week
//! and so drops it out of the ranking mid-session: an offset would then skip commanders never
//! shown. The server reads at most [`MAX_DEAL_EXCLUDE`] of them, so a session that has dealt that
//! many has no next page.

use std::cmp::Ordering;
use std::collections::HashSet;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::models::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::sort_direction::SortDirection;
use zwipe_core::domain::card::search_card::cards::Cards;
use zwipe_core::domain::deck::models::format::Format;
use zwipe_core::http::contracts::suggestions::{
    HttpCommanderDeal, HttpCommanderSuggestion, MAX_DEAL_EXCLUDE, RankedBy,
};

use crate::deck::form;

/// The line over a list ranked by popularity: the user has nothing to rank by yet.
pub const POPULAR_LINE: &str = "Popular commanders until you've built a deck";

/// A row's reason when it shares no Oracle tag with the user's decks.
pub const POPULAR_REASON: &str = "Popular commander";

/// How many commanders a page of Commanders' Suggested list holds.
pub const LIST_PAGE: u32 = 10;

/// [`LIST_PAGE`] as a count of rows, for a list's ghost.
pub const LIST_PAGE_ROWS: usize = 10;

/// Where a deal comes from, which decides whether the commander maybeboard stays in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
    /// Commanders' Suggested list and its Swipe: the maybeboard stays out.
    Suggested,
    /// Deck creation's commander slot, for `format`: the maybeboard stays in, since saving a
    /// commander is often why a deck gets built.
    DeckCreation(Format),
}

/// `filter` as `door` deals under it: deck creation narrows it as every commander pick does
/// ([`form::narrow_to_commanders`]), to its format's commander rules and its legality, joined to
/// any legality the filter already asks for. Suggested has no deck format and takes `filter` as it
/// is.
#[must_use]
pub fn door_filter(door: Door, filter: &CardQueryBuilder) -> CardQueryBuilder {
    let mut dealt = filter.clone();
    if let Door::DeckCreation(format) = door {
        form::narrow_to_commanders(&mut dealt, format);
    }
    dealt
}

/// Whether `door` may deal `card`: deck creation leaves out one that can't lead there
/// ([`form::may_lead`]). Suggested has no deck format and takes any.
#[must_use]
pub fn may_deal(door: Door, card: &Card) -> bool {
    match door {
        Door::Suggested => true,
        Door::DeckCreation(format) => form::may_lead(card, format),
    }
}

/// The next page for `door` under the card `filter`, `limit` commanders long, leaving out the
/// oracle ids in `dealt`; `None` once `dealt` holds [`MAX_DEAL_EXCLUDE`], past which the server
/// would deal them again.
#[must_use]
pub fn next_page(
    door: Door,
    filter: &CardQueryBuilder,
    dealt: &[Uuid],
    limit: u32,
) -> Option<HttpCommanderDeal> {
    if dealt.len() >= MAX_DEAL_EXCLUDE {
        return None;
    }
    let format = match door {
        Door::Suggested => None,
        Door::DeckCreation(format) => Some(format),
    };
    Some(HttpCommanderDeal {
        filter: door_filter(door, filter).build().ok(),
        format,
        offset: 0,
        limit,
        exclude: dealt.to_vec(),
        // Both doors leave the commander maybeboard out: a saved commander has its own list.
        keep_maybeboard: false,
    })
}

/// Whether a page of `got` commanders, asked `limit` long, was the ranking's last.
#[must_use]
pub fn is_last_page(got: usize, limit: u32) -> bool {
    u32::try_from(got).is_ok_and(|got| got < limit)
}

/// The line over a list ranked by `ranked_by`: [`POPULAR_LINE`] for popularity, else none.
#[must_use]
pub fn ranked_line(ranked_by: RankedBy) -> Option<&'static str> {
    match ranked_by {
        RankedBy::Popularity => Some(POPULAR_LINE),
        RankedBy::Playstyle | RankedBy::Unknown => None,
    }
}

/// The bolt's name in the Commanders swipe's dock, where Add has Synergy's: on, the pile deals the
/// suggested order; off, popularity's.
pub const SUGGESTED: &str = "Suggested";

/// The toast when the first commander past the suggestions reaches the top.
pub const SUGGESTIONS_SPENT: &str = "No suggestions left. Showing popular commanders";

/// `filter` as the Commanders swipe deals it with [`SUGGESTED`] off: most popular first, unless
/// the user picked a sort. The user's own filter stays as it is, so its button shows no dot for
/// this order.
#[must_use]
pub fn by_popularity(filter: &CardQueryBuilder) -> CardQueryBuilder {
    let mut dealt = filter.clone();
    if dealt.sort().is_none() {
        dealt.set_sort(CardSortKey::BestMatch);
    }
    dealt
}

/// Whether the pile deals the user's own suggested order, the one that can run out of
/// suggestions: [`SUGGESTED`] on, no picked sort, and decks to rank by.
#[must_use]
pub fn is_suggested_order(
    suggested: bool,
    filter: &CardQueryBuilder,
    deck_count: u32,
    ranked_by: Option<RankedBy>,
) -> bool {
    suggested && filter.sort().is_none() && deck_count > 0 && ranked_by == Some(RankedBy::Playstyle)
}

/// What [`SuggestionsEnd::check`] asks of the pile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndStep {
    /// Nothing.
    Wait,
    /// Ask for the next page now, to see whether it holds a suggestion.
    Ask,
    /// Raise [`SUGGESTIONS_SPENT`].
    Say,
}

/// A Commanders pile as [`SuggestionsEnd::check`] reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PileNow<'pile> {
    /// The reasons behind every card dealt.
    pub suggestions: &'pile [HttpCommanderSuggestion],
    /// How many cards the pile has dealt.
    pub dealt: usize,
    /// Whether there are no more to load.
    pub ended: bool,
}

/// Watches one Commanders pile for the end of its suggestions, to say so once.
///
/// The ranking spreads color identities, so commanders that are only popular deal among the
/// suggested ones: one on top doesn't mean the suggestions ran out. They have once nothing from
/// the top on shares a tag with the user's decks and either the pile has no more to load or a whole
/// page held none either: the next one, asked for from there, or the first of the pile.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SuggestionsEnd {
    said: bool,
    /// How many cards the pile had dealt when the page that decides it was asked for.
    asked_at: Option<usize>,
}

impl SuggestionsEnd {
    /// The same pile deals again, under another filter or order: what it said stays said.
    pub fn redealt(&mut self) {
        self.asked_at = Some(0);
    }

    /// What to do with the cards `ahead`, from the top one on, in the pile as it is `now`. A page
    /// that never comes changes nothing: the next check waits for it.
    pub fn check<'a>(
        &mut self,
        ahead: impl IntoIterator<Item = &'a Card>,
        now: PileNow<'_>,
    ) -> EndStep {
        let mut ahead = ahead.into_iter().peekable();
        if self.said || ahead.peek().is_none() {
            return EndStep::Wait;
        }
        let suggested: HashSet<Uuid> = now
            .suggestions
            .iter()
            .filter(|s| !s.reasons.tags.is_empty())
            .filter_map(|s| s.card.scryfall_data.oracle_id)
            .collect();
        if ahead.any(|card| {
            card.scryfall_data
                .oracle_id
                .is_some_and(|id| suggested.contains(&id))
        }) {
            self.asked_at = None;
            return EndStep::Wait;
        }
        if now.ended || self.asked_at.is_some_and(|at| now.dealt > at) {
            self.said = true;
            return EndStep::Say;
        }
        if self.asked_at.is_some() {
            return EndStep::Wait;
        }
        self.asked_at = Some(now.dealt);
        EndStep::Ask
    }
}

/// The oracle ids of `suggestions`, for the next page to leave out.
#[must_use]
pub fn oracle_ids(suggestions: &[HttpCommanderSuggestion]) -> Vec<Uuid> {
    suggestions
        .iter()
        .filter_map(|s| s.card.scryfall_data.oracle_id)
        .collect()
}

/// `saved` narrowed to the commanders that lead a deck in `door`'s format (Commander for
/// Suggested) by the format's commander rules, are legal in it where the door has a deck format,
/// as the deal asks the server for, and that `filter` matches. A filter that doesn't build
/// narrows by the format alone.
#[must_use]
pub fn maybeboard_matching(
    mut saved: Vec<Card>,
    filter: &CardQueryBuilder,
    door: Door,
) -> Vec<Card> {
    saved.retain(|card| may_deal(door, card));
    let format = match door {
        Door::Suggested => Format::Commander,
        Door::DeckCreation(format) => format,
    };
    let mut narrowed = door_filter(door, filter);
    narrowed.set_is_commander_in_format(format);
    let criteria = narrowed.build_criteria().or_else(|_| {
        let mut format_only = door_filter(door, &CardQueryBuilder::new());
        format_only.set_is_commander_in_format(format);
        format_only.build_criteria()
    });
    let matched: Vec<Card> = match criteria {
        Ok(criteria) => Cards::from(saved).matching(&criteria).into(),
        Err(_) => saved,
    };
    let unpriced = if filter.set_equals_any().is_some() {
        Unpriced::Last
    } else {
        Unpriced::LeftOut
    };
    let sort = filter.sort().map(|key| (key, filter.direction()));
    order(matched, sort, unpriced)
}

/// `cards` in the order the deal serves `sort` in, for the Maybe pile the device filters itself:
/// the cards the deal leaves out for the key are out (a power or toughness that isn't a number, no
/// price in any finish), unranked cards sort last both ways under EDHREC rank and best match,
/// best match is best first whatever the direction, and a tie goes by name, then oracle id.
/// Random shuffles. No sort keeps `cards` as they are.
///
/// The server's best match also lifts the 100 most-helmed commanders by their deck count, which
/// a saved card doesn't carry, so here it is the EDHREC rank alone. Names compare by their bytes,
/// not by the server's collation.
#[must_use]
pub fn deal_order(cards: Vec<Card>, sort: Option<(CardSortKey, SortDirection)>) -> Vec<Card> {
    order(cards, sort, Unpriced::LeftOut)
}

/// What a price sort does with the cards that have no price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unpriced {
    /// They are out.
    LeftOut,
    /// They go last in either direction, as the deal has them with a Set picked.
    Last,
}

/// [`deal_order`], a price sort treating the cards with no price as `unpriced` says.
fn order(
    cards: Vec<Card>,
    sort: Option<(CardSortKey, SortDirection)>,
    unpriced: Unpriced,
) -> Vec<Card> {
    let Some((key, direction)) = sort else {
        return cards;
    };
    let mut kept: Vec<Card> = cards
        .into_iter()
        .filter(|card| deal_keeps(key, &card.scryfall_data, unpriced))
        .collect();
    if key == CardSortKey::Random {
        return Cards::from(kept).sorted(key, direction).into();
    }
    kept.sort_by(|a, b| {
        let (a, b) = (&a.scryfall_data, &b.scryfall_data);
        deal_key_order(key, direction, a, b)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.oracle_id.cmp(&b.oracle_id))
    });
    kept
}

/// The price the deal ranks `data` on under `key`, in the finish the card is sold in: nonfoil, or
/// foil with no nonfoil price, or etched with neither. `None` with no price, or for a key that
/// isn't a price.
fn sold_price(key: CardSortKey, data: &ScryfallData) -> Option<f64> {
    let prices = &data.prices;
    let finishes = match key {
        CardSortKey::PriceUsd => [&prices.usd, &prices.usd_foil, &prices.usd_etched],
        CardSortKey::PriceEur => [&prices.eur, &prices.eur_foil, &prices.eur_etched],
        CardSortKey::PriceTix => [&prices.tix, &None, &None],
        CardSortKey::Name
        | CardSortKey::Cmc
        | CardSortKey::Power
        | CardSortKey::Toughness
        | CardSortKey::Rarity
        | CardSortKey::ReleasedAt
        | CardSortKey::EdhrecRank
        | CardSortKey::Random
        | CardSortKey::BestMatch
        | CardSortKey::CollectorNumber => return None,
    };
    let mut sold = finishes.into_iter().flatten();
    sold.find(|price| !price.is_empty())?.parse().ok()
}

/// Whether the deal keeps `data` under `key`: a stat sort needs a whole number, and a price sort a
/// price unless the cards without one go last.
fn deal_keeps(key: CardSortKey, data: &ScryfallData, unpriced: Unpriced) -> bool {
    let whole =
        |v: Option<&str>| v.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
    match key {
        CardSortKey::Power => whole(data.front_power()),
        CardSortKey::Toughness => whole(data.front_toughness()),
        CardSortKey::PriceUsd | CardSortKey::PriceEur | CardSortKey::PriceTix => {
            unpriced == Unpriced::Last || sold_price(key, data).is_some()
        }
        CardSortKey::Name
        | CardSortKey::Cmc
        | CardSortKey::Rarity
        | CardSortKey::ReleasedAt
        | CardSortKey::EdhrecRank
        | CardSortKey::Random
        | CardSortKey::BestMatch
        | CardSortKey::CollectorNumber => true,
    }
}

/// `a` against `b` on `key` alone, as the deal orders it.
fn deal_key_order(
    key: CardSortKey,
    direction: SortDirection,
    a: &ScryfallData,
    b: &ScryfallData,
) -> Ordering {
    let directed = |ord: Ordering, direction: SortDirection| match direction {
        SortDirection::Ascending => ord,
        SortDirection::Descending => ord.reverse(),
    };
    match key {
        CardSortKey::EdhrecRank | CardSortKey::BestMatch => {
            let direction = if key == CardSortKey::BestMatch {
                SortDirection::Ascending
            } else {
                direction
            };
            match (a.edhrec_rank, b.edhrec_rank) {
                (Some(a), Some(b)) => directed(a.cmp(&b), direction),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        }
        CardSortKey::PriceUsd | CardSortKey::PriceEur | CardSortKey::PriceTix => {
            match (sold_price(key, a), sold_price(key, b)) {
                (Some(a), Some(b)) => directed(a.total_cmp(&b), direction),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        }
        CardSortKey::Name
        | CardSortKey::Cmc
        | CardSortKey::Power
        | CardSortKey::Toughness
        | CardSortKey::Rarity
        | CardSortKey::ReleasedAt
        | CardSortKey::CollectorNumber
        | CardSortKey::Random => directed(key.compare(a, b), direction),
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::models::scryfall_data::colors::Color;
    use zwipe_core::domain::card::models::scryfall_data::rarity::Rarity;

    use super::*;

    #[test]
    fn the_ghost_holds_a_page_of_rows() {
        assert_eq!(u32::try_from(LIST_PAGE_ROWS).ok(), Some(LIST_PAGE));
    }

    fn ids(n: usize) -> Vec<Uuid> {
        (0..n).map(|_| Uuid::new_v4()).collect()
    }

    #[test]
    fn both_doors_leave_the_maybeboard_out_and_deck_creation_asks_in_its_format() {
        let filter = CardQueryBuilder::new();
        let suggested = next_page(Door::Suggested, &filter, &[], LIST_PAGE).unwrap();
        assert!(!suggested.keep_maybeboard);
        assert_eq!(suggested.format, None, "Commander, the server's default");
        let deck = next_page(Door::DeckCreation(Format::Brawl), &filter, &[], 25).unwrap();
        assert!(
            !deck.keep_maybeboard,
            "a saved commander is not dealt again"
        );
        assert_eq!(deck.format, Some(Format::Brawl));
        assert_eq!(deck.limit, 25);
    }

    #[test]
    fn deck_creation_deals_only_commanders_legal_in_its_format() {
        let mut filter = CardQueryBuilder::new();
        filter.set_legalities_contains_all(vec!["commander".to_owned()]);
        let brawl = door_filter(Door::DeckCreation(Format::Brawl), &filter);
        assert_eq!(
            brawl.legalities_contains_all(),
            Some(["commander".to_owned(), "brawl".to_owned()].as_slice()),
            "the format joins what the user asked for"
        );
        let page = next_page(
            Door::DeckCreation(Format::StandardBrawl),
            &CardQueryBuilder::new(),
            &[],
            25,
        )
        .unwrap();
        assert_eq!(
            page.filter.and_then(|q| q
                .criteria()
                .legalities_contains_all()
                .map(<[String]>::to_vec)),
            Some(vec!["standardbrawl".to_owned()]),
            "the server deals in the format's legality"
        );
        assert_eq!(
            door_filter(Door::Suggested, &CardQueryBuilder::new()).legalities_contains_all(),
            None,
            "Suggested has no deck format"
        );
        assert_eq!(
            brawl.is_commander_in_format(),
            Some(&Format::Brawl),
            "the same narrowing as every other commander pick (form::narrow_to_commanders)"
        );
    }

    #[test]
    fn a_next_page_leaves_out_what_was_dealt_instead_of_counting_an_offset() {
        let dealt = ids(3);
        let page = next_page(Door::Suggested, &CardQueryBuilder::new(), &dealt, LIST_PAGE).unwrap();
        assert_eq!(page.offset, 0);
        assert_eq!(page.exclude, dealt);
    }

    #[test]
    fn no_filter_sends_none_and_a_filter_goes_to_the_server() {
        let none = next_page(Door::Suggested, &CardQueryBuilder::new(), &[], LIST_PAGE).unwrap();
        assert_eq!(
            none.filter, None,
            "an empty query can't be built, so no filter is None"
        );
        let mut filter = CardQueryBuilder::new();
        filter.set_color_identity_equals(vec![Color::White, Color::Blue, Color::Red].into());
        let narrowed = next_page(Door::Suggested, &filter, &[], LIST_PAGE).unwrap();
        assert!(narrowed.filter.is_some(), "the server applies the filter");
    }

    #[test]
    fn a_session_that_dealt_the_server_s_exclude_cap_has_no_next_page() {
        let filter = CardQueryBuilder::new();
        assert!(next_page(Door::Suggested, &filter, &ids(MAX_DEAL_EXCLUDE - 1), 25).is_some());
        assert_eq!(
            next_page(Door::Suggested, &filter, &ids(MAX_DEAL_EXCLUDE), 25),
            None
        );
    }

    #[test]
    fn a_short_page_is_the_last() {
        assert!(is_last_page(3, 10));
        assert!(is_last_page(0, 10));
        assert!(!is_last_page(10, 10));
    }

    /// A commander named `name`, legal in Commander.
    fn commander(name: &str) -> Card {
        let mut card = crate::test_support::card(name);
        card.scryfall_data.type_line = Some("Legendary Creature — Goblin".to_owned());
        card.scryfall_data.power = Some("1".to_owned());
        card.scryfall_data.toughness = Some("1".to_owned());
        card
    }

    fn names(cards: &[Card]) -> Vec<&str> {
        cards
            .iter()
            .map(|c| c.scryfall_data.name.as_str())
            .collect()
    }

    #[test]
    fn the_maybe_pile_takes_the_filter_s_sort_both_ways() {
        let rarities = [
            ("Mythic", Rarity::Mythic),
            ("Common", Rarity::Common),
            ("Special", Rarity::Special),
            ("Rare", Rarity::Rare),
            ("Uncommon", Rarity::Uncommon),
        ];
        let saved: Vec<Card> = rarities
            .iter()
            .map(|(name, rarity)| {
                let mut card = commander(name);
                card.scryfall_data.rarity = *rarity;
                card
            })
            .collect();
        let mut filter = CardQueryBuilder::new();
        filter.set_sort(CardSortKey::Rarity);
        let door = Door::DeckCreation(Format::Commander);
        let up = maybeboard_matching(saved.clone(), &filter, door);
        assert_eq!(
            names(&up),
            ["Common", "Uncommon", "Rare", "Mythic", "Special"]
        );
        filter.set_direction(SortDirection::Descending);
        let down = maybeboard_matching(saved.clone(), &filter, door);
        assert_eq!(
            names(&down),
            ["Special", "Mythic", "Rare", "Uncommon", "Common"]
        );
        let unsorted = maybeboard_matching(saved, &CardQueryBuilder::new(), door);
        assert_eq!(
            names(&unsorted),
            ["Mythic", "Common", "Special", "Rare", "Uncommon"],
            "no sort keeps the saved order"
        );
    }

    #[test]
    fn a_stat_or_price_sort_leaves_out_what_the_deal_leaves_out() {
        let with = |name: &str, power: Option<&str>, usd: Option<&str>| {
            let mut card = crate::test_support::card(name);
            card.scryfall_data.power = power.map(str::to_owned);
            card.scryfall_data.prices.usd = usd.map(str::to_owned);
            card
        };
        let cards = vec![
            with("Star", Some("*"), Some("2.00")),
            with("Three", Some("3"), None),
            with("One", Some("1"), Some("")),
            with("None", None, Some("0.50")),
            with("Two", Some("2"), Some("9.00")),
        ];
        let power = deal_order(
            cards.clone(),
            Some((CardSortKey::Power, SortDirection::Descending)),
        );
        assert_eq!(
            names(&power),
            ["Three", "Two", "One"],
            "a power the server can't read as a number is out"
        );
        let usd = deal_order(
            cards,
            Some((CardSortKey::PriceUsd, SortDirection::Ascending)),
        );
        assert_eq!(
            names(&usd),
            ["None", "Star", "Two"],
            "no price, or an empty one, is out"
        );
    }

    #[test]
    fn a_price_sort_reads_the_finish_a_card_is_sold_in_and_a_picked_set_keeps_the_unpriced() {
        let sold = |name: &str, nonfoil: Option<&str>, foil: Option<&str>, etched: Option<&str>| {
            let mut card = commander(name);
            card.scryfall_data.set_name = "neo".to_owned();
            let prices = &mut card.scryfall_data.prices;
            prices.usd = nonfoil.map(str::to_owned);
            prices.usd_foil = foil.map(str::to_owned);
            prices.usd_etched = etched.map(str::to_owned);
            prices.eur = prices.usd.clone();
            prices.eur_foil = prices.usd_foil.clone();
            prices.eur_etched = prices.usd_etched.clone();
            prices.tix = nonfoil.map(str::to_owned);
            card
        };
        let saved = vec![
            sold("Unsold", None, None, None),
            sold("Foil only", Some(""), Some("10.00"), Some("1.00")),
            sold("Nonfoil", Some("9.00"), Some("0.10"), None),
            sold("Blank", Some(""), Some(""), Some("")),
            sold("Etched only", None, None, Some("2.00")),
        ];
        let door = Door::DeckCreation(Format::Commander);
        for key in [CardSortKey::PriceUsd, CardSortKey::PriceEur] {
            let mut filter = CardQueryBuilder::new();
            filter.set_sort(key);
            let sorted = |filter: &CardQueryBuilder| {
                let cards = maybeboard_matching(saved.clone(), filter, door);
                names(&cards).join(", ")
            };
            assert_eq!(sorted(&filter), "Etched only, Nonfoil, Foil only", "{key}");
            filter.set_direction(SortDirection::Descending);
            assert_eq!(sorted(&filter), "Foil only, Nonfoil, Etched only", "{key}");

            filter.set_set_equals_any(["neo"]);
            assert_eq!(
                sorted(&filter),
                "Foil only, Nonfoil, Etched only, Blank, Unsold",
                "{key} in a set"
            );
            filter.set_direction(SortDirection::Ascending);
            assert_eq!(
                sorted(&filter),
                "Etched only, Nonfoil, Foil only, Blank, Unsold",
                "{key} in a set"
            );
        }

        let mut tix = CardQueryBuilder::new();
        tix.set_sort(CardSortKey::PriceTix);
        let cards = maybeboard_matching(saved.clone(), &tix, door);
        assert_eq!(names(&cards), ["Nonfoil"]);
        tix.set_set_equals_any(["neo"]);
        let cards = maybeboard_matching(saved, &tix, door);
        assert_eq!(
            names(&cards),
            ["Nonfoil", "Blank", "Etched only", "Foil only", "Unsold"]
        );
    }

    #[test]
    fn a_stat_sort_reads_a_two_faced_cards_front_face() {
        let own = |name: &str, stat: &str| {
            let mut card = crate::test_support::card(name);
            card.scryfall_data.power = Some(stat.to_owned());
            card.scryfall_data.toughness = Some(stat.to_owned());
            card
        };
        let faced = |name: &str, front: &str, back: &str| {
            let mut card = crate::test_support::card(name);
            card.scryfall_data.card_faces =
                serde_json::from_value(serde_json::json!([
                    { "object": "card_face", "name": "Front", "mana_cost": "", "power": front, "toughness": front },
                    { "object": "card_face", "name": "Back", "mana_cost": "", "power": back, "toughness": back },
                ]))
                .unwrap();
            card
        };
        let cards = vec![
            own("Three", "3"),
            faced("Two // Nine", "2", "9"),
            faced("Star // Four", "*", "4"),
            own("One", "1"),
        ];
        for key in [CardSortKey::Power, CardSortKey::Toughness] {
            let sorted = deal_order(cards.clone(), Some((key, SortDirection::Ascending)));
            assert_eq!(names(&sorted), ["One", "Two // Nine", "Three"], "{key}");
        }
    }

    #[test]
    fn edhrec_and_best_match_put_unranked_last_and_best_match_ignores_direction() {
        let ranked = |name: &str, rank: Option<i32>| {
            let mut card = crate::test_support::card(name);
            card.scryfall_data.edhrec_rank = rank;
            card
        };
        let cards = vec![
            ranked("Unranked", None),
            ranked("Tenth", Some(10)),
            ranked("First", Some(1)),
        ];
        let up = deal_order(
            cards.clone(),
            Some((CardSortKey::EdhrecRank, SortDirection::Ascending)),
        );
        assert_eq!(names(&up), ["First", "Tenth", "Unranked"]);
        let down = deal_order(
            cards.clone(),
            Some((CardSortKey::EdhrecRank, SortDirection::Descending)),
        );
        assert_eq!(
            names(&down),
            ["Tenth", "First", "Unranked"],
            "unranked last both ways"
        );
        for direction in [SortDirection::Ascending, SortDirection::Descending] {
            let best = deal_order(cards.clone(), Some((CardSortKey::BestMatch, direction)));
            assert_eq!(
                names(&best),
                ["First", "Tenth", "Unranked"],
                "best first, whatever the direction"
            );
        }
    }

    #[test]
    fn a_tie_goes_by_name_then_oracle_id() {
        let cmc = |name: &str, cmc: f64| {
            let mut card = crate::test_support::card(name);
            card.scryfall_data.cmc = Some(cmc);
            card
        };
        let cards = vec![cmc("Bravo", 2.0), cmc("Alpha", 2.0), cmc("Charlie", 1.0)];
        for direction in [SortDirection::Ascending, SortDirection::Descending] {
            let sorted = deal_order(cards.clone(), Some((CardSortKey::Cmc, direction)));
            let tied: Vec<&str> = names(&sorted)
                .into_iter()
                .filter(|n| *n != "Charlie")
                .collect();
            assert_eq!(
                tied,
                ["Alpha", "Bravo"],
                "ties by name ascending either way"
            );
        }
    }

    #[test]
    fn only_a_popularity_ranking_gets_the_line() {
        assert_eq!(ranked_line(RankedBy::Popularity), Some(POPULAR_LINE));
        assert_eq!(ranked_line(RankedBy::Playstyle), None);
        assert_eq!(ranked_line(RankedBy::Unknown), None);
    }

    #[test]
    fn a_pauper_commander_deck_s_saved_pile_holds_uncommon_creatures_but_no_banned_one() {
        use zwipe_core::domain::card::scryfall_data::legalities::LegalityKind;

        let uncommon = |name: &str, legality| {
            let mut card = crate::test_support::card(name);
            card.scryfall_data.type_line = Some("Creature \u{2014} Drake".to_owned());
            card.scryfall_data.rarity = Rarity::Uncommon;
            card.scryfall_data.legalities.paupercommander = Some(legality);
            card
        };
        let drake = uncommon("Crackling Drake", LegalityKind::NotLegal);
        let banned = uncommon("Pradesh Gypsies", LegalityKind::Banned);
        assert_eq!(
            maybeboard_matching(
                vec![drake.clone(), banned],
                &CardQueryBuilder::new(),
                Door::DeckCreation(Format::PauperCommander)
            ),
            [drake]
        );
    }
}
