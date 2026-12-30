//! What the app already knows about a deck before its page loads, so the page's loading shape is
//! the deck's own: each deck's profile as a list, a save or its page last read it, and the cards
//! its page last featured. Kept in memory for the session.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_ui::screens::deck_cards;

/// The decks read so far.
static KNOWN: GlobalSignal<Known> = Signal::global(Known::default);

/// A deck as last read.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownDeck {
    /// The deck's profile.
    pub profile: DeckProfile,
    /// The names of the cards its page featured, `None` until the page has shown them.
    featured: Option<Vec<String>>,
    /// Whether it makes tokens, `None` until its page has read them.
    tokens: Option<bool>,
}

impl KnownDeck {
    /// Whether the deck's page holds the featured cards' place while it loads: as its page last
    /// showed them, else when the deck has a command zone card.
    #[must_use]
    pub fn holds_featured(&self) -> bool {
        deck_cards::holds_featured(Some(&self.profile), self.featured.as_ref().map(Vec::len))
    }

    /// Whether the deck's page holds the Command zone chip's place while it loads.
    #[must_use]
    pub fn holds_zone_chip(&self) -> bool {
        deck_cards::holds_zone_chip(Some(&self.profile))
    }

    /// Whether a page that shows the Tokens chip only for a deck that makes some holds its place
    /// while it loads: as its page last found, else as if it does.
    #[must_use]
    pub fn holds_tokens_chip(&self) -> bool {
        self.tokens.unwrap_or(true)
    }
}

/// The decks read so far, by id.
#[derive(Debug, Default)]
struct Known(HashMap<Uuid, KnownDeck>);

impl Known {
    /// Takes `profile` in place of the one held. The featured names go when the command zone
    /// changed, and a price the reply leaves out stays as last read.
    fn learn(&mut self, profile: &DeckProfile) {
        let mut profile = profile.clone();
        let mut featured = None;
        let mut tokens = None;
        if let Some(held) = self.0.remove(&profile.id) {
            let last = held.profile;
            tokens = held.tokens;
            if deck_cards::zone_requests(&last) == deck_cards::zone_requests(&profile) {
                featured = held.featured;
            }
            profile.total_price_usd = profile.total_price_usd.or(last.total_price_usd);
            profile.total_price_eur = profile.total_price_eur.or(last.total_price_eur);
            profile.total_price_tix = profile.total_price_tix.or(last.total_price_tix);
        }
        let known = KnownDeck {
            profile,
            featured,
            tokens,
        };
        self.0.insert(known.profile.id, known);
    }

    /// The deck `id` when it is `user`'s own.
    fn of(&self, id: Uuid, user: Uuid) -> Option<KnownDeck> {
        self.0
            .get(&id)
            .filter(|deck| deck.profile.user_id == user)
            .cloned()
    }
}

/// The last deck list read and the user it is for.
static LISTED: GlobalSignal<Option<(Uuid, Vec<DeckProfile>)>> = Signal::global(|| None);

/// Passes on a `reply` to a request for every deck `user` has, noting the decks when they came, so
/// a place whose own request failed can show them.
///
/// # Errors
///
/// The error `reply` holds, as it came.
pub fn note<E>(user: Uuid, reply: Result<Vec<DeckProfile>, E>) -> Result<Vec<DeckProfile>, E> {
    if let Ok(decks) = &reply {
        learn(decks);
        *LISTED.write() = Some((user, decks.clone()));
    }
    reply
}

/// Every deck `user` has as last read, if any place has read them. An effect that calls it runs
/// again with each new list.
#[must_use]
pub fn listed(user: Option<Uuid>) -> Option<Vec<DeckProfile>> {
    of_user(LISTED.read().as_ref(), user)
}

/// [`listed`] without following the lists still to come.
#[must_use]
pub fn peek_listed(user: Option<Uuid>) -> Option<Vec<DeckProfile>> {
    of_user(LISTED.peek().as_ref(), user)
}

/// The decks of `listed` when they are `user`'s.
fn of_user(
    listed: Option<&(Uuid, Vec<DeckProfile>)>,
    user: Option<Uuid>,
) -> Option<Vec<DeckProfile>> {
    listed
        .filter(|(owner, _)| Some(*owner) == user)
        .map(|(_, decks)| decks.clone())
}

/// How many decks were added or deleted from a page that may have gone since.
static ADDED: GlobalSignal<u32> = Signal::global(|| 0);

/// Tells the deck list on show, if any, that a deck was added, so it reads the decks again.
pub fn note_added() {
    let mut added = ADDED.write();
    *added = added.wrapping_add(1);
}

/// Tells the deck list on show, if any, that a deck was deleted, as [`note_added`] does for one
/// added.
pub fn note_deleted() {
    note_added();
}

/// Runs `on_added` for each deck [`note_added`] or [`note_deleted`] tells of while the calling component is up.
pub fn use_on_added(mut on_added: impl FnMut() + 'static) {
    let mut seen = use_signal(|| *ADDED.peek());
    use_effect(move || {
        let added = *ADDED.read();
        if added != *seen.peek() {
            seen.set(added);
            on_added();
        }
    });
}

/// Notes each of `decks` as a save or the deck's own page read it.
pub fn learn<'deck>(decks: impl IntoIterator<Item = &'deck DeckProfile>) {
    let mut known = KNOWN.write();
    for deck in decks {
        known.learn(deck);
    }
}

