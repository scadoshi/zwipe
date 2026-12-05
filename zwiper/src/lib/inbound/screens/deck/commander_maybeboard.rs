//! The Commanders screen: the commander maybeboard, then the suggested commanders under it
//! (`SuggestedSection`), one filter narrowing both, the dock's funnel at the bottom right.
//!
//! Maybeboard entries arrive three ways: up-swiping during any commander Swipe select,
//! up-swiping in this list's own Swipe overlay or a suggestion's Maybeboard, or tapping a
//! floating result chip under the Quick add input (a debounced commander-name search, hung
//! downward since this console sits at the top of the page). Right-swiping in a Swipe overlay,
//! or an expanded row's **Create deck**, seeds the create screen with that commander
//! (capacity-gated like the deck list's Create). **Remove** un-maybes an entry in place.
//!
//! What the Maybeboard knows and does is `zwipe_ui::screens::commander_maybeboard`, and the
//! Suggested list's `zwipe_ui::screens::suggested_commanders`; this file draws their state and
//! performs the Maybeboard's effects.

use std::collections::HashSet;
use std::iter;

use components::{
    AlertDialog, Button, ButtonVariant, CardListFold, Chip, ClearWrap, DialogAction, DockFilter,
    ListMore, MoreGhostRows, Toasts, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::deck::format::Format;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::commander::maybeboard::{Sort, SortBy};
use zwipe_ui::commander::more_page::{MoreItem, MorePage};
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::commander_maybeboard::{
    self as model, Action, Destination, Effect, QuickAddResults, State, Status,
};
use zwipe_ui::screens::{deck_list, suggested_commanders};

use super::commanders_suggested::SuggestedSection;
use super::components::danger_zone::DangerZoneAction;
use super::components::skeletons::{ChipGhost, ChipRowGhost, QuickAddSkeleton};
use super::components::swipe_select::{SwipeMode, SwipeSelect};
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::navigation::back_handler;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{Screen, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::card_row::{
    CardRow, OtagDescribe, OtagExamplesOpen, ShowRowArt,
};
use crate::inbound::screens::deck::card::components::image_preview::ImagePreview;
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;
use crate::inbound::screens::deck::create::CreateDeckCommanderSeed;
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;
use crate::outbound::{maybeboard_sort_store, timer};

/// One maybeboard entry: the shared expandable card row, with this screen's
/// Create deck / Remove pair riding the row's own action bar (`extra_actions`)
/// next to the shared Printing button.
#[component]
fn MaybeboardRow(
    card: Card,
    expanded_card: Signal<Option<Uuid>>,
    preview_card: Signal<Option<(ScryfallData, usize)>>,
    preview_dismissing: Signal<bool>,
    on_create: EventHandler<Card>,
    on_remove: EventHandler<Uuid>,
    on_printing: EventHandler<Card>,
) -> Element {
    let oracle_id = card.scryfall_data.oracle_id;
    let card_for_create = card.clone();
    rsx! {
        CardRow {
            card,
            qty: 1,
            expanded_card,
            preview_card,
            preview_dismissing,
            on_printing: move |c: Card| on_printing.call(c),
            extra_actions: rsx! {
                button {
                    class: "card-action-btn",
                    onclick: move |evt| {
                        evt.stop_propagation();
                        on_create.call(card_for_create.clone());
                    },
                    {model::CREATE_DECK}
                }
                if let Some(oid) = oracle_id {
                    button {
                        class: "card-action-btn",
                        onclick: move |evt| {
                            evt.stop_propagation();
                            on_remove.call(oid);
                        },
                        {model::REMOVE}
                    }
                }
            },
        }
    }
}

/// The maybeboard's model with the handles that perform its effects. Copy,
/// so every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
    seed: CreateDeckCommanderSeed,
    usage_buffer: Signal<UsageBuffer>,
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

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let authed = self.authed;
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
            }
            Effect::FetchMaybeboard(ticket) => {
                spawn(async move {
                    // try_run reports a failure and raises its error toast.
                    let reply = authed
                        .try_run("load_maybeboard", |c, s| async move {
                            c.fetch_commander_maybeboard(&s).await
                        })
                        .await;
                    self.dispatch(match reply {
                        Ok(cards) => Action::Loaded { ticket, cards },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::FetchDeckProfiles => {
                spawn(async move {
                    // Quiet: backs the create gate only; a failure leaves the
                    // gate open and telemetry records it.
                    let found = authed
                        .run_quiet("load_deck_profiles", |c, s| async move {
                            c.fetch_deck_profiles(&s).await
                        })
                        .await;
                    if let Some(profiles) = found {
                        self.dispatch(Action::DeckProfilesLoaded {
                            count: profiles.len(),
                        });
                    }
                });
            }
            Effect::Debounce { ticket, wait } => {
                spawn(async move {
                    timer::sleep(wait).await;
                    self.dispatch(Action::Debounced { ticket });
                });
            }
            Effect::SearchCommanders { ticket, query } => {
                let usage_buffer = self.usage_buffer;
                usage_buffer().record_search();
                spawn(async move {
                    // Quiet: fires per debounced keystroke; a toast per failed
                    // keypress would bury the screen, and the results simply
                    // stay stale.
                    let found = authed
                        .run_quiet("maybeboard_search", |c, s| async move {
                            c.search_commanders(&query, &s).await
                        })
                        .await;
                    self.dispatch(match found {
                        Some(cards) => Action::Searched { ticket, cards },
                        None => Action::Failed { ticket },
                    });
                });
            }
            Effect::AddCommander { ticket, oracle_id } => self.edit(
                "add_commander_maybeboard",
                ticket,
                Action::Added { ticket },
                move |c, s| async move { c.add_commander_maybeboard_card(oracle_id, &s).await },
            ),
            Effect::RemoveCommander { ticket, oracle_id } => self.edit(
                "remove_commander_maybeboard",
                ticket,
                Action::Removed { ticket },
                move |c, s| async move { c.remove_commander_maybeboard_card(oracle_id, &s).await },
            ),
            Effect::ClearMaybeboard(ticket) => self.edit(
                "clear_commander_maybeboard",
                ticket,
                Action::Cleared { ticket },
                |c, s| async move { c.clear_commander_maybeboard(&s).await },
            ),
            Effect::SeedCommander(card) => {
                let mut slot = self.seed.0;
                slot.set(Some(*card));
            }
            Effect::Navigate(Destination::DeckList) => {
                back_handler::back_or(self.navigator, Router::DeckList {});
            }
            Effect::Navigate(Destination::CreateDeck) => {
                self.navigator.push(Router::CreateDeck);
            }
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
            Effect::RememberSort(sort) => maybeboard_sort_store::infallible_save(sort),
        }
    }

    /// Runs the list edit `call`, reported under `op`, and answers with
    /// `done`, or with [`Action::Failed`] carrying `ticket` once the runner
    /// has raised its error toast.
    fn edit<Fut>(
        self,
        op: &'static str,
        ticket: Ticket,
        done: Action,
        call: impl FnOnce(ZwipeClient, Session) -> Fut + 'static,
    ) where
        Fut: Future<Output = Result<(), ClientError>> + 'static,
    {
        let authed = self.authed;
        spawn(async move {
            let reply = authed.run(op, call).await;
            self.dispatch(match reply {
                Some(()) => done,
                None => Action::Failed { ticket },
            });
        });
    }

    /// Starts a deck with `card`, through the create gate.
    fn create(self, card: Card) {
        let verified = self
            .session
            .peek()
            .as_ref()
            .is_none_or(|s| s.user.email_verified_at.is_some());
        self.dispatch(Action::Create {
            card: Box::new(card),
            verified,
        });
    }
}

/// The Commanders screen: the Maybeboard, with search-to-add, its own commander Swipe overlay and
/// per-entry Create deck and Remove, then the Suggested list.
#[component]
pub fn CommanderMaybeboard() -> Element {
    let driver = Driver {
        model: use_signal(|| State::with_sort(maybeboard_sort_store::restored())),
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(Screen::CommanderMaybeboard),
        session: use_context(),
        client: use_context(),
        hint_open: use_signal(|| false),
        seed: use_context(),
        usage_buffer: use_context(),
    };
    let auth_client = driver.client;
    let hint_open = driver.hint_open;
    // Offers the hint and fetches the list and the decks once per mount,
    // while the screen first draws, so the hint opens with the screen.
    use_hook(move || driver.dispatch(Action::Load));
    // Art-crop thumbnails on the rows, on by default; the "Art" chip in the
    // Show row toggles it, easing the thumbs in and out (the shared row keeps
    // them mounted, same as the deck cards screen). Screen-local.
    let mut show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));

    // Oracle-tag reveal inside expanded rows: the same wiring as the deck
    // cards screen: a description lookup from the shared catalog cache and an
    // examples-browse opener, handed to every CardRow via context. Without
    // these the rows keep plain, non-expandable otag chips.
    let cache: CatalogCache = use_context();
    use_effect(move || {
        cache.ensure_oracle_tags(auth_client);
    });
    let describe_tag = use_callback(move |slug: String| {
        cache.oracle_tags.cell().read().loaded().and_then(|tags| {
            tags.iter()
                .find(|t| t.slug == slug)
                .and_then(|t| t.description.clone())
        })
    });
    let mut otag_examples_open = use_signal(|| false);
    let mut otag_examples_slug = use_signal(String::new);
    let open_examples = use_callback(move |slug: String| {
        otag_examples_slug.set(slug);
        otag_examples_open.set(true);
    });
    use_context_provider(|| OtagDescribe(describe_tag));
    use_context_provider(|| OtagExamplesOpen(open_examples));

    let expanded_card: Signal<Option<Uuid>> = use_signal(|| None);
    let preview_card: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let preview_dismissing = use_signal(|| false);
    let mut swipe_open = use_signal(|| false);
    let swipe_mode = use_memo(|| Some(SwipeMode::Commander(Format::Commander)));
    // Suggested's swipe, opened from its list and rendered at the root beside the Maybeboard's.
    let mut suggested_swipe_open = use_signal(|| false);
    let suggested_swipe_mode = use_memo(|| Some(SwipeMode::Suggested));
    let suggested_deck_count = use_signal(|| 0u32);
    // Printing sheet target: the row whose Printing button was tapped. The
    // swap is display-local (the maybeboard is oracle-keyed; a refetch goes
    // back to the preferred printing), but a Create deck after swapping
    // carries the chosen printing into the new deck's commander slot.
    let mut printing_card: Signal<Option<Card>> = use_signal(|| None);
    let mut printing_open = use_signal(|| false);

    // This screen's own filter, blank by default and Reset returns to blank;
    // no format filter (the list is commanders only). Apply bumps the counter.
    let mut filter_builder = use_signal(CardQueryBuilder::new);
    let mut filter_reset_counter = use_signal(|| 0u32);
    // The Suggested list's model, which a picked printing swaps into too.
    let mut suggested = use_signal(suggested_commanders::State::new);
    let mut filters_overlay_open = use_signal(|| false);
    let mut show_clear_dialog = use_signal(|| false);

    // Tells the model when the Swipe overlay closes: its up swipes saved
    // entries, so the list fetches again.
    let mut swipe_was_open = use_signal(|| false);
    use_effect(move || {
        if swipe_open() {
            swipe_was_open.set(true);
        } else if *swipe_was_open.peek() {
            swipe_was_open.set(false);
            driver.dispatch(Action::SwipeClosed);
        }
    });

    let on_create = move |card: Card| driver.create(card);

    let clear_maybeboard = use_callback(move |()| {
        driver.dispatch(Action::Clear);
    });

    let on_remove = move |oracle_id: Uuid| driver.dispatch(Action::Remove(oracle_id));
    let create_from_suggested = use_callback(move |card: Card| driver.create(card));
    // A suggestion saved from its row lands in the Maybeboard: the list loads again.
    let reload_board = use_callback(move |()| driver.dispatch(Action::SwipeClosed));

    // Already-saved oracles: the Swipe overlay excludes them from its pile
    // (discovery wants fresh commanders; deck create/edit still serve saves).
    let saved_oracles = use_memo(move || -> HashSet<Uuid> { driver.model.read().saved_oracles() });

    // The card filter sheet narrows after the Show pips. `filter_reset_counter`
    // is the subscription (the sheet's Apply bumps it); the builder itself is
    // peeked so mid-edit sheet state doesn't reshuffle the list, mirroring the
    // deck cards screen.
    let _ = filter_reset_counter();
    let builder = filter_builder.peek().clone();
    let view = driver.model.read();
    let is_loading = view.status() == Status::Loading;
    let sort = view.sort();
    let nothing_saved = view.status() == Status::Empty;
    let query = view.query().to_owned();
    let quick_add = view.quick_add();
    let message = view.message(&builder);
    let filtered = view.shown(&builder);
    drop(view);

    // The list shows ten at a time; a new sort or an applied filter shows the first ten again.
    let mut more_page = use_signal(MorePage::new);
    let list_view = use_memo(move || (driver.model.read().sort(), filter_reset_counter()));
    use_effect(move || {
        let _view = list_view();
        more_page.write().reset();
    });
    let list_open = use_signal(|| true);
    let page = more_page.read().clone();
    let items = page
        .layout(&filtered, |c| c.scryfall_data.oracle_id)
        .into_iter()
        .map(|item| (item.key(|c| c.scryfall_data.id.to_string()), item));
    let ghosts = page.ghosts().clone();
    let offers_more = page.offers_more(filtered.len());
    let leaves = page.next_shows_the_rest(filtered.len());

    rsx! {
        div { class: "screen",
            ScreenHeader { title: model::SCREEN_TITLE, hint: hint_open, back: move |()| driver.dispatch(Action::Back) }

            OneTimeHintDialog { open: hint_open, hint: OneTimeHint::Commanders }

            div { class: "screen-content",
                // Bounded like the deck cards screen: screen-content centers
                // its children, so an unbounded column would grow to content
                // width and overflow the viewport on long rows.
                div {
                    class: "flex-col",
                    style: "max-width: 40rem; width: 100%; padding: 0 var(--space-4);",
                    // The whole page ghosts on the first load: the Quick add and Show
                    // rows as their shapes, the list with its header title as a bar.
                    if is_loading {
                        QuickAddSkeleton { label: model::QUICK_ADD }
                        ChipRowGhost {
                            label: model::SHOW,
                            chips: vec![ChipGhost::Text(model::ART.to_string())],
                        }
                        ChipRowGhost {
                            label: deck_list::SORT,
                            chips: SortBy::ALL
                                .into_iter()
                                .map(|by| ChipGhost::Text(by.label().to_string()))
                                .chain(iter::once(ChipGhost::Text(sort.direction.to_string())))
                                .collect::<Vec<_>>(),
                        }
                        div { class: "maybeboard-list card-group row-enter",
                            div { class: "card-group-header",
                                div { class: "skeleton-bar skeleton-card-bar-header" }
                            }
                            for i in 0..6 {
                                div { key: "{i}", class: "skeleton-card-row",
                                    div { class: "skeleton-bar skeleton-card-thumb" }
                                    div { class: "skeleton-bar skeleton-card-bar-row" }
                                }
                            }
                        }
                    } else {
                        div {
                        div { class: "chip-row",
                            label {
                                class: "stat-chip stat-chip-p1 chip-row-label",
                                r#for: "commander-maybeboard-search",
                                {model::QUICK_ADD}
                            }
                            ClearWrap {
                                filled: !query.is_empty(),
                                on_clear: move |()| driver.dispatch(Action::Type(String::new())),
                                label: "Clear the search".to_string(),
                                input {
                                    class: "input input-compact",
                                    id: "commander-maybeboard-search",
                                    r#type: "text",
                                    placeholder: model::QUICK_ADD_PLACEHOLDER,
                                    value: "{query}",
                                    autocapitalize: "none",
                                    autocorrect: "off",
                                    spellcheck: "false",
                                    oninput: move |event| driver.dispatch(Action::Type(event.value())),
                                }
                            }
                        }
                        // The results sit under the bar in the page's flow, as the deck page's Quick
                        // add does, so the rows below move down rather than hide under them.
                        if let Some(results) = quick_add {
                            div { class: "card-filter-results quick-add-results",
                                match results {
                                    QuickAddResults::Searching => rsx! {
                                        div { class: "chip-unselected card-filter-result", {model::SEARCHING} }
                                    },
                                    QuickAddResults::Empty => rsx! {
                                        div { class: "chip-unselected card-filter-result", {model::NO_RESULTS} }
                                    },
                                    QuickAddResults::Found(found) => rsx! {
                                        for (i, card) in found.into_iter().enumerate() {
                                            button {
                                                r#type: "button",
                                                class: "chip-unselected card-filter-result",
                                                style: "animation-delay: {i.saturating_mul(40)}ms;",
                                                onclick: move |_| {
                                                    if let Some(oracle_id) = card.scryfall_data.oracle_id {
                                                        driver.dispatch(Action::Add(oracle_id));
                                                    }
                                                },
                                                "{card.scryfall_data.name}"
                                            }
                                        }
                                    },
                                }
                            }
                        }
                        }
                        div { class: "chip-row",
                            span { class: "stat-chip stat-chip-p1 chip-row-label", {model::SHOW} }
                            // Art alone: colors come from the screen's filter.
                            Chip {
                                selected: show_row_art(),
                                onclick: move |_| show_row_art.set(!show_row_art()),
                                {model::ART}
                            }
                        }
                        // The key chips pick, the last chip turns the order
                        // around, as on Decks.
                        div { class: "chip-row",
                            span { class: "stat-chip stat-chip-p1 chip-row-label", {deck_list::SORT} }
                            for by in SortBy::ALL {
                                Chip {
                                    key: "{by.label()}",
                                    selected: sort.by == by,
                                    onclick: move |_| driver.dispatch(Action::Sort(Sort { by, ..sort })),
                                    "{by.label()}"
                                }
                            }
                            Chip {
                                selected: false,
                                onclick: move |_| driver.dispatch(Action::Sort(Sort { direction: sort.direction.flipped(), ..sort })),
                                "{sort.direction}"
                            }
                        }

                        // Same bordered container the deck cards list wraps
                        // its rows in, there whether or not anything is saved.
                        // Swipe sits in the list's header, so it says what gets
                        // swiped; with nothing to list, one row says why.
                        CardListFold {
                            title: model::BOARD_TITLE,
                            open: list_open,
                            actions: rsx! {
                                Button {
                                    variant: ButtonVariant::Action,
                                    onclick: move |_| swipe_open.set(true),
                                    {model::SWIPE}
                                }
                            },
                            if let Some(message) = message {
                                div { class: "card-row card-row-note", {message} }
                            }
                            // One keyed run, so the rows an earlier press showed never change
                            // parent when a later press moves the ghosts after them.
                            for (key, item) in items {
                                Fragment { key: "{key}",
                                    {match item {
                                        MoreItem::Row(card) => rsx! {
                                            MaybeboardRow {
                                                card,
                                                expanded_card,
                                                preview_card,
                                                preview_dismissing,
                                                on_create,
                                                on_remove,
                                                on_printing: move |c: Card| {
                                                    printing_card.set(Some(c));
                                                    printing_open.set(true);
                                                },
                                            }
                                        },
                                        MoreItem::Ghosts => rsx! {
                                            MoreGhostRows {
                                                ghosts: ghosts.clone(),
                                                on_animation_end: move |name: String| more_page.write().animation_ended(&name),
                                            }
                                        },
                                    }}
                                }
                            }
                        }
                        // Show more sits under the panel and shows ten more rows; the press that
                        // shows the last of them sends it away on its exit.
                        ListMore {
                            offers: offers_more,
                            open: list_open(),
                            leaves,
                            onclick: move |()| {
                                let rows = driver.model.peek().shown(&filter_builder.peek());
                                more_page.write().show_more(&rows, |c| c.scryfall_data.oracle_id);
                                true
                            },
                        }
                        DangerZoneAction {
                            label: model::CLEAR_MAYBEBOARD,
                            button: model::CLEAR,
                            disabled: nothing_saved,
                            onclick: move |()| show_clear_dialog.set(true),
                        }
                    }
                    // Suggested sits under the Maybeboard, under the same filter.
                    SuggestedSection {
                        model: suggested,
                        filter: filter_builder,
                        filter_applied: filter_reset_counter,
                        swipe_open: suggested_swipe_open,
                        deck_count: suggested_deck_count,
                        expanded_card,
                        preview_card,
                        preview_dismissing,
                        on_printing: move |c: Card| {
                            printing_card.set(Some(c));
                            printing_open.set(true);
                        },
                        on_create: create_from_suggested,
                        on_saved: reload_board,
                    }
                }
            }

            // The one filter over both lists floats at the bottom right as the dock's funnel.
            div { class: "action-dock action-dock-right",
                DockFilter {
                    label: model::FILTER,
                    dot: !filter_builder.read().is_empty() || filter_builder.read().sort().is_some(),
                    onclick: move |()| filters_overlay_open.set(true),
                }
            }

            AlertDialog {
                open: show_clear_dialog,
                title: model::CLEAR_MAYBEBOARD,
                actions: vec![
                    DialogAction::Dismiss(model::CANCEL.into()),
                    DialogAction::Confirm {
                        label: model::CLEAR.into(),
                        danger: true,
                        on_confirm: clear_maybeboard,
                    },
                ],
                {model::CLEAR_BODY}
            }

            CardFilterPanel {
                open: filters_overlay_open,
                filter: filter_builder,
                config: SheetConfig::default(),
                quiet_reset: true,
                on_apply: move |applied: CardQueryBuilder| {
                    filter_builder.set(applied);
                    let next = filter_reset_counter.peek().wrapping_add(1);
                    filter_reset_counter.set(next);
                },
            }

            // Commanders not saved yet: up saves one here, right starts a
            // deck with it and goes to the create screen.
            SwipeSelect {
                host_screen: screen::COMMANDER_MAYBEBOARD,
                open: swipe_open,
                mode: swipe_mode,
                exclude_oracle_ids: Some(saved_oracles.into()),
                starts_deck: true,
                on_select: move |card: Card| {
                    swipe_open.set(false);
                    driver.create(card);
                },
                on_close: move |()| swipe_open.set(false),
            }

            // The suggested deal, from the screen's filter: right starts a deck with the pick, up
            // saves it, left skips it for a week.
            SwipeSelect {
                host_screen: screen::COMMANDER_MAYBEBOARD,
                open: suggested_swipe_open,
                mode: suggested_swipe_mode,
                start_filter: Some(filter_builder.into()),
                reasons_deck_count: Some(suggested_deck_count.into()),
                on_select: move |card: Card| {
                    suggested_swipe_open.set(false);
                    create_from_suggested.call(card);
                },
                on_close: move |()| suggested_swipe_open.set(false),
            }

            // Pick a printing → swap that row's card in place and keep the
            // row expanded under its new scryfall id.
            if let Some(card) = printing_card() {
                PrintingSheet {
                    card,
                    open: printing_open,
                    host_screen: screen::COMMANDER_MAYBEBOARD,
                    on_save: move |new_card: Card| {
                        if new_card.scryfall_data.oracle_id.is_some() {
                            let mut expanded = expanded_card;
                            expanded.set(Some(new_card.scryfall_data.id));
                        }
                        suggested.write().swap_printing(&new_card);
                        driver.dispatch(Action::PickPrinting(Box::new(new_card)));
                    },
                }
            }

            if otag_examples_open() {
                OracleTagExamples { open: otag_examples_open, slug: otag_examples_slug() }
            }

            ImagePreview { card: preview_card, dismissing: preview_dismissing }
        }
    }
}
