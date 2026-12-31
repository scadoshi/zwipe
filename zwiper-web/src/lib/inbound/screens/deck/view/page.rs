//! The owner's deck: the deck page both sites share, editing. The head names
//! the deck over its facts, as the shared page does (the page's `?` sits in
//! the nav), with the featured cards over the controls; the controls add
//! Quick add and the Boards row; the bands are the editor's rows, opening
//! inline with their actions as on the phone, the hover preview pinned to
//! the side the cursor is not on; and the side column beside the cards holds
//! the stats, then Warnings with their fixes. The head's more
//! options menu holds Share and Buy, then Clone, Import and Export, then
//! Clear skips and Delete. The dock floats Edit, then add, remove, the
//! filter and undo.

use components::icons::{DockIcon, EditIcon, MINUS, PLUS, UNDO};
use components::tune::{TuneButton, TunePopup};
use components::{
    DeckFacts, DeckMoreActions, DeckRowHost, DeckTargetsDrawer, KnownDeck, MoreMenu, PickedCopy,
    Targets, TargetsSave, use_stack_details, use_targets_editor,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{DeckEntry, TargetKind};
use zwipe_ui::deck::targets;
use zwipe_ui::deck::view::{DeckView, StatsProfile};
use zwipe_ui::deck_cards::stacks::Reveal;
use zwipe_ui::filter::picker::Sources;
use zwipe_ui::screens::deck_view::{self, EDIT};
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::tune_cuts::Kind;
use zwipe_ui::{add, buy, deck_cards};

use super::body::DeckPageBody;
use super::dialogs::DeckDialogs;
use super::profile::DeckWarnings;
use super::sections::{UnpricedEntry, WarningActions, WarningFixes, warnings_count};
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_row::use_kept_card_overlays;
use crate::inbound::cards::otag::use_otag_reveals;
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::stack_view::{use_cards_view, use_stack_details_sync};
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog};
use crate::inbound::router::Route;
use crate::inbound::screens::deck::cards::editor::{Editor, use_deck_editor, use_deck_row_host};
use crate::inbound::screens::deck::cards::quick_add::QuickAdd;
use crate::inbound::screens::deck::export::ExportDeckDrawer;
use crate::inbound::screens::deck::import::ImportDeckDrawer;

/// Anchors inside the boxes the deck page scrolls in: the page's column, and a phone's Cards layer.
const DECK_SCROLLERS: [&str; 2] = [".deck-profile-page", ".web-deck-cards-view"];

