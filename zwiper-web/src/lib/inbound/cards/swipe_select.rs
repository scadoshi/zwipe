//! Swipe select: swipe through commanders to pick one, as a full-window
//! overlay over the screen that opened it.
//!
//! A host mounts [`SwipeSelect`] once, beside its frame, and opens it with
//! its `open` signal. It stays mounted while closed, so a reopen picks up
//! where the user left off. For the commander maybeboard:
//!
//! ```ignore
//! SwipeSelect {
//!     open: swipe_open,
//!     mode: SwipeMode::Commander(Format::Commander),
//!     exclude_oracle_ids: saved_ids,     // a ReadSignal<HashSet<Uuid>>
//!     starts_deck: true,                 // the hint says a pick starts a deck
//!     on_select: move |card: Card| { swipe_open.set(false); create_with(card); },
//!     on_close: move |()| swipe_open.set(false),
//! }
//! ```
//!
//! [`SwipeMode::Commander`] deals commanders most played first through
//! `search_commanders`, leaving out `exclude_oracle_ids`; the deck form's
//! [`SwipeMode::Partner`], [`SwipeMode::Background`] and
//! [`SwipeMode::SignatureSpell`] deal the same way for their slot, the last
//! within the `commander` prop's colors. [`SwipeMode::Commanders`] deals
//! the merged commander ranking through `deal_commanders` instead, for its
//! door: Commanders' Suggested list, or deck creation's commander slot. It
//! starts from the host's `start_filter` on every open, and a next page
//! leaves out what it already dealt.
//!
//! Right picks (`on_select`), left skips (a week's dismissal when dealing
//! the merged ranking), up saves to the commander maybeboard (not for a background or a
//! signature spell), down undoes. The card drags,
//! the arrow keys swipe, and four buttons under the card do the same.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use components::icons::{DockIcon, REFRESH};
use components::keys::{use_page_keys_through, use_undo_key};
use components::swipe_stack::{
    Swipe, SwipeControl, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    BackArrow, CardGhost, DockButtonGhost, DockEye, DockFilter, FromRow, LastRow, MAYBEBOARD,
    MeldSource, Mounted, PageHeader, PanelSide, PileEnd, PrintingsFace, ScreenLoadFailed,
    ScreenTitle, SuggestedBolt, SwipePanel, TOAST_QUICK, open_on_shown_face, spawn_write_in_order,
    turn_face, use_details_eye, use_kept, use_kept_open, use_mounted, use_overlay_back,
    use_title_in_header,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::deck::format::Format;
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_core::http::contracts::suggestions::{HttpCommanderSuggestion, RankedBy};
use zwipe_ui::commander::deal::{self, Door, EndStep, PileNow, SUGGESTIONS_SPENT, SuggestionsEnd};
use zwipe_ui::commander::maybeboard;
use zwipe_ui::deck::form::{self, Slot};
use zwipe_ui::filter;
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::generation::Generation;
use zwipe_ui::hint::SwipeSelectMode;
use zwipe_ui::screens::add_cards::Source;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::swipe_select::{
    LOAD_FAILED, NO_OATHBREAKER, NOT_SAVED, SUGGESTED_HEADER, empty_pile_line, filter_lit,
    save_failed,
};
use zwipe_ui::stack::{CardStack, Direction, NO_CARDS_LEFT, StackAction};
use zwipe_ui::stores::undo::UNDO_FAILED;
use zwipe_ui::telemetry::vocabulary::component;
use zwipe_ui::timing::{LOAD_MORE_AT, PAGE_SIZE};

use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::otag::{OtagExamplesOpen, use_describe_tag};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_confirm::use_swipe_confirm;
use crate::inbound::cards::swipe_screen::{SwipeBottomRow, SwipeScreenBody};
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, SwipeSelectHint, open_and_record_hint};
use crate::inbound::chrome::shortcuts::{
    self, SELECT_LABELS, SUGGESTED_LABELS, Shortcut, ShortcutsScreen,
};
use crate::inbound::chrome::shortcuts_sheet::{use_global_keys, use_offer_shortcuts};
use crate::inbound::screens::deck::cards::{SwipeDetailsGhost, SwipeDetailsPanel};
use crate::inbound::shell::use_overlay_nav;
use crate::inbound::telemetry;

/// The open sheet whose keys still reach the screen, and those keys: `v` through the details
/// drawer turns the card, as on deck Add.
const SWIPE_KEYS_THROUGH: (&str, &[&str; 8]) = (DETAILS_DRAWER_CLASS, &THROUGH_DRAWER_KEYS);

/// Pages of commanders the search keeps pulling when the host's exclusions
/// empty a page, before it waits for the next swipe.
const EXCLUDED_PAGE_RETRIES: usize = 4;

/// What a Swipe select deals. A host keys the overlay by its mode's inputs
/// (the format, the commander), so a change deals a fresh pile while an
/// unchanged reopen keeps the old one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeMode {
    /// Commanders legal in the format, most played first.
    Commander(Format),
    /// Partner commanders, for the deck form's Partner slot.
    Partner,
    /// Backgrounds, for the deck form's Background slot.
    Background,
    /// Signature spells within the `commander` prop's colors.
    SignatureSpell,
    /// The merged commander ranking for this door, paged by the server.
    Commanders(Door),
}

impl SwipeMode {
    /// The deck form slot this mode fills and the format it searches in,
    /// for zwipe-ui's query; `None` for the merged ranking, which isn't a search.
    fn slot(self) -> Option<(Slot, Option<Format>)> {
        match self {
            Self::Commander(format) => Some((Slot::Commander, Some(format))),
            Self::Partner => Some((Slot::Partner, None)),
            Self::Background => Some((Slot::Background, None)),
            Self::SignatureSpell => Some((Slot::SignatureSpell, None)),
            Self::Commanders(_) => None,
        }
    }

    /// Whether the cards it deals lead a Commander deck, so their stats show As a commander.
    const fn leads(self) -> bool {
        match self {
            Self::Commander(_) | Self::Partner | Self::Commanders(_) => true,
            Self::Background | Self::SignatureSpell => false,
        }
    }

    /// The door whose merged ranking the mode deals, if it deals one.
    fn door(self) -> Option<Door> {
        match self {
            Self::Commanders(door) => Some(door),
            Self::Commander(_) | Self::Partner | Self::Background | Self::SignatureSpell => None,
        }
    }

    /// The word a right swipe picks, as zwipe-ui's slot names it.
    fn noun(self) -> &'static str {
        match (self.slot(), self.door()) {
            (Some((slot, format)), _) => slot.noun(format),
            (None, Some(Door::DeckCreation(format))) => Slot::Commander.noun(Some(format)),
            (None, Some(Door::Suggested) | None) => "commander",
        }
    }

    /// Whether up saves to the commander maybeboard: commanders and
    /// partners, which can lead a deck.
    fn saves_up(self) -> bool {
        !matches!(self, Self::Background | Self::SignatureSpell)
    }
}

/// A swipe that moved the pile on, so undo can reverse it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectSwipe {
    /// Left: nothing saved.
    Skip,
    /// Up, saving nothing: the card had no oracle id.
    UnsavedUp,
    /// Up: saved this oracle to the commander maybeboard.
    Maybe(Uuid),
    /// Left on the merged ranking: dismissed this oracle for a week.
    Dismissed(Uuid),
}

impl StackAction for SelectSwipe {
    fn exited(&self) -> Direction {
        match self {
            Self::Skip | Self::Dismissed(_) => Direction::Left,
            Self::Maybe(_) | Self::UnsavedUp => Direction::Up,
        }
    }
}

/// What a pile's saves share with the page Back opens, which starts from a copy of the pile.
#[derive(Default)]
struct Kept {
    /// Commanders a Save found already on the maybeboard, or couldn't check: Undo takes back only
    /// what the pile added, so it leaves these rows.
    held: RefCell<HashSet<Uuid>>,
    /// The page last showing the pile.
    page: Cell<Option<(Signal<CardStack<SelectSwipe>>, Mounted)>>,
    /// Cards whose save was refused with no page up, for the next one.
    late: RefCell<Vec<Card>>,
}

impl Kept {
    /// Makes `stack`'s page the one that takes the pile's refused saves, starting with those that
    /// came while none was up.
    fn show(&self, stack: Signal<CardStack<SelectSwipe>>, mounted: Mounted) {
        self.page.set(Some((stack, mounted)));
        for card in self.late.take() {
            self.refuse(card);
        }
    }

    /// Brings `card`, whose save was refused, back on top of the pile, or holds it for the page
    /// Back opens.
    fn refuse(&self, card: Card) {
        match self.page.get().filter(|(_, mounted)| mounted.get()) {
            Some((mut stack, _)) => unsave(&mut stack.write(), card),
            None => self.late.borrow_mut().push(card),
        }
    }
}

/// Takes the save of `card` out of the swipes and puts the card back on top for another try. Does
/// nothing when the save was undone or the pile dealt again.
fn unsave(stack: &mut CardStack<SelectSwipe>, card: Card) {
    let mut dropped = false;
    stack.retain_swiped(|swiped, action| {
        let failed = !dropped
            && swiped.scryfall_data.id == card.scryfall_data.id
            && matches!(action, SelectSwipe::Maybe(_));
        dropped |= failed;
        !failed
    });
    if dropped {
        stack.insert_current(card);
    }
}

