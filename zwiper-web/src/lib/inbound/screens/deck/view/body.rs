//! The deck page's body, one assembly for the owner's deck and a shared deck: the head with its
//! facts and featured cards, the controls, the List or Stacks of cards, the stat panels, the
//! floating dock, the filter, the stores, the Stacks drawer, the image preview and printings, and
//! the Oracle tags' examples. The owner's page passes its edit actions and its own pieces (Quick
//! add, Warnings' fixes, Import, the dock's edit buttons); a shared deck passes none, and every
//! edit control stays out. The data and the keys come from the caller, so the body draws the same
//! either way.
//!
//! From [`DECK_SIDE_PX`] the page shows the cards with the profile's panels in a side column
//! beside them. Narrower it shows one of its two views, the Cards as a layer over the Profile, and
//! a switch under the head moves between them through the route.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use components::featured_strip::FeaturedStrip;
use components::icons::DockIcon;
use components::screen_return::{UNDER_LAYER, replay_entrances, use_screen_returns};
use components::{
    CART, Chip, DECK_SIDE_PX, DeckCardsView, DeckControls, DeckEditActions, DeckFacts,
    DeckFeatured, DeckHead, DeckPage, DeckRowHost, DeckStackDrawer, DeckStats, DeckViewSwitch,
    DeckViewSwitchGhost, DockFilter, FeaturedCard, GroupBuyDialog, HoverStackHost, KnownDeck,
    StackDetails, StoreDialog, Targets, deck_sections, use_group_buy, use_hover_stack,
    use_layer_presence, use_min_width, use_stack_details_sync, use_wide_crossing,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::group_cards::GroupByOption;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::{Board, Format};
use zwipe_ui::buy::{self, BuyLink};
use zwipe_ui::deck::view::{DeckView, StatsProfile};
use zwipe_ui::deck_cards::listing::{Listed, RowMeta};
use zwipe_ui::deck_cards::stacks::{CardsView, Reveal};
use zwipe_ui::deck_cards::{self, Boards, FeaturedOpen};
use zwipe_ui::filter;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::filter::picker::Sources;

use super::cards_layer::DeckCardsLayer;
use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::cards::card_row::{CardOverlays, CardOverlaysHost};
use crate::inbound::cards::otag::{OtagDescribe, OtagExamples, OtagExamplesHost, OtagExamplesOpen};
use crate::inbound::cards::stack_view::{CardsViewSwitch, use_stacks_dealing};
use crate::outbound::timer;

/// The Profile's body below the side column breakpoint, under the head and the switch: the part
/// that enters again when the Cards layer closes over it.
const PROFILE_ROOT: &str = ".deck-profile-body";

/// How long the featured cards wait for their images before they deal anyway.
const FEATURED_WAIT: Duration = Duration::from_secs(4);

/// How long the first deal of the featured cards takes: the sixth card's 0.9s stagger and its
/// 0.78s drop (`magic.css`).
const FEATURED_DEAL: Duration = Duration::from_millis(1_700);

/// The deck page's body; see the module's doc. The owner's deck page fills it from its editor, a
/// shared deck from the shared deck.
#[component]
pub(crate) fn DeckPageBody(
    // Whether the deck is in; until then the page draws its ghosts.
    loaded: bool,
    // The deck's name over its facts.
    name: Option<String>,
    // Who shares the deck, beside its name; the owner's own page leaves it out.
    #[props(default)] byline: Option<String>,
    // The more options menu, after the name's `?`: the owner's actions, or a shared deck's Export.
    #[props(default)] head_menu: Option<Element>,
    // The head's facts; the head is a ghost without them.
    facts: Option<DeckFacts>,
    // The featured cards with their roles, whether shapes hold their place until the deck is in,
    // and the deck as last read, which sizes the head's shapes.
    featured: Vec<(Card, &'static str)>,
    #[props(default = true)] holds_featured: bool,
    #[props(default)] known: Option<KnownDeck>,
    // The deck's format, which orders the groups.
    format: Option<Format>,
    // The rows as listed, and each card's quantity, board and star.
    listing: Listed,
    meta: HashMap<Uuid, RowMeta>,
    // The Group by choice.
    group_by: Signal<GroupByOption>,
    // Show's Tokens and Command zone chips, where the deck offers them, and Art.
    show_tokens: Option<Signal<bool>>,
    show_zone: Option<Signal<bool>>,
    show_art: Signal<bool>,
    // Show's Flagged chip and how many cards are flagged, where the page offers it.
    #[props(default)] show_flagged: Option<(Signal<bool>, usize)>,
    // The Boards chips, and whether the maybeboard and sideboard have cards.
    mut boards: Signal<Boards>,
    has_maybe: bool,
    has_side: bool,
    // List or Stacks.
    view: Signal<CardsView>,
    // The folded groups, the open row, its face and every card's face.
    collapsed: Signal<HashSet<String>>,
    mut selected: Signal<Option<Uuid>>,
    face: Signal<usize>,
    faces: Signal<HashMap<Uuid, usize>>,
    // The Stacks view's reveal and drawer.
    details: StackDetails,
    // The filter, its sheet and the picker's sources.
    mut filter: Signal<CardQueryBuilder>,
    mut filter_open: Signal<bool>,
    on_reset_filter: Callback<()>,
    sources: Sources,
    // The rows' price currency, and the Budget panel's choice.
    row_currency: PriceCurrency,
    currency: Signal<PriceCurrency>,
    // The stat panels' inputs.
    stats: Option<StatsProfile>,
    metrics: Option<DeckMetrics>,
    land_target: Option<i32>,
    // The Targets panel and what its pencil opens; a shared deck has neither.
    #[props(default)] targets: Targets,
    #[props(default)] on_edit_targets: Option<EventHandler<()>>,
    // The deck's store links, behind the dock's cart.
    deck_buy: Option<Vec<BuyLink>>,
    // Whether the store links are still on their way, the cart a ghost meanwhile.
    #[props(default)] buy_pending: bool,
    // What opens the deck's store dialog when the caller offers it elsewhere, as the owner's more
    // options menu does; the docks then carry no cart. `None` puts the cart in the docks.
    #[props(default)] buy_open: Option<Signal<bool>>,
    // The rows' edits; `None` for a shared deck, which edits nothing.
    actions: Option<DeckEditActions>,
    // The rows' buttons in the List, and in the Stacks drawer.
    host: DeckRowHost,
    drawer_host: DeckRowHost,
    // The image preview and the printing sheet to look at.
    overlays: CardOverlays,
    // The Oracle tags' example cards.
    examples: OtagExamples,
    // The folded stats panels and whether the side column fits, from a caller that draws the page
    // once for its ghosts and again for the deck; `None` keeps them here.
    #[props(default)] kept_folded: Option<Signal<HashSet<String>>>,
    #[props(default)] kept_side_fits: Option<Signal<bool>>,
    // The view the route shows below the side column breakpoint, what the switch under the head
    // moves to, and where the back arrow over the Cards layer goes, as the page's own does.
    #[props(default)] shown: DeckView,
    on_view: Callback<DeckView>,
    on_leave: Callback<()>,
    // Below the breakpoint, the Profile's dock before its cart.
    #[props(default)] profile_dock: Option<Element>,
    // The card dock's buttons after the filter: in the Cards layer, and in the wide
    // page's card dock.
    #[props(default)] cards_dock_tail: Option<Element>,
    // Below the breakpoint, what the title's `?` opens over the Cards layer.
    #[props(default)] cards_hint: Option<Callback<()>>,
    // Quick add, at the head of the controls.
    #[props(default)] quick_add: Option<Element>,
    // The Warnings panel, first in the side column and after the stats below the breakpoint.
    #[props(default)] warnings: Option<Element>,
    // The card dock's buttons before the filter, and, on a wide window, the deck's own buttons
    // in a dock of their own beside it.
    #[props(default)] dock_lead: Option<Element>,
    #[props(default)] dock_tail: Option<Element>,
    // Anything else the page draws over itself.
    #[props(default)] extra: Option<Element>,
) -> Element {
    let CardOverlays { mut preview, .. } = overlays;
    // The rows' hover stack, drawn outside the rows and the page's entrance, whose transforms
    // would pin it to them instead of the window.
    let hover_stack = use_hover_stack();
    let own_folded = components::use_kept("deck folded", components::first_folded);
    let folded = kept_folded.unwrap_or(own_folded);
    // Below the side column breakpoint the page draws the Profile and the Cards as a layer over it.
    let own_side_fits = use_min_width(DECK_SIDE_PX);
    let side_fits = kept_side_fits.unwrap_or(own_side_fits);
    let split = !side_fits();
    let by_type = group_by() == GroupByOption::CardType;
    let cards_open = shown == DeckView::Cards;
    // A card's drawer takes the page's form, the wide side panel or the phone's sheet over the
    // Cards, so crossing the breakpoint closes it rather than carry one form into the other. The
    // window's first report is no crossing, so a drawer kept for Back stays open.
    use_wide_crossing(move |_| {
        let StackDetails {
            mut reveal,
            mut details_open,
            ..
        } = details;
        details_open.set(false);
        reveal.set(Reveal::default());
    });
    // The Cards layer stays up while it slides out.
    let layer = use_layer_presence(split && cards_open);
    // The store dialog a group's cart opens, in the List or the stacks.
    let group_buy = use_group_buy();
    // The deck's store dialog, from the dock's cart or the caller's own opener.
    let dock_buy_open = use_signal(|| false);
    let mut deck_buy_open = buy_open.unwrap_or(dock_buy_open);
    let dock_cart = buy_open.is_none() && (deck_buy.is_some() || buy_pending || !loaded);
    let all_rows = listing.rows.clone();
    let listed_ids = use_memo(use_reactive!(|all_rows| all_rows
        .iter()
        .map(|r| r.card.scryfall_data.id)
        .collect::<Vec<_>>()));
    let known_ids = use_memo(use_reactive!(
        |loaded| loaded.then(|| listed_ids.read().clone())
    ));
    use_stack_details_sync(details.reveal, details.details_open, known_ids);
    // The featured cards with their image bytes in hand. Gray cards hold their places until
    // every card reports in, or the wait runs out, then they deal. The wait and the deal both
    // start once the row is there, or the deck is in without one.
    let mut featured_loaded = use_signal(|| 0usize);
    let mut featured_timed_out = use_signal(|| false);
    let row_in = loaded || (facts.is_some() && !featured.is_empty());
    use_effect(use_reactive!(|row_in| {
        if row_in {
            spawn(async move {
                timer::sleep(FEATURED_WAIT).await;
                featured_timed_out.set(true);
            });
        }
    }));
    let featured_ready = row_in && (featured_timed_out() || featured_loaded() >= featured.len());
    // The cards deal once they're ready, and again each time the Cards layer opens over
    // them, into the space the row holds; once a deal is done, a card starred later joins
    // without one. Each deal outdates the one before it.
    let mut featured_dealt = use_signal(|| false);
    let mut deal_round = use_signal(|| 0u32);
    let mut deal = move || {
        let round = deal_round.peek().wrapping_add(1);
        deal_round.set(round);
        featured_dealt.set(false);
        spawn(async move {
            timer::sleep(FEATURED_DEAL).await;
            if *deal_round.peek() == round {
                featured_dealt.set(true);
            }
        });
    };
    use_effect(use_reactive!(|featured_ready| {
        if featured_ready && *deal_round.peek() == 0 {
            deal();
        }
    }));
    let layer_open = split && cards_open;
    use_effect(use_reactive!(|layer_open| {
        if layer_open && *deal_round.peek() > 0 {
            deal();
        }
    }));
    // Below the breakpoint the Profile under the Cards is gone until the Cards close, and comes
    // back as if entered fresh (screen_return).
    let profile_covered = split && layer.shown();
    let profile_returns = use_screen_returns(profile_covered);
    let profile_back = profile_returns();
    use_effect(use_reactive!(|profile_back| {
        if profile_back > 0 {
            replay_entrances(PROFILE_ROOT);
            // A wide window's first width report reads as a return too, before the deck is in.
            if *deal_round.peek() > 0 {
                deal();
            }
        }
    }));
    // The stacks deal on entering Stacks and each time the Cards open.
    let stack_entries = u32::from(layer_open);
    let dealing = use_stacks_dealing(view, loaded, stack_entries);
    let featured_class = match (featured_ready, featured_dealt()) {
        (true, true) => "deck-head-deal ready dealt",
        (true, false) => "deck-head-deal ready",
        _ => "deck-head-deal",
    };
    // A featured card opens its details in the drawer, as the same card in the List or Stacks
    // does, or its image when no listed card has details to show.
    let featured_cards: Vec<Card> = featured.iter().map(|(card, _)| card.clone()).collect();
    let open_featured =
        use_callback(
            move |id: Uuid| match deck_cards::featured_open(id, &listed_ids.peek()) {
                FeaturedOpen::Details => details.feature(id),
                FeaturedOpen::Image => {
                    if let Some(card) = featured_cards.iter().find(|c| c.scryfall_data.id == id) {
                        preview.set(Some((card.scryfall_data.clone(), 0)));
                    }
                }
            },
        );
    let on_featured_load = move |()| {
        let loaded = *featured_loaded.peek();
        featured_loaded.set(loaded.saturating_add(1));
    };

    let row_boards: HashMap<Uuid, Board> = meta.iter().map(|(id, m)| (*id, m.board)).collect();
    let applied = filter.read().clone();
    let shown_boards = boards();
    let filter_on = !applied.is_empty();
    let dot = filter::shows_dot(&applied);
    let no_main = listing.groups.is_empty() && listing.lands.is_empty();
    let sections = deck_sections(listing, &meta, format);
    let empty = loaded && sections.is_empty();
    // The fold-all button: every band shut, or every one open again.
    let section_keys: Vec<String> = sections.iter().map(|(s, _)| s.key.clone()).collect();
    let all_folded = {
        let shut = collapsed.read();
        !section_keys.is_empty() && section_keys.iter().all(|k| shut.contains(k))
    };
    let fold_all = move |()| {
        let mut collapsed = collapsed;
        let mut shut = collapsed.write();
        if all_folded {
            for key in &section_keys {
                shut.remove(key);
            }
        } else {
            shut.extend(section_keys.iter().cloned());
        }
    };
    // The Oracle tag lookups the rows and the Distributions charts hand to their tags.
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    // The head: the name and its facts, on the page and atop the Cards layer. Below the breakpoint
    // the view switch follows them, then the featured cards as the app's strip, the same
    // component, so they scroll sideways at the app's size and deal in each time the Cards open
    // or come back. A wide page opens its main column with them instead.
    let strip: Vec<(Card, String)> = featured
        .iter()
        .map(|(card, role)| (card.clone(), role.to_string()))
        .collect();
    let has_facts = facts.is_some();
    // Which Show chips' places the ghost holds: the known deck's, else, until the deck says which
    // it offers, all of them.
    let zone_ghost = known.as_ref().map_or_else(
        || !has_facts || show_zone.is_some(),
        KnownDeck::holds_zone_chip,
    );
    let tokens_ghost = known.as_ref().is_none_or(KnownDeck::holds_tokens_chip);
    // The head with its more options menu, or without it. The menu's popout goes by its id, so
    // while the Cards layer covers the page only the layer's head carries the menu.
    let head_with = move |menu: Option<Element>| -> Element {
        rsx! {
            if let Some(facts) = facts.clone() {
                DeckHead { name: name.clone(), byline: byline.clone(), facts, menu }
                if split {
                    DeckViewSwitch { shown, on_pick: move |view| on_view.call(view) }
                    FeaturedStrip {
                        cards: strip.clone(),
                        // The cards are in with the facts, so the strip goes straight over its
                        // shapes and doesn't wait for the head's fade as the rows do.
                        loaded: true,
                        deal_key: stack_entries,
                        on_tap: move |card: Card| open_featured.call(card.scryfall_data.id),
                        faces,
                    }
                }
            } else {
                components::DeckHeadGhost {
                    phone: split,
                    featured: split && holds_featured,
                    switch: split.then(|| rsx! {
                        DeckViewSwitchGhost { shown }
                    }),
                    known: known.clone(),
                }
            }
        }
    };
    // The wide page's featured cards, atop its main column.
    let featured_row: Element = rsx! {
        if !has_facts {
            if holds_featured {
                components::FeaturedRowGhost {}
            }
        } else if !featured.is_empty() {
            DeckFeatured { featured_class: featured_class.to_string(),
                for (card, role) in featured.iter().cloned() {
                    FeaturedCard {
                        key: "{card.scryfall_data.id}-{role}",
                        card,
                        role: role.to_string(),
                        on_select: open_featured,
                        on_load: on_featured_load,
                        faces,
                    }
                }
            }
        }
    };
    // The page's controls, on the wide page or in the Cards layer.
    let controls: Element = rsx! {
        if !loaded {
            components::DeckControlsGhost {
                view: view(),
                group_by: group_by(),
                main: shown_boards.main,
                maybe: shown_boards.maybe,
                side: shown_boards.side,
                tokens: tokens_ghost.then(|| show_tokens.is_some_and(|on| on())),
                command_zone: zone_ghost.then(|| show_zone.is_some_and(|on| on())),
                art: show_art(),
                flagged: Some(show_flagged.is_some_and(|(on, _)| on())),
                quick_add: quick_add.is_some(),
            }
        } else {
            DeckControls {
                group_by,
                show_tokens,
                show_zone,
                show_flagged,
                show_art,
                art_disabled: view() == CardsView::Stacks,
                all_folded,
                on_fold_all: fold_all,
                on_change: move |()| selected.set(None),
                leading: quick_add,
                view: rsx! {
                    CardsViewSwitch { view, on_change: move |()| selected.set(None) }
                },
                boards: rsx! {
                    // Board chips ease the cards in and out (`settle`).
                    div { class: "chip-row", "data-settle": "",
                        span { class: "chip-row-label", "Boards" }
                        for (label, board, on, enabled) in [
                            ("Main", Board::Deck, shown_boards.main, true),
                            ("Maybe", Board::Maybeboard, shown_boards.maybe, has_maybe || shown_boards.maybe),
                            ("Side", Board::Sideboard, shown_boards.side, has_side || shown_boards.side),
                        ] {
                            Chip {
                                key: "{label}",
                                selected: on,
                                disabled: !enabled,
                                onclick: move |_| {
                                    boards.write().toggle(board);
                                    selected.set(None);
                                },
                                "{label}"
                            }
                        }
                    }
                },
            }
        }
    };

    rsx! {
        // The dock floats outside the page's entrance, whose transform would otherwise pin it to
        // the page instead of the window.
        div {
            class: if profile_covered { "content-enter web-page deck-page-wide deck-profile-page {UNDER_LAYER}" } else { "content-enter web-page deck-page-wide deck-profile-page" },
            "inert": profile_covered.then_some(""),
            DeckPage {
                head: head_with(head_menu.clone().filter(|_| !profile_covered)),
                split,
                featured: (!split).then(|| featured_row.clone()),
                controls: (!split).then(|| controls.clone()),
                empty: empty && !split,
                on_clear_filter: filter_on.then(|| EventHandler::new(move |()| on_reset_filter.call(()))),
                bands: (!split).then(|| rsx! {
                    // The ghost follows the saved view.
                    if !loaded && view() == CardsView::Stacks {
                        components::DeckStacksGhost { touch: false, by_type }
                    } else if !loaded {
                        components::DeckBandsGhost { by_type }
                    } else {
                        DeckCardsView {
                            sections: sections.clone(),
                            view: view(),
                            currency: row_currency,
                            collapsed,
                            details,
                            selected,
                            face,
                            faces,
                            boards: row_boards.clone(),
                            group_buy,
                            dealing: dealing(),
                            by_type,
                            show_art: Some(show_art),
                            actions,
                            host,
                        }
                    }
                }),
                // The side column, one fold to a row: the stats, then Warnings.
                side: (!split).then(|| rsx! {
                    DeckStats { stats: stats.clone(), metrics: metrics.clone(), land_target, targets: targets.clone(), on_edit_targets, currency, folded, describe_tag, on_examples, loading: !loaded }
                    {warnings.clone()}
                }),
                // Below the breakpoint, the side column's order: the stats two across where they
                // fit, then Warnings.
                // The head and the switch hold still when the Profile comes back from under the
                // Cards; only this body enters again. The page's own entrance carries it the
                // first time.
                profile: split.then(|| rsx! {
                    div {
                        class: if profile_back > 0 { "content-enter deck-profile-body" } else { "deck-profile-body" },
                        style: "display: flex; flex-direction: column; gap: var(--panel-gap);",
                        div { class: "deck-stats",
                            DeckStats { stats: stats.clone(), metrics: metrics.clone(), land_target, targets: targets.clone(), on_edit_targets, currency, folded, describe_tag, on_examples, loading: !loaded }
                        }
                        {warnings.clone()}
                    }
                }),
            }
        }
        if split {
            if layer.shown() {
                DeckCardsLayer {
                    sections,
                    view,
                    currency: row_currency,
                    collapsed,
                    selected,
                    face,
                    faces,
                    show_art,
                    boards: row_boards.clone(),
                    details,
                    group_buy,
                    dealing: dealing(),
                    by_type,
                    loaded,
                    empty: (loaded && shown_boards.main && no_main) || empty,
                    on_clear_filter: filter_on.then(|| EventHandler::new(move |()| on_reset_filter.call(()))),
                    actions,
                    host,
                    head: head_with(head_menu),
                    controls,
                    on_close: move |()| on_leave.call(()),
                    on_hint: cards_hint.unwrap_or_else(|| Callback::new(|()| {})),
                    leaving: layer.leaving(),
                    on_animation_end: move |name: String| layer.ended(&name),
                    // The layer's dock: the deck's own (Edit), then the build loop (the caller's
                    // lead, the filter, the caller's tail), every button one gap apart.
                    dock: rsx! {
                        {dock_tail}
                        {dock_lead}
                        DockFilter {
                            label: "Filter",
                            dot,
                            active: filter_on,
                            onclick: move |()| filter_open.set(true),
                            on_reset: move |()| on_reset_filter.call(()),
                        }
                        {cards_dock_tail}
                    },
                }
            }
            if !cards_open {
                // The Profile's dock, actions alone: the caller's buttons, then the cart.
                div { class: "action-dock action-dock-right content-enter-delayed",
                    {profile_dock}
                    if dock_cart {
                        CartDockButton { loaded: deck_buy.is_some(), onclick: move |()| deck_buy_open.set(true) }
                    }
                }
            }
        } else {
            // The page's actions as two docks side by side at the bottom right, as the swipe
            // screens pair theirs: the deck's own (the caller's tail, then the cart), then the
            // cards' nearest the edge (the caller's lead, the filter, the cards' tail).
            div { class: "swipe-dock-pair",
                div { class: "action-dock",
                    {dock_tail}
                    if dock_cart {
                        CartDockButton { loaded: deck_buy.is_some(), onclick: move |()| deck_buy_open.set(true) }
                    }
                }
                div { class: "action-dock",
                    {dock_lead}
                    DockFilter {
                        label: "Filter",
                        dot,
                        active: filter_on,
                        onclick: move |()| filter_open.set(true),
                        on_reset: move |()| on_reset_filter.call(()),
                    }
                    {cards_dock_tail}
                }
            }
        }
        CardFilterPanel {
            open: filter_open,
            filter,
            config: SheetConfig { show_format: true, sources, default_sort: Some(CardSortKey::Name), ..SheetConfig::default() },
            on_apply: move |next: CardQueryBuilder| {
                filter.set(next);
                selected.set(None);
            },
        }
        HoverStackHost { stack: hover_stack }
        if let Some(links) = deck_buy {
            StoreDialog {
                open: deck_buy_open,
                title: buy::DECK_TITLE.to_owned(),
                links,
            }
        }
        GroupBuyDialog { group_buy }
        // The drawer a stack card opens, and in either view a featured card.
        DeckStackDrawer {
            rows: all_rows,
            boards: row_boards,
            details,
            faces,
            actions,
            host: drawer_host,
        }
        CardOverlaysHost { overlays, faces }
        OtagExamplesHost { examples }
        {extra}
    }
}

/// The dock's cart, which opens the deck's stores; until the deck lands a ghost in the button's
/// box, holding its place so the dock's icons stay put.
#[component]
fn CartDockButton(loaded: bool, onclick: EventHandler) -> Element {
    rsx! {
        button {
            class: if loaded { "action-dock-btn" } else { "action-dock-btn ghost-box" },
            "aria-label": buy::CART_LABEL,
            disabled: !loaded,
            onclick: move |_| onclick.call(()),
            DockIcon { path: CART }
        }
    }
}
