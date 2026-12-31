//! The Add screen's view of its deck and the rules around its search: what the deck already holds, its card count, land and price running totals, the filter it starts from, and the messages a search answers with.

use std::collections::HashSet;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::colors::{Color, Colors};
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::deck_price;
use zwipe_core::domain::deck::{
    Board, Deck, DeckCard, DeckEntry, DeckProfile, Format, Quantity, TargetKind,
};
use zwipe_core::http::contracts::deck::HttpDeckCardSearch;

use crate::deck::drawer::{self, DeckDrawer, Verb};
use crate::deck_signals::{self, DeckFill, Level, land_count};
use crate::filter::seeded::Seeded;
use crate::filter::{AddContext, ensure_lands_excluded};
use crate::timing;

/// The deck as Add sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct AddDeck {
    /// The deck's ID.
    pub id: Uuid,
    /// The deck's format, if set.
    pub format: Option<Format>,
    /// The commander's combined color identity, when the format checks it.
    pub colors: Option<Colors>,
    /// Whether the deck has a commander.
    pub has_commander: bool,
    /// Oracle IDs on every board and in the command zone, which searches never serve.
    pub in_deck: HashSet<Uuid>,
    /// The maybeboard, which the Maybeboard source swipes.
    pub maybeboard: Vec<DeckEntry>,
    /// The deck's profile, which the Deck drawer reads.
    pub profile: DeckProfile,
    /// The main board with this screen's adds, which the counts and the Deck drawer's charts read.
    pub main: Vec<DeckEntry>,
    /// The command zone's cards.
    pub command_zone: Vec<Card>,
    /// The deck's own land target, which the toast uses, `None` when it is off; the format default only stops lands.
    pub land_target: Option<i32>,
    /// The deck's price target, if set.
    pub budget: Option<f64>,
    /// The currency the price and budget are in.
    pub currency: PriceCurrency,
}

impl AddDeck {
    /// The deck as Add sees it, read from the full deck.
    #[must_use]
    pub fn from_deck(deck: &Deck) -> Self {
        let profile = &deck.deck_profile;
        let in_deck: HashSet<Uuid> = deck
            .entries
            .iter()
            .map(|e| &e.card)
            .chain(&deck.command_zone_cards)
            .filter_map(|c| c.scryfall_data.oracle_id)
            .collect();
        let has_commander = profile.commander_id.is_some();
        let colors = identity_limit(deck);
        let currency = profile.price_target_currency.unwrap_or(PriceCurrency::Usd);
        Self {
            id: profile.id,
            format: profile.format,
            colors,
            has_commander,
            in_deck,
            maybeboard: deck
                .entries
                .iter()
                .filter(|e| e.deck_card.board.is_maybeboard())
                .cloned()
                .collect(),
            profile: profile.clone(),
            main: deck
                .entries
                .iter()
                .filter(|e| e.deck_card.board.is_active())
                .cloned()
                .collect(),
            command_zone: deck.command_zone_cards.clone(),
            land_target: profile.own_target(TargetKind::Lands).map(i32::from),
            budget: profile.price_target,
            currency,
        }
    }

    /// The main deck plus the command zone, counting copies, as the deck list counts it. The
    /// maybeboard and sideboard stay out.
    #[must_use]
    pub fn card_count(&self) -> i64 {
        drawer::card_count(&self.profile, &self.main)
    }

    /// Lands on the main board, counting copies.
    #[must_use]
    pub fn land_count(&self) -> i32 {
        land_count(&self.main)
    }

    /// The main board's and the command zone's price.
    #[must_use]
    pub fn total_price(&self) -> f64 {
        deck_price(&self.main, &self.command_zone, self.currency)
    }

    /// What the Deck drawer shows of this deck.
    #[must_use]
    pub fn drawer(&self) -> DeckDrawer {
        drawer::of_deck(Verb::AddTo, &self.profile, &self.main, &self.command_zone)
    }

    /// The card count against the format's fixed size, which the dock shows. `None` when the format has no fixed size.
    #[must_use]
    pub fn fill(&self) -> Option<DeckFill> {
        DeckFill::new(self.format, self.card_count())
    }

    /// Puts one `card` on the main deck, returning the warning when it fills the deck.
    pub fn count_in(&mut self, card: Card) -> Option<(Level, String)> {
        self.count_entry_in(entry(self.id, card, Board::Deck))
    }