/// Takes the newest swipe off `stack` and steps back to its card, which comes back from the
/// side it left by. `None` with nothing to undo, or when the swiped card is gone, which keeps
/// the swipe.
fn undo_step(stack: &mut CardStack<SelectSwipe>) -> Option<SelectSwipe> {
    let action = stack.pop_action()?;
    if !stack.step_back(&action) {
        stack.record(action);
        return None;
    }
    stack.prime_entering(action.exited());
    Some(action)
}

/// The page at `offset` for `mode`: zwipe-ui's slot query over the user's
/// `filter`, with no tokens and a page at a time. With no sort chosen the
/// server serves its most-played order.
/// A signature spell needs the commander whose colors bound it.
fn page_query(
    mode: SwipeMode,
    filter: &CardQueryBuilder,
    commander: Option<&Card>,
    offset: u32,
) -> Option<CardQuery> {
    let (slot, format) = mode.slot()?;
    if slot == Slot::SignatureSpell && commander.is_none() {
        return None;
    }
    form::swipe_query(filter, slot, format, commander, offset).ok()
}

/// The line in place of the card when `mode` deals nothing until a `commander` is picked: a signature
/// spell's colors come from its oathbreaker.
fn no_commander_line(mode: SwipeMode, commander: Option<&Card>) -> Option<&'static str> {
    (mode == SwipeMode::SignatureSpell && commander.is_none()).then_some(NO_OATHBREAKER)
}

/// `cards` without the ones `mode`'s slot can't take: banned in the format on the commander pile, or
/// on the partner pile the ones the chosen commander cannot pair with.
fn slot_legal(mode: SwipeMode, commander: Option<&Card>, cards: Vec<Card>) -> Vec<Card> {
    match (mode, commander) {
        (SwipeMode::Commander(format), _) => form::legal_commanders(format, cards),
        (SwipeMode::Partner, Some(commander)) => form::legal_partners(commander, cards),
        _ => cards,
    }
}

/// Whether a card is one of the host's exclusions.
fn excluded(card: &Card, ids: &HashSet<Uuid>) -> bool {
    card.scryfall_data
        .oracle_id
        .is_some_and(|oracle_id| ids.contains(&oracle_id))
}

/// The oracle ids a next page of the merged ranking leaves out: the pile's cards and the host's
/// exclusions.
fn dealt_ids(stack: &CardStack<SelectSwipe>, host: &HashSet<Uuid>) -> Vec<Uuid> {
    stack
        .cards()
        .iter()
        .filter_map(|c| c.scryfall_data.oracle_id)
        .chain(host.iter().copied())
        .collect()
}

/// The Commanders pile's bolt, and what tells that its suggestions ran out, kept while the overlay
/// is closed.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Suggested {
    /// Whether the bolt is lit: the pile deals the suggested order, or popularity's while off.
    on: Signal<bool>,
    /// What the pile's last page was ranked by.
    ranked_by: Signal<Option<RankedBy>>,
    end: Signal<SuggestionsEnd>,
}

impl Suggested {
    /// The user's `filter` as `mode` deals it: by popularity on the Commanders pile with the bolt
    /// off.
    fn dealt_filter(self, mode: SwipeMode, filter: &CardQueryBuilder) -> CardQueryBuilder {
        if has_bolt(mode) && !*self.on.peek() {
            deal::by_popularity(filter)
        } else {
            filter.clone()
        }
    }
}

/// Whether `mode`'s dock has the Suggested bolt: the Commanders screen's pile alone.
fn has_bolt(mode: SwipeMode) -> bool {
    mode.door() == Some(Door::Suggested)
}

/// One page of `door`'s merged ranking under `filter`, leaving out `dealt`: `Ok(None)` once the
/// session has dealt as many as the server reads, and `Err(())` when the request failed (logged
/// quietly; the pile just stops growing).
async fn deal_page(
    authed: Authed,
    door: Door,
    filter: &CardQueryBuilder,
    dealt: Vec<Uuid>,
    mut ranked_by: Signal<Option<RankedBy>>,
) -> Result<Option<Vec<HttpCommanderSuggestion>>, ()> {
    let Some(request) = deal::next_page(door, filter, &dealt, PAGE_SIZE) else {
        return Ok(None);
    };
    authed
        .run_quiet("swipe_select_deal", |c, s| async move {
            c.deal_commanders(request, &s).await
        })
        .await
        .map(|page| {
            ranked_by.set(Some(page.ranked_by));
            Some(page.suggestions)
        })
        .ok_or(())
}

/// A Maybe load: how many commanders are saved, and the ones `filter` and the door's format let
/// through. `Err(())` when it didn't load.
type MaybeReply = Result<(usize, Vec<Card>), ()>;

/// The user's commander maybeboard under `filter` for `door`, matched on the device: `Err(())`
/// when it didn't load (logged quietly; the caller says so).
async fn maybeboard_pile(authed: Authed, filter: &CardQueryBuilder, door: Door) -> MaybeReply {
    let saved = authed
        .run_quiet("swipe_select_maybeboard", |c, s| async move {
            c.fetch_commander_maybeboard(&s).await
        })
        .await
        .ok_or(())?;
    let count = saved.len();
    Ok((count, deal::maybeboard_matching(saved, filter, door)))
}

/// The line Maybe's empty card carries, as the commander maybeboard's own list words it: the
/// failed load, nothing saved, or saved commanders none of which pass. `None` with cards to swipe.
fn maybe_note(reply: &MaybeReply) -> Option<&'static str> {
    maybeboard::pile_note(
        reply
            .as_ref()
            .ok()
            .map(|(saved, matched)| (*saved, matched.len())),
    )
}

/// The swipes `mode` takes from `source`, and whether left skips a commander for a week: the
/// maybeboard's commanders are saved already, so up saves nothing there and left only passes one
/// by.
fn swipes(mode: SwipeMode, source: Option<Source>) -> (Vec<Swipe>, bool) {
    let on_maybe = source == Some(Source::Maybeboard);
    let dismisses = mode.door().is_some() && !on_maybe;
    let allowed = if mode.saves_up() && !on_maybe {
        vec![Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down]
    } else {
        vec![Swipe::Left, Swipe::Right, Swipe::Down]
    };
    (allowed, dismisses)
}

/// Lands a deal's reply on the pile: the first page replaces it, a next one joins it; a short
/// page, or none left to ask for, ends the pile.
fn land_deal(pile: &Pile, reply: Result<Option<Vec<HttpCommanderSuggestion>>, ()>, first: bool) {
    let Pile {
        mut stack,
        mut suggestions,
        mut exhausted,
        mut searched,
        mut failed,
        ..
    } = *pile;
    let page = match reply {
        Ok(Some(page)) => page,
        Ok(None) => {
            exhausted.set(true);
            failed.set(false);
            return;
        }
        Err(()) => {
            failed.set(true);
            return;
        }
    };
    searched.set(true);
    failed.set(false);
    exhausted.set(deal::is_last_page(page.len(), PAGE_SIZE));
    let cards: Vec<Card> = page.iter().map(|s| s.card.clone()).collect();
    if first {
        stack.write().replace(cards);
    } else {
        stack.write().append(cards);
    }
    suggestions.write().extend(page);
}

/// Takes the cards `door` may not deal off the pile ahead. It runs after [`land_deal`], which reads
/// the page's full length to tell whether it was the last.
fn drop_banned(pile: &Pile, door: Door) {
    let mut stack = pile.stack;
    stack
        .write()
        .retain_ahead(|card| deal::may_deal(door, card));
}

/// The pile and where the user is in it, kept while the overlay is closed.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pile {
    stack: Signal<CardStack<SelectSwipe>>,
    suggestions: Signal<Vec<HttpCommanderSuggestion>>,
    deck_count: Signal<u32>,
    offset: Signal<u32>,
    exhausted: Signal<bool>,
    loading: Signal<bool>,
    loading_more: Signal<bool>,
    /// Whether the search's first page has landed since the last deal.
    searched: Signal<bool>,
    /// Whether the last search, deal or Maybe load failed, its first page or a next one: with no
    /// card left to show, the pile says so with a Retry in place of its ghost.
    failed: Signal<bool>,
    loads: Signal<Generation>,
    /// The line Maybe's empty card carries since its last load ([`maybe_note`]).
    maybe_line: Signal<Option<&'static str>>,
}

/// What a kept pile still needs when its overlay opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Missing {
    /// Nothing: it has a card on top, a request out, a failure to show, or no more to load.
    Nothing,
    /// The next page, whose request ended with the page it was left on.
    NextPage,
    /// Its first cards, whose request ended the same way.
    Deal,
}

impl Pile {
    /// What this pile, already dealt once, still needs. Reads without subscribing.
    fn missing(&self) -> Missing {
        let waiting = *self.loading.peek() || *self.loading_more.peek();
        let settled = *self.failed.peek() || *self.exhausted.peek();
        if waiting || settled || self.stack.peek().current().is_some() {
            Missing::Nothing
        } else if *self.searched.peek() {
            Missing::NextPage
        } else {
            Missing::Deal
        }
    }