/// Notes the `names` of the cards the page of deck `id` features.
pub fn learn_featured(id: Uuid, names: Vec<String>) {
    if let Some(deck) = KNOWN.write().0.get_mut(&id) {
        deck.featured = Some(names);
    }
}

/// Notes whether deck `id` makes `tokens`, as its page read them.
pub fn learn_tokens(id: Uuid, tokens: bool) {
    if let Some(deck) = KNOWN.write().0.get_mut(&id) {
        deck.tokens = Some(tokens);
    }
}

/// The deck `id` as last read, when it is `user`'s own.
#[must_use]
pub fn known(id: Uuid, user: Option<Uuid>) -> Option<KnownDeck> {
    KNOWN.peek().of(id, user?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A deck of the user `user`, 40 of 100 cards at $12.50, led by a double-faced commander.
    pub(crate) fn deck(user: Uuid) -> KnownDeck {
        let profile = serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(), "name": "Sai Thopters", "user_id": user,
            "commander_id": Uuid::new_v4(), "commander_name": "Sai, Master Thopterist // Sai",
            "format": "commander", "card_count": 40, "total_price_usd": 12.5
        }))
        .expect("a deck's profile");
        KnownDeck {
            profile,
            featured: None,
            tokens: None,
        }
    }

    #[test]
    fn a_list_hears_only_of_decks_added_while_it_is_up() {
        thread_local! {
            static HEARD: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        }
        #[component]
        fn List() -> Element {
            use_on_added(|| HEARD.set(HEARD.get().saturating_add(1)));
            rsx! {}
        }
        fn settle(dom: &mut VirtualDom) {
            for _ in 0..4 {
                dom.process_events();
                dom.render_immediate_to_vec();
            }
        }
        let mut dom = VirtualDom::new(|| {
            // Added before the list mounts, so its own first read has it.
            use_hook(note_added);
            rsx! { List {} }
        });
        dom.rebuild_in_place();
        settle(&mut dom);
        assert_eq!(HEARD.get(), 0);
        for heard in [1, 2] {
            dom.in_scope(ScopeId::ROOT, note_added);
            settle(&mut dom);
            assert_eq!(HEARD.get(), heard);
        }
    }

    #[test]
    fn a_deck_holds_the_featured_place_by_its_zone_until_its_page_has_shown() {
        let user = Uuid::new_v4();
        let mut known = Known::default();
        let mut bare = deck(user).profile;
        bare.commander_id = None;
        bare.commander_name = None;
        known.learn(&bare);
        let held = known.of(bare.id, user).expect("known");
        assert!(!held.holds_featured(), "nothing to feature");
        known.0.get_mut(&bare.id).expect("held").featured = Some(vec!["Sol Ring".to_owned()]);
        let held = known.of(bare.id, user).expect("known");
        assert!(held.holds_featured(), "an MVP the page showed");
    }

    #[test]
    fn a_new_command_zone_drops_the_featured_names_and_a_missing_price_stays() {
        let user = Uuid::new_v4();
        let mut known = Known::default();
        let mut profile = deck(user).profile;
        known.learn(&profile);
        known.0.get_mut(&profile.id).expect("held").featured = Some(Vec::new());
        profile.total_price_usd = None;
        known.learn(&profile);
        let held = known.of(profile.id, user).expect("known");
        assert_eq!(held.profile.total_price_usd, Some(12.5));
        assert!(!held.holds_featured(), "the page showed none");
        profile.commander_id = Some(Uuid::new_v4());
        known.learn(&profile);
        let held = known.of(profile.id, user).expect("known");
        assert!(held.holds_featured());
    }

    #[test]
    fn a_deck_holds_the_show_chips_its_format_zone_and_tokens_call_for() {
        let user = Uuid::new_v4();
        let mut known = Known::default();
        let mut bare = deck(user).profile;
        known.learn(&bare);
        let held = known.of(bare.id, user).expect("known");
        assert!(held.holds_zone_chip() && held.holds_tokens_chip());
        bare.format = None;
        assert!(deck_cards::holds_zone_chip(Some(&bare)), "a commander");
        bare.commander_id = None;
        known.0.get_mut(&bare.id).expect("held").tokens = Some(false);
        known.learn(&bare);
        let held = known.of(bare.id, user).expect("known");
        assert!(!held.holds_zone_chip(), "no zone and no format with one");
        assert!(!held.holds_tokens_chip(), "a save keeps what the page read");
    }

    #[test]
    fn only_the_deck_s_owner_is_told_of_it() {
        let user = Uuid::new_v4();
        let mut known = Known::default();
        let profile = deck(user).profile;
        known.learn(&profile);
        assert!(known.of(profile.id, Uuid::new_v4()).is_none());
    }

    #[test]
    fn a_list_read_anywhere_is_there_for_its_user_and_a_failed_one_leaves_it() {
        let dom = VirtualDom::new(|| rsx! {});
        dom.in_runtime(|| {
            let user = Uuid::new_v4();
            assert_eq!(peek_listed(Some(user)), None);
            let decks = vec![deck(user).profile];
            assert!(note(user, Ok::<_, ()>(decks.clone())).is_ok());
            assert!(note(user, Err(())).is_err());
            assert_eq!(listed(Some(user)), Some(decks));
            assert_eq!(listed(Some(Uuid::new_v4())), None, "another user's");
            assert_eq!(listed(None), None, "signed out");
        });
    }
}
