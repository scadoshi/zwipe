//! Full-screen "Swipe select" screen: swipe to pick a command-zone card.
//!
//! Rendered as a sibling overlay above the create/edit form and toggled by
//! `open`: it stays mounted while closed so its filter and swipe position
//! persist, letting you commit a pick and reopen right where you left off. The
//! [`SwipeMode`] decides the always-on pool (commander, partner, background, or
//! signature spell); cards are served in **popularity order** through the
//! full [`CardFilterPanel`]. Swipe **left** to skip, **right** to choose,
//! **down** to undo; **up** saves to the commander maybeboard (commander and
//! partner modes only: the pile advances and selection continues).
//!
//! [`SwipeMode::Suggested`] deals the merged commander ranking a page at a time
//! instead of a search, starting from the host's filter (`start_filter`). There a
//! left swipe dismisses the commander for a week and the eyeball sheet carries the
//! reasons it was suggested.
//!
//! What the overlay knows and does is `zwipe_ui::screens::swipe_select`; this
//! file draws its state and performs its effects.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use components::hint::ContentHintDialog;
use components::icons::{self, EyeIcon};
use components::swipe_stack::{SwipeDock, use_swipe_control};
use components::{
    DockAction, DockButtonGhost, DockFilter, FromRow, MAYBEBOARD, MAYBEBOARD_EDITS, Mounted,
    RootModel, SELECT_LABELS, SETTLE_WAIT, ScreenLoadFailed, SuggestedBolt, ToastOptions, Toasts,
    use_mounted, use_overlay_back, use_toast, writes_settled,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_core::http::contracts::suggestions::HttpCommanderDeal;
use zwipe_ui::commander::maybeboard;
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::generation::Ticket;
use zwipe_ui::hint::{SwipeSelectMode, one_time};
use zwipe_ui::screens::add_cards;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
pub(crate) use zwipe_ui::screens::swipe_select::Mode as SwipeMode;
use zwipe_ui::screens::swipe_select::{self as model, Action, Destination, Effect, State, Status};
use zwipe_ui::stack;
use zwipe_ui::stores::undo::UNDO_FAILED;
use zwipe_ui::toast::{Toast, ToastKind};

use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::interactions::swipe::{SwipeDownArea, SwipeStack};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::swipe_confirm::{self, Said, SwipeConfirmChip};
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::component;
use crate::inbound::components::{hint_dialog, ui_toast};
use crate::inbound::screens::deck::card::components::card_info::{
    CardDetailsSheet, CardSkeleton, use_describe_tag,
};
use crate::inbound::screens::deck::card::components::card_row::OtagExamplesOpen;
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;
use crate::outbound::timer;

/// Pixels a down swipe on the pile's end travels to undo, as on a card.
const SWIPE_DISTANCE_PX: f64 = 90.0;
/// Pixels per millisecond a flick on the pile's end needs to undo.
const SWIPE_SPEED_PX_PER_MS: f64 = 2.5;

/// What a pile's saves share with the page Back opens, which starts from a copy of the pile's model.
#[derive(Default)]
struct Kept {
    /// Commanders a Save found already on the maybeboard, or couldn't check, which Undo leaves
    /// there: it takes back only what the pile added. Shared, so a Save that answers after the page
    /// goes still marks its commander for the pile Back finds.
    held: RefCell<HashSet<Uuid>>,
    /// The page last showing the pile.
    page: Cell<Option<(Signal<State>, Mounted)>>,
    /// Answers that came with no page up, for the next one.
    late: RefCell<Vec<Action>>,
}

impl Kept {
    /// Makes `model`'s page the one that takes the pile's answers, starting with those that came
    /// while none was up.
    fn show(&self, model: Signal<State>, mounted: Mounted) {
        self.page.set(Some((model, mounted)));
        for action in self.late.take() {
            self.tell(action);
        }
    }

    /// Gives the pile an answer to a page that has gone. That page's save has said it already, so
    /// the model's effects are dropped.
    fn tell(&self, action: Action) {
        match self.page.get().filter(|(_, mounted)| mounted.get()) {
            Some((mut model, _)) => {
                let _said = model.write().update(action);
            }
            None => self.late.borrow_mut().push(action),
        }
    }
}

/// The overlay's model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    mounted: Mounted,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage_buffer: Signal<UsageBuffer>,
    toast: Toasts,
    hint_open: Signal<bool>,
    entering: Signal<Option<Direction>>,
    host_screen: &'static str,
    on_select: EventHandler<Card>,
    on_close: EventHandler<()>,
    /// The swipe confirmation chip's words.
    said: Said,
    /// What the pile's saves found, in the root with the saves and skips it has out, which land
    /// after the page goes.
    saved: RootModel<Rc<Kept>>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Feeds a reply back through [`Self::dispatch`] while the page is up. Its model and chip go
    /// with it, so a save's reply that lands later goes to the pile Back finds.
    fn answer(self, action: Action) {
        if self.mounted.get() {
            self.dispatch(action);
        } else {
            self.saved.model.peek().tell(action);
        }
    }

    /// Takes back the swipe an undo just reversed, which left by `side`: a left swipe was a skip
    /// of the card it brings back, and an up swipe a save.
    fn take_back(self, side: stack::Direction) {
        let usage = self.usage_buffer.peek();
        usage.take_back_swipe(side);
        if matches!(side, stack::Direction::Left | stack::Direction::Up) {
            let card = self
                .model
                .peek()
                .current()
                .and_then(|c| c.scryfall_data.oracle_id);
            usage.take_back_select_signal(card, side);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::answer`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
            }
            Effect::SearchCommanders { ticket, query } => {
                if self.session.peek().is_some() {
                    self.usage_buffer.peek().record_search();
                }
                self.search(ticket, *query, "zwipe select search failed");
            }
            Effect::LoadMore { ticket, query } => {
                self.search(ticket, *query, "zwipe select load-more failed");
            }
            Effect::LoadMaybeboard { ticket } => self.load_maybeboard(ticket),
            Effect::DealCommanders { ticket, request } => self.deal(ticket, *request),
            Effect::DismissCommander(oracle_id) => {
                // Quiet like a deck skip: the pile already moved on, and a
                // failed post only means it comes back sooner.
                let client = self.client;
                self.saved.write(Some((MAYBEBOARD, oracle_id)), async move {
                    let reply = match self.fresh().await {
                        Ok(session) => client().dismiss_commander(oracle_id, &session).await,
                        Err(e) => Err(e),
                    };
                    if let Err(e) = reply {
                        tracing::warn!("dismiss commander failed: {e}");
                    }
                });
            }
            Effect::UndismissCommander(oracle_id) => {
                // Quiet like the dismissal itself: the card is already back.
                let client = self.client;
                self.saved.write(Some((MAYBEBOARD, oracle_id)), async move {
                    let reply = match self.fresh().await {
                        Ok(session) => client().undismiss_commander(oracle_id, &session).await,
                        Err(e) => Err(e),
                    };
                    if let Err(e) = reply {
                        tracing::warn!("undo commander dismissal failed: {e}");
                        self.report("undismiss_commander", &e);
                    }
                });
            }
            Effect::AddMaybeboardCard { ticket, oracle_id } => {
                self.add_maybeboard_card(ticket, oracle_id);
            }
            Effect::RemoveMaybeboardCard { ticket, oracle_id } => {
                let client = self.client;
                let kept = Rc::clone(&self.saved.model.peek());
                self.saved.write(Some(MAYBEBOARD_EDITS), async move {
                    // The row was there before this pile's Save, so the undo leaves it. The model's
                    // removal settles with no toast of its own.
                    if kept.held.borrow_mut().remove(&oracle_id) {
                        self.answer(Action::Failed { ticket });
                        if self.mounted.get() {
                            swipe_confirm::confirm(
                                self.said,
                                &Toast::quick(ToastKind::Info, model::STILL_SAVED),
                            );
                        }
                        return;
                    }
                    let reply = match self.fresh().await {
                        Ok(session) => {
                            client()
                                .remove_commander_maybeboard_card(oracle_id, &session)
                                .await
                        }
                        Err(e) => Err(e),
                    };
                    self.settle(
                        ticket,
                        reply,
                        "undo commander maybeboard save failed",
                        "undo_commander_maybeboard",
                    );
                });
            }
            Effect::Enter(direction) => {
                self.take_back(direction);
                let mut entering = self.entering;
                entering.set(Some(match direction {
                    stack::Direction::Left => Direction::Left,
                    stack::Direction::Right => Direction::Right,
                    stack::Direction::Up => Direction::Up,
                }));
            }
            Effect::Pick(card) => self.on_select.call(*card),
            Effect::Navigate(Destination::Previous) => self.on_close.call(()),
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
            Effect::Confirm(toast) | Effect::Quiet(toast) => {
                swipe_confirm::confirm(self.said, &toast);
            }
        }
    }

    /// Saves `oracle_id` to the commander maybeboard. A failure names the card and brings it back
    /// on top, which the model's answer to the failure says, in place of the generic toast. Once
    /// the page has gone a toast here names it.
    fn add_maybeboard_card(self, ticket: Ticket, oracle_id: Uuid) {
        let client = self.client;
        let kept = Rc::clone(&self.saved.model.peek());
        let failed = self.model.peek().save_failed_line(oracle_id);
        self.saved.write(Some(MAYBEBOARD_EDITS), async move {
            let reply = match self.fresh().await {
                Ok(session) => {
                    // The pile deals commanders already saved: note those, so Undo leaves them. One
                    // that can't be checked is left too, rather than taken off a list it was on.
                    let list = client().fetch_commander_maybeboard(&session).await.ok();
                    maybeboard::note_held(&mut kept.held.borrow_mut(), oracle_id, list.as_deref());
                    client()
                        .add_commander_maybeboard_card(oracle_id, &session)
                        .await
                }
                Err(e) => Err(e),
            };
            match reply {
                Ok(()) => self.answer(Action::Landed { ticket }),
                Err(e) => {
                    tracing::warn!("add to commander maybeboard failed: {e}");
                    self.report("add_commander_maybeboard", &e);
                    if !self.mounted.get() {
                        self.toast
                            .error(components::carry_title(&failed), ToastOptions::default());
                    }
                    self.answer(Action::Failed { ticket });
                }
            }
        });
    }

    /// Runs a page search and answers with [`Action::Found`], or with
    /// [`Action::Failed`] after logging `failure`.
    fn search(self, ticket: Ticket, query: CardQuery, failure: &'static str) {
        let Some(session) = self.session.peek().clone() else {
            self.answer(Action::Failed { ticket });
            return;
        };
        let client = self.client;
        spawn(async move {
            let reply = client()
                .search_commanders(&query, UniversesBeyond::FollowSetting, &session)
                .await;
            self.answer(match reply {
                Ok(cards) => Action::Found { ticket, cards },
                Err(e) => {
                    tracing::warn!("{failure}: {e}");
                    Action::Failed { ticket }
                }
            });
        });
    }

    /// Asks the merged ranking for `request` and answers with [`Action::Dealt`], logging a
    /// failure.
    fn deal(self, ticket: Ticket, request: HttpCommanderDeal) {
        let client = self.client;
        spawn(async move {
            let reply = match self.fresh().await {
                Ok(session) => client().deal_commanders(request, &session).await,
                Err(e) => Err(e),
            };
            let reply = reply.map_err(|e| tracing::warn!("swipe select deal failed: {e}"));
            self.answer(Action::Dealt { ticket, reply });
        });
    }

    /// Loads the user's commander maybeboard and answers with [`Action::MaybeboardLoaded`], or
    /// with [`Action::Failed`] after logging the failure.
    fn load_maybeboard(self, ticket: Ticket) {
        let client = self.client;
        spawn(async move {
            let reply = match self.fresh().await {
                Ok(session) => client().fetch_commander_maybeboard(&session).await,
                Err(e) => Err(e),
            };
            self.answer(match reply {
                Ok(saved) => Action::MaybeboardLoaded { ticket, saved },
                Err(e) => {
                    tracing::warn!("swipe select maybeboard load failed: {e}");
                    Action::Failed { ticket }
                }
            });
        });
    }

    /// The oracle ids on the user's commander maybeboard; none when it can't be read, so a pile
    /// still deals. The saves still out land first, for as long as a slow one is worth the wait.
    async fn saved_commanders(self) -> HashSet<Uuid> {
        writes_settled(MAYBEBOARD, timer::sleep(SETTLE_WAIT)).await;
        let client = self.client;
        let Ok(session) = self.fresh().await else {
            return HashSet::new();
        };
        match client().fetch_commander_maybeboard(&session).await {
            Ok(saved) => saved
                .iter()
                .filter_map(|c| c.scryfall_data.oracle_id)
                .collect(),
            Err(e) => {
                tracing::warn!("swipe select maybeboard read failed: {e}");
                HashSet::new()
            }
        }
    }

    /// The session with an access token that is still good, refreshed first when it is due.
    async fn fresh(self) -> Result<Session, ClientError> {
        self.session.ensure_fresh(self.client).await
    }

    /// Answers the undo of a maybeboard save: [`Action::Landed`], or on a failure a
    /// warning, a report under `op`, the error toast and [`Action::Failed`].
    fn settle(
        self,
        ticket: Ticket,
        reply: Result<(), ClientError>,
        warning: &'static str,
        op: &'static str,
    ) {
        match reply {
            Ok(()) => self.answer(Action::Landed { ticket }),
            Err(e) => {
                tracing::warn!("{warning}: {e}");
                self.report(op, &e);
                self.toast.error(
                    components::carry_title(&e.user_message_or(UNDO_FAILED)),
                    ToastOptions::default(),
                );
                self.answer(Action::Failed { ticket });
            }
        }
    }

    /// Reports a failed request under the host screen and this overlay.
    fn report(self, op: &'static str, e: &ClientError) {
        self.usage_buffer
            .peek()
            .report_error(self.host_screen, component::SWIPE_SELECT, op, e);
    }
}

/// In-place swipe picker for a command-zone slot. Toggled by `open`; `mode` is
/// the (reactive) slot to fill. `on_select` fires with the chosen card;
/// `on_close` cancels. Reads `Session` + `ZwipeClient` from context.
#[component]
pub(crate) fn SwipeSelect(
    open: Signal<bool>,
    mode: ReadSignal<Option<SwipeMode>>,
    on_select: EventHandler<Card>,
    on_close: EventHandler<()>,
    /// Host screen const for error-report breadcrumbs, passed through to the
    /// printing sheet (this overlay serves deck edit and deck create).
    host_screen: &'static str,
    /// Oracle ids kept out of the pile. The commander maybeboard passes its
    /// own saves here (its Swipe is discovery: a saved commander is a wasted
    /// deal); deck create/edit pass the cards already in the command zone, so
    /// the partner stack never offers the commander.
    #[props(default)]
    exclude_oracle_ids: Option<ReadSignal<HashSet<Uuid>>>,
    /// The host's filter, which the pile starts from: an open that finds it
    /// changed since the last deals again under it, on Search.
    #[props(default)]
    start_filter: Option<ReadSignal<CardQueryBuilder>>,
    /// Decks the suggested reasons count against, as the host knows it.
    #[props(default)]
    reasons_deck_count: Option<ReadSignal<u32>>,
    /// Whether a pick starts a new deck, as from the commander maybeboard,
    /// which the hint then says.
    #[props(default)]
    starts_deck: bool,
    /// The line in place of the card while `mode` is `None`, for a slot whose pile waits on
    /// another pick.
    #[props(default)]
    no_mode_line: Option<&'static str>,
) -> Element {
    // The overlay, its pile and its filter outlive a page opened over it (a set chip), so Back finds them as they were.
    let slot = |name: &str| format!("swipe-select {host_screen} {:?} {name}", mode.peek());
    components::use_kept_open(&slot("open"), open);
    // OS back gesture closes this overlay before touching the router.
    let layer = use_overlay_back(open);
    let usage_buffer: Signal<UsageBuffer> = use_context();
    let kept = components::use_kept(&slot("kept"), Rc::<Kept>::default);
    let saved = RootModel::use_new(move || Rc::clone(&kept.peek()));
    use_drop(move || saved.leave());
    let driver = Driver {
        model: components::use_kept(&slot("model"), State::new),
        mounted: use_mounted(),
        session: use_context(),
        client: use_context(),
        usage_buffer,
        toast: use_toast(),
        hint_open: use_signal(|| false),
        entering: use_signal(|| None),
        host_screen,
        on_select,
        on_close,
        said: components::use_kept(&slot("said"), || None),
        saved,
    };
    use_hook(move || saved.model.peek().show(driver.model, driver.mounted));
    let mut hint_open = driver.hint_open;
    let entering = driver.entering;

    // This overlay's own filter, apart from the add screen's. Starts
    // sortless: the server's popularity ordering is the default. Persists across open/close
    // because this component stays mounted.
    let mut filter_builder = components::use_kept(&slot("filter"), CardQueryBuilder::new);
    let mut filter_reset_counter = components::use_kept(&slot("filter_resets"), || 0u32);
    // The counter value the pile was last searched for: the sheet's Apply
    // bumps the counter, and Refresh bumps it and searches itself.
    let mut searched_counter = components::use_kept(&slot("searched"), || 0u32);

    let mut filters_overlay_open = use_signal(|| false);
    let show_details = use_signal(|| false);
    // The dock's Image button asks the stack to lift its top card.
    let lift_top = use_signal(|| false);
    // The face each card shows, the front where it has none: its stack image and its details
    // drawer show it, and either's flip turns it, so the image and the details turn together.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut printing_open = use_signal(|| false);

    // Each open hands the model the mode, the filter, the reasons' deck count
    // and the host's exclusions; the model keeps the pile or deals afresh, and
    // offers the hint on the first open. A host filter that changed since deals
    // again under it.
    // The deck form's Commander pile leaves out the commanders already on the commander maybeboard,
    // as Suggested does. Its ids are read while the overlay is closed, so an open has them; the
    // Commanders screen's own swipe has its host leave them out already.
    let leaves_saved_out =
        move || !starts_deck && matches!(*mode.peek(), Some(SwipeMode::Commander(_)));
    let mut saved_ids: Signal<Option<HashSet<Uuid>>> = use_signal(|| None);
    use_effect(move || {
        // The format picked later sets the mode, so this effect follows it.
        let _ = mode();
        if open() || !leaves_saved_out() {
            return;
        }
        // The next open waits for this read, so a commander saved since the last open is left out.
        saved_ids.set(None);
        spawn(async move {
            saved_ids.set(Some(driver.saved_commanders().await));
        });
    });

    use_effect(move || {
        if !open() {
            return;
        }
        // Waits for the saved commanders, then opens: the pile never deals one first.
        if leaves_saved_out() && saved_ids.read().is_none() {
            return;
        }
        let mode = mode.peek().clone();
        let filter = filter_builder.peek().clone();
        let deck_count = reasons_deck_count.map_or(0, |count| *count.peek());
        let mut excluded = exclude_oracle_ids.map_or_default(|ids| ids.peek().clone());
        if leaves_saved_out() {
            excluded.extend(saved_ids.peek().iter().flatten().copied());
        }
        driver.dispatch(Action::Open {
            mode,
            filter,
            deck_count,
            excluded,
            from: starts_deck,
        });
        let on_search = driver.model.peek().source() != Some(add_cards::Source::Maybeboard);
        if let Some(start) = start_filter.filter(|_| on_search) {
            let start = start.peek().clone();
            if *driver.model.peek().filter() != start {
                driver.dispatch(Action::Filter(start));
            }
        }
        // An open back on Search takes Search's own filter: the sheet shows it, its sections reset.
        let dealt_under = driver.model.peek().filter().clone();
        if *filter_builder.peek() != dealt_under {
            filter_builder.set(dealt_under);
            let counter = filter_reset_counter.peek().wrapping_add(1);
            searched_counter.set(counter);
            filter_reset_counter.set(counter);
        }
    });

    // A pile kept while its next page loaded asks for that page again.
    use_effect(move || driver.dispatch(Action::Returned));

    // The filter sheet's Apply bumped the counter: search again.
    use_effect(move || {
        let counter = filter_reset_counter();
        if counter == *searched_counter.peek() {
            return;
        }
        searched_counter.set(counter);
        let filter = filter_builder.peek().clone();
        driver.dispatch(Action::Filter(filter));
    });

    // Bumps the counter so the filter sections reset with the pile, and
    // searches again from the top.
    let mut refresh = move || {
        let counter = filter_reset_counter().wrapping_add(1);
        searched_counter.set(counter);
        filter_reset_counter.set(counter);
        let filter = filter_builder.peek().clone();
        driver.dispatch(Action::Refresh(filter));
    };

    // The From chip: the model parks this source's filter and deals the other, and the filter
    // sheet shows the filter it took back, its sections reset to it.
    let mut pick_source = move |to: add_cards::Source| {
        driver.dispatch(Action::PickSource(to));
        let taken = driver.model.peek().filter().clone();
        filter_builder.set(taken);
        let counter = filter_reset_counter().wrapping_add(1);
        searched_counter.set(counter);
        filter_reset_counter.set(counter);
    };

    // The screen stays mounted and fades via CSS (`.show`). The inner content is
    // unmounted whenever closed so a just-committed card can't snap back to
    // center mid-fade; the solid screen simply fades out, easing the form in.
    let screen_class = if open() {
        "screen swipe-select-screen show"
    } else {
        "screen swipe-select-screen"
    };

    // Read from the prop, as the model takes the mode only after an open's first draw.
    let no_mode_line = no_mode_line.filter(|_| mode.read().is_none());
    let state = driver.model.read();
    let (window, current_card) = if open() && no_mode_line.is_none() {
        (state.window().to_vec(), state.current().cloned())
    } else {
        (Vec::new(), None)
    };
    let has_cards = !window.is_empty();
    let can_undo = state.can_undo();
    let printing_card = current_card.clone();
    let status = state.status();
    let load_failure = state.load_failure();
    let empty_line = no_mode_line
        .map(str::to_owned)
        .or_else(|| (status == Status::Empty).then(|| state.message()).flatten());
    let end_spans = state.end_spans();
    let noun = state.noun();
    let suggested = state.is_suggested();
    let suggested_on = state.suggested_on();
    // Up-swipe = "maybe this commander" (per-user save), so it's only live in
    // the modes whose pool is commanders.
    let maybe_enabled = state.can_save();
    let current_reasons = state.reasons().cloned();
    let deck_count = state.deck_count();
    drop(state);
    // The reasons behind the card on top, for the details sheet's body. Its
    // shared-tag chips take the sheet's own description lookup and the host's
    // examples opener as props: the suggested commanders screen provides the
    // opener, and its examples overlay draws over this screen and the sheet.
    let describe_tag = use_describe_tag();
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let source = driver.model.read().source();
    let hint_mode = if suggested {
        SwipeSelectMode::Suggested { has_filter: true }
    } else if starts_deck {
        SwipeSelectMode::StartsDeck {
            from_maybe: source == Some(add_cards::Source::Maybeboard),
        }
    } else {
        SwipeSelectMode::Picking(noun)
    };
    // The header takes the short name where the hint spells it out.
    let title = if suggested {
        zwipe_ui::screens::swipe_select::SUGGESTED_HEADER
    } else {
        hint_mode.title()
    };
    let mut allowed = vec![Direction::Left, Direction::Right, Direction::Down];
    if maybe_enabled {
        allowed.push(Direction::Up);
    }
    let control = use_swipe_control();

    // While cards are on their way and none shows, the From row and the docks are ghosts too.
    let ghost = status == Status::Loading;
    // Apply bumps the counter, and the pile searches again.
    let mut apply_filter = move |applied: CardQueryBuilder| {
        filter_builder.set(applied);
        let next = filter_reset_counter.peek().wrapping_add(1);
        filter_reset_counter.set(next);
    };
    let dock = rsx! {
        div { class: "action-dock",
            // The Commanders pile's own order, or popularity's with the bolt off.
            if suggested {
                if ghost {
                    DockButtonGhost {}
                } else {
                    SuggestedBolt {
                        on: suggested_on,
                        onclick: move |()| driver.dispatch(Action::ToggleSuggested),
                    }
                }
            }
            // Popularity order is this screen's default (no sort), so any user
            // filter or explicit sort lights the dot.
            DockFilter {
                label: model::FILTER,
                dot: model::filter_lit(&filter_builder.read()),
                active: !filter_builder.read().is_empty(),
                ghost,
                onclick: move |()| filters_overlay_open.set(true),
                on_reset: move |()| {
                    let blank = draft::plain_reset(&filter_builder.peek());
                    apply_filter(blank);
                },
            }
            if ghost {
                DockButtonGhost {}
                DockButtonGhost {}
            } else {
                DockAction {
                    label: model::REFRESH,
                    icon: icons::REFRESH,
                    onclick: move |()| refresh(),
                }
                button {
                    class: "action-dock-btn",
                    "aria-label": "Card details",
                    disabled: !has_cards,
                    onclick: move |_| {
                        let mut open = show_details;
                        open.toggle();
                    },
                    EyeIcon {}
                }
            }
        }
    };

    rsx! {
        div { class: "{screen_class}", style: layer().map(|z| format!("--overlay-z: {z};")),
            if open() {
                ScreenHeader {
                    back: move |()| driver.dispatch(Action::Back),
                    overlay: true,
                    title,
                    on_hint: move |()| hint_open.set(true),
                }

                SwipeScreenBody {
                    // Where the pile has sources, From and a chip per source on their own line
                    // above the card, the last swipe's chips at the line's right end; else the
                    // same line with only the last swipe's chips.
                    top: rsx! {
                    if let Some(source) = source {
                        FromRow {
                            picked: source,
                            on_pick: move |to: add_cards::Source| pick_source(to),
                            said: (driver.said)(),
                            at_end: false,
                            loading: ghost,
                        }
                    } else {
                        SwipeConfirmChip { said: driver.said, at_end: false }
                    }
                    },
                    card: rsx! {
                    if has_cards {
                        SwipeStack {
                            control: Some(control),
                            lift: Some(lift_top),
                            faces: Some(faces),
                            ghost: true,
                            cards: window,
                            allowed,
                            entering,
                            on_swipe_left: move |card: Card| {
                                usage_buffer().record_swipe(Direction::Left);
                                usage_buffer()
                                    .record_select_signal(card.scryfall_data.oracle_id, Direction::Left);
                                driver.dispatch(Action::Skip);
                            },
                            on_swipe_right: move |card: Card| {
                                usage_buffer().record_swipe(Direction::Right);
                                usage_buffer()
                                    .record_select_signal(card.scryfall_data.oracle_id, Direction::Right);
                                driver.dispatch(Action::Choose);
                            },
                            on_swipe_up: move |card: Card| {
                                // Save is non-committal: the pile advances and
                                // selection continues, exactly like a skip.
                                usage_buffer().record_swipe(Direction::Up);
                                usage_buffer()
                                    .record_select_signal(card.scryfall_data.oracle_id, Direction::Up);
                                driver.dispatch(Action::Save);
                            },
                            on_swipe_down: move |_card: Card| {
                                driver.dispatch(Action::Undo);
                            },
                        }
                    } else if let Some(message) = load_failure {
                        ScreenLoadFailed { message, on_retry: move |()| driver.dispatch(Action::Retry) }
                    } else if let Some(line) = empty_line {
                        // Why there is no card, inside the card's own box, as deck Add says it.
                        CardSkeleton { note: line }
                    } else if !end_spans.is_empty() {
                        // The end of the pile: a down swipe on the ghost card undoes the last
                        // swipe, as on a card.
                        SwipeDownArea {
                            config: SwipeConfig::new(
                                vec![Direction::Down],
                                SWIPE_DISTANCE_PX,
                                SWIPE_SPEED_PX_PER_MS,
                            ),
                            on_down: move |()| driver.dispatch(Action::Undo),
                            CardSkeleton { spans: end_spans }
                        }
                    } else {
                        CardSkeleton {}
                    }
                    },
                }

                // Filter, refresh and card details as the action dock. The
                // suggested ranking filters by the host's Show chips alone; a
                // chosen identity lights the dot.
                div { class: "swipe-bottom-row",
                    SwipeDock {
                        control,
                        buttons: if maybe_enabled { SELECT_LABELS.buttons() } else { SELECT_LABELS.without_up().buttons() },
                        right_tone: SELECT_LABELS.right_tone,
                        card_on_top: has_cards,
                        ghost,
                        labeled: false,
                        on_undo: move |()| driver.dispatch(Action::Undo),
                        can_undo,
                        {dock}
                    }
                }

                // Root-mounted (siblings of the ActionBar) so the bottom sheets
                // cover the footer, the printing sheet after the details sheet
                // so it draws over it.
                if let Some(card) = current_card {
                    CardDetailsSheet {
                        on_image: move |()| {
                            let mut lift = lift_top;
                            lift.set(true);
                        },
                        faces: Some(faces),
                        open: show_details,
                        card,
                        on_printings: move |()| printing_open.set(true),
                        // Folded under the row's chip at the body's end, so the foot keeps
                        // only its actions.
                        body_end: current_reasons.map(|reasons| rsx! {
                            components::SuggestionReasons {
                                reasons,
                                deck_count,
                                describe_tag,
                                on_examples,
                            }
                        }),
                    }
                }

                // Pick a printing → swap the focused card and close only Printings;
                // swipe-right selects that printing (persisted as commander_id).
                if let Some(card) = printing_card {
                    PrintingSheet {
                        card,
                        open: printing_open,
                        host_screen,
                        mode: PrintingsMode::Pick,
                        on_save: move |new_card: Card| driver.dispatch(Action::PickPrinting(Box::new(new_card))),
                    }
                }

                CardFilterPanel {
                    open: filters_overlay_open,
                    filter: filter_builder,
                    config: SheetConfig::default(),
                    on_apply: apply_filter,
                }

                ContentHintDialog {
                    open: hint_open,
                    actions: components::hint::guide_for_swipe_select(hint_mode),
                    content: one_time::swipe_select(hint_mode, one_time::DeckLayout::Narrow),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;
    use zwipe_core::domain::deck::format::Format;

    use super::*;

    thread_local! {
        /// Which page is up: 0 for none, else its number.
        static PAGE: Cell<u8> = const { Cell::new(0) };
        /// The pile's model, as each page leaves it for the next.
        static LEFT: RefCell<Option<State>> = const { RefCell::new(None) };
        /// What the pile's pages share.
        static KEPT: Rc<Kept> = Rc::default();
    }

    /// The model of the page that is up.
    #[derive(Clone, Copy)]
    struct Shown(Signal<Option<Signal<State>>>);

    fn app() -> Element {
        use_context_provider(|| Shown(Signal::new(None)));
        let page = PAGE.get();
        rsx! {
            if page > 0 {
                Page { key: "{page}" }
            }
        }
    }

    #[component]
    fn Page() -> Element {
        let model = use_signal(|| LEFT.take().unwrap_or_default());
        let mounted = use_mounted();
        let mut shown = use_context::<Shown>().0;
        use_hook(move || {
            KEPT.with(|kept| kept.show(model, mounted));
            shown.set(Some(model));
        });
        use_drop(move || LEFT.set(Some(model.peek().clone())));
        rsx! {}
    }

    /// Puts page `page` up in place of the last one.
    fn turn_to(dom: &mut VirtualDom, page: u8) {
        PAGE.set(page);
        dom.mark_dirty(ScopeId::APP);
        dom.render_immediate(&mut NoOpMutations);
    }

    /// Runs `action` on the page that is up.
    fn update(dom: &VirtualDom, action: Action) -> Vec<Effect> {
        dom.in_scope(ScopeId::APP, || {
            let shown = consume_context::<Shown>().0;
            let mut model = shown.peek().expect("a page is up");
            model.write().update(action)
        })
    }

    /// Saves the pile's one card on page 1 and returns the save's ticket.
    fn save_on_page_one(dom: &mut VirtualDom) -> Ticket {
        dom.rebuild_in_place();
        turn_to(dom, 1);
        let searched = update(
            dom,
            Action::Open {
                mode: Some(SwipeMode::Commander(Format::Commander)),
                filter: CardQueryBuilder::new(),
                deck_count: 0,
                excluded: HashSet::new(),
                from: false,
            },
        );
        let ticket = searched
            .iter()
            .find_map(|e| {
                if let Effect::SearchCommanders { ticket, .. } = e {
                    Some(*ticket)
                } else {
                    None
                }
            })
            .expect("the pile's search");
        let json = include_str!("../../../../../../../zwipe-ui/src/test_support/card.json");
        let card: Card = serde_json::from_str(json).expect("the card");
        let cards = vec![card];
        update(dom, Action::Found { ticket, cards });
        update(dom, Action::Save)
            .iter()
            .find_map(|e| {
                if let Effect::AddMaybeboardCard { ticket, .. } = e {
                    Some(*ticket)
                } else {
                    None
                }
            })
            .expect("the save")
    }

    /// Whether Undo on the page that is up sends a removal.
    fn undo_removes(dom: &VirtualDom) -> bool {
        update(dom, Action::Undo)
            .iter()
            .any(|e| matches!(e, Effect::RemoveMaybeboardCard { .. }))
    }

    #[test]
    fn a_refusal_after_the_page_went_reaches_the_pile_back_finds() {
        for refused_while_away in [false, true] {
            let mut dom = VirtualDom::new(app);
            let ticket = save_on_page_one(&mut dom);
            let refuse = |dom: &VirtualDom| {
                dom.in_scope(ScopeId::ROOT, || {
                    KEPT.with(|kept| kept.tell(Action::Failed { ticket }));
                });
            };
            turn_to(&mut dom, 0);
            if refused_while_away {
                refuse(&dom);
            }
            turn_to(&mut dom, 2);
            if !refused_while_away {
                refuse(&dom);
            }
            assert!(
                !undo_removes(&dom),
                "refused while away: {refused_while_away}"
            );
            turn_to(&mut dom, 0);
            LEFT.take();
        }
    }

    #[test]
    fn a_save_still_out_is_undone_with_a_removal() {
        let mut dom = VirtualDom::new(app);
        save_on_page_one(&mut dom);
        turn_to(&mut dom, 0);
        turn_to(&mut dom, 2);
        assert!(undo_removes(&dom));
    }
}