    /// Whether every card dealt has been swiped, with no page out or failed.
    fn ended(&self) -> bool {
        let stack = self.stack.read();
        !(self.loading)()
            && !(self.loading_more)()
            && !(self.failed)()
            && !stack.is_empty()
            && stack.current().is_none()
    }
}

/// The door the From chip's Maybe pile is matched under, where the overlay has the chip: deck
/// creation's commander slot, and the Commander maybeboard's swipe (`starts_deck`), whose Maybe
/// pile is its saved commanders for Commander. Suggested only swipes its deal, so it has none.
fn from_door(mode: SwipeMode, starts_deck: bool) -> Option<Door> {
    match mode {
        SwipeMode::Commanders(door @ Door::DeckCreation(_)) => Some(door),
        SwipeMode::Commander(format) if starts_deck => Some(Door::DeckCreation(format)),
        SwipeMode::Commanders(Door::Suggested)
        | SwipeMode::Commander(_)
        | SwipeMode::Partner
        | SwipeMode::Background
        | SwipeMode::SignatureSpell => None,
    }
}

/// The overlay's title in the nav: the suggested ranking's short name, which the hint spells
/// out, else the mode's own title.
fn header_title(mode: SwipeSelectMode) -> &'static str {
    match mode {
        SwipeSelectMode::Suggested { .. } => SUGGESTED_HEADER,
        SwipeSelectMode::StartsDeck { .. } | SwipeSelectMode::Picking(_) => mode.title(),
    }
}

/// What the overlay is for, which names it and picks its hint: the suggested ranking, the
/// Commanders screen's swipe (`starts_deck`, where a pick starts a deck, titled by its From
/// chip's source, the maybeboard when `from_maybe`), or a command-zone pick.
fn overlay_mode(mode: SwipeMode, starts_deck: bool, from_maybe: bool) -> SwipeSelectMode {
    match mode {
        SwipeMode::Commanders(Door::Suggested) => SwipeSelectMode::Suggested { has_filter: true },
        _ if starts_deck => SwipeSelectMode::StartsDeck { from_maybe },
        SwipeMode::Commander(_)
        | SwipeMode::Commanders(Door::DeckCreation(_))
        | SwipeMode::Partner
        | SwipeMode::Background
        | SwipeMode::SignatureSpell => SwipeSelectMode::Picking(mode.noun()),
    }
}

