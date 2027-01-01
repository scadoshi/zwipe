use std::collections::{HashMap, HashSet};

use ::components::featured_strip::FeaturedStrip;
use components::icons::{self};
use components::{
    Button, ButtonVariant, CardsViewSwitch, Chip, DeckEditActions, DeckFacts, DeckHead,
    DeckMoreActions, DeckRowHost, DeckSection, DeckStackDrawer, DeckStacks, DockAction, DockFilter,
    GroupBuyDialog, GroupFold, MoreMenu, Mounted, PickedCopy, RootModel, ScreenHint,
    ScreenLoadFailed, ScreenTitle, TailPlace, Toasts, group_tail, use_back_online, use_group_buy,
    use_mounted, use_settle, use_stack_details, use_stack_details_sync, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::group_cards::GroupByOption;
use zwipe_core::domain::deck::models::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::{Board, Deck};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
use zwipe_ui::deck::command_zone::Slot;
use zwipe_ui::deck::type_symbol::TypeSymbol;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::deck::{copies, warning};
use zwipe_ui::deck_cards::keys::RowInfo;
use zwipe_ui::deck_cards::stacks::{
    CardsView, DEAL_DURATION, DEAL_STAGGER_CAP, DealCue, Reveal, deal_delay,
};
use zwipe_ui::deck_cards::{FeaturedOpen, Write, Zone, featured_open};
use zwipe_ui::filter;
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::filter::picker::Sources;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_cards::{
    self, Action, Destination, Effect, Op, Place, StackGroup, State,
};
use zwipe_ui::screens::deck_view::{self, MoreItem};
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::send_to::{self, SendUndo};
use zwipe_ui::stores::undo::UNDO_FAILED;
use zwipe_ui::write_repeat::{self, WriteKey, Written};

use super::components::card_row::{
    CardRow, DeckFaces, DeckFlagToggle, OtagDescribe, OtagExamplesOpen, ShowRowArt,
};
use super::components::filter_store::{FilterScope, FilterStore};
use super::components::image_preview::ImagePreview;
use super::components::printing_sheet::PrintingSheet;
use super::components::quick_add::QuickAdd;
use super::components::undo_log::{UndoAction, UndoLog, UndoStore, take_newest_in};
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, component, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::components::budget_pick::BudgetPicks;
use crate::inbound::screens::deck::components::tune::TuneDockButton;
use crate::inbound::screens::deck::missing_deck;
use crate::inbound::screens::deck::view::{DeckMenu, HeldDeck, OpenOnCards};
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;
use crate::outbound::{cards_view_store, timer};

/// The head's facts for `deck` as it stands, priced in `currency`: its metrics while it holds a
/// card, and a warnings count that takes the unpriced cards as one more, as the Profile's does.
fn head_facts(deck: &Deck, currency: PriceCurrency) -> DeckFacts {
    let metrics = (!deck.entries.is_empty() || !deck.command_zone_cards.is_empty()).then(|| {
        DeckMetrics::from_entries_and_command_zone(&deck.entries, &deck.command_zone_cards)
    });
    let unpriced = warning::unpriced(&deck.entries, &deck.command_zone_cards, currency);
    let warnings = deck
        .warnings
        .len()
        .saturating_add(usize::from(!unpriced.is_empty()));
    DeckFacts::of_profile(&deck.deck_profile, metrics.as_ref(), currency).with_warnings(warnings)
}

/// The line a write for the deck `deck_id` goes out in: `card`'s, or one of its own for a change
/// that waits for no other, which the deck's reads still wait for.
fn line(deck_id: Uuid, card: Option<Uuid>) -> (Uuid, Uuid) {
    (deck_id, card.unwrap_or_else(Uuid::new_v4))
}

/// The deck cards view's model with the handles that perform its effects.
/// Copy, so every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    /// The model and its writes out, kept in the root so a change still lands once the page goes.
    root: RootModel<State>,
    /// `root`'s model.
    model: Signal<State>,
    mounted: Mounted,
    deck_id: Uuid,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage_buffer: Signal<UsageBuffer>,
    undo_log: UndoLog,
    /// Every deck's undo stack, which takes this page's entries once the page has gone.
    undo_store: UndoStore,
    filter: Signal<CardQueryBuilder>,
    counter: Signal<u32>,
    expanded_card: Signal<Option<Uuid>>,
    printing_sheet_open: Signal<bool>,
    hint_open: Signal<bool>,
    /// The deck the deck route already holds, which the screen opens on without a fetch.
    held: Option<HeldDeck>,
    /// The deck this screen last agreed on with the held deck, by writing it there or taking it
    /// from there. Only a deck that differs from it is this screen's own edit.
    synced: Signal<Option<Deck>>,
    /// The stacks' reveal and open card, which a printing change rekeys.
    reveal: Signal<Reveal>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        // A star or an undo can add or take a featured card and move the cards under it, and a card
        // added or taken off moves the cards after it, so the page settles around it. The watch has to note
        // the cards before they move, and the webview runs scripts apart from the screen's updates,
        // so the change waits for it, in the root, since the page can go meanwhile.
        if self.mounted.get()
            && matches!(
                action,
                Action::ToggleMvp { .. }
                    | Action::ChangeQuantity { .. }
                    | Action::MoveTo { .. }
                    | Action::Undo(_)
                    | Action::Created { .. }
            )
        {
            self.root.write(Some(line(self.deck_id, None)), async move {
                components::settle::watched().await;
                self.apply(action);
            });
            return;
        }
        self.apply(action);
    }

    /// Feeds a read's or a timer's reply back through [`Self::dispatch`] while the page is up.
    /// Nothing counts these out, so the model may have gone with the page.
    fn answer(self, action: Action) {
        if self.mounted.get() {
            self.dispatch(action);
        }
    }

    /// Runs `action` through the model and performs its effects, once the page has gone only
    /// those that outlive it.
    fn apply(self, action: Action) {
        let mut model = self.model;
        let mut effects = model.write().update(action);
        let mounted = self.mounted.get();
        if !mounted {
            // A tap that lands after the page goes has no timer to wait on.
            effects.extend(model.write().update(Action::Leave));
        }
        for effect in effects {
            if mounted || effect.outlives_screen() {
                self.perform(effect);
            }
        }
    }

    /// Records `action` on the deck's undo log, or on its stack in the store once the page has
    /// gone.
    fn record_undo(self, action: UndoAction) {
        if self.mounted.get() {
            self.undo_log.push(action);
        } else {
            let mut store = self.undo_store;
            store.record(self.deck_id, action);
        }
    }

    /// Takes the newest entry `matches` picks off the deck's undo log, or off its stack in the
    /// store once the page has gone.
    fn forget_undo(self, matches: impl Fn(&UndoAction) -> bool) {
        if self.mounted.get() {
            let mut log = self.undo_log.0;
            take_newest_in(&mut log.write(), matches);
        } else {
            let mut store = self.undo_store;
            store.forget(self.deck_id, matches);
        }
    }

    /// Takes the newest [`UndoAction::Removed`] entry for `card_id` off the undo log, after its delete failed.
    fn forget_removal(self, card_id: Uuid) {
        self.forget_undo(
            |a| matches!(a, UndoAction::Removed { entry, .. } if entry.card.scryfall_data.id == card_id),
        );
    }

    /// Takes the newest matching [`UndoAction::QuantityChanged`] entry off the undo log, after its write failed.
    fn forget_quantity_change(self, card_id: Uuid, net: i32, baseline: i32) {
        self.forget_undo(|a| {
            matches!(
                a,
                UndoAction::QuantityChanged { card_id: id, net: n, baseline: b, .. }
                    if *id == card_id && *n == net && *b == baseline
            )
        });
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let Self {
            navigator,
            toast,
            session,
            client,
            usage_buffer,
            mut filter,
            mut counter,
            mut expanded_card,
            mut printing_sheet_open,
            hint_open,
            ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(hint.key(), session, client, hint_open);
            }
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(ticket, deck_id),
            effect @ (Effect::FetchTokens { .. }
            | Effect::SearchCards { .. }
            | Effect::FetchPrintings { .. }) => {
                self.fetch(effect);
            }
            effect @ (Effect::CreateCard { .. }
            | Effect::PatchCard { .. }
            | Effect::DeleteCard { .. }
            | Effect::PatchProfile { .. }) => self.request(effect),
            Effect::UndoSend {
                ticket,
                deck_id,
                card_id,
                board,
                copies,
            } => self.undo_send(ticket, deck_id, card_id, board, copies),
            Effect::Debounce { ticket, wait } => {
                spawn(async move {
                    timer::sleep(wait).await;
                    self.answer(Action::Debounced { ticket });
                });
            }
            Effect::Flush {
                ticket,
                deck_id,
                card_id,
                card,
                write,
                op,
            } => self.flush(ticket, deck_id, card_id, card, write, op),
            Effect::RecordRemoval { deck_id, oracle_id } => {
                usage_buffer.peek().record_removal(deck_id, oracle_id);
            }
            Effect::TakeBackRemoval { deck_id, oracle_id } => {
                usage_buffer.peek().take_back_removal(deck_id, oracle_id);
            }
            Effect::RecordUndo(action) => self.record_undo(*action),
            Effect::PrintingSwapped { old_id, new_id } => {
                let mut reveal = self.reveal;
                reveal.write().rekey(old_id, new_id);
            }
            Effect::ForgetRemoval { card_id } => self.forget_removal(card_id),
            Effect::ForgetQuantityChange {
                card_id,
                net,
                baseline,
            } => self.forget_quantity_change(card_id, net, baseline),
            Effect::ClearFilter => {
                let blank = draft::plain_reset(&filter.peek());
                filter.set(blank);
            }
            Effect::Refilter => {
                let current = *counter.peek();
                counter.set(current.wrapping_add(1));
            }
            Effect::Collapse => expanded_card.set(None),
            Effect::OpenPrintings => printing_sheet_open.set(true),
            Effect::Navigate(destination) => match route(destination) {
                Some(route) => {
                    navigator.push(route);
                }
                None => navigator.go_back(),
            },
            Effect::Replace(destination) => match route(destination) {
                Some(route) => {
                    navigator.replace(route);
                }
                None => navigator.go_back(),
            },
            Effect::Toast(t) => ui_toast::raise(toast, t),
        }
    }

    /// Sends one quiet fetch and feeds its reply back through
    /// [`Self::dispatch`].
    fn fetch(self, effect: Effect) {
        let Self {
            authed,
            usage_buffer,
            ..
        } = self;
        match effect {
            Effect::FetchTokens { ticket, deck_id } => {
                spawn(async move {
                    // Quiet: tokens are a decorative section, so a failure
                    // reads as "no tokens"; the facade records it.
                    let tokens = authed
                        .run_quiet("load_tokens", |c, s| async move {
                            c.fetch_deck_tokens(deck_id, &s).await
                        })
                        .await
                        .unwrap_or_default();
                    self.answer(Action::TokensLoaded { ticket, tokens });
                });
            }
            Effect::SearchCards {
                ticket,
                deck_id,
                query,
            } => {
                usage_buffer.peek().record_search();
                spawn(async move {
                    // Quiet: fires per debounced keystroke; the dropdown just closes.
                    let page = authed
                        .run_quiet_at(
                            component::QUICK_ADD,
                            "quick_add_search",
                            |c, s| async move {
                                c.search_deck_cards(deck_id, &query, UniversesBeyond::Show, &s)
                                    .await
                            },
                        )
                        .await;
                    self.answer(match page {
                        Some(page) => Action::Searched {
                            ticket,
                            cards: page.cards,
                        },
                        None => Action::Failed { ticket },
                    });
                });
            }
            Effect::FetchPrintings { ticket, oracle_id } => {
                let client = self.client;
                // Part of the add, so it goes on when the page goes.
                let key = Some((self.deck_id, oracle_id));
                self.root.write(key, async move {
                    // Quiet: a failure adds the picked printing as before.
                    let http = client.peek().clone();
                    self.dispatch(match http.fetch_printings(oracle_id).await {
                        Ok(printings) => Action::PrintingsLoaded { ticket, printings },
                        Err(e) => {
                            tracing::warn!("quick add printings failed: {e}");
                            Action::Failed { ticket }
                        }
                    });
                });
            }
            Effect::OfferHint(_)
            | Effect::FetchDeck { .. }
            | Effect::Debounce { .. }
            | Effect::CreateCard { .. }
            | Effect::PatchCard { .. }
            | Effect::DeleteCard { .. }
            | Effect::UndoSend { .. }
            | Effect::PatchProfile { .. }
            | Effect::Flush { .. }
            | Effect::RecordRemoval { .. }
            | Effect::TakeBackRemoval { .. }
            | Effect::RecordUndo(_)
            | Effect::PrintingSwapped { .. }
            | Effect::ForgetRemoval { .. }
            | Effect::ForgetQuantityChange { .. }
            | Effect::ClearFilter
            | Effect::Refilter
            | Effect::Collapse
            | Effect::OpenPrintings
            | Effect::Navigate(_)
            | Effect::Replace(_)
            | Effect::Toast(_) => {}
        }
    }

    /// Sends one write and feeds its reply back through [`Self::dispatch`].
    /// Each reports and toasts its own failure.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per write effect, plus the listed effects this does not send"
    )]
    fn request(self, effect: Effect) {
        let authed = self.authed;
        match effect {
            Effect::CreateCard {
                ticket,
                deck_id,
                card,
                request,
                op,
            } => {
                let sent = request.clone();
                self.root.write(Some(line(deck_id, card)), async move {
                    let call = |c: ZwipeClient, s: Session| async move {
                        c.create_deck_card(deck_id, &request, &s).await
                    };
                    let created = if op == Op::QuickAddCard {
                        let printing = sent.scryfall_data_id.parse().unwrap_or_default();
                        let key = WriteKey::add(deck_id, printing);
                        match authed
                            .run_add_at(component::QUICK_ADD, op.name(), key, deck_id, &sent, call)
                            .await
                        {
                            Written::Done(deck_card) => Some(deck_card),
                            // A lost earlier try added it: the deck holds the row that request
                            // made.
                            Written::LandedEarlier => {
                                write_repeat::landed_deck_card(deck_id, &sent)
                            }
                            Written::AlreadyIn | Written::Failed => None,
                        }
                    } else {
                        authed
                            .try_run_saying(op.name(), |e| failure(op, e), call)
                            .await
                            .ok()
                    };
                    self.dispatch(match created {
                        Some(deck_card) => Action::Created {
                            ticket,
                            deck_card: Box::new(deck_card),
                        },
                        None => Action::Failed { ticket },
                    });
                });
            }
            Effect::PatchCard {
                ticket,
                deck_id,
                card_id,
                card,
                request,
                op,
            } => {
                self.root.write(Some(line(deck_id, card)), async move {
                    let patched = authed
                        .try_run_saying(
                            op.name(),
                            |e| failure(op, e),
                            |c, s| async move {
                                c.update_deck_card(deck_id, card_id, &request, &s).await
                            },
                        )
                        .await;
                    self.dispatch(match patched {
                        Ok(deck_card) => Action::Patched {
                            ticket,
                            deck_card: Box::new(deck_card),
                        },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::DeleteCard {
                ticket,
                deck_id,
                card_id,
                card,
                op,
            } => {
                self.root.write(Some(line(deck_id, card)), async move {
                    // An undone add goes back without a removal suppression, so the card can
                    // serve in Add again. A removal's lost earlier try reads as removed.
                    let deleted = if op == Op::Undo {
                        authed
                            .try_run_saying(
                                op.name(),
                                |e| failure(op, e),
                                |c, s| async move {
                                    c.delete_undone_deck_card(deck_id, card_id, &s).await
                                },
                            )
                            .await
                            .is_ok()
                    } else {
                        authed
                            .run_write(
                                op.name(),
                                WriteKey::remove_card(deck_id, card_id),
                                |c, s| async move { c.delete_deck_card(deck_id, card_id, &s).await },
                            )
                            .await
                            .or_landed(|| ())
                            .is_some()
                    };
                    self.dispatch(if deleted {
                        Action::Deleted { ticket }
                    } else {
                        Action::Failed { ticket }
                    });
                });
            }
            Effect::PatchProfile {
                ticket,
                deck_id,
                request,
                op,
            } => {
                self.root.write(Some(line(deck_id, None)), async move {
                    let patched = authed
                        .try_run_saying(op.name(), |e| failure(op, e), |c, s| async move {
                            c.update_deck_profile(deck_id, &request, &s).await
                        })
                        .await;
                    self.dispatch(match patched {
                        Ok(_) => Action::ProfilePatched { ticket },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::OfferHint(_)
            | Effect::FetchDeck { .. }
            | Effect::UndoSend { .. }
            | Effect::FetchTokens { .. }
            | Effect::Debounce { .. }
            | Effect::SearchCards { .. }
            | Effect::FetchPrintings { .. }
            | Effect::Flush { .. }
            | Effect::RecordRemoval { .. }
            | Effect::TakeBackRemoval { .. }
            | Effect::RecordUndo(_)
            | Effect::PrintingSwapped { .. }
            | Effect::ForgetRemoval { .. }
            | Effect::ForgetQuantityChange { .. }
            | Effect::ClearFilter
            | Effect::Refilter
            | Effect::Collapse
            | Effect::OpenPrintings
            | Effect::Navigate(_)
            | Effect::Replace(_)
            | Effect::Toast(_) => {}
        }
    }

    /// Takes back what a Send to added to the deck `deck_id`: reads the card's row there, then
    /// lowers it by `copies` or deletes it, or leaves a row that moved boards or left.
    fn undo_send(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid, board: Board, copies: i32) {
        let authed = self.authed;
        self.root.write(Some(line(deck_id, None)), async move {
            let took_back = authed
                .try_run_saying(
                    Op::Undo.name(),
                    |e| failure(Op::Undo, e),
                    |c, s| async move {
                        let deck = c.fetch_deck(deck_id, &s).await?;
                        let row = deck
                            .entries
                            .iter()
                            .find(|e| e.deck_card.scryfall_data_id == card_id)
                            .map(|e| &e.deck_card);
                        match send_to::send_undo(row, board, copies) {
                            None => Ok(false),
                            Some(SendUndo::Remove) => c
                                .delete_undone_deck_card(deck_id, card_id, &s)
                                .await
                                .map(|()| true),
                            Some(SendUndo::Lower(quantity)) => {
                                let request = HttpPatchDeckCard::new(Some(*quantity), None);
                                c.update_deck_card(deck_id, card_id, &request, &s)
                                    .await
                                    .map(|_| true)
                            }
                        }
                    },
                )
                .await;
            self.dispatch(match took_back {
                Ok(true) => Action::Deleted { ticket },
                Ok(false) => Action::UndoLeftAlone { ticket },
                Err(_) => Action::Failed { ticket },
            });
        });
    }

    /// Posts a burst the screen leaves behind, and hands its answer back so a failure takes its
    /// undo entry off.
    fn flush(
        self,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        card: Option<Uuid>,
        write: Write,
        op: Op,
    ) {
        let authed = self.authed;
        let target = match write {
            Write::Nothing => return,
            Write::Delete => None,
            Write::Set(target) => Some(target),
        };
        self.root.write(Some(line(deck_id, card)), async move {
            let answer = authed
                .try_run_saying(
                    "flush_quantity",
                    |e| failure(op, e),
                    |c, s| async move {
                        if let Some(target) = target {
                            // PATCH: the burst's absolute target, replay-safe.
                            let request = HttpPatchDeckCard::new(Some(target), None);
                            c.update_deck_card(deck_id, card_id, &request, &s)
                                .await
                                .map(|deck_card| Action::Patched {
                                    ticket,
                                    deck_card: Box::new(deck_card),
                                })
                        } else {
                            c.delete_deck_card(deck_id, card_id, &s)
                                .await
                                .map(|()| Action::Deleted { ticket })
                        }
                    },
                )
                .await;
            self.dispatch(answer.unwrap_or(Action::Failed { ticket }));
        });
    }

    /// Answers the load holding `ticket` with the deck the deck route holds, when it is
    /// `deck_id`'s. Returns whether it did.
    fn take_held(self, ticket: Ticket, deck_id: Uuid) -> bool {
        let held = self
            .held
            .and_then(|held| held.0.peek().clone())
            .filter(|deck| deck.deck_profile.id == deck_id);
        let Some(deck) = held else {
            return false;
        };
        let zone = Zone::of_deck(&deck);
        self.dispatch(Action::ProfileLoaded {
            ticket,
            profile: Box::new(deck.deck_profile.clone()),
        });
        self.dispatch(Action::Loaded {
            ticket,
            deck: Box::new(deck),
            zone: Box::new(zone),
        });
        let mut synced = self.synced;
        synced.set(self.model.peek().deck());
        true
    }

    /// Loads the deck with one request, as the web's deck page does: its reply holds the profile
    /// and the command zone's cards, so the head and the rows land together or the load fails.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        // The deck the route holds answers at once, with no fetch and no ghost.
        if self.take_held(ticket, deck_id) {
            return;
        }
        let Self { authed, .. } = self;
        // The page says a load failed. A deck already on it stays there, so a refresh toasts, and
        // so does a gone deck, which leaves for the deck list.
        let said = if self.model.peek().is_loaded() {
            |_: &ClientError| false
        } else {
            |e: &ClientError| !e.is_deck_gone()
        };
        spawn(async move {
            // This deck's writes out land first, so the reply holds them, unless one stalls.
            ::components::writes_settled(
                deck_id,
                crate::outbound::timer::sleep(::components::SETTLE_WAIT),
            )
            .await;
            let loaded = authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            if !self.mounted.get() {
                return;
            }
            // The route can come to hold the deck while this fetch is out, as last shown or from
            // the Profile's own fetch, and that deck stands in for one that failed.
            if !matches!(loaded, Ok(_) | Err(ClientError::NotFound(_)))
                && self.take_held(ticket, deck_id)
            {
                return;
            }
            self.dispatch(missing_deck::settle(
                loaded,
                |deck| Action::Loaded {
                    ticket,
                    zone: Box::new(Zone::of_deck(&deck)),
                    deck: Box::new(deck),
                },
                Action::Gone { ticket },
                Action::Failed { ticket },
            ));
        });
    }
}

/// The screen's model loaded on `deck`, as a load answered by it would leave it, with the effects
/// that load still asks for (the tokens, the hint).
fn seeded_state(deck_id: Uuid, deck: &Deck, filter: Box<CardQueryBuilder>) -> (State, Vec<Effect>) {
    let mut state = State::new();
    let mut pending = Vec::new();
    for effect in state.update(Action::Load { deck_id, filter }) {
        let Effect::FetchDeck { ticket, .. } = effect else {
            pending.push(effect);
            continue;
        };
        let zone = Zone::of_deck(deck);
        pending.extend(state.update(Action::ProfileLoaded {
            ticket,
            profile: Box::new(deck.deck_profile.clone()),
        }));
        pending.extend(state.update(Action::Loaded {
            ticket,
            deck: Box::new(deck.clone()),
            zone: Box::new(zone),
        }));
    }
    (state, pending)
}

/// The route a destination opens, or `None` for the screen before this one.
fn route(destination: Destination) -> Option<Router> {
    match destination {
        Destination::Previous => None,
        Destination::AddCards(deck_id) => Some(Router::AddDeckCard { deck_id }),
        Destination::RemoveCards(deck_id) => Some(Router::RemoveDeckCard { deck_id }),
        Destination::DeckList => Some(Router::DeckList {}),
    }
}

/// What the error toast says when `op` fails with `e`: an undo says so where the error itself would
/// only say something went wrong.
fn failure(op: Op, e: &ClientError) -> String {
    if matches!(op, Op::Undo | Op::UndoQuantity) {
        e.user_message_or(UNDO_FAILED)
    } else {
        e.to_user_message()
    }
}

/// An anchor inside the box the screen scrolls in.
const DECK_SCROLLERS: [&str; 1] = [".deck-cards-column"];

#[component]
pub fn View(deck_id: Uuid) -> Element {
    let navigator = use_navigator();

    // This screen's own filter: seeded from the per-(screen, deck) store,
    // provided as context so the filter modules bind to it, parked on leave.
    let filter_store: FilterStore = use_context();
    let filter_builder: Signal<CardQueryBuilder> = use_signal(|| {
        filter_store
            .restore(FilterScope::Cards, deck_id)
            .unwrap_or_default()
    });
    use_context_provider(|| filter_builder);
    use_drop(move || {
        let mut store = filter_store;
        store.park(FilterScope::Cards, deck_id, filter_builder.peek().clone());
    });

    let mut filters_overlay_open = use_signal(|| false);

    // The filter sheet bumps this on Apply, and the model asks for a bump
    // whenever the deck changes; the sheet's sections clear their typed
    // searches on it. Readers only see that it moved, so bumps wrap.
    let filter_reset_counter: Signal<u32> = use_signal(|| 0);
    use_context_provider(|| filter_reset_counter);

    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let usage_buffer: Signal<UsageBuffer> = use_context();
    let toast = use_toast();
    let authed = use_authed(Screen::Deck(DeckScreen::CardView));

    // Undo log: the model records entries and the Undo button pops them.
    // Seeded from the app-level per-deck store on mount and parked back on
    // leave, so the stack survives navigating around the app.
    let undo_store: UndoStore = use_context();
    let undo_log = UndoLog(use_signal(|| undo_store.restore(deck_id)));
    use_hook(move || {
        let mut store = undo_store;
        store.attach(deck_id, undo_log);
    });
    use_drop(move || {
        let mut store = undo_store;
        store.park(deck_id, undo_log.0.peek().clone());
    });

    // Shared with every CardRow so compact-row prices use the deck's currency.
    let mut price_budget_currency: Signal<PriceCurrency> = use_signal(|| PriceCurrency::Usd);
    use_context_provider(|| price_budget_currency);

    // Oracle-tag reveal inside expanded rows: a description lookup (from the shared
    // catalog cache) and an examples-browse opener, handed to every CardRow via
    // context. The examples overlay is owned here (this screen has no transform, so
    // its fixed overlay resolves to the viewport, unlike the filter sheet).
    let cache: CatalogCache = use_context();
    use_effect(move || {
        cache.ensure_oracle_tags(client);
    });
    let describe_tag = use_callback(move |slug: String| cache.describe(&slug));
    let mut otag_examples_open = components::use_kept("otag-examples open", || false);
    let mut otag_examples_slug = components::use_kept("otag-examples slug", String::new);
    let open_examples = use_callback(move |slug: String| {
        otag_examples_slug.set(slug);
        otag_examples_open.set(true);
    });
    use_context_provider(|| OtagDescribe(describe_tag));
    use_context_provider(|| OtagExamplesOpen(open_examples));
    // Art-crop thumbnails on the card rows, on by default; the "Art" chip in
    // the controls toggles it.
    let mut show_row_art = components::use_kept("deck show_art", || true);
    use_context_provider(|| ShowRowArt(show_row_art));
    // Which card row is expanded (None = all collapsed)
    let expanded_card: Signal<Option<Uuid>> = components::use_kept("deck expanded", || None);

    // Card image preview: stores the card to preview (None = closed). Carries the
    // full ScryfallData so the modal's FlippableCardImage can read both faces of DFCs.
    let preview_card: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let printing_sheet_open: Signal<bool> = components::use_kept("deck printing_open", || false);
    // Controls the dismiss animation before clearing the URL
    let preview_dismissing: Signal<bool> = use_signal(|| false);

    let mut deck_cards_hint_open = use_signal(|| false);
    // The head's `?` opens this screen's guide.
    let screen_hint = use_signal(|| Some(Callback::new(move |()| deck_cards_hint_open.set(true))));
    use_context_provider(|| ScreenHint(screen_hint.into()));
    // The stacks' reveal and open card, before the driver, which rekeys it when a printing changes.
    let reveal = components::use_kept("deck reveal", Reveal::default);

    // With the deck the route holds, the screen starts loaded on it, so it never draws its ghost;
    // what that load asks for next runs once it mounts.
    let held = try_use_context::<HeldDeck>();
    let seeded = use_hook(|| {
        let deck = held
            .and_then(|held| held.0.peek().clone())
            .filter(|deck| deck.deck_profile.id == deck_id)?;
        let filter = Box::new(filter_builder.peek().clone());
        Some(seeded_state(deck_id, &deck, filter))
    });
    let (start, pending) = seeded.map_or_else(
        || (State::new(), None),
        |(state, effects)| (state, Some(effects)),
    );
    let synced = use_signal(|| start.deck());
    let root = RootModel::use_new(move || start);
    let driver = Driver {
        root,
        model: root.model,
        mounted: use_mounted(),
        deck_id,
        navigator,
        toast,
        authed,
        session,
        client,
        usage_buffer,
        undo_log,
        undo_store,
        filter: filter_builder,
        counter: filter_reset_counter,
        expanded_card,
        printing_sheet_open,
        hint_open: deck_cards_hint_open,
        held,
        synced,
        reveal,
    };

    // Back to the screen finds the view as it was left: the grouping, boards, toggles, folds and
    // the printing sheet's card, laid over the deck as it loads again.
    let mut kept_place = components::use_kept("deck place", || None::<Place>);
    let returning = use_hook(move || kept_place.peek().clone());

    // Each edit here writes the deck as it stands back into the deck route's held deck, so the
    // Profile and the next open read it. The write follows this screen's own edits only: when the
    // effect runs for any other reason (a load of the same deck landing, the held deck changing
    // around it), the deck it drew may be older than the held one, and writing it would put the
    // stale deck back over the fresh one.
    use_effect(move || {
        let Some(HeldDeck(mut held)) = held else {
            return;
        };
        let mut synced = synced;
        let edited = driver.model.read().deck();
        if edited.is_some() && *synced.peek() != edited {
            synced.set(edited.clone());
            if *held.peek() != edited {
                held.set(edited);
            }
        }
    });

    let menu = try_use_context::<DeckMenu>();
    // The deck route's held deck can change under this screen: the Profile's fetch lands after the
    // screen was seeded from the deck as last shown, or an import or a swipe screen changed the
    // deck. The screen takes it, as a load that held it would.
    use_effect(move || {
        let Some(HeldDeck(held)) = held else {
            return;
        };
        let Some(deck) = held
            .read()
            .clone()
            .filter(|deck| deck.deck_profile.id == deck_id)
        else {
            return;
        };
        // This effect can run after a later edit here: the deck this screen wrote is no change to
        // take, and taking it would undo that edit on the page.
        if synced.peek().as_ref() == Some(&deck) {
            return;
        }
        let filter = Box::new(filter_builder.peek().clone());
        let (taken, _) = seeded_state(deck_id, &deck, filter.clone());
        let model = driver.model.peek();
        let settled = model.is_loaded() || model.load_failed();
        let same = taken.deck() == model.deck();
        let changing = model.changes_out();
        drop(model);
        if !settled || same {
            return;
        }
        if changing && let Some(menu) = menu {
            // It may be older than a change made here: this screen's own deck goes back, to be
            // read again once the change is saved.
            let own = driver.model.peek().deck();
            let (mut synced, mut held, mut owed) = (synced, held, menu.owed);
            synced.set(own.clone());
            held.set(own);
            owed.set(true);
            return;
        }
        let place = driver.model.peek().place();
        driver.dispatch(Action::Load { deck_id, filter });
        driver.dispatch(Action::Return(Box::new(place)));
    });
    // A deck read that a change here overtook goes out again once every change is saved.
    use_effect(move || {
        let Some(menu) = menu else {
            return;
        };
        if (menu.owed)() && !driver.model.read().changes_out() {
            menu.refresh.call(());
        }
    });

    use_effect(move || {
        let filter = Box::new(filter_builder.peek().clone());
        match pending.clone() {
            Some(effects) => {
                for effect in effects {
                    driver.perform(effect);
                }
            }
            None => driver.dispatch(Action::Load { deck_id, filter }),
        }
        if let Some(place) = returning.clone() {
            driver.dispatch(Action::Return(Box::new(place)));
        }
    });
    // An import that landed changed the deck under this screen, so it loads again.
    use_effect(move || {
        let Some(menu) = menu else {
            return;
        };
        if (menu.imported)() > 0 {
            // The deck page reads the deck after an import too, and that read waits for a change
            // still out here.
            if driver.model.peek().changes_out() {
                return;
            }
            let filter = Box::new(filter_builder.peek().clone());
            driver.dispatch(Action::Load { deck_id, filter });
        }
    });
    // Fetches a deck that failed to load again, the Profile's under it too, from Retry or the
    // connection coming back.
    let retry = use_callback(move |()| {
        if !driver.model.peek().load_failed() {
            return;
        }
        let place = driver.model.peek().place();
        let filter = Box::new(filter_builder.peek().clone());
        driver.dispatch(Action::Load { deck_id, filter });
        driver.dispatch(Action::Return(Box::new(place)));
        if let Some(menu) = menu {
            menu.retry.call(());
        }
    });
    use_back_online(retry);
    let pick = move |item: MoreItem| {
        if let Some(menu) = menu {
            menu.pick.call(item);
        }
    };
    let ask_import = use_callback(move |()| pick(MoreItem::ImportCards));
    let ask_export = use_callback(move |()| pick(MoreItem::ExportCards));
    let ask_clear = use_callback(move |()| pick(MoreItem::ClearSkips));
    let ask_delete = use_callback(move |()| pick(MoreItem::DeleteDeck));
    let ask_clone = use_callback(move |()| pick(MoreItem::CloneDeck));
    let ask_share = use_callback(move |()| pick(MoreItem::ShareDeck));
    let ask_buy = use_callback(move |()| {
        if let Some(menu) = menu {
            menu.buy.call(());
        }
    });
    let buy_ready = menu.is_some_and(|m| (m.buy_ready)());
    // The view as it stands is kept as the screen goes, for Back to bring it back.
    use_effect(move || {
        let place = driver.model.read().place();
        if kept_place.peek().as_ref() != Some(&place) {
            kept_place.set(Some(place));
        }
    });
    // The cards it features are noted, so the next opening holds their place as they are.
    use_effect(move || {
        let model = driver.model.read();
        if model.is_loaded() {
            if let Some(profile) = model.profile() {
                components::known_decks::learn([profile]);
            }
            let names = model.featured().into_iter();
            components::known_decks::learn_featured(
                deck_id,
                names.map(|(card, _)| card.scryfall_data.name).collect(),
            );
        }
    });
    let ready = use_memo(move || driver.model.read().is_loaded());
    components::use_kept_scroll("deck scroll", &DECK_SCROLLERS, ready.into());

    // A tap inside the debounce window must still reach the server when the
    // user leaves the screen: every waiting burst posts on unmount. The model goes once the
    // last write out has answered.
    use_drop(move || {
        let mut model = driver.model;
        let effects = model.write().update(Action::Leave);
        for effect in effects {
            driver.perform(effect);
        }
        driver.root.leave();
    });

    // Each counter bump hands the filter as it stands to the model, which
    // groups the main board by it.
    use_effect(move || {
        let _ = filter_reset_counter();
        let filter = filter_builder.peek().clone();
        driver.dispatch(Action::Filter(Box::new(filter)));
    });

    // Each deck card's image shines as its copy is.
    let finishes = use_memo(move || components::copy_finishes(driver.model.read().entries()));
    use_context_provider(|| components::CopyFinishes(finishes));

    // The rows' prices read the currency picked in the deck's Budget, else the model's, through
    // their own context signal.
    let budget_picks: BudgetPicks = use_context();
    use_effect(move || {
        let shown = budget_picks
            .pick(deck_id)
            .unwrap_or_else(|| driver.model.read().currency());
        if *price_budget_currency.peek() != shown {
            price_budget_currency.set(shown);
        }
    });

    // List or Stacks, as last left on this device, and as left on this screen for Back.
    let view = components::use_kept("deck view", cards_view_store::restored);
    // The stacks' reveal and open card, the face each card shows, and the
    // folds as the model holds them, which the stack headers read.
    let details_open = components::use_kept("deck details_open", || false);
    let stack_details = use_stack_details(reveal, details_open);
    // Every card's shown face, shared by its row, its stack card, its details drawer and its
    // featured card, so a flip on any of them turns them all.
    let stack_faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    use_context_provider(|| DeckFaces(stack_faces));
    // The owner's flags, which the rows, stacks and drawer mark and toggle.
    let flagged_ids = use_memo(move || driver.model.read().flagged_ids());
    use_context_provider(|| components::Flagged(flagged_ids.into()));
    let deck_total = use_memo(move || driver.model.read().deck_total());
    let card_limit = use_memo(move || {
        copies::card_limit(
            session
                .read()
                .as_ref()
                .is_none_or(|s| s.user.email_verified_at.is_some()),
        )
    });
    use_context_provider(|| components::CopyRoom::new(deck_total.into(), card_limit.into()));
    use_context_provider(|| {
        DeckFlagToggle(Callback::new(move |(card_id, _flagged): (Uuid, bool)| {
            driver.dispatch(Action::ToggleFlag { card_id });
        }))
    });
    let mut folds: Signal<HashSet<String>> = use_signal(HashSet::new);
    use_effect(move || {
        let model = driver.model.read();
        if *folds.peek() != *model.collapsed() {
            folds.set(model.collapsed().clone());
        }
    });
    let listed_ids = use_memo(move || {
        let model = driver.model.read();
        let live = filter_builder.read();
        let display = model.display(&live);
        model
            .stack_groups(&display, &live)
            .into_iter()
            .flat_map(|group| group.rows)
            .map(|row| row.card.scryfall_data.id)
            .collect::<Vec<_>>()
    });
    let known_ids = use_memo(move || {
        driver
            .model
            .read()
            .is_loaded()
            .then(|| listed_ids.read().clone())
    });
    use_stack_details_sync(reveal, details_open, known_ids);
    // A card the Profile's Unpriced entry sent opens its details once the deck is in: at once
    // when it is listed, and it is let go either way.
    let open_on_cards = try_use_context::<OpenOnCards>();
    use_effect(move || {
        let Some(OpenOnCards(mut pending)) = open_on_cards else {
            return;
        };
        let Some(id) = pending() else {
            return;
        };
        if !driver.model.read().is_loaded() {
            return;
        }
        pending.set(None);
        if listed_ids.read().contains(&id) {
            stack_details.feature(id);
        }
    });
    // The stacks deal in on entering Stacks, once the deck is in, for as
    // long as the longest stack takes.
    let mut deal_cue = use_signal(DealCue::default);
    let mut dealing = use_signal(|| false);
    use_effect(move || {
        let shown = view();
        let ready = driver.model.read().is_loaded();
        if deal_cue.write().on(shown, ready) {
            dealing.set(true);
            spawn(async move {
                timer::sleep(deal_delay(DEAL_STAGGER_CAP).saturating_add(DEAL_DURATION)).await;
                dealing.set(false);
            });
        }
    });
    let group_buy = use_group_buy();
    // A reveal in the stacks pushes the stacks below it down, and they slide
    // there and back instead of snapping.
    use_settle();

    let filter = filter_builder.read().clone();
    // The rows wait for the head's fade over its ghosts, so the fade paints before they mount.
    let head_in = use_memo(move || driver.model.read().profile().is_some());
    let deck_in = use_memo(move || driver.model.read().is_loaded());
    let loaded = components::use_after_head_fade(head_in.into(), deck_in.into());
    let model = driver.model.read();
    let deck_name = model.profile().map(|p| p.name.to_string());
    let deck_format = model.profile().and_then(|p| p.format);
    // The head's facts follow the cards as edited here; until they load, the profile's own.
    let held_deck = model.deck();
    let has_cards = held_deck
        .as_ref()
        .is_some_and(|d| !d.entries.is_empty() || !d.command_zone_cards.is_empty());
    let currency = budget_picks
        .pick(deck_id)
        .unwrap_or_else(|| model.currency());
    let facts = held_deck
        .as_ref()
        .map(|d| head_facts(d, currency))
        .or_else(|| {
            model
                .profile()
                .map(|p| DeckFacts::of_profile(p, None, currency))
        });
    let featured_cards: Vec<(Card, String)> = model
        .featured()
        .into_iter()
        .map(|(card, role)| (card, role.to_string()))
        .collect();
    // What a list or an earlier visit read of the deck shapes the page until the deck is in, and
    // the deck itself from then until its rows show.
    let user = session.peek().as_ref().map(|s| s.user.id);
    let known = components::known_decks::known(deck_id, user).filter(|_| !model.is_loaded());
    let zone_ghost = known.as_ref().map_or_else(
        || deck_cards::holds_zone_chip(model.profile()),
        components::KnownDeck::holds_zone_chip,
    );
    let featured_ghost = known.as_ref().map_or_else(
        || {
            deck_cards::holds_featured(
                model.profile(),
                model.is_loaded().then_some(featured_cards.len()),
            )
        },
        components::KnownDeck::holds_featured,
    );
    let display = model.display(&filter);
    let group_by = model.group_by();
    let by_type = group_by == GroupByOption::CardType;
    let show_deck = model.board_on(Board::Deck);
    let show_maybe = model.board_on(Board::Maybeboard);
    let show_side = model.board_on(Board::Sideboard);
    let maybe_enabled = model.board_enabled(Board::Maybeboard);
    let side_enabled = model.board_enabled(Board::Sideboard);
    let show_tokens = model.show_tokens();
    let flagged_only = model.flagged_only();
    let flagged_count = flagged_ids.read().len();
    let show_command_zone = model.show_command_zone();
    let offers_command_zone = model.offers_command_zone();
    let tokens = model.tokens(&filter);
    let expanded = |key: &str| !model.is_collapsed(key);
    let tokens_expanded = expanded(deck_cards::TOKENS_KEY);
    let maybe_expanded = expanded(deck_cards::MAYBEBOARD_KEY);
    let side_expanded = expanded(deck_cards::SIDEBOARD_KEY);
    let lands_expanded = expanded(deck_cards::LANDS_KEY);
    let commander_expanded = expanded(Slot::Commander.group_key());
    let background_expanded = expanded(Slot::Background.group_key());
    let spell_expanded = expanded(Slot::SignatureSpell.group_key());
    let zone_card = |slot: Slot| {
        display
            .zone
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, card)| card.clone())
    };
    let displayed_commander = zone_card(Slot::Commander);
    let displayed_partner = zone_card(Slot::Partner);
    let displayed_background = zone_card(Slot::Background);
    let displayed_signature_spell = zone_card(Slot::SignatureSpell);
    let has_partner = displayed_partner.is_some();
    // Each group with its header and its rows' quantity, board and star.
    let mut groups = Vec::with_capacity(display.groups.len());
    for group in &display.groups {
        let rows: Vec<_> = group
            .cards
            .iter()
            .map(|card| (card.clone(), model.row(card.scryfall_data.id)))
            .collect();
        groups.push((
            deck_cards::group_title(&group.label, model.copies(&group.cards)),
            group.key.clone(),
            group.pips.clone(),
            !model.is_collapsed(&group.key),
            rows,
        ));
    }
    // The fold-all button covers every section on screen.
    let mut section_keys: Vec<String> = display.groups.iter().map(|g| g.key.clone()).collect();
    section_keys.push(deck_cards::LANDS_KEY.to_owned());
    if show_tokens {
        section_keys.push(deck_cards::TOKENS_KEY.to_owned());
    }
    if show_maybe && !display.maybe.is_empty() {
        section_keys.push(deck_cards::MAYBEBOARD_KEY.to_owned());
    }
    if show_side && !display.side.is_empty() {
        section_keys.push(deck_cards::SIDEBOARD_KEY.to_owned());
    }
    if show_command_zone {
        for (slot, shown) in [
            (
                Slot::Commander,
                displayed_commander.is_some() || has_partner,
            ),
            (Slot::Background, displayed_background.is_some()),
            (Slot::SignatureSpell, displayed_signature_spell.is_some()),
        ] {
            if shown {
                section_keys.push(slot.group_key().to_owned());
            }
        }
    }
    let all_collapsed = model.all_collapsed(&section_keys);
    let lands_title = deck_cards::lands_title(model.copies(&display.lands));
    let lands: Vec<_> = display
        .lands
        .iter()
        .map(|card| (card.clone(), model.row(card.scryfall_data.id)))
        .collect();
    let no_cards = model.no_cards(&display);
    // A sheet kept for Back waits for the deck, so it opens in the render the drawer does and
    // stacks over a drawer it was opened from, as it was left.
    let printing_card = model.printing().filter(|_| model.is_loaded()).cloned();
    let printing_finish = model.printing_finish();
    let quick_query = model.quick_query().to_owned();
    let quick_results = model.quick_add();
    let quick_named = model.quick_add_named().map(ToOwned::to_owned);
    let stacks_on = view() == CardsView::Stacks;
    // The groups as stacks, which the List's group carts read too.
    let stack_groups = model.stack_groups(&display, &filter);
    let stack_boards: HashMap<Uuid, Board> = stack_groups
        .iter()
        .flat_map(|group| &group.rows)
        .filter_map(|row| {
            let id = row.card.scryfall_data.id;
            model.row(id).map(|r| (id, r.board))
        })
        .collect();
    drop(model);
    let stack_rows: Vec<RowInfo> = stack_groups
        .iter()
        .flat_map(|group| group.rows.iter().cloned())
        .collect();
    // Each List group's header and rows, by its fold key, for its cart.
    let group_rows: HashMap<String, (String, Vec<RowInfo>)> = stack_groups
        .iter()
        .map(|group| (group.key.clone(), (group.title.clone(), group.rows.clone())))
        .collect();
    let currency = price_budget_currency();
    // A List group's price and cart on the line under its title, as a stack's header shows
    // them: nothing for a group with neither, such as the tokens.
    let tail = |key: &str| -> Option<Element> {
        let (title, rows) = group_rows.get(key)?.clone();
        group_tail(TailPlace::List, title, rows, currency, group_buy)
    };
    let stack_sections: Vec<(DeckSection, Vec<RowInfo>)> = stack_groups
        .into_iter()
        .map(
            |StackGroup {
                 key,
                 title,
                 pips,
                 rows,
             }| {
                let cards = rows.iter().map(|row| row.card.clone()).collect();
                (
                    DeckSection {
                        key,
                        title,
                        pips,
                        cards,
                    },
                    rows,
                )
            },
        )
        .collect();
    let edit_actions = DeckEditActions {
        change_quantity: Callback::new(move |(card_id, delta, _record): (Uuid, i32, bool)| {
            driver.dispatch(Action::ChangeQuantity { card_id, delta });
        }),
        move_to_board: Callback::new(move |(card_id, board, _record): (Uuid, Board, bool)| {
            driver.dispatch(Action::MoveTo { card_id, board });
        }),
        toggle_mvp: Callback::new(move |(card_id, _starred): (Uuid, bool)| {
            driver.dispatch(Action::ToggleMvp {
                card_id,
                now: chrono::Utc::now(),
            });
        }),
        toggle_flag: Callback::new(move |(card_id, _flagged): (Uuid, bool)| {
            driver.dispatch(Action::ToggleFlag { card_id });
        }),
    };
    let stack_host = DeckRowHost {
        on_image: Some(Callback::new(move |shown: (ScryfallData, usize)| {
            let mut preview_card = preview_card;
            preview_card.set(Some(shown));
        })),
        on_printing: Some(Callback::new(move |(card, slot): (Card, Option<Slot>)| {
            driver.dispatch(Action::OpenPrintings {
                card: Box::new(card),
                slot,
            });
        })),
        on_view_printing: None,
        describe_tag: Some(describe_tag),
        on_examples: Some(open_examples),
    };

    let open_printings = move |card: Card, slot: Option<Slot>| {
        driver.dispatch(Action::OpenPrintings {
            card: Box::new(card),
            slot,
        });
    };
    let toggle_section = move |key: &str| {
        let key = key.to_owned();
        move |()| driver.dispatch(Action::ToggleSection(key.clone()))
    };

    if driver.model.read().load_failed() {
        return rsx! {
            div { class: "screen",
                ScreenHeader { back: move |()| driver.dispatch(Action::Back) }
                div { class: "screen-content",
                    ScreenTitle { title: deck_view::TITLE, on_hint: move |()| deck_cards_hint_open.set(true) }
                    ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: retry }
                }
                OneTimeHintDialog { open: deck_cards_hint_open, hint: OneTimeHint::DeckCards }
            }
        };
    }

    rsx! {
            div {
                class: "screen",
                // Any tap while the stacks show can reveal a card or close one.
                "data-settle": stacks_on.then_some(""),
                // A tap off every card closes the reveal, of a stack card or a featured card; a
                // card's own tap stops at the card.
                onclick: move |_| stack_details.dismiss(),
                ScreenHeader { back: move |()| driver.dispatch(Action::Back) }

                div { class: "screen-content",

                div { class: if loaded { "deck-cards-column rows-land" } else { "deck-cards-column" }, style: "max-width: 40rem; width: 100%; padding: 0 var(--space-4);",
                    // The deck's name with its `?` and More menu over its facts, then the switch
                    // to the deck's Profile, which pushes its route so the OS back returns here.
                    if let Some(facts) = facts {
                        // The gap to the switch is the Profile's, so the switch holds its place between them.
                        div { style: "margin-bottom: var(--panel-gap);",
                            DeckHead {
                                name: deck_name,
                                facts,
                                menu: menu.is_some().then(|| rsx! {
                                    MoreMenu {
                                        id: "deck-cards-more",
                                        items: DeckMoreActions {
                                            share: ask_share,
                                            buy: ask_buy,
                                            clone: ask_clone,
                                            import: ask_import,
                                            export: ask_export,
                                            clear_skips: ask_clear,
                                            delete: ask_delete,
                                            profile_ready: true,
                                            buy_ready,
                                            export_ready: has_cards,
                                        }
                                        .items(),
                                    }
                                }),
                            }
                        }
                        components::DeckViewSwitch {
                            shown: DeckView::Cards,
                            on_pick: move |view: DeckView| {
                                navigator.push(Router::ViewDeck { deck_id, view: Some(view) });
                            },
                        }
                    } else if !loaded {
                        // The head's ghost in its own spot until the profile lands.
                        components::DeckHeadGhost {
                            phone: true,
                            featured: false,
                            // The loaded head's margin to the switch, as the switch's own top margin.
                            switch: rsx! {
                                div { style: "margin-top: var(--panel-gap);",
                                    components::DeckViewSwitchGhost { shown: DeckView::Cards }
                                }
                            },
                            known,
                        }
                    }

                    // The featured strip holds its place with ghost cards while the deck loads,
                    // when it has cards to feature, so the controls under it never move when
                    // the cards arrive.
                    FeaturedStrip {
                        cards: featured_cards,
                        loaded,
                        faces: Some(stack_faces),
                        ghost: featured_ghost,
                        // The first tap opens the card's details, as a click does on the web:
                        // nothing covers a featured card, so there is nothing to float clear
                        // first. A card no listed row has opens its image.
                        on_tap: move |card: Card| {
                            let id = card.scryfall_data.id;
                            match featured_open(id, &listed_ids.peek()) {
                                FeaturedOpen::Details => stack_details.feature(id),
                                FeaturedOpen::Image => {
                                    let mut preview = preview_card;
                                    preview.set(Some((card.scryfall_data, 0)));
                                }
                            }
                        },
                    }

                    // The controls ghost with the list until the deck lands: nothing
                    // here is usable before then.
                    if loaded {
                        // Quick-add: type a name, add straight to the mainboard.
                        QuickAdd {
                            query: quick_query,
                            results: quick_results,
                            named: quick_named,
                            oninput: move |query: String| driver.dispatch(Action::Type(query)),
                            onclear: move |()| driver.dispatch(Action::ClearQuickAdd),
                            onclose: move |()| driver.dispatch(Action::CloseQuickAdd),
                            onadd: move |card: Card| driver.dispatch(Action::AddCard(Box::new(card))),
                        }

                        // List or Stacks
                        CardsViewSwitch {
                            view,
                            on_change: move |choice: CardsView| cards_view_store::infallible_save(choice),
                        }

                        // Group-by row
                        div { class: "chip-row",
                            span { class: "chip-row-label", "{deck_cards::GROUP_BY}" }
                            for option in GroupByOption::all() {
                                Chip {
                                    key: "{option}",
                                    selected: group_by == option,
                                    onclick: move |_| driver.dispatch(Action::PickGroupBy(option)),
                                    "{option}"
                                }
                            }
                        }

                        // Board filter row (multi-select, at least one must be on)
                        div { class: "chip-row",
                            span { class: "chip-row-label", "{deck_cards::BOARDS}" }
                            Chip {
                                selected: show_deck,
                                onclick: move |_| driver.dispatch(Action::ToggleBoard(Board::Deck)),
                                "{deck_cards::board_label(Board::Deck)}"
                            }
                            Chip {
                                selected: show_maybe,
                                disabled: !maybe_enabled,
                                onclick: move |_| driver.dispatch(Action::ToggleBoard(Board::Maybeboard)),
                                "{deck_cards::board_label(Board::Maybeboard)}"
                            }
                            Chip {
                                selected: show_side,
                                disabled: !side_enabled,
                                onclick: move |_| driver.dispatch(Action::ToggleBoard(Board::Sideboard)),
                                "{deck_cards::board_label(Board::Sideboard)}"
                            }
                        }

                        // Show toggles row
                        div { class: "chip-row",
                            span { class: "chip-row-label", "{deck_cards::SHOW}" }
                            Chip {
                                selected: show_tokens,
                                onclick: move |_| driver.dispatch(Action::ToggleTokens),
                                "{deck_cards::TOKENS}"
                            }
                            if offers_command_zone {
                                Chip {
                                    selected: show_command_zone,
                                    onclick: move |_| driver.dispatch(Action::ToggleCommandZone),
                                    "{deck_cards::COMMAND_ZONE}"
                                }
                            }
                            Chip {
                                selected: show_row_art(),
                                disabled: stacks_on,
                                onclick: move |_| show_row_art.set(!show_row_art()),
                                "{deck_cards::ART}"
                            }
                            Chip {
                                selected: flagged_only,
                                disabled: flagged_count == 0,
                                onclick: move |_| driver.dispatch(Action::ToggleFlaggedOnly),
                                {zwipe_ui::deck_cards::FLAGGED}
                            }
                            Button {
                                variant: ButtonVariant::Action,
                                class: "btn-icon deck-fold-all",
                                onclick: move |_| {
                                    // Folding every stack can move stacks between the columns,
                                    // and the settle skips this button, so it starts the watch.
                                    if stacks_on {
                                        components::settle::watch();
                                    }
                                    driver.dispatch(Action::SetSections {
                                        keys: section_keys.clone(),
                                        collapsed: !all_collapsed,
                                    });
                                },
                                icons::DockIcon { path: if all_collapsed { icons::UNFOLD } else { icons::FOLD } }

                                span { class: "sr-only", if all_collapsed { "Open every group" } else { "Shut every group" } }
                            }
                        }
                    } else {
                        components::DeckControlsGhost {
                            view: view(),
                            group_by,
                            main: show_deck,
                            maybe: show_maybe,
                            side: show_side,
                            tokens: Some(show_tokens),
                            command_zone: zone_ghost.then_some(show_command_zone),
                            art: show_row_art(),
                            flagged: Some(flagged_only),
                        }
                        // The cards' ghost follows the saved view.
                        if view() == CardsView::Stacks {
                            components::DeckStacksGhost { touch: true, by_type }
                        } else {
                            div { class: "deck-list-groups", components::DeckBandsGhost { by_type } }
                        }
                    }

                    if loaded && stacks_on {
                        div { class: "app-deck-stacks", "data-settle-scope": "",
                            DeckStacks {
                                sections: stack_sections,
                                currency: price_budget_currency(),
                                collapsed: folds,
                                details: stack_details,
                                faces: stack_faces,
                                group_buy,
                                dealing: dealing(),
                                by_type,
                                touch: true,
                                on_fold: move |key: String| driver.dispatch(Action::ToggleSection(key)),
                            }
                        }
                    } else if loaded {
                    div { "data-settle-scope": "", class: "deck-list-groups",
                    if show_command_zone {
                        // Pinned commander/oathbreaker group (includes partner if present)
                        if displayed_commander.is_some() || has_partner {
                            GroupFold {
                                class: "row-enter",
                                title: Slot::Commander.group_header(deck_format, has_partner),
                                count: usize::from(displayed_commander.is_some()).saturating_add(usize::from(has_partner)),
                                open: commander_expanded,
                                fold_key: Slot::Commander.group_key(),
                                on_toggle: toggle_section(Slot::Commander.group_key()),
                                accessory: tail(Slot::Commander.group_key()),
                                if let Some(cmd) = displayed_commander {
                                    CardRow {
                                        group: Some(Slot::Commander.group_key().to_owned()),
                                        card: cmd,
                                        qty: 1,
                                        expanded_card,
                                        preview_card,
                                        on_printing: move |card: Card| open_printings(card, Some(Slot::Commander)),
                                    }
                                }
                                if let Some(partner) = displayed_partner {
                                    CardRow {
                                        group: Some(Slot::Commander.group_key().to_owned()),
                                        card: partner,
                                        qty: 1,
                                        expanded_card,
                                        preview_card,
                                        on_printing: move |card: Card| open_printings(card, Some(Slot::Partner)),
                                    }
                                }
                            }
                        }

                        // Pinned background group
                        if let Some(bg) = displayed_background {
                            GroupFold {
                                class: "row-enter",
                                title: Slot::Background.group_header(deck_format, has_partner),
                                count: 1,
                                open: background_expanded,
                                fold_key: Slot::Background.group_key(),
                                on_toggle: toggle_section(Slot::Background.group_key()),
                                accessory: tail(Slot::Background.group_key()),
                                CardRow {
                                    group: Some(Slot::Background.group_key().to_owned()),
                                    card: bg,
                                    qty: 1,
                                    expanded_card,
                                    preview_card,
                                    on_printing: move |card: Card| open_printings(card, Some(Slot::Background)),
                                }
                            }
                        }

                        // Pinned signature spell (Oathbreaker only)
                        if let Some(spell) = displayed_signature_spell {
                            GroupFold {
                                class: "row-enter",
                                title: Slot::SignatureSpell.group_header(deck_format, has_partner),
                                count: 1,
                                open: spell_expanded,
                                fold_key: Slot::SignatureSpell.group_key(),
                                on_toggle: toggle_section(Slot::SignatureSpell.group_key()),
                                accessory: tail(Slot::SignatureSpell.group_key()),
                                CardRow {
                                    group: Some(Slot::SignatureSpell.group_key().to_owned()),
                                    card: spell,
                                    qty: 1,
                                    expanded_card,
                                    preview_card,
                                    on_printing: move |card: Card| open_printings(card, Some(Slot::SignatureSpell)),
                                }
                            }
                        }
                    }

                    // Card groups (active deck cards only)
                    if show_deck {
                        for (title, key, pips, group_expanded, rows) in groups {
                            GroupFold {
                                key: "{key}",
                                class: "row-enter",
                                // Color groups show pips in place of a label, so the
                                // title is just the count; the key comes from the pips.
                                title,
                                pips,
                                type_icon: TypeSymbol::of_group(&key, by_type),
                                open: group_expanded,
                                fold_key: key.clone(),
                                on_toggle: toggle_section(&key),
                                accessory: tail(&key),
                                for (card, row) in rows {
                                    {
                                        let card_id = card.scryfall_data.id;
                                        let qty = row.map_or(1, |r| r.quantity);
                                        let is_mvp = row.is_some_and(|r| r.mvp);
                                        rsx! {
                                            CardRow {
                                                key: "{card_id}",
                                                card,
                                                qty,
                                                group: Some(key.clone()),
                                                expanded_card,
                                                preview_card,
                                                on_qty_change: move |delta: i32| driver.dispatch(Action::ChangeQuantity { card_id, delta }),
                                                on_move_to: move |board: Board| driver.dispatch(Action::MoveTo { card_id, board }),
                                                current_board: row.map(|r| r.board),
                                                on_printing: move |card: Card| open_printings(card, None),
                                                mvp: Some(is_mvp),
                                                on_toggle_mvp: move |()| driver.dispatch(Action::ToggleMvp { card_id, now: chrono::Utc::now() }),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Lands section: pinned at the bottom of the mainboard, out of
                    // the group-by pipeline so it reads the same in every grouping
                    // mode. Hide lands via the card filter's Land type exclusion.
                    if show_deck && !lands.is_empty() {
                        GroupFold {
                            class: "row-enter",
                            title: lands_title,
                            type_icon: TypeSymbol::of_group(deck_cards::LANDS_KEY, by_type),
                            open: lands_expanded,
                            fold_key: deck_cards::LANDS_KEY,
                            on_toggle: toggle_section(deck_cards::LANDS_KEY),
                            accessory: tail(deck_cards::LANDS_KEY),
                            for (card, row) in lands {
                                {
                                    let card_id = card.scryfall_data.id;
                                    let qty = row.map_or(1, |r| r.quantity);
                                    let is_mvp = row.is_some_and(|r| r.mvp);
                                    rsx! {
                                        CardRow {
                                            key: "{card_id}",
                                            group: Some(deck_cards::LANDS_KEY.to_owned()),
                                            card,
                                            qty,
                                            expanded_card,
                                            preview_card,
                                            on_qty_change: move |delta: i32| driver.dispatch(Action::ChangeQuantity { card_id, delta }),
                                            on_move_to: move |board: Board| driver.dispatch(Action::MoveTo { card_id, board }),
                                            current_board: row.map(|r| r.board),
                                            on_printing: move |card: Card| open_printings(card, None),
                                            mvp: Some(is_mvp),
                                            on_toggle_mvp: move |()| driver.dispatch(Action::ToggleMvp { card_id, now: chrono::Utc::now() }),
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Maybeboard section
                    if show_maybe && !display.maybe.is_empty() {
                        GroupFold {
                            class: "row-enter",
                            title: deck_cards::maybeboard_title(copies::of_entries(&display.maybe)),
                            open: maybe_expanded,
                            fold_key: deck_cards::MAYBEBOARD_KEY,
                            on_toggle: toggle_section(deck_cards::MAYBEBOARD_KEY),
                            accessory: tail(deck_cards::MAYBEBOARD_KEY),
                            for entry in display.maybe.iter() {
                                {
                                    let card_id = entry.card.scryfall_data.id;
                                    let qty = *entry.deck_card.quantity;
                                    rsx! {
                                        CardRow {
                                            key: "{card_id}",
                                            group: Some(deck_cards::MAYBEBOARD_KEY.to_owned()),
                                            card: entry.card.clone(),
                                            qty,
                                            expanded_card,
                                            preview_card,
                                            on_qty_change: move |delta: i32| driver.dispatch(Action::ChangeQuantity { card_id, delta }),
                                            on_move_to: move |board: Board| driver.dispatch(Action::MoveTo { card_id, board }),
                                            current_board: Some(Board::Maybeboard),
                                            on_printing: move |card: Card| open_printings(card, None),
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Sideboard section
                    if show_side && !display.side.is_empty() {
                        GroupFold {
                            class: "row-enter",
                            title: deck_cards::sideboard_title(copies::of_entries(&display.side)),
                            open: side_expanded,
                            fold_key: deck_cards::SIDEBOARD_KEY,
                            on_toggle: toggle_section(deck_cards::SIDEBOARD_KEY),
                            accessory: tail(deck_cards::SIDEBOARD_KEY),
                            for entry in display.side.iter() {
                                {
                                    let card_id = entry.card.scryfall_data.id;
                                    let qty = *entry.deck_card.quantity;
                                    rsx! {
                                        CardRow {
                                            key: "{card_id}",
                                            group: Some(deck_cards::SIDEBOARD_KEY.to_owned()),
                                            card: entry.card.clone(),
                                            qty,
                                            expanded_card,
                                            preview_card,
                                            on_qty_change: move |delta: i32| driver.dispatch(Action::ChangeQuantity { card_id, delta }),
                                            on_move_to: move |board: Board| driver.dispatch(Action::MoveTo { card_id, board }),
                                            current_board: Some(Board::Sideboard),
                                            on_printing: move |card: Card| open_printings(card, None),
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Token list
                    if show_tokens {
                        if let Some(tokens) = tokens {
                            if !tokens.is_empty() {
                                GroupFold {
                                    class: "row-enter",
                                    title: deck_cards::tokens_title(tokens.len()),
                                    open: tokens_expanded,
                                    fold_key: deck_cards::TOKENS_KEY,
                                    on_toggle: toggle_section(deck_cards::TOKENS_KEY),
                                    accessory: tail(deck_cards::TOKENS_KEY),
                                    for token in tokens.iter() {
                                        CardRow {
                                            key: "{token.scryfall_data.id}",
                                            group: Some(deck_cards::TOKENS_KEY.to_owned()),
                                            card: token.clone(),
                                            qty: 1,
                                            expanded_card,
                                            preview_card,
                                        }
                                    }
                                }
                            }
                        }
                    }

                    }
                    }

                    if no_cards {
                        components::DeckEmpty {
                            line: deck_cards::NO_CARDS,
                            on_clear: (!filter.is_empty()).then(|| EventHandler::new(move |()| driver.dispatch(Action::ResetFilter))),
                        }
                    }

                }
            }

            // The screen's actions as one floating icon bar at the bottom right:
            // edit, then the build loop: add and remove,
            // the filter and undo.
            div { class: "action-dock action-dock-right",
                TuneDockButton {}
                DockAction {
                    label: deck_view::EDIT,
                    icon: icons::PENCIL,
                    onclick: move |()| {
                        navigator.push(Router::EditDeck { deck_id });
                    },
                }
                DockAction {
                    label: deck_cards::ADD,
                    icon: icons::PLUS,
                    onclick: move |()| driver.dispatch(Action::OpenAdd),
                }
                DockAction {
                    label: deck_cards::REMOVE,
                    icon: icons::MINUS,
                    onclick: move |()| driver.dispatch(Action::OpenRemove),
                }
                DockFilter {
                    label: deck_cards::FILTER,
                    dot: filter::shows_dot(&filter),
                    active: !filter.is_empty(),
                    onclick: move |()| filters_overlay_open.set(true),
                    on_reset: move |()| driver.dispatch(Action::ResetFilter),
                }
                // Walks the undo log newest-first; disabled while there is
                // nothing to undo, so the pill keeps its width.
                DockAction {
                    label: deck_cards::UNDO,
                    icon: icons::UNDO,
                    disabled: undo_log.0.read().is_empty(),
                    onclick: move |()| {
                        let mut log = undo_log.0;
                        let popped = log.write().pop();
                        if let Some(action) = popped {
                            driver.dispatch(Action::Undo(Box::new(action)));
                        }
                    },
                }
            }

            CardFilterPanel {
                open: filters_overlay_open,
                filter: filter_builder,
                config: SheetConfig {
                    show_format: true,
                    sources: Sources::deck(driver.model.read().filter_cards()),
                    default_sort: Some(CardSortKey::Name),
                    ..SheetConfig::default()
                },
                // Apply reruns the filter and collapses the expanded card.
                on_apply: move |applied: CardQueryBuilder| {
                    let mut filter_builder = filter_builder;
                    let mut counter = filter_reset_counter;
                    let mut expanded_card = expanded_card;
                    filter_builder.set(applied);
                    expanded_card.set(None);
                    let next = counter.peek().wrapping_add(1);
                    counter.set(next);
                },
            }

            GroupBuyDialog { group_buy }
            // The sheet a stack card opens, and in either view a featured card.
            DeckStackDrawer {
                rows: stack_rows,
                boards: stack_boards,
                details: stack_details,
                faces: stack_faces,
                actions: Some(edit_actions),
                host: stack_host,
            }

            ImagePreview { card: preview_card, dismissing: preview_dismissing, faces: Some(stack_faces) }

            OneTimeHintDialog { open: deck_cards_hint_open, hint: OneTimeHint::DeckCards }

            if let Some(card) = printing_card {
                // A deck card's copy is a printing and its finish; a command zone card's a
                // printing alone.
                PrintingSheet {
                    host_screen: screen::DECK_CARD_VIEW,
                    mode: PrintingsMode::Save,
                    card,
                    open: printing_sheet_open,
                    finish: printing_finish,
                    on_save: printing_finish.is_none().then(|| EventHandler::new(move |new_card: Card| driver.dispatch(Action::PickPrinting(Box::new(new_card))))),
                    on_save_copy: printing_finish.map(|_| EventHandler::new(move |picked: PickedCopy| driver.dispatch(Action::PickCopy(Box::new(picked.card), picked.finish)))),
                }
            }

            if otag_examples_open() {
                OracleTagExamples { open: otag_examples_open, slug: otag_examples_slug() }
            }
            }
    }
}

#[cfg(test)]
mod tests {
    /// The settle slides a row within its group, and only what sits in a scope.
    #[test]
    fn the_list_names_its_groups_and_rows_for_the_settle() {
        let (_, list) = include_str!("view.rs")
            .split_once("} else if loaded {")
            .expect("the List view");
        let (list, _) = list.split_once("if no_cards {").expect("its end");
        assert!(
            list.trim_start()
                .starts_with(r#"div { "data-settle-scope": "","#),
            "{list}"
        );
        assert_eq!(
            list.matches("GroupFold {").count(),
            list.matches("fold_key: ").count(),
            "every group has its key"
        );
        assert_eq!(
            list.matches("CardRow {").count(),
            list.matches("group: Some(").count(),
            "every row is named by its group's showing"
        );
    }

    /// A drawer's buttons sit outside the scope, so the change waits for the watch itself.
    #[test]
    fn every_way_of_taking_a_card_off_settles_the_page() {
        let (_, dispatch) = include_str!("view.rs")
            .split_once("fn dispatch(self, action: Action) {")
            .expect("dispatch");
        let (watched, _) = dispatch
            .split_once("components::settle::watched().await;")
            .expect("its watch");
        for action in ["ChangeQuantity", "MoveTo", "Undo"] {
            assert!(watched.contains(&format!("Action::{action}")), "{action}");
        }
    }

    /// Quick add's card lands well after its press, so the watch comes with the answer.
    #[test]
    fn an_added_card_settles_the_page_too() {
        let (_, dispatch) = include_str!("view.rs")
            .split_once("fn dispatch(self, action: Action) {")
            .expect("dispatch");
        let (watched, _) = dispatch
            .split_once("components::settle::watched().await;")
            .expect("its watch");
        assert!(watched.contains("Action::Created { .. }"), "{watched}");
    }
}