    /// Moves `card` from the maybeboard to the main deck with every copy it holds there, returning
    /// the warning when that fills the deck. A card the main deck already holds isn't counted again.
    pub fn count_move_in(&mut self, card: &Card) -> Option<(Level, String)> {
        let id = card.scryfall_data.id;
        let kept = self
            .maybeboard
            .iter()
            .position(|e| e.card.scryfall_data.id == id)
            .map(|at| self.maybeboard.remove(at));
        if self.main.iter().any(|e| e.card.scryfall_data.id == id) {
            return None;
        }
        let mut moved = kept.unwrap_or_else(|| entry(self.id, card.clone(), Board::Deck));
        moved.deck_card.board = Board::Deck;
        self.count_entry_in(moved)
    }

    fn count_entry_in(&mut self, entry: DeckEntry) -> Option<(Level, String)> {
        let before = self.card_count();
        self.main.push(entry);
        deck_signals::full_crossing(self.format, before, self.card_count())
    }

    /// Moves `card` from the main deck back to the maybeboard, with the copies it came with. A card
    /// the maybeboard already holds only leaves the main deck.
    pub fn count_move_out(&mut self, card: Card) {
        let id = card.scryfall_data.id;
        let mut moved = self
            .count_out(&card)
            .unwrap_or_else(|| entry(self.id, card, Board::Maybeboard));
        moved.deck_card.board = Board::Maybeboard;
        if self
            .maybeboard
            .iter()
            .all(|e| e.card.scryfall_data.id != id)
        {
            self.maybeboard.push(moved);
        }
    }

    /// Takes the newest entry of `card` off the main deck and returns it, if it is there.
    pub fn count_out(&mut self, card: &Card) -> Option<DeckEntry> {
        let id = card.scryfall_data.id;
        self.main
            .iter()
            .rposition(|e| e.card.scryfall_data.id == id)
            .map(|at| self.main.remove(at))
    }

    /// Settles the main deck on one entry of `card`, which the server says the deck already holds:
    /// a second one goes, and a missing one is counted in. A card the maybeboard has is on neither
    /// count.
    pub fn count_held(&mut self, card: Card) {
        let oracle_id = card.scryfall_data.oracle_id;
        if oracle_id.is_none() {
            return;
        }
        let same = |e: &DeckEntry| e.card.scryfall_data.oracle_id == oracle_id;
        let wanted = usize::from(!self.maybeboard.iter().any(same));
        let counted = self.main.iter().filter(|e| same(e)).count();
        if counted < wanted {
            self.main.push(entry(self.id, card, Board::Deck));
        } else if counted > wanted
            && let Some(at) = self.main.iter().rposition(same)
        {
            self.main.remove(at);
        }
    }

    /// Whether the main board reached its land target, or the format's default when the deck sets none. Never when the target is off.
    #[must_use]
    pub fn lands_at_target(&self) -> bool {
        if self.profile.targets_off.contains(TargetKind::Lands) {
            return false;
        }
        self.land_target
            .or_else(|| self.format.and_then(|f| f.default_land_target()))
            .is_some_and(|target| self.land_count() >= target)
    }

    /// The deck facts Add's search filter is built from.
    #[must_use]
    pub fn context(&self) -> AddContext {
        AddContext {
            format: self.format,
            colors: self.colors.clone(),
            has_commander: self.has_commander,
            lands_at_target: self.lands_at_target(),
        }
    }

    /// Fills the deck context into a filter as the app does on load: synergy follows the commander unless the filter was remembered, lands stop at the target, and legality and commander colors fill in when the filter has none.
    pub fn seed(&self, filter: &mut CardQueryBuilder, remembered: bool) {
        if !remembered {
            filter.set_synergy(self.has_commander);
        }
        if self.lands_at_target() {
            ensure_lands_excluded(filter);
        }
        self.fill_legality(filter);
        self.fill_colors(filter);
    }

    /// Moves a remembered `filter` that Add last filled in as `last` onto the deck as it is now, and returns what to remember with it. What the user set stays, a legality or colors they cleared too until the deck's own change.
    #[must_use]
    pub fn reseed(&self, filter: &mut CardQueryBuilder, last: &Seeded) -> Seeded {
        let seeded = last.moved_to(self.context(), filter);
        if last.context.format != self.format {
            self.fill_legality(filter);
        }
        if last.context.colors != self.colors || filter.color_identity_equals().is_some() {
            self.fill_colors(filter);
        }
        seeded
    }