/// The overlay. `on_select` takes the picked card; `on_close` is `Back`.
/// See the module docs for the modes and their props.
#[component]
pub fn SwipeSelect(
    open: Signal<bool>,
    mode: SwipeMode,
    on_select: EventHandler<Card>,
    on_close: EventHandler<()>,
    #[props(default)] exclude_oracle_ids: Option<ReadSignal<HashSet<Uuid>>>,
    #[props(default)] start_filter: Option<ReadSignal<CardQueryBuilder>>,
    #[props(default)] reasons_deck_count: Option<ReadSignal<u32>>,
    #[props(default)] commander: Option<Card>,
    #[props(default)] starts_deck: bool,
) -> Element {
    // The overlay, its pile and its filter outlive a page opened over it (a set chip), so Back finds them as they were.
    let slot = move |name: &str| format!("swipe-select {mode:?} {name}");
    use_kept_open(&slot("open"), open);
    let layer = use_overlay_back(open);
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let authed = use_authed().in_component(component::SWIPE_SELECT);
    let usage = telemetry::use_usage();
    let toast = use_toast();
    // The From chip's source, where the overlay has the chip ([`from_door`]); kept across a close.
    let mut source = use_kept(&slot("source"), Source::default);
    let maybe_door = from_door(mode, starts_deck);
    let on_maybe_now = move || maybe_door.is_some() && *source.peek() == Source::Maybeboard;
    // Each source's filter, parked while another is picked.
    let mut parked: Signal<HashMap<Source, CardQueryBuilder>> =
        use_kept(&slot("parked"), HashMap::new);
    let pile = Pile {
        stack: use_kept(&slot("stack"), CardStack::default),
        suggestions: use_kept(&slot("suggestions"), Vec::new),
        deck_count: use_kept(&slot("deck_count"), || 0),
        offset: use_kept(&slot("offset"), || 0),
        exhausted: use_kept(&slot("exhausted"), || false),
        loading: use_signal(|| false),
        loading_more: use_signal(|| false),
        searched: use_kept(&slot("searched"), || false),
        failed: use_kept(&slot("failed"), || false),
        loads: use_signal(Generation::default),
        maybe_line: use_kept(&slot("maybe_line"), || None),
    };
    let Pile {
        mut stack,
        mut suggestions,
        mut deck_count,
        mut offset,
        mut exhausted,
        mut loading,
        mut loading_more,
        mut searched,
        mut failed,
        mut loads,
        mut maybe_line,
    } = pile;
    let kept: Signal<Rc<Kept>> = use_kept(&slot("kept"), Rc::default);
    let mounted = use_mounted();
    use_hook(move || kept.peek().show(stack, mounted));
    let mut suggested = Suggested {
        on: use_kept(&slot("suggested_on"), || true),
        ranked_by: use_kept(&slot("ranked_by"), || None),
        end: use_kept(&slot("suggestions_end"), SuggestionsEnd::default),
    };
    // The card filter's applied filter for the search modes, kept while
    // closed like the pile; Apply deals again.
    let user_filter = use_kept(&slot("user_filter"), CardQueryBuilder::new);
    // The Refresh count the pile was last dealt at; `None` before the first.
    let mut dealt_at: Signal<Option<u32>> = use_kept(&slot("dealt_at"), || None);
    let mut refreshes = use_kept(&slot("refreshes"), || 0u32);
    // Whether this open has taken the host's `start_filter` yet. Apply and Refresh deal again
    // within the same open, so they must keep the filter the user just applied.
    let mut seeded = use_kept(&slot("seeded"), || false);
    use_effect(move || {
        if !open() {
            seeded.set(false);
        }
    });
    // Every fresh open starts on Search: closing on Maybe parks its filter, takes back Search's
    // and deals afresh at the next open. A sheet or the details over the overlay keep it open, so
    // they keep Maybe.
    use_effect(move || {
        if open() || maybe_door.is_none() || *source.peek() != Source::Maybeboard {
            return;
        }
        let mut user_filter = user_filter;
        let leaving = user_filter.peek().clone();
        parked.write().insert(Source::Maybeboard, leaving);
        let search = parked
            .peek()
            .get(&Source::Search)
            .cloned()
            .unwrap_or_default();
        user_filter.set(search);
        source.set(Source::Search);
        dealt_at.set(None);
    });
    let hint_open = use_signal(|| false);
    let mut hint_fired = use_signal(|| false);
    use_effect(move || {
        if open() && !*hint_fired.peek() {
            hint_fired.set(true);
            open_and_record_hint(OneTimeHint::SwipeSelect, session, client, hint_open);
        }
    });

    // The deck count a suggestion's reasons count against, as the host knows it.
    use_effect(move || {
        if let Some(count) = reasons_deck_count {
            deck_count.set(count());
        }
    });

    let excluded_now =
        move || -> HashSet<Uuid> { exclude_oracle_ids.map_or_default(|ids| ids.peek().clone()) };

    // The next page of commanders. The host's exclusions can empty a page
    // while more remain, so it keeps pulling a few pages until cards land.
    let commander_for_more = commander.clone();
    let load_more = use_callback(move |(): ()| {
        if *loading_more.peek() || *exhausted.peek() {
            return;
        }
        loading_more.set(true);
        let ticket = loads.peek().current();
        let commander = commander_for_more.clone();
        // The Maybe pile is whole once loaded.
        if on_maybe_now() {
            loading_more.set(false);
            return;
        }
        if let Some(door) = mode.door() {
            spawn(async move {
                let dealt = dealt_ids(&stack.peek(), &excluded_now());
                let applied = suggested.dealt_filter(mode, &user_filter.peek());
                let reply = deal_page(authed, door, &applied, dealt, suggested.ranked_by).await;
                if loads.peek().is_current(ticket) {
                    land_deal(&pile, reply, /* first */ false);
                    drop_banned(&pile, door);
                    if *exhausted.peek()
                        && stack.peek().current().is_none()
                        && !stack.peek().is_empty()
                    {
                        toast.info(
                            NO_CARDS_LEFT.to_owned(),
                            ToastOptions::default().duration(TOAST_QUICK),
                        );
                    }
                }
                loading_more.set(false);
            });
            return;
        }
        spawn(async move {
            for _ in 0..EXCLUDED_PAGE_RETRIES {
                let at = *offset.peek();
                let Some(filter) = page_query(mode, &user_filter.peek(), commander.as_ref(), at)
                else {
                    break;
                };
                if session.peek().is_some() {
                    usage.peek().record_search();
                }
                let reply = authed
                    .run_quiet("swipe_select_more", |c, s| async move {
                        c.search_commanders(&filter, UniversesBeyond::FollowSetting, &s)
                            .await
                    })
                    .await;
                if !loads.peek().is_current(ticket) {
                    break;
                }
                let Some(found) = reply else {
                    failed.set(true);
                    break;
                };
                failed.set(false);
                if found.is_empty() {
                    exhausted.set(true);
                    // The cursor waits past the last card: the pile has run out.
                    let at_end = {
                        let s = stack.peek();
                        !s.is_empty() && s.current().is_none()
                    };
                    if at_end {
                        toast.info(
                            NO_CARDS_LEFT.to_owned(),
                            ToastOptions::default().duration(TOAST_QUICK),
                        );
                    }
                    break;
                }
                let seen: HashSet<Uuid> = stack
                    .peek()
                    .cards()
                    .iter()
                    .map(|c| c.scryfall_data.id)
                    .collect();
                let skip = excluded_now();
                let page: Vec<Card> = found
                    .into_iter()
                    .filter(|c| !seen.contains(&c.scryfall_data.id) && !excluded(c, &skip))
                    .collect();
                let page = slot_legal(mode, commander.as_ref(), page);
                let Some(next) = at.checked_add(PAGE_SIZE) else {
                    exhausted.set(true);
                    stack.write().append(page);
                    break;
                };
                offset.set(next);
                if !page.is_empty() {
                    stack.write().append(page);
                    break;
                }
            }
            loading_more.set(false);
        });
    });

    // A pile kept across a close can hold a commander saved since it was dealt: each open of the
    // deck form's Commander pile drops the saved ones from the cards ahead.
    let leaves_saved_out = matches!(mode, SwipeMode::Commanders(Door::DeckCreation(_)));
    use_effect(move || {
        if !open() || !leaves_saved_out {
            return;
        }
        spawn(async move {
            let saved = authed
                .run_quiet("swipe_select_saved", |c, s| async move {
                    c.fetch_commander_maybeboard(&s).await
                })
                .await;
            let ids: HashSet<Uuid> = saved
                .iter()
                .flatten()
                .filter_map(|c| c.scryfall_data.oracle_id)
                .collect();
            let holds_one = {
                let held = stack.peek();
                held.cards()
                    .iter()
                    .skip(held.index())
                    .any(|c| excluded(c, &ids))
            };
            if !holds_one {
                return;
            }
            stack.write().retain_ahead(|c| !excluded(c, &ids));
            if stack.peek().current().is_none() {
                load_more.call(());
            }
        });
    });

    let no_commander_line = no_commander_line(mode, commander.as_ref());
    let commander_for_deal = commander;
    // Deal on the first open and on Refresh. A pile is kept across a close, so
    // reopening picks up where the user left off; Refresh deals a fresh one.
    use_effect(move || {
        if !open() {
            return;
        }
        let refresh = refreshes();
        // The host's filter is where the pile starts: on a fresh open, a change
        // from the filter in place deals again from the top.
        let mut restart = false;
        if let Some(start) = start_filter
            && *source.peek() == Source::Search
            && !*seeded.peek()
        {
            seeded.set(true);
            let start = start.peek().clone();
            if *user_filter.peek() != start {
                let mut user_filter = user_filter;
                user_filter.set(start);
                restart = true;
            }
        }
        if !restart && *dealt_at.peek() == Some(refresh) {
            match pile.missing() {
                Missing::Nothing => return,
                Missing::NextPage => {
                    load_more.call(());
                    return;
                }
                Missing::Deal => {}
            }
        }
        dealt_at.set(Some(refresh));
        let ticket = loads.write().next_ticket();
        loading.set(false);
        stack.write().reset();
        offset.set(0);
        exhausted.set(false);
        searched.set(false);
        failed.set(false);
        suggestions.set(Vec::new());
        suggested.end.write().redealt();
        maybe_line.set(None);
        if let Some(door) = maybe_door.filter(|_| on_maybe_now()) {
            loading.set(true);
            spawn(async move {
                let applied = user_filter.peek().clone();
                let reply = maybeboard_pile(authed, &applied, door).await;
                if !loads.peek().is_current(ticket) {
                    return;
                }
                loading.set(false);
                let mut line = pile.maybe_line;
                line.set(maybe_note(&reply));
                let Ok((_, saved)) = reply else {
                    failed.set(true);
                    return;
                };
                searched.set(true);
                exhausted.set(true);
                stack.write().replace(saved);
            });
            return;
        }
        if let Some(door) = mode.door() {
            loading.set(true);
            spawn(async move {
                let applied = suggested.dealt_filter(mode, &user_filter.peek());
                let dealt = dealt_ids(&CardStack::default(), &excluded_now());
                let reply = deal_page(authed, door, &applied, dealt, suggested.ranked_by).await;
                if !loads.peek().is_current(ticket) {
                    return;
                }
                loading.set(false);
                land_deal(&pile, reply, /* first */ true);
                drop_banned(&pile, door);
            });
            return;
        }
        let Some(filter) = page_query(mode, &user_filter.peek(), commander_for_deal.as_ref(), 0)
        else {
            return;
        };
        if session.peek().is_some() {
            usage.peek().record_search();
        }
        loading.set(true);
        let commander_for_page = commander_for_deal.clone();
        spawn(async move {
            let reply = authed
                .run_quiet("swipe_select_search", |c, s| async move {
                    c.search_commanders(&filter, UniversesBeyond::FollowSetting, &s)
                        .await
                })
                .await;
            if !loads.peek().is_current(ticket) {
                return;
            }
            loading.set(false);
            let Some(found) = reply else {
                failed.set(true);
                return;
            };
            searched.set(true);
            let raw_empty = found.is_empty();
            let skip = excluded_now();
            let page: Vec<Card> = found.into_iter().filter(|c| !excluded(c, &skip)).collect();
            let page = slot_legal(mode, commander_for_page.as_ref(), page);
            exhausted.set(raw_empty);
            offset.set(PAGE_SIZE);
            let need_more = !raw_empty && page.is_empty();
            stack.write().replace(page);
            if need_more {
                load_more.call(());
            }
        });
    });

    // The Commanders pile says once when its suggestions run out, asking for the next page early
    // when that decides it.
    use_effect(move || {
        let on = (suggested.on)();
        let pile_now = stack.read();
        let (dealt_cards, ended) = (suggestions.read(), exhausted());
        if !open() || !has_bolt(mode) {
            return;
        }
        let ranked_by = *suggested.ranked_by.peek();
        if !deal::is_suggested_order(on, &user_filter.peek(), deck_count(), ranked_by) {
            return;
        }
        let step = suggested.end.write().check(
            pile_now.cards().iter().skip(pile_now.index()),
            PileNow {
                suggestions: &dealt_cards,
                dealt: pile_now.len(),
                ended,
            },
        );
        match step {
            EndStep::Wait => {}
            EndStep::Ask => load_more.call(()),
            EndStep::Say => toast.info(SUGGESTIONS_SPENT.to_owned(), ToastOptions::default()),
        }
    });

    // A From chip: parks this source's filter, takes the picked one's, and deals again.
    let pick_source = use_callback(move |to: Source| {
        let from = *source.peek();
        if to == from {
            return;
        }
        let leaving = user_filter.peek().clone();
        parked.write().insert(from, leaving);
        let entering = parked.peek().get(&to).cloned().unwrap_or_default();
        let mut user_filter = user_filter;
        user_filter.set(entering);
        source.set(to);
        let next = refreshes.peek().wrapping_add(1);
        refreshes.set(next);
    });

    let hint_mode = overlay_mode(mode, starts_deck, source() == Source::Maybeboard);
    let title = header_title(hint_mode);
    // On a wide window the overlay sits under the nav, whose back arrow
    // closes it; its title and ? open the body.
    let mut hint_from_nav = hint_open;
    let nav_title = use_memo(move || {
        let from_maybe = source() == Source::Maybeboard;
        header_title(overlay_mode(mode, starts_deck, from_maybe)).to_owned()
    });
    use_overlay_nav(
        open,
        nav_title,
        true,
        Callback::new(move |()| hint_from_nav.set(true)),
        Callback::new(move |()| on_close.call(())),
    );

    rsx! {
        div {
            class: if open() { "screen swipe-select-screen web-swipe-select web-scroll-screen show" } else { "screen swipe-select-screen web-swipe-select web-scroll-screen" },
            style: layer().map(|z| format!("--overlay-z: {z};")),
            if open() {
                SwipeSelectBody {
                    pile,
                    kept,
                    mode,
                    no_commander_line,
                    title,
                    hint_open,
                    on_select,
                    on_close,
                    load_more,
                    on_refresh: move |()| {
                        let next = refreshes.peek().wrapping_add(1);
                        refreshes.set(next);
                    },
                    // The page that failed again: the next one once cards were dealt, else the
                    // first, by dealing again.
                    on_retry: move |()| {
                        failed.set(false);
                        if stack.peek().is_empty() {
                            let next = refreshes.peek().wrapping_add(1);
                            refreshes.set(next);
                        } else {
                            load_more.call(());
                        }
                    },
                    user_filter,
                    source: maybe_door.map(|_| source),
                    pick_source,
                    suggested,
                    on_new_pile: move |()| suggested.end.set(SuggestionsEnd::default()),
                }
            }
            SwipeSelectHint { open: hint_open, mode: hint_mode }
        }
    }
}

