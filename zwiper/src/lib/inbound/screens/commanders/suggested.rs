//! The Commanders screen's Suggested list, under the Maybeboard: the merged commander ranking dealt
//! ten at a time under the screen's one filter, with its Show row, Swipe, the list's `?`, Show
//! more once under the list, and Clear skips in its header's more options menu.
//!
//! What the list knows and does is `zwipe_ui::screens::suggested_commanders`, which the web's
//! Commanders screen runs on too; this file draws its state and performs its effects.

use components::hint::HintButton;
use components::{
    AlertDialog, COMMANDER_LIST_CLASS, DialogAction, ListMore, LoadFailed, MAYBEBOARD,
    MAYBEBOARD_EDITS, MoreGhostRows, MoreMenu, MoreMenuItem, Mounted, PlainSection, RootModel,
    SETTLE_WAIT, Toasts, use_kept, use_mounted, use_toast, writes_settled,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::commander::deal::LIST_PAGE_ROWS;
use zwipe_ui::commander::more_ghosts::MoreItem;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::commander_maybeboard as maybeboard_model;
use zwipe_ui::screens::suggested_commanders::{self as model, Action, Effect, Page, State};

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::telemetry::vocabulary::Screen;
use crate::inbound::components::ui_toast;
use crate::inbound::screens::deck::card::components::card_row::ShowRowArt;
use crate::inbound::screens::playstyle::SuggestionRow;
use crate::outbound::timer;

/// How deep the suggestions route is asked for: no list, only the deck count the reasons count
/// against, since the list deals from the merged ranking.
const HELD_LIMIT: u32 = 0;

/// The list's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    /// The model in the root with the saves it has out, which land after the page goes.
    root: RootModel<State>,
    model: Signal<State>,
    mounted: Mounted,
    authed: Authed,
    toast: Toasts,
    /// Called once a row's save landed, so the Maybeboard above loads it.
    on_saved: Callback<()>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        // With the page gone only a save's answer gets here, and there is nothing left to draw.
        if !self.mounted.get() {
            return;
        }
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Feeds a read's or a timer's reply back through [`Self::dispatch`] while the page is up. A
    /// save that lands starts its reads from the root, so one can outlive the page and its model.
    fn answer(self, action: Action) {
        if self.mounted.get() {
            self.dispatch(action);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let authed = self.authed;
        match effect {
            Effect::Deal {
                ticket,
                request,
                page,
            } => {
                let first = matches!(page, Page::First);
                let op = match page {
                    Page::First => "deal_suggestions",
                    Page::More => "deal_more_suggestions",
                };
                spawn(async move {
                    // A save or skip still out lands first, so its commander is not dealt again.
                    if first {
                        writes_settled(MAYBEBOARD, timer::sleep(SETTLE_WAIT)).await;
                    }
                    let request = *request;
                    let result = authed
                        .try_run_quiet(
                            op,
                            |c, s| async move { c.deal_commanders(request, &s).await },
                        )
                        .await;
                    let (reply, error) = match result {
                        Ok(found) => (Ok(found), None),
                        Err(e) => (Err(()), Some(e)),
                    };
                    self.answer(Action::Page { ticket, reply });
                    // A first page that fails with no rows says so inline, with Retry; any other
                    // failed deal has only the toast to say it.
                    if let Some(e) = error
                        && self.mounted.get()
                        && !self.model.peek().load_failed()
                    {
                        authed.toast_error(&e);
                    }
                });
            }
            Effect::AddMaybeboard(oracle_id) => {
                let failed = self.model.peek().add_failed(oracle_id);
                self.root.write(Some(MAYBEBOARD_EDITS), async move {
                    if authed
                        .try_run_saying(
                            "add_commander_maybeboard",
                            |e| e.user_message_or(&failed),
                            |c, s| async move {
                                c.add_commander_maybeboard_card(oracle_id, &s).await
                            },
                        )
                        .await
                        .is_ok()
                    {
                        if self.mounted.get() {
                            self.on_saved.call(());
                        }
                        self.dispatch(Action::Saved(oracle_id));
                    }
                });
            }
            Effect::Dismiss(oracle_id) => {
                let failed = self.model.peek().skip_failed(oracle_id);
                self.root.write(Some((MAYBEBOARD, oracle_id)), async move {
                    if authed
                        .try_run_saying(
                            "dismiss_commander",
                            |e| e.user_message_or(&failed),
                            |c, s| async move { c.dismiss_commander(oracle_id, &s).await },
                        )
                        .await
                        .is_ok()
                    {
                        self.dispatch(Action::Dismissed(oracle_id));
                    }
                });
            }
            Effect::ClearDismissals => {
                self.root
                    .write(Some((MAYBEBOARD, Uuid::nil())), async move {
                        if authed
                            .try_run_saying(
                                "clear_commander_dismissals",
                                |e| e.user_message_or(model::CLEAR_SKIPS_FAILED),
                                |c, s| async move { c.clear_commander_dismissals(&s).await },
                            )
                            .await
                            .is_ok()
                        {
                            self.dispatch(Action::Cleared);
                        }
                    });
            }
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
        }
    }
}

/// The Suggested list, dealt under the screen's `filter`, again each time the filter
/// sheet's Apply bumps `filter_applied`. Its rows open into `expanded_card` and their image and
/// Printings into the screen's overlays; Create deck goes through `on_create`, and a row's save
/// calls `on_saved`. `swipe_open` is the screen's swipe over this deal, which the
/// screen renders at its root; closing it deals again. `deck_count` is the count the reasons count
/// against, which it loads once for the rows and the swipe. Its Show row's Art chip shows or hides
/// this list's art only. `settled` turns on once the rows the screen opens with are in, Show more's
/// too on a return to it.
#[component]
pub(crate) fn SuggestedSection(
    mut settled: Signal<bool>,
    filter: Signal<CardQueryBuilder>,
    filter_applied: Signal<u32>,
    swipe_open: Signal<bool>,
    mut deck_count: Signal<u32>,
    expanded_card: Signal<Option<Uuid>>,
    preview_card: Signal<Option<(ScryfallData, usize)>>,
    on_printing: EventHandler<Card>,
    on_create: Callback<Card>,
    on_saved: Callback<()>,
) -> Element {
    let root = RootModel::use_new(State::new);
    use_drop(move || root.leave());
    let model = root.model;
    let driver = Driver {
        root,
        model,
        mounted: use_mounted(),
        authed: use_authed(Screen::CommanderMaybeboard),
        toast: use_toast(),
        on_saved,
    };
    let authed = driver.authed;
    let mut show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));
    let mut clear_open = use_signal(|| false);

    // The first page on mount, and again whenever the filter sheet applies.
    use_effect(move || {
        let _applied = filter_applied();
        let applied = filter.peek().clone();
        driver.dispatch(Action::Load(Box::new(applied)));
    });

    // Back to the screen deals Show more's page again under the first when it was open, and the
    // list has settled once that is in or has failed.
    let mut more_open = use_kept("suggested more open", || false);
    let mut reopening = use_signal(|| *more_open.peek());
    use_effect(move || {
        let state = model.read();
        let (loading, offers) = (state.is_loading(), state.offers_more());
        let open = state.entries().len() > LIST_PAGE_ROWS;
        let dealing = loading || (!open && state.ghosts().drawn());
        drop(state);
        if !loading && reopening.replace(false) && offers {
            driver.dispatch(Action::ShowMore);
        } else if !dealing {
            more_open.set(open);
            settled.set(true);
        }
    });

    // The deck count the reasons count against, once.
    use_hook(move || {
        spawn(async move {
            let found = authed
                .run_quiet("load_suggestions", |c, s| async move {
                    c.commander_suggestions(HELD_LIMIT, &s).await
                })
                .await;
            if let Some(found) = found {
                deck_count.set(found.deck_count);
            }
        });
    });

    // The overlay's swipes saved and skipped commanders the list must not show any more, so
    // closing it deals again.
    let mut swipe_was_open = use_signal(|| false);
    use_effect(move || {
        if swipe_open() {
            swipe_was_open.set(true);
        } else if *swipe_was_open.peek() {
            swipe_was_open.set(false);
            driver.dispatch(Action::Redeal);
        }
    });

    let clear_skips = use_callback(move |()| driver.dispatch(Action::ClearSkips));
    let ask_clear = use_callback(move |()| clear_open.set(true));
    let on_maybe = move |oracle_id: Uuid| driver.dispatch(Action::Maybeboard(oracle_id));
    let on_dismiss = move |oracle_id: Uuid| driver.dispatch(Action::Dismiss(oracle_id));

    let state = model.read();
    let is_loading = state.is_loading();
    let load_failed = state.load_failed();
    let items = state
        .layout()
        .into_iter()
        .map(|item| (item.key(|s| s.card.scryfall_data.id.to_string()), item));
    let ghosts = state.ghosts().clone();
    let line = state.ranked_line();
    let empty = state.empty_line();
    let offers = state.offers_more();
    drop(state);

    rsx! {
        // Its own column, under the Maybeboard.
        div { class: "flex-col commanders-suggested",
            if is_loading {
                components::SuggestedGhost { art: show_row_art() }
            } else if load_failed {
                LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Redeal) }
            } else {
                // The clear waits in the more options menu.
                PlainSection {
                    title: model::LIST_TITLE,
                    class: COMMANDER_LIST_CLASS,
                    hint: rsx! {
                        HintButton { topic: HintTopic::SuggestionList }
                    },
                    actions: rsx! {
                        MoreMenu {
                            id: "suggested-more",
                            items: vec![MoreMenuItem::danger(model::CLEAR_SKIPS, ask_clear)],
                        }
                    },
                    components::ShowArtRow { art: show_row_art(), on_toggle: move |()| show_row_art.set(!show_row_art()) }
                    if let Some(line) = line {
                        div { class: "card-row card-row-note", {line} }
                    }
                    if let Some(empty) = empty {
                        div { class: "card-row card-row-note", {empty} }
                    }
                    // One keyed run, so rows a later page joins after never change parent.
                    for (key, item) in items {
                        Fragment { key: "{key}",
                            {match item {
                                MoreItem::Row(suggestion) => rsx! {
                                    SuggestionRow {
                                        suggestion,
                                        deck_count: deck_count(),
                                        expanded_card,
                                        preview_card,
                                        on_start: move |card: Card| on_create.call(card),
                                        on_maybe,
                                        on_dismiss,
                                        on_printing: move |card: Card| on_printing.call(card),
                                    }
                                },
                                // Show more's ghost rows answer its press while its page is out, then
                                // lie under the rows it dealt as they ease in.
                                MoreItem::Ghosts => rsx! {
                                    MoreGhostRows {
                                        ghosts: ghosts.clone(),
                                        on_animation_end: move |name: String| driver.dispatch(Action::GhostsEnded(name)),
                                    }
                                },
                            }}
                        }
                    }
                }
                // Show more sits under the list and deals one page.
                // Once per deal, so it leaves on its exit while the page loads.
                ListMore {
                    offers,
                    leaves: true,
                    // Taken when its page went out, which spends it; a press while a top-up is
                    // out isn't.
                    onclick: move |()| {
                        driver.dispatch(Action::ShowMore);
                        !driver.model.peek().offers_more()
                    },
                }
            }
        }

        AlertDialog {
            open: clear_open,
            title: model::CLEAR_SKIPS_TITLE,
            actions: vec![
                DialogAction::Dismiss(maybeboard_model::CANCEL.into()),
                DialogAction::Confirm {
                    label: model::CLEAR_SKIPS.into(),
                    danger: true,
                    on_confirm: clear_skips,
                },
            ],
            {model::CLEAR_SKIPS_LINE}
        }
    }
}