    fn fill_legality(&self, filter: &mut CardQueryBuilder) {
        if let Some(format) = self.format
            && filter.legalities_contains_any().is_none()
            && filter.legalities_contains_all().is_none()
        {
            filter.set_legalities_contains_any(vec![format.to_legality_key().to_owned()]);
        }
    }

    fn fill_colors(&self, filter: &mut CardQueryBuilder) {
        if filter.color_identity_equals().is_some() {
            // Exact colors are the user's, and the deck's beside them would match nothing.
            filter.unset_color_identity_within();
        } else if let Some(colors) = &self.colors
            && filter.color_identity_within().is_none()
        {
            filter.set_color_identity_within(colors.clone());
        }
    }

    /// Whether the deck holds a card with this oracle ID.
    #[must_use]
    pub fn holds(&self, card: &Card) -> bool {
        card.scryfall_data
            .oracle_id
            .is_some_and(|id| self.in_deck.contains(&id))
    }
}

/// One copy of `card` on `board` of the deck `deck_id`, in its default finish, as an add puts it.
#[must_use]
pub fn entry(deck_id: Uuid, card: Card, board: Board) -> DeckEntry {
    DeckEntry {
        deck_card: DeckCard {
            deck_id,
            scryfall_data_id: card.scryfall_data.id,
            oracle_id: card.scryfall_data.oracle_id.unwrap_or_default(),
            quantity: Quantity::one(),
            board,
            mvp_at: None,
            flagged: false,
            finish: CardFinish::default_for(&card.scryfall_data),
        },
        card,
    }
}

/// The colors a card must stay within to belong in `deck`: its command zone's identity when the
/// deck has a commander and its format checks color identity, else `None` (any colors).
#[must_use]
pub fn identity_limit(deck: &Deck) -> Option<Colors> {
    let profile = &deck.deck_profile;
    profile
        .format
        .filter(|f| f.checks_color_identity() && profile.commander_id.is_some())
        .map(|_| commander_identity(deck))
}

/// The combined, sorted color identity of the commander, partner and background.
fn commander_identity(deck: &Deck) -> Colors {
    let profile = &deck.deck_profile;
    let zone = [
        profile.commander_id,
        profile.partner_commander_id,
        profile.background_id,
    ];
    let mut colors: Vec<Color> = deck
        .command_zone_cards
        .iter()
        .filter(|c| zone.contains(&Some(c.scryfall_data.id)))
        .flat_map(|c| c.scryfall_data.color_identity.iter().copied())
        .collect();
    colors.sort();
    colors.dedup();
    colors.into()
}

/// The filter as Add sends it: no tokens, a page of 25, always from the top.
#[must_use]
pub fn normalized(filter: &CardQueryBuilder) -> CardQueryBuilder {
    let mut b = filter.clone();
    b.set_is_token(false)
        .set_limit(timing::PAGE_SIZE)
        .set_offset(0);
    b
}

/// The printing IDs from where the server says related cards begin.
#[must_use]
pub fn related_ids(page: &HttpDeckCardSearch) -> HashSet<Uuid> {
    page.related_from
        .and_then(|from| page.cards.get(from..))
        .unwrap_or_default()
        .iter()
        .map(|c| c.card_profile.scryfall_data_id)
        .collect()
}