/// The open overlay: the header, the stack with its buttons and keys, the
/// card's details beside it on a wide window, the toolbar and the sheets.
/// Mounted only while open, so its keys never answer under a closed overlay.
#[component]
fn SwipeSelectBody(
    pile: Pile,
    /// Held by `Rc`, since a save and its undo can land after the screen, and its signals, are
    /// gone.
    kept: Signal<Rc<Kept>>,
    mode: SwipeMode,
    /// The line in place of the card when the pile waits on a commander.
    no_commander_line: Option<&'static str>,
    title: &'static str,
    hint_open: Signal<bool>,
    on_select: EventHandler<Card>,
    on_close: EventHandler<()>,
    load_more: Callback<()>,
    on_refresh: EventHandler<()>,
    on_retry: EventHandler<()>,
    user_filter: Signal<CardQueryBuilder>,
    source: Option<Signal<Source>>,
    pick_source: Callback<Source>,
    suggested: Suggested,
    on_new_pile: EventHandler<()>,
) -> Element {
    let toast = use_toast();
    let confirm = use_swipe_confirm(&format!("swipe-select {mode:?}"));
    // A write lands even after the screen goes; its confirmation waits on this.
    let mounted = use_mounted();
    let stores = try_use_context::<CardStores>();
    let authed = use_authed().in_component(component::SWIPE_SELECT);
    let usage = telemetry::use_usage();
    let describe_tag = use_describe_tag();
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let Pile {
        mut stack,
        suggestions,
        deck_count,
        exhausted,
        loading,
        loading_more,
        searched,
        failed,
        maybe_line,
        ..
    } = pile;
    let mut hint_again = hint_open;
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);
    let mut printing_open = use_signal(|| false);
    // The face each card shows, the front where it has none: its stack image, its pane and its
    // drawer show it, and their flips and `v` turn it, so the image and the details turn together.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let handed = try_use_context::<PrintingsFace>();
    let melds = try_use_context::<MeldSource>();
    let mut filter_open = use_signal(|| false);
    let on_maybe = source.is_some_and(|s| s() == Source::Maybeboard);
    let (allowed, dismisses) = swipes(mode, source.map(|s| s()));
    let control: SwipeControl = use_swipe_control();
    // A swipe screen: Shift+H opens the shortcuts sheet here.
    let labels = if has_bolt(mode) {
        SUGGESTED_LABELS
    } else if mode.saves_up() {
        SELECT_LABELS
    } else {
        SELECT_LABELS.without_up()
    };
    // The maybeboard pile saves nothing, so its dock and its sheet have no up swipe.
    let shown = if on_maybe {
        labels.without_up()
    } else {
        labels
    };
    use_offer_shortcuts(ShortcutsScreen::Swipe(shown));

    // Moves past the swiped card, fetching the next page near the end, and
    // says whether the pile ran out under it: no card left and none to come.
    let mut advance = move || -> bool {
        let near_end = {
            let mut s = stack.write();
            let total = s.len();
            s.advance() && total.saturating_sub(s.index()) <= LOAD_MORE_AT
        };
        if near_end && !*exhausted.peek() {
            load_more.call(());
        }
        let done = *exhausted.peek();
        done && !*loading_more.peek() && stack.peek().current().is_none()
    };
    // The pile's end replaces the swipe's own line, whatever the
    // confirmation setting.
    let ran_out = move || {
        toast.info(
            NO_CARDS_LEFT.to_owned(),
            ToastOptions::default().duration(TOAST_QUICK),
        );
    };

    let undo = use_callback(move |()| {
        let had_history = stack.peek().has_history();
        let Some(action) = undo_step(&mut stack.write()) else {
            if !had_history {
                toast.info("Nothing to undo".to_string(), ToastOptions::default());
            }
            return;
        };
        // The undone swipe leaves the counts it made: a left swipe was a skip of the card it
        // brings back, and an up swipe a save.
        let exited = action.exited();
        usage.peek().take_back_swipe(exited.into());
        if matches!(exited, Direction::Left | Direction::Up) {
            let card = stack
                .peek()
                .current()
                .and_then(|c| c.scryfall_data.oracle_id);
            usage.peek().take_back_select_signal(card, exited.into());
        }
        match action {
            SelectSwipe::Maybe(oracle_id) => {
                let kept = Rc::clone(&kept.peek());
                spawn_write_in_order(MAYBEBOARD, async move {
                    if kept.held.borrow().contains(&oracle_id) {
                        if mounted.get() {
                            confirm.say("Still on maybeboard");
                        }
                        return;
                    }
                    let removed = authed
                        .try_run_saying(
                            "undo_commander_maybeboard",
                            |e| e.user_message_or(UNDO_FAILED),
                            |c, s| async move {
                                c.remove_commander_maybeboard_card(oracle_id, &s).await
                            },
                        )
                        .await
                        .is_ok();
                    if removed && let Some(stores) = stores {
                        stores.maybeboard_written();
                    }
                    if removed && mounted.get() {
                        confirm.say("Removed from maybeboard");
                    }
                });
            }
            SelectSwipe::Dismissed(oracle_id) => {
                spawn_write_in_order(oracle_id, async move {
                    authed
                        .run_quiet("undismiss_commander", |c, s| async move {
                            c.undismiss_commander(oracle_id, &s).await
                        })
                        .await;
                });
                confirm.say("Undid skip");
            }
            SelectSwipe::Skip | SelectSwipe::UnsavedUp => {
                confirm.say("Undid skip");
            }
        }
    });
    use_swipe_keys_or_undo(
        control,
        allowed.clone(),
        Callback::new(move |()| stack.peek().current().is_some()),
        undo,
    );
    use_undo_key(Callback::new(move |()| undo.call(())));

    // Refresh, from its dock button or `r`.
    let refresh = use_callback(move |()| {
        on_new_pile.call(());
        on_refresh.call(());
        toast.info(
            "Stack refreshed".to_string(),
            ToastOptions::default().duration(TOAST_QUICK),
        );
    });
    // The bolt, from its dock button or `s`: the same filter deals again in the other order.
    let toggle_suggested = use_callback(move |()| {
        let mut on = suggested.on;
        on.toggle();
        on_refresh.call(());
    });
    let send_to = try_use_context::<components::SendTo>();
    // The swipe screen's letter keys, each the same action as its dock
    // button; the swipes come through the swipe keys above.
    use_page_keys_through(
        SWIPE_KEYS_THROUGH.0,
        SWIPE_KEYS_THROUGH.1,
        Callback::new(
            move |key: String| match shortcuts::swipe_screen_shortcut(&key) {
                Some(Shortcut::Printings) => {
                    if let Some(card) = stack.peek().current() {
                        open_on_shown_face(handed, faces, card.scryfall_data.id, printing_open);
                    }
                }
                Some(Shortcut::SendTo) => {
                    if let (Some(send_to), Some(card)) = (send_to, stack.peek().current().cloned())
                    {
                        send_to.open_for(card);
                    }
                }
                Some(Shortcut::Details) => {
                    if stack.peek().current().is_some() {
                        eye.press();
                    }
                }
                Some(Shortcut::Filter) => filter_open.set(true),
                Some(Shortcut::FilterByName) => components::open_at_name(filter_open),
                Some(Shortcut::Image) => control.lift(),
                Some(Shortcut::Flip) => {
                    if let Some(card) = stack.peek().current() {
                        turn_face(faces, card, melds);
                    }
                }
                Some(Shortcut::Refresh) => refresh.call(()),
                Some(Shortcut::Synergy) if has_bolt(mode) => toggle_suggested.call(()),
                Some(Shortcut::Synergy | Shortcut::Swipe(_)) | None => {}
            },
        ),
    );
    // `?` opens this screen's hint, as its `?` button does.
    use_global_keys(Some(use_callback(move |()| hint_again.set(true))));

    let mut on_decision = move |(swipe, card): (Swipe, Card)| match swipe {
        Swipe::Left => {
            let action = match (dismisses, card.scryfall_data.oracle_id) {
                (true, Some(oracle_id)) => {
                    // Quiet like a deck skip: a failed post only means it
                    // comes back sooner.
                    spawn_write_in_order(oracle_id, async move {
                        authed
                            .run_quiet("dismiss_commander", |c, s| async move {
                                c.dismiss_commander(oracle_id, &s).await
                            })
                            .await;
                    });
                    SelectSwipe::Dismissed(oracle_id)
                }
                _ => SelectSwipe::Skip,
            };
            stack.write().record(action);
            let last = advance();
            confirm.say("Skipped");
            if last {
                ran_out();
            }
        }
        Swipe::Right => {
            let mut label = mode.noun().to_string();
            if let Some(first) = label.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            confirm.say(&format!("{label} selected"));
            on_select.call(card);
        }
        Swipe::Up => {
            let Some(oracle_id) = card.scryfall_data.oracle_id else {
                stack.write().record(SelectSwipe::UnsavedUp);
                advance();
                toast.error(
                    "This card can't be saved".to_string(),
                    ToastOptions::default(),
                );
                return;
            };
            stack.write().record(SelectSwipe::Maybe(oracle_id));
            let last = advance();
            if last {
                ran_out();
            }
            let kept = Rc::clone(&kept.peek());
            spawn_write_in_order(MAYBEBOARD, async move {
                // The pile deals commanders already saved: note those, so Undo leaves them. One
                // that can't be checked is left too, rather than taken off a list it was on.
                let list = authed
                    .run_quiet("swipe_select_maybeboard", |c, s| async move {
                        c.fetch_commander_maybeboard(&s).await
                    })
                    .await;
                maybeboard::note_held(&mut kept.held.borrow_mut(), oracle_id, list.as_deref());
                // A failure says which card it was, wherever the user is by then, in place of the
                // generic toast, and brings that card back on top for another try.
                let saved = authed
                    .try_run_field(
                        "add_commander_maybeboard",
                        |_| true,
                        |c, s| async move { c.add_commander_maybeboard_card(oracle_id, &s).await },
                    )
                    .await
                    .is_ok();
                if !saved {
                    let up = mounted.get();
                    let failed = save_failed(&card.scryfall_data.name);
                    // With the page gone, the toast stays up through Back to the pile.
                    let title = if up {
                        failed
                    } else {
                        components::carry_title(&failed)
                    };
                    toast.error(title, ToastOptions::default());
                    kept.refuse(card);
                    if up {
                        confirm.say(NOT_SAVED);
                    }
                }
                if saved && let Some(stores) = stores {
                    stores.maybeboard_written();
                }
                if saved && mounted.get() {
                    confirm.say("Added to maybeboard");
                }
            });
        }
        Swipe::Down => undo.call(()),
    };
    let on_swipe = move |(swipe, card): (Swipe, Card)| {
        usage.peek().record_swipe(swipe.into());
        if matches!(swipe, Swipe::Left | Swipe::Right | Swipe::Up) {
            usage
                .peek()
                .record_select_signal(card.scryfall_data.oracle_id, swipe.into());
        }
        on_decision((swipe, card));
    };

    let (window, current, next, entering) = {
        let s = stack.read();
        (
            s.window().to_vec(),
            s.current().cloned(),
            s.next().cloned(),
            s.entering(),
        )
    };
    let reasons = current.as_ref().and_then(|card| {
        suggestions
            .read()
            .iter()
            .find(|s| s.card.scryfall_data.id == card.scryfall_data.id)
            .map(|s| s.reasons.clone())
    });
    let dealt_nothing = searched() && !loading() && !loading_more() && stack.read().is_empty();
    let empty_line =
        dealt_nothing.then(|| empty_pile_line(mode.noun(), filter_lit(&user_filter.read())));
    let has_card = current.is_some();
    let can_undo = stack.read().has_history();
    // While the first cards are on their way, with no swipe yet to take back, the From row and
    // the docks are ghosts too.
    let ghost = !has_card && !can_undo && (loading() || loading_more());

    // Where the folded header holds the overlay's title, the overlay draws none of its own.
    let title_in_header = use_title_in_header();
    let apply_filter = move |applied: CardQueryBuilder| {
        let mut user_filter = user_filter;
        user_filter.set(applied);
        on_refresh.call(());
    };
    let dock = rsx! {
        SwipeDock {
            control,
            buttons: shown.buttons(),
            card_on_top: has_card,
            can_undo,
            ghost,
            on_undo: move |()| undo.call(()),
            div { class: if source.is_some() { "action-dock" } else { "action-dock action-dock-right" },
                if has_bolt(mode) {
                    if ghost {
                        DockButtonGhost {}
                    } else {
                        SuggestedBolt { on: (suggested.on)(), onclick: move |()| toggle_suggested.call(()) }
                    }
                }
                DockFilter {
                    label: "Filter",
                    dot: filter::shows_dot(&user_filter.read()),
                    active: !user_filter.read().is_empty(),
                    ghost,
                    onclick: move |()| filter_open.set(true),
                    on_reset: move |()| {
                        let blank = draft::plain_reset(&user_filter.peek());
                        apply_filter(blank);
                    },
                }
                if ghost {
                    DockButtonGhost {}
                } else {
                    button {
                        class: "action-dock-btn",
                        "aria-label": "Refresh",
                        onclick: move |_| refresh.call(()),
                        DockIcon { path: REFRESH }
                    }
                }
                DockEye { eye, disabled: !has_card, ghost }
            }
        }
    };

    rsx! {
        PageHeader {
            title,
            leading: rsx! {
                BackArrow { class: "page-header-support", onclick: move |()| on_close.call(()) }
            },
            on_hint: move |()| hint_again.set(true),
        }
        // On a wide window the page header gives way to the nav, so the title opens the body,
        // unless the folded header holds it, as it holds a section's title, so the card stands
        // where Add's does.
        if !title_in_header {
            div { class: "web-swipe-select-title",
                ScreenTitle { title, on_hint: move |()| hint_again.set(true) }
            }
        }
        SwipeScreenBody {
            class: "web-swipe-select-body",
            // From and a chip per source on their own line above the card, where the pile has
            // sources; else the same line with only the last swipe's words.
            top: rsx! {
                if let Some(source) = source {
                    FromRow {
                        picked: source(),
                        on_pick: move |to: Source| pick_source.call(to),
                        said: confirm.said(),
                        at_end: false,
                        loading: ghost,
                    }
                } else {
                    LastRow { said: confirm.said(), at_end: false }
                }
            },
            card: rsx! {
                if current.is_some() {
                    SwipeStack {
                        cards: window,
                        allowed,
                        control,
                        entering,
                        on_entered: move |()| stack.write().cancel_entering(),
                        on_swipe,
                        faces,
                        ghost: true,
                    }
                } else if loading() || loading_more() {
                    CardGhost {}
                } else if failed() {
                    ScreenLoadFailed {
                        message: if on_maybe { maybeboard::LOAD_FAILED } else { LOAD_FAILED },
                        on_retry: move |()| on_retry.call(()),
                    }
                } else if let Some(line) = maybe_line().filter(|_| on_maybe) {
                    // Maybe's empty card, worded as the commander maybeboard's list words it.
                    CardGhost { note: line }
                } else if let Some(line) = no_commander_line {
                    CardGhost { note: line }
                } else if let Some(line) = empty_line {
                    // Why there is no card, inside the card's own box, as deck Add says it.
                    CardGhost { note: line }
                } else if pile.ended() {
                    PileEnd { on_back: move |()| undo.call(()),
                        CardGhost { spans: source.map_or(Source::Search, |s| s()).end_note() }
                    }
                } else {
                    CardGhost {}
                }
            },
            if let Some(card) = current.clone() {
                SwipePanel { side: PanelSide::Right,
                    components::Remount { id: "{card.scryfall_data.id}",
                        SwipeDetailsPanel {
                            card,
                            next,
                            describe_tag: Some(describe_tag),
                            on_printings: move |()| printing_open.set(true),
                            on_image: move |()| control.lift(),
                            faces: Some(faces),
                            body_end: reasons.clone().map(|reasons| rsx! {
                                components::SuggestionReasons {
                                    reasons,
                                    deck_count: deck_count(),
                                    popular: true,
                                    describe_tag,
                                    on_examples,
                                }
                            }),
                        }
                    }
                }
            } else if loading() || loading_more() {
                SwipePanel { side: PanelSide::Right,
                    SwipeDetailsGhost { leads: mode.leads() }
                }
            }
        }
        // Filter, refresh and card details as the action dock. Back is the header's arrow.
        SwipeBottomRow { {dock} }
        if let Some(card) = current {
            CardDetailsSheet {
                on_image: move |_| control.lift(),
                open: show_details,
                card: card.clone(),
                on_printings: move |()| printing_open.set(true),
                face: faces.read().get(&card.scryfall_data.id).copied().unwrap_or(0),
                on_face_change: {
                    let id = card.scryfall_data.id;
                    let mut faces = faces;
                    move |next: usize| {
                        faces.write().insert(id, next);
                    }
                },
                body_end: reasons.map(|reasons| rsx! {
                    components::SuggestionReasons {
                        reasons,
                        deck_count: deck_count(),
                        popular: true,
                        describe_tag,
                        on_examples,
                    }
                }),
            }
            PrintingSheet {
                card,
                open: printing_open,
                mode: PrintingsMode::Pick,
                on_save: move |picked: Card| stack.write().replace_current(picked),
            }
        }
        CardFilterPanel {
            open: filter_open,
            filter: user_filter,
            config: SheetConfig::default(),
            on_apply: apply_filter,
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::scryfall_data::legalities::LegalityKind;

    use super::*;

    thread_local! {
        static PILE: std::cell::Cell<Option<Pile>> = const { std::cell::Cell::new(None) };
    }

    /// Mounts an empty pile and hands it to the test.
    #[component]
    fn EmptyPile() -> Element {
        let pile = Pile {
            stack: use_signal(CardStack::default),
            suggestions: use_signal(Vec::new),
            deck_count: use_signal(|| 0),
            offset: use_signal(|| 0),
            exhausted: use_signal(|| false),
            loading: use_signal(|| false),
            loading_more: use_signal(|| false),
            searched: use_signal(|| false),
            failed: use_signal(|| false),
            loads: use_signal(Generation::default),
            maybe_line: use_signal(|| None),
        };
        PILE.with(|p| p.set(Some(pile)));
        rsx! {}
    }

    #[test]
    fn a_failed_deal_marks_the_pile_failed_and_a_landed_page_clears_it() {
        let mut dom = VirtualDom::new(EmptyPile);
        dom.rebuild_in_place();
        let pile = PILE.with(std::cell::Cell::get).expect("mounted");
        dom.in_runtime(|| land_deal(&pile, Ok(Some(Vec::new())), /* first */ true));
        assert!(!dom.in_runtime(|| *pile.failed.peek()), "a page landed");
        dom.in_runtime(|| land_deal(&pile, Err(()), /* first */ true));
        assert!(
            dom.in_runtime(|| *pile.failed.peek()),
            "a 500 on the deal says so with a Retry, not a ghost"
        );
        assert!(dom.in_runtime(|| pile.stack.peek().is_empty()));
        dom.in_runtime(|| land_deal(&pile, Ok(Some(Vec::new())), /* first */ false));
        assert!(
            !dom.in_runtime(|| *pile.failed.peek()),
            "a later page that lands clears the failure"
        );
        dom.in_runtime(|| land_deal(&pile, Err(()), /* first */ false));
        dom.in_runtime(|| land_deal(&pile, Ok(None), /* first */ false));
        assert!(
            !dom.in_runtime(|| *pile.failed.peek()),
            "nothing left to ask for ends the pile without a Retry"
        );
    }

    #[test]
    fn a_pile_left_while_it_loaded_asks_again_when_it_is_back() {
        let mut dom = VirtualDom::new(EmptyPile);
        dom.rebuild_in_place();
        let mut pile = PILE.with(std::cell::Cell::get).expect("mounted");
        dom.in_runtime(|| {
            assert_eq!(pile.missing(), Missing::Deal, "its first cards never came");
            pile.loading.set(true);
            assert_eq!(pile.missing(), Missing::Nothing, "they are on their way");
            pile.loading.set(false);
            pile.failed.set(true);
            assert_eq!(pile.missing(), Missing::Nothing, "Retry shows");
            pile.failed.set(false);
            pile.searched.set(true);
            assert_eq!(pile.missing(), Missing::NextPage, "swiped to its end");
            pile.loading_more.set(true);
            assert_eq!(pile.missing(), Missing::Nothing, "the page is on its way");
            pile.loading_more.set(false);
            pile.exhausted.set(true);
            assert_eq!(pile.missing(), Missing::Nothing, "no more to load");
        });
    }

    #[test]
    fn a_pile_has_ended_only_once_its_cards_are_all_swiped() {
        let mut dom = VirtualDom::new(EmptyPile);
        dom.rebuild_in_place();
        let mut pile = PILE.with(std::cell::Cell::get).expect("mounted");
        dom.in_runtime(|| {
            assert!(!pile.ended(), "no card was dealt");
            pile.stack.write().replace(vec![card()]);
            assert!(!pile.ended(), "a card shows");
            pile.stack.write().record(SelectSwipe::Skip);
            assert!(pile.stack.write().advance());
            assert!(pile.ended(), "the last card is swiped");
            pile.loading_more.set(true);
            assert!(!pile.ended(), "a page is on its way");
            pile.loading_more.set(false);
            pile.failed.set(true);
            assert!(!pile.ended(), "Retry shows");
            pile.failed.set(false);
            assert!(undo_step(&mut pile.stack.write()).is_some());
            assert!(!pile.ended(), "Undo brings the card back");
        });
    }

    #[test]
    fn from_shows_on_deck_creation_and_the_maybeboard_swipe_and_not_on_suggested() {
        assert_eq!(
            from_door(SwipeMode::Commanders(Door::Suggested), false),
            None,
            "Suggested only swipes its deal"
        );
        assert_eq!(
            from_door(
                SwipeMode::Commanders(Door::DeckCreation(Format::Brawl)),
                false
            ),
            Some(Door::DeckCreation(Format::Brawl))
        );
        assert_eq!(
            from_door(SwipeMode::Commander(Format::Commander), true),
            Some(Door::DeckCreation(Format::Commander)),
            "the maybeboard swipe's Maybe pile is Commander's"
        );
        for picking in [
            SwipeMode::Commander(Format::Commander),
            SwipeMode::Partner,
            SwipeMode::Background,
            SwipeMode::SignatureSpell,
        ] {
            assert_eq!(from_door(picking, false), None, "{picking:?}");
        }
        assert_eq!(Source::default(), Source::Search, "From starts on Search");
    }

    #[test]
    fn every_swipe_names_itself_and_the_commanders_swipe_by_its_from_chip() {
        let commander = SwipeMode::Commander(Format::Commander);
        assert_eq!(
            header_title(overlay_mode(commander, true, false)),
            "Commanders",
            "the Commanders screen's Swipe from Search"
        );
        assert_eq!(
            header_title(overlay_mode(commander, true, true)),
            "Maybeboard",
            "the Commanders screen's Swipe from Maybe"
        );
        assert_eq!(
            header_title(overlay_mode(commander, false, false)),
            "Pick a commander"
        );
        for (picking, title) in [
            (
                SwipeMode::Commanders(Door::DeckCreation(Format::Commander)),
                "Pick a commander",
            ),
            (SwipeMode::Partner, "Pick a partner"),
            (SwipeMode::Background, "Pick a background"),
            (SwipeMode::SignatureSpell, "Pick a signature spell"),
        ] {
            assert_eq!(
                header_title(overlay_mode(picking, false, false)),
                title,
                "{picking:?}"
            );
        }
        let suggested = SwipeMode::Commanders(Door::Suggested);
        assert_eq!(
            header_title(overlay_mode(suggested, false, false)),
            "Commanders"
        );
    }

    /// A real card, as the API serves it.
    fn card() -> Card {
        serde_json::from_str(include_str!(
            "../../../../../zwipe-ui/src/test_support/card.json"
        ))
        .expect("the fixture card parses")
    }

    #[test]
    fn maybe_deals_the_maybeboard_under_the_filter() {
        let saved = commander("Legendary Creature — Human Wizard");
        let name = saved.scryfall_data.name.clone();
        let door = Door::Suggested;
        assert_eq!(
            deal::maybeboard_matching(vec![saved.clone()], &CardQueryBuilder::new(), door).len(),
            1,
            "no filter keeps every saved commander"
        );
        let mut miss = CardQueryBuilder::new();
        miss.set_name_contains("zzzzqqq");
        assert_eq!(
            deal::maybeboard_matching(vec![saved.clone()], &miss, door).len(),
            0,
            "a name it lacks drops it"
        );
        let mut hit = CardQueryBuilder::new();
        hit.set_name_contains(name);
        assert_eq!(deal::maybeboard_matching(vec![saved], &hit, door).len(), 1);
    }

    #[test]
    fn maybe_deals_only_commanders_that_lead_in_the_door_s_format() {
        let vehicle = commander("Legendary Artifact — Vehicle");
        let none = CardQueryBuilder::new();
        assert_eq!(
            deal::maybeboard_matching(vec![vehicle.clone()], &none, Door::Suggested).len(),
            1,
            "a legendary vehicle with power and toughness leads in Commander"
        );
        assert_eq!(
            deal::maybeboard_matching(vec![vehicle], &none, Door::DeckCreation(Format::Brawl))
                .len(),
            0,
            "but not in Brawl"
        );
        let mut creature = commander("Legendary Creature — Human Wizard");
        creature.scryfall_data.legalities.brawl = Some(LegalityKind::Legal);
        assert_eq!(
            deal::maybeboard_matching(vec![creature], &none, Door::DeckCreation(Format::Brawl))
                .len(),
            1
        );
    }

    #[test]
    fn maybe_on_a_brawl_deck_drops_a_commander_not_legal_in_brawl() {
        let mut meren = commander("Legendary Creature — Human Shaman");
        meren.scryfall_data.name = "Meren of Clan Nel Toth".to_owned();
        meren.scryfall_data.legalities.commander = Some(LegalityKind::Legal);
        meren.scryfall_data.legalities.brawl = Some(LegalityKind::NotLegal);
        meren.scryfall_data.legalities.standardbrawl = Some(LegalityKind::NotLegal);
        let none = CardQueryBuilder::new();
        assert_eq!(
            deal::maybeboard_matching(vec![meren.clone()], &none, Door::Suggested).len(),
            1,
            "Suggested has no deck format to hold it to"
        );
        for format in [Format::Brawl, Format::StandardBrawl] {
            assert_eq!(
                deal::maybeboard_matching(vec![meren.clone()], &none, Door::DeckCreation(format))
                    .len(),
                0,
                "{format:?}"
            );
        }
        let mut legal = commander("Legendary Creature — Human Wizard");
        legal.scryfall_data.legalities.brawl = Some(LegalityKind::Legal);
        assert_eq!(
            deal::maybeboard_matching(vec![legal], &none, Door::DeckCreation(Format::Brawl)).len(),
            1
        );
    }

    #[test]
    fn maybe_s_ghost_reads_as_the_commander_maybeboard_does() {
        assert_eq!(
            maybe_note(&Err(())),
            Some(maybeboard::LOAD_FAILED),
            "a failed load says so, not a gray card"
        );
        assert_eq!(
            maybe_note(&Ok((0, vec![]))),
            Some(maybeboard::NO_COMMANDERS),
            "nothing saved"
        );
        assert_eq!(
            maybe_note(&Ok((2, vec![]))),
            Some(maybeboard::NO_MATCH),
            "saved commanders, none through the filter or the format"
        );
        assert_eq!(maybe_note(&Ok((2, vec![card()]))), None, "cards to swipe");
    }

    #[test]
    fn on_maybe_up_saves_nothing_and_left_only_passes() {
        let mode = SwipeMode::Commanders(Door::Suggested);
        assert_eq!(
            swipes(mode, Some(Source::Search)),
            (
                vec![Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down],
                /* dismisses */ true
            )
        );
        assert_eq!(
            swipes(mode, Some(Source::Maybeboard)),
            (vec![Swipe::Left, Swipe::Right, Swipe::Down], false)
        );
    }

    /// The fixture card with `type_line`, for the commander rules.
    fn commander(type_line: &str) -> Card {
        let mut card = card();
        card.scryfall_data.type_line = Some(type_line.to_owned());
        card
    }

    #[test]
    fn the_merged_ranking_s_doors_deal_it_and_the_search_modes_don_t() {
        assert_eq!(
            SwipeMode::Commanders(Door::Suggested).door(),
            Some(Door::Suggested)
        );
        let deck = Door::DeckCreation(Format::Commander);
        assert_eq!(SwipeMode::Commanders(deck).door(), Some(deck));
        for mode in [
            SwipeMode::Commander(Format::Commander),
            SwipeMode::Partner,
            SwipeMode::Background,
            SwipeMode::SignatureSpell,
        ] {
            assert_eq!(mode.door(), None, "{mode:?}");
        }
        assert_eq!(
            SwipeMode::Commanders(Door::Suggested).slot(),
            None,
            "not a search"
        );
    }

    #[test]
    fn deck_creation_names_the_format_s_leader_and_suggested_a_commander() {
        assert_eq!(SwipeMode::Commanders(Door::Suggested).noun(), "commander");
        assert_eq!(
            SwipeMode::Commanders(Door::DeckCreation(Format::Commander)).noun(),
            SwipeMode::Commander(Format::Commander).noun()
        );
        assert_eq!(
            SwipeMode::Commanders(Door::DeckCreation(Format::Oathbreaker)).noun(),
            "oathbreaker"
        );
    }

    #[test]
    fn only_a_spell_pile_with_no_oathbreaker_asks_for_one() {
        let oathbreaker = commander("Legendary Planeswalker");
        let spell = SwipeMode::SignatureSpell;
        assert_eq!(no_commander_line(spell, None), Some(NO_OATHBREAKER));
        assert_eq!(no_commander_line(spell, Some(&oathbreaker)), None);
        assert_eq!(no_commander_line(SwipeMode::Partner, None), None);
    }

    #[test]
    fn a_next_deal_leaves_out_the_pile_and_the_host_s_exclusions() {
        let mut stack: CardStack<SelectSwipe> = CardStack::default();
        let dealt = card();
        stack.replace(vec![dealt.clone()]);
        let host = Uuid::new_v4();
        let ids = dealt_ids(&stack, &HashSet::from([host]));
        assert!(ids.contains(&dealt.scryfall_data.oracle_id.unwrap()));
        assert!(ids.contains(&host));
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn undo_brings_a_card_back_from_the_side_it_left_by() {
        for (swiped, back_from) in [
            (SelectSwipe::Maybe(Uuid::nil()), Direction::Up),
            (SelectSwipe::UnsavedUp, Direction::Up),
            (SelectSwipe::Skip, Direction::Left),
            (SelectSwipe::Dismissed(Uuid::nil()), Direction::Left),
        ] {
            let mut stack: CardStack<SelectSwipe> = CardStack::default();
            stack.replace(vec![card(), card()]);
            stack.record(swiped);
            let _ = stack.advance();
            assert_eq!(undo_step(&mut stack), Some(swiped), "{swiped:?}");
            assert_eq!(stack.entering(), Some(back_from), "{swiped:?}");
            assert_eq!(stack.index(), 0, "{swiped:?}");
        }
    }

    #[test]
    fn every_card_key_reaches_the_screen_through_its_open_details_drawer() {
        use crate::inbound::cards::card_info::{DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS};
        assert_eq!(
            DETAILS_DRAWER_CLASS, "card-details-drawer",
            "the drawer's own class"
        );
        assert_eq!(THROUGH_DRAWER_KEYS, zwipe_ui::shortcuts::CARD_READ_KEYS);
        for (key, does) in [
            ("p", Shortcut::Printings),
            (zwipe_ui::shortcuts::SEND_TO_KEY, Shortcut::SendTo),
            ("i", Shortcut::Image),
            ("v", Shortcut::Flip),
            ("d", Shortcut::Details),
        ] {
            assert!(THROUGH_DRAWER_KEYS.contains(&key), "{key}");
            assert_eq!(
                shortcuts::swipe_screen_shortcut(key),
                Some(does),
                "{key} acts on the card from the drawer"
            );
        }
        assert_eq!(
            SWIPE_KEYS_THROUGH,
            (DETAILS_DRAWER_CLASS, &THROUGH_DRAWER_KEYS),
            "the commander swipe hears v through its drawer, as deck Add does"
        );
    }

    thread_local! {
        /// Which page is up: 0 for none, else its number.
        static PAGE: Cell<u8> = const { Cell::new(0) };
        /// The pile, as each page leaves it for the next.
        static LEFT: RefCell<Option<CardStack<SelectSwipe>>> = const { RefCell::new(None) };
        /// The pile of the page that is up.
        static SHOWN: Cell<Option<Signal<CardStack<SelectSwipe>>>> = const { Cell::new(None) };
    }

    /// Holds the page that is up, over what the pile's pages share.
    #[component]
    fn Pages() -> Element {
        let kept: Rc<Kept> = use_hook(Rc::default);
        use_context_provider(|| kept);
        let page = PAGE.get();
        rsx! {
            if page > 0 {
                PilePage { key: "{page}" }
            }
        }
    }

    #[component]
    fn PilePage() -> Element {
        let stack = use_signal(|| LEFT.take().unwrap_or_default());
        let mounted = use_mounted();
        use_hook(move || {
            consume_context::<Rc<Kept>>().show(stack, mounted);
            SHOWN.set(Some(stack));
        });
        use_drop(move || LEFT.set(Some(stack.peek().clone())));
        rsx! {}
    }

    /// Puts page `page` up in place of the last one.
    fn turn_to(dom: &mut VirtualDom, page: u8) {
        PAGE.set(page);
        dom.mark_dirty(ScopeId::APP);
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
    }

    /// Runs `f` on the pile of the page that is up.
    fn on_pile<T>(dom: &VirtualDom, f: impl FnOnce(&mut CardStack<SelectSwipe>) -> T) -> T {
        let mut stack = SHOWN.get().expect("a page is up");
        dom.in_runtime(|| f(&mut stack.write()))
    }

    /// Page 1 up, with its one card saved.
    fn saved_on_page_one() -> VirtualDom {
        LEFT.take();
        PAGE.set(1);
        let mut dom = VirtualDom::new(Pages);
        dom.rebuild_in_place();
        let oracle_id = card().scryfall_data.oracle_id.expect("an oracle id");
        on_pile(&dom, |pile| {
            pile.insert_current(card());
            pile.record(SelectSwipe::Maybe(oracle_id));
            pile.advance();
        });
        dom
    }

    /// Refuses the save of the pile's card, as its task does from the root.
    fn refuse(dom: &VirtualDom) {
        dom.in_scope(ScopeId::APP, || {
            consume_context::<Rc<Kept>>().refuse(card());
        });
    }

    #[test]
    fn a_save_refused_after_the_page_went_is_off_the_pile_back_finds() {
        for refused_while_away in [false, true] {
            let mut dom = saved_on_page_one();
            turn_to(&mut dom, 0);
            if refused_while_away {
                refuse(&dom);
            }
            turn_to(&mut dom, 2);
            if !refused_while_away {
                refuse(&dom);
            }
            on_pile(&dom, |pile| {
                let on_top = pile.current().map(|c| c.scryfall_data.id);
                assert_eq!(
                    on_top,
                    Some(card().scryfall_data.id),
                    "refused while away: {refused_while_away}"
                );
                assert_eq!(pile.len(), 1, "the card is there once");
                assert_eq!(undo_step(pile), None, "no save left to undo");
            });
        }
    }

    #[test]
    fn a_save_undone_before_it_is_refused_leaves_its_card_there_once() {
        let mut dom = saved_on_page_one();
        turn_to(&mut dom, 0);
        turn_to(&mut dom, 2);
        assert!(on_pile(&dom, undo_step).is_some(), "the save is undone");
        refuse(&dom);
        assert_eq!(on_pile(&dom, |pile| pile.len()), 1);
    }

    /// The page's own confirmation waits on the page. The error toast and the pile don't.
    #[test]
    fn a_refused_save_says_so_wherever_the_user_is() {
        let src = include_str!("swipe_select.rs");
        let (_, refused) = src.split_once("if !saved {").expect("the refused save");
        let (anywhere, _) = refused
            .split_once("confirm.say(NOT_SAVED)")
            .expect("the chip");
        assert!(anywhere.contains("save_failed(&card.scryfall_data.name)"));
        assert!(anywhere.contains("carry_title(&failed)"));
        assert!(anywhere.contains("toast.error(title"));
        assert!(anywhere.contains("kept.refuse(card)"));
    }
}