/// The page for `deck_id`. `fixes` are the warnings' fixes, and `fixed`
/// counts the ones that have landed: each reloads the deck. `rows` holds the
/// deck's rows as the page's editor has them, its edits included, for the host's fixes. The page
/// sets `cards_failed` when the deck can't load, and the host shows its Retry instead, and
/// `welcome_open` when this visit's one hint is the host's.
#[component]
pub fn DeckWidePage(
    deck_id: Uuid,
    currency: Signal<PriceCurrency>,
    fixes: WarningFixes,
    fixed: ReadSignal<u32>,
    mut rows: Signal<Vec<DeckEntry>>,
    cards_failed: Signal<bool>,
    welcome_open: Signal<bool>,
    dialogs: DeckDialogs,
    // Below the side column breakpoint, the view the route shows, what moves between the two,
    // where the Cards layer's back arrow goes, and the Profile's dock before the cart.
    deck_view: DeckView,
    on_view: Callback<DeckView>,
    on_leave: Callback<()>,
    profile_dock: Element,
    // Whether the deck's profile has loaded, which the menu's Share and Clone wait for.
    profile_loaded: bool,
    // Whether shapes hold the featured cards' place until the deck is in, and the deck as last
    // read, which sizes the head's shapes.
    holds_featured: bool,
    known: Option<KnownDeck>,
) -> Element {
    let navigator = use_navigator();
    let DeckDialogs {
        mut clone,
        mut share,
        mut clear,
        mut delete,
    } = dialogs;
    let ask_clear = use_callback(move |()| clear.set(true));
    let ask_delete = use_callback(move |()| delete.set(true));
    let ask_clone = use_callback(move |()| clone.set(true));
    let ask_share = use_callback(move |()| share.set(true));
    // The deck's store dialog, from the menu's Buy.
    let mut buy_open = use_signal(|| false);
    let ask_buy = use_callback(move |()| buy_open.set(true));
    // Before the editor, whose `i` opens the image preview.
    let overlays = use_kept_card_overlays("deck view printing");
    // Back finds the rows' and charts' role and tag chips open as they were left.
    use_context_provider(|| components::KeptChips(deck_view::KEPT_CHIPS));
    // The stacks' reveal and the open card, before the editor, whose `d` moves them as a click.
    let reveal = components::use_kept("deck reveal", Reveal::default);
    let details_open = components::use_kept("deck details_open", || false);
    let stack_details = use_stack_details(reveal, details_open);
    let stack_details_state = use_context_provider(|| stack_details);
    // An unpriced card's chip opens its details, where a priced printing can be picked.
    let open_unpriced = use_callback(move |id: Uuid| stack_details_state.feature(id));
    let ed = use_deck_editor(deck_id, cards_failed, welcome_open);
    // Each deck card's image shines as its copy is.
    let entries = ed.entries;
    let finishes = use_memo(move || components::copy_finishes(entries.read().iter()));
    use_context_provider(|| components::CopyFinishes(finishes));
    let Editor {
        deck,
        entries,
        zone,
        profile,
        loaded,
        tokens,
        filter,
        group_by,
        boards,
        show_tokens,
        show_zone,
        show_art,
        collapsed,
        selected,
        printing,
        printing_open,
        filter_open,
        hint_open,
        listing,
        meta,
        save_printing,
        apply_undo,
        reset_filter,
        ..
    } = ed;
    // The rows wait for the head's fade over its ghosts, so the fade paints before they mount.
    let head_in = use_memo(move || profile.read().is_some());
    let rows_loaded = components::use_after_head_fade(head_in.into(), loaded.into());
    // Back to the page finds it, and a phone's Cards layer, scrolled where they were left, once the
    // rows stand in for their ghosts and the tokens are in, whose Show chip can wrap the controls
    // onto another line.
    let laid_out = use_memo(use_reactive!(
        |rows_loaded| rows_loaded && tokens.read().is_some()
    ));
    components::use_kept_scroll("deck scroll", &DECK_SCROLLERS, laid_out.into());
    let CardStores { undo, .. } = use_context();
    let examples = use_otag_reveals("deck-page");
    let row_host = use_deck_row_host(&ed);
    // List or Stacks, as last left on this deck.
    let view = use_cards_view(deck_id);
    let listed_ids = use_memo(move || {
        let ids: Vec<Uuid> = listing()
            .rows
            .iter()
            .map(|r| r.card.scryfall_data.id)
            .collect();
        loaded().then_some(ids)
    });
    use_stack_details_sync(reveal, details_open, listed_ids);
    // The host's rows follow the editor's, the one fetch the page makes and every edit since.
    use_effect(move || {
        let held = entries.read().clone();
        if *rows.peek() != held {
            rows.set(held);
        }
    });
    // Import and Export, drawers over the page.
    let mut import_open = use_signal(|| false);
    let mut export_open = use_signal(|| false);
    let ask_import = use_callback(move |()| import_open.set(true));
    let ask_export = use_callback(move |()| export_open.set(true));
    // A fix made at the foot reloads the deck once it has landed, so the
    // rows, the counts and the warnings follow.
    use_effect(move || {
        if fixed() > 0 {
            ed.reload.call(());
        }
    });

    // A warning's quantity fix goes through the editor, the one deck the Profile and the Cards
    // read, so it records its undo from the copies as they stand, edits in the Cards included.
    let edit = ed.edit_actions();
    let fixes = WarningFixes {
        fix_quantity: Callback::new(move |(card, quantity): (Uuid, i32)| {
            let now = meta.peek().get(&card).map_or(1, |m| m.qty);
            let step = quantity.saturating_sub(now);
            if step != 0 {
                edit.change_quantity.call((card, step, true));
            }
        }),
        ..fixes
    };
    // The Card targets drawer over the page. A save lands on the profile the panel reads.
    let authed = use_authed();
    // Whether Tune can run, and how many runs the day has left: the dock has no wrench until
    // the server says it is on.
    let tune_status = use_resource(move || async move {
        authed
            .try_run_quiet("tune_status", |c, s| async move { c.tune_status(&s).await })
            .await
            .ok()
    });
    let tune = tune_status.read().as_ref().copied().flatten();
    let tune_on = tune.as_ref().is_some_and(|status| status.enabled);
    let tune_open = use_signal(|| false);
    let save_targets = use_callback(move |save: TargetsSave| {
        let TargetsSave {
            deck_id,
            update,
            editor,
        } = save;
        let (mut profile, mut deck) = (profile, deck);
        spawn(async move {
            let saved = authed
                .run("save_profile", |c, s| async move {
                    c.update_deck_profile(deck_id, &update.request, &s).await
                })
                .await;
            let Some(saved) = saved else {
                editor.failed(update.ticket);
                return;
            };
            if let Some(held) = profile.write().as_mut() {
                targets::take_targets(held, &saved);
            }
            if let Some(held) = deck.write().as_mut() {
                targets::take_targets(&mut held.deck_profile, &saved);
            }
            editor.saved(update.ticket);
        });
    });
    let targets_editor = use_targets_editor(save_targets);
    let held_profile = profile();
    let format = held_profile.as_ref().and_then(|p| p.format);
    let oathbreaker = format.is_some_and(|f| f.has_signature_spell());
    let has_maybe = entries
        .read()
        .iter()
        .any(|e| e.deck_card.board.is_maybeboard());
    let has_side = entries
        .read()
        .iter()
        .any(|e| e.deck_card.board.is_sideboard());
    let featured = deck_cards::featured(&zone.read(), &entries.read(), oathbreaker);
    let sources = Sources::deck(
        &entries
            .read()
            .iter()
            .map(|e| e.card.clone())
            .collect::<Vec<_>>(),
    );
    let names: Vec<String> = featured
        .iter()
        .map(|(card, _)| card.scryfall_data.name.clone())
        .collect();
    use_effect(use_reactive!(|names| {
        if loaded() {
            components::known_decks::learn_featured(deck_id, names);
        }
    }));
    use_effect(move || {
        if let Some(tokens) = tokens.read().as_ref() {
            components::known_decks::learn_tokens(deck_id, !tokens.is_empty());
        }
    });
    let undo_ready = !undo.read().is_empty(deck_id);

    // The owner's facts, stats and warnings follow the cards as edited here;
    // the store links stay the deck's as fetched.
    let held_deck = deck();
    let metrics = held_deck
        .as_ref()
        .and_then(|d| zone.read().live_metrics(&d.entries, &entries.read()));
    let warnings = held_deck.as_ref().map_or_default(|d| {
        zone.read()
            .live_warnings(&d.deck_profile, &d.entries, &entries.read())
    });
    let deck_buy = held_deck.as_ref().map(buy::deck_links);
    let buy_ready = deck_buy.is_some();
    let has_cards = metrics.is_some();
    let shown = currency();
    let unpriced = UnpricedEntry {
        cards: held_deck.as_ref().map_or_default(|d| {
            zone.read()
                .live_unpriced(&d.entries, &entries.read(), shown)
        }),
        currency: shown,
        open: open_unpriced,
    };
    let name = held_profile.as_ref().map(|p| p.name.to_string());
    // The head's warnings chip counts what the Warnings panel lists.
    let warned = warnings_count(&warnings, Some(&unpriced));
    let facts = held_profile
        .as_ref()
        .map(|p| DeckFacts::of_profile(p, metrics.as_ref(), shown).with_warnings(warned));
    let target_bars = held_profile
        .as_ref()
        .map(|p| targets::target_bars(p, metrics.as_ref()));
    let land_target = held_profile
        .as_ref()
        .and_then(|p| p.own_target(TargetKind::Lands))
        .map(i32::from);
    let stats = held_profile.as_ref().map(StatsProfile::from);
    let printing_copy =
        printing().and_then(|(card, _)| deck_cards::copy_finish(&ed.entries.peek(), &card));

    rsx! {
        DeckPageBody {
            loaded: rows_loaded,
            name,
            head_menu: rsx! {
                MoreMenu {
                    id: "deck-more",
                    items: DeckMoreActions {
                        share: ask_share,
                        buy: ask_buy,
                        clone: ask_clone,
                        import: ask_import,
                        export: ask_export,
                        clear_skips: ask_clear,
                        delete: ask_delete,
                        profile_ready: profile_loaded,
                        buy_ready,
                        export_ready: has_cards,
                    }
                    .items(),
                }
            },
            facts,
            featured,
            holds_featured,
            known,
            format,
            listing: listing(),
            meta: meta(),
            group_by,
            show_tokens: tokens().is_some_and(|t| !t.is_empty()).then_some(show_tokens),
            show_zone: zone.read().offers_chip(format).then_some(show_zone),
            show_flagged: Some((ed.flagged_only, ed.flagged.read().len())),
            show_art,
            boards,
            has_maybe,
            has_side,
            view,
            collapsed,
            selected,
            face: ed.face,
            faces: ed.faces,
            details: stack_details_state,
            filter,
            filter_open,
            on_reset_filter: reset_filter,
            sources,
            row_currency: shown,
            currency,
            stats,
            metrics,
            land_target,
            targets: target_bars.clone().map_or(Targets::Loading, Targets::Loaded),
            on_edit_targets: move |()| {
                if let Some(held) = profile.peek().as_ref() {
                    targets_editor.open(held);
                }
            },
            deck_buy,
            buy_open: Some(buy_open),
            actions: Some(ed.edit_actions()),
            host: row_host,
            drawer_host: DeckRowHost { on_view_printing: None, ..row_host },
            overlays,
            examples,
            shown: deck_view,
            on_view,
            on_leave,
            // The title's `?` over the Cards opens their hint.
            cards_hint: Callback::new(move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            }),
            profile_dock,
            // The card dock's undo, after the filter. Undo puts a card back, so the page settles
            // around it.
            cards_dock_tail: rsx! {
                button {
                    class: "action-dock-btn",
                    "aria-label": "Undo",
                    "data-action": components::data_action::UNDO,
                    "data-settle": "",
                    disabled: !undo_ready,
                    onclick: move |_| apply_undo.call(()),
                    DockIcon { path: UNDO }
                }
            },
            quick_add: rsx! {
                QuickAdd { deck_id, entries, identity: held_deck.as_ref().and_then(add::identity_limit), on_added: move |()| {} }
            },
            warnings: rsx! {
                DeckWarnings {
                    loaded: loaded(),
                    warnings,
                    actions: Some(WarningActions {
                        deck_id,
                        fixes,
                        on_import: ask_import,
                    }),
                    unpriced,
                }
            },
            // Add and remove, before the filter.
            dock_lead: rsx! {
                button {
                    class: "action-dock-btn",
                    "aria-label": "Add",
                    onclick: move |_| {
                        navigator.push(Route::AddDeckCard { deck_id });
                    },
                    DockIcon { path: PLUS }
                }
                button {
                    class: "action-dock-btn",
                    "aria-label": "Remove",
                    onclick: move |_| {
                        navigator.push(Route::RemoveDeckCard { deck_id });
                    },
                    DockIcon { path: MINUS }
                }
            },
            // The deck's own, in the wide page's deck dock: Tune where the server has it on, then
            // edit.
            dock_tail: rsx! {
                if tune_on {
                    TuneButton { open: tune_open }
                }
                button {
                    class: "action-dock-btn",
                    "aria-label": EDIT,
                    onclick: move |_| {
                        navigator.push(Route::EditDeck { deck_id });
                    },
                    EditIcon {}
                }
            },
            extra: rsx! {
                if let Some(status) = tune.filter(|_| tune_on) {
                    TunePopup {
                        open: tune_open,
                        status,
                        on_pick: move |kind| match kind {
                            Kind::Cuts => {
                                navigator.push(Route::TuneCuts { deck_id });
                            }
                            Kind::Adds => {
                                navigator.push(Route::TuneAdds { deck_id });
                            }
                            Kind::Skips | Kind::Problems => {}
                        },
                        // The button reads as noted at once; a press the server never heard of
                        // is offered again on the next visit.
                        on_want_more: move |()| {
                            spawn(async move {
                                let asked = authed
                                    .try_run_quiet(
                                        "tune_want_more",
                                        |c, s| async move { c.want_more_tune_runs(&s).await },
                                    )
                                    .await;
                                drop(asked);
                            });
                        },
                    }
                }
                DeckTargetsDrawer { editor: targets_editor, bars: target_bars.unwrap_or_default() }
                OneTimeHintDialog { hint: OneTimeHint::DeckCards, open: hint_open }
                ImportDeckDrawer { deck_id, open: import_open, on_imported: ed.reload }
                ExportDeckDrawer { deck_id, open: export_open }
                // A sheet kept for Back waits for the deck, so it opens in the render the drawer
                // does and stacks over a drawer it was opened from, as it was left.
                if let Some((card, _)) = printing().filter(|_| loaded()) {
                    // A deck entry's copy is a printing and its finish; a command zone card's a
                    // printing alone.
                    PrintingSheet {
                        key: "{card.scryfall_data.id}",
                        face: Some(ed.faces.peek().get(&card.scryfall_data.id).copied().unwrap_or(0)),
                        finish: printing_copy,
                        card,
                        open: printing_open,
                        mode: PrintingsMode::Save,
                        on_save: printing_copy.is_none().then(|| EventHandler::new(move |picked: Card| save_printing.call(PickedCopy { finish: CardFinish::default_for(&picked.scryfall_data), card: picked }))),
                        on_save_copy: printing_copy.map(|_| EventHandler::new(move |picked: PickedCopy| save_printing.call(picked))),
                    }
                }
            },
        }
    }
}