/// The line under an empty search's "No cards match your filters" when Synergy was on: why Synergy may be
/// the reason. `warming` is a search that ran without Synergy because its scores are not ready.
#[must_use]
pub fn synergy_note(synergy: bool, warming: bool) -> Option<&'static str> {
    match (synergy, warming) {
        (false, _) => None,
        (true, true) => Some("Synergy is warming up, so all cards were searched"),
        (true, false) => Some("Synergy is on"),
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::search_card::card_type::CardType;
    use zwipe_core::domain::deck::Board;

    use super::*;
    use crate::test_support::{card, deck, deck_profile};

    #[test]
    fn the_count_is_the_main_deck_and_command_zone_and_warns_on_filling() {
        let mut profile = deck_profile("Count");
        profile.format = Some(Format::Commander);
        profile.commander_id = Some(uuid::Uuid::new_v4());
        let mut d = deck(
            profile,
            vec![card("Elf"), card("Bear"), card("Maybe"), card("Side")],
        );
        d.entries[0].deck_card.quantity = zwipe_core::domain::deck::Quantity::new(97).unwrap();
        d.entries[2].deck_card.board = Board::Maybeboard;
        d.entries[3].deck_card.board = Board::Sideboard;
        let mut add = AddDeck::from_deck(&d);
        assert_eq!(add.card_count(), 99, "97 + 1 on the main deck, 1 commander");
        assert_eq!(add.fill().map(|f| f.label()).as_deref(), Some("99/100"));
        let (elf, bear) = (card("Elf 2"), card("Bear 2"));
        assert_eq!(
            add.count_in(elf.clone()).map(|(_, text)| text).as_deref(),
            Some("Deck is full: 100/100")
        );
        assert_eq!(
            add.count_in(bear.clone()),
            None,
            "over the size, no second toast"
        );
        add.count_out(&elf);
        add.count_out(&bear);
        add.count_out(&card("Never added"));
        assert_eq!(add.card_count(), 99);

        let mut open = d.clone();
        open.deck_profile.format = Some(Format::Modern);
        assert_eq!(AddDeck::from_deck(&open).fill(), None, "no fixed size");
    }

    fn commander_context() -> AddContext {
        AddContext {
            format: Some(Format::Commander),
            ..AddContext::default()
        }
    }

    /// A card legal in Pauper and banned in Commander.
    fn pauper_only_card() -> Card {
        use zwipe_core::domain::card::scryfall_data::legalities::LegalityKind;
        let mut c = card("Pauper Only");
        c.scryfall_data.legalities.pauper = Some(LegalityKind::Legal);
        c.scryfall_data.legalities.commander = Some(LegalityKind::Banned);
        c
    }

    #[test]
    fn another_format_picked_beside_the_deck_format_is_a_filter() {
        let ctx = commander_context();
        let mut b = CardQueryBuilder::default();
        b.set_legalities_contains_any(["commander", "pauper"]);
        assert!(ctx.shows_dot(&b), "Commander + Pauper is a filter");
        assert!(b.has_search_intent(Some(Format::Commander)));
        let mut own = CardQueryBuilder::default();
        own.set_legalities_contains_any(["commander"]);
        assert!(!ctx.shows_dot(&own), "the deck's own format is the default");
    }

    #[test]
    fn an_any_pick_widens_the_deck_format() {
        let mut own = CardQueryBuilder::default();
        own.set_legalities_contains_any(["commander"]);
        let query = normalized(&own).build().unwrap();
        assert!(
            !query.criteria().matches(&pauper_only_card()),
            "the deck's format alone keeps a Commander-banned card out"
        );
        let mut b = CardQueryBuilder::default();
        b.set_legalities_contains_any(["commander", "pauper"]);
        let query = normalized(&b).build().unwrap();
        assert!(
            query.criteria().matches(&pauper_only_card()),
            "Commander + Pauper lets a Pauper card in; the deck only warns"
        );
    }

    fn commander_deck() -> Deck {
        let mut commander = card("Commander");
        commander.scryfall_data.color_identity = vec![Color::Green, Color::Blue].into();
        let mut spell = card("Spell");
        spell.scryfall_data.color_identity = vec![Color::Red].into();
        let mut profile = deck_profile("Simic");
        profile.commander_id = Some(commander.scryfall_data.id);
        profile.signature_spell_id = Some(spell.scryfall_data.id);
        profile.format = Some(Format::Commander);
        let mut maybe = card("Maybe");
        maybe.scryfall_data.type_line = Some("Land".to_owned());
        let mut d = deck(profile, vec![card("Main"), maybe]);
        d.entries[1].deck_card.board = Board::Maybeboard;
        d.command_zone_cards = vec![commander, spell];
        d
    }

    #[test]
    fn a_commander_deck_seeds_synergy_legality_and_colors() {
        let d = commander_deck();
        let add = AddDeck::from_deck(&d);
        assert!(add.has_commander);
        assert_eq!(add.in_deck.len(), 4, "boards and command zone");
        assert_eq!(add.maybeboard.len(), 1);
        assert_eq!(add.land_count(), 0, "maybeboard lands do not count");
        assert_eq!(
            add.colors.as_deref(),
            Some(&[Color::Blue, Color::Green][..])
        );

        let mut filter = CardQueryBuilder::default();
        add.seed(&mut filter, false);
        assert!(filter.synergy());
        assert_eq!(
            filter.legalities_contains_any(),
            Some(&["commander".to_owned()][..])
        );
        assert!(filter.color_identity_within().is_some());
        assert_eq!(filter.card_type_excludes_any(), None);

        let mut all = CardQueryBuilder::default();
        all.set_legalities_contains_all(["modern", "pioneer"]);
        add.seed(&mut all, false);
        assert_eq!(
            all.legalities_contains_any(),
            None,
            "an All pick is not narrowed by the deck's format"
        );

        let mut remembered = CardQueryBuilder::default();
        add.seed(&mut remembered, true);
        assert!(
            !remembered.synergy(),
            "a remembered filter keeps its toggle"
        );
    }

    #[test]
    fn a_land_target_that_is_off_never_holds_lands_back() {
        let mut deck = commander_deck();
        deck.deck_profile.land_target = Some(0);
        assert!(AddDeck::from_deck(&deck).lands_at_target());
        deck.deck_profile.targets_off = [zwipe_core::domain::deck::TargetKind::Lands]
            .into_iter()
            .collect();
        let add = AddDeck::from_deck(&deck);
        assert!(!add.lands_at_target());
        assert_eq!(add.land_target, None, "and the toast has no number");
    }

    #[test]
    fn lands_stop_at_the_deck_target_or_the_format_default() {
        let mut add = AddDeck::from_deck(&commander_deck());
        let land = |n: usize| {
            let mut c = card(&format!("Forest {n}"));
            c.scryfall_data.type_line = Some("Basic Land".to_owned());
            c
        };
        let default = Format::Commander.default_land_target().unwrap();
        for n in 0..default {
            let _ = add.count_in(land(usize::try_from(n).unwrap()));
        }
        assert!(add.lands_at_target(), "the format's default stands in");
        add.land_target = Some(40);
        assert!(!add.lands_at_target());
        for n in default..40 {
            let _ = add.count_in(land(usize::try_from(n).unwrap()));
        }
        let mut filter = CardQueryBuilder::default();
        add.seed(&mut filter, true);
        assert_eq!(filter.card_type_excludes_any(), Some(&[CardType::Land][..]));
    }

    #[test]
    fn the_charts_and_price_follow_adds_and_their_undos() {
        let mut add = AddDeck::from_deck(&commander_deck());
        assert_eq!(add.drawer().name, "Simic");
        assert_eq!(add.drawer().verb, Verb::AddTo);
        assert_eq!(add.drawer().zone[0].role, "Commander");
        let mut forest = card("Forest");
        forest.scryfall_data.type_line = Some("Basic Land".to_owned());
        forest.scryfall_data.prices.usd = Some("0.25".to_owned());
        let (lands, price) = (add.drawer().metrics.land_count, add.total_price());
        let _ = add.count_in(forest.clone());
        assert_eq!(add.drawer().metrics.land_count, lands + 1);
        assert!((add.total_price() - price - 0.25).abs() < 1e-9);
        add.count_out(&forest);
        assert_eq!(add.drawer().metrics.land_count, lands);
        assert!((add.total_price() - price).abs() < 1e-9);
    }

    #[test]
    fn a_pile_has_no_context() {
        let add = AddDeck::from_deck(&deck(deck_profile("Pile"), Vec::new()));
        assert!(!add.lands_at_target());
        let mut filter = CardQueryBuilder::default();
        add.seed(&mut filter, false);
        assert!(!filter.has_search_intent(add.format));
        assert!(!add.context().serves(&filter));
    }

    #[test]
    fn related_ids_start_where_the_server_says() {
        let cards = vec![card("A"), card("B"), card("C")];
        let page = HttpDeckCardSearch {
            cards: cards.clone(),
            synergy_applied: true,
            related_from: Some(1),
        };
        let ids = related_ids(&page);
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&cards[2].scryfall_data.id));
        assert!(
            related_ids(&HttpDeckCardSearch {
                related_from: None,
                ..page
            })
            .is_empty()
        );
    }

    #[test]
    fn the_synergy_note_says_why_synergy_found_nothing() {
        assert_eq!(synergy_note(false, true), None);
        assert_eq!(synergy_note(true, false), Some("Synergy is on"));
        assert_eq!(
            synergy_note(true, true),
            Some("Synergy is warming up, so all cards were searched")
        );
    }

    #[test]
    fn the_search_asks_for_one_page_of_non_tokens() {
        let b = normalized(&CardQueryBuilder::default());
        assert_eq!((b.limit(), b.offset(), b.is_token()), (25, 0, Some(false)));
    }
}
