//! The deck's Cards below the deck page's side column breakpoint, as the app draws them: a
//! full-screen layer over the deck's Profile, where a deck opens, with the nav's back arrow
//! leaving the deck, the deck's head with its view switch and featured cards, the page's controls
//! (Quick add for the owner, View, Group by, Boards and Show), then the List's groups with their
//! price and cart or the stacks, in tap mode on a touch screen and under hover with a mouse, and
//! the site footer at its end, as a screen ends. The owner's deck and a shared deck draw the same
//! layer; only the owner's passes edit actions and the edit buttons in the dock.
//!
//! The layer sits on the overlay stack, and a sheet it opens (the filter, a card's drawer) sits
//! over it. Esc closes those sheets and leaves the layer open. The route holds it open: every
//! route of the deck but its Profile's (`?view=profile`, [`use_view_route`]).

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use components::{
    DeckEditActions, DeckRow, DeckRowHost, DeckSection, DeckStacks, DeckStacksGhost, GroupBuy,
    GroupFold, StackDetails, TailPlace, group_tail, use_overlay_back_action, use_pointer,
};
use dioxus::history::history;
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::Board;
use zwipe_ui::deck::type_symbol::TypeSymbol;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::deck_cards::keys::RowInfo;
use zwipe_ui::deck_cards::stacks::CardsView;
use zwipe_ui::screens::deck_cards::TITLE;

use crate::inbound::app::EscKeeps;
use crate::inbound::chrome::leave_guard::use_route_overlay;
use crate::inbound::chrome::trail::{previous_route, tidy};
use crate::inbound::router::Route;
use crate::inbound::shell::{WebFooter, use_overlay_nav};
use crate::outbound::timer;

/// The query a deck's route carries while its Profile shows.
const PROFILE_QUERY: &str = "view=profile";

/// How long [`replace_deck_views`] gives the browser to finish one step back.
const BACK_SETTLE: Duration = Duration::from_millis(80);

/// Most steps back [`replace_deck_views`] takes: an open dialog's entry, then the Profile's.
const BACK_STEPS: u32 = 3;

/// Shows `to`, a deck opened from this one such as its clone, in place of the deck's views, so
/// one Back from it lands on the screen before the deck was opened. On the Profile, which sits on
/// the Cards of the same deck, the Cards go too: the browser goes back until the Profile is gone
/// (an open dialog owns an entry at the Profile's URL, so that takes a step more; each step
/// finishes on the browser's own turn, so this waits for it), and `to` replaces the Cards. A move
/// that leaves the deck's routes entirely pushes `to` instead of replacing a screen that is not
/// the deck's. When the screen before the deck is `to` itself, the move goes back onto it instead
/// of putting a second copy beside it.
pub(crate) async fn replace_deck_views(navigator: Navigator, deck_id: Uuid, to: Route) {
    let mut replace = true;
    if history().current_route().contains(PROFILE_QUERY) {
        for _ in 0..BACK_STEPS {
            if !navigator.can_go_back() || !history().current_route().contains(PROFILE_QUERY) {
                break;
            }
            navigator.go_back();
            timer::sleep(BACK_SETTLE).await;
        }
        replace = history().current_route().contains(&deck_id.to_string());
    }
    if replace && previous_route().is_some_and(|before| before == tidy(to.to_string())) {
        // The screen before the deck is already `to` (a deck opened from Decks, then deleted):
        // stand on it, so one Back from there still goes to what was before.
        navigator.go_back();
    } else if replace {
        navigator.replace(to);
    } else {
        navigator.push(to);
    }
}

/// Moves a deck between its Cards and its Profile through its route, `route` giving the deck's
/// route with a view. The Profile pushes the route with `?view=profile`, one history entry, so
/// the browser's Back returns to the Cards. The Cards go back over that entry when the app has
/// one behind it, the Cards the Profile opened from, and otherwise (a link that opened on the
/// Profile) put the Cards in its place, so the move never leaves the deck. A pick of the view on
/// show does nothing.
pub(crate) fn use_view_route(
    route: impl Fn(Option<DeckView>) -> Route + 'static,
) -> Callback<DeckView> {
    let navigator = use_navigator();
    // A tab that opens straight on the Profile gets the Cards under it, so Back lands there.
    let cards_route = route(None);
    let profile_route = route(Some(DeckView::Profile));
    use_effect(move || {
        if history().current_route().contains(PROFILE_QUERY) && !navigator.can_go_back() {
            navigator.replace(cards_route.clone());
            navigator.push(profile_route.clone());
        }
    });
    use_callback(move |view: DeckView| {
        let on_profile = history().current_route().contains(PROFILE_QUERY);
        match view {
            DeckView::Profile if !on_profile => {
                navigator.push(route(Some(DeckView::Profile)));
            }
            DeckView::Cards if on_profile && navigator.can_go_back() => navigator.go_back(),
            DeckView::Cards if on_profile => {
                navigator.replace(route(None));
            }
            DeckView::Cards | DeckView::Profile => {}
        }
    })
}

/// The Cards layer; see the module's doc. `controls` are the page's own, `dock` the floating
/// icon bar's buttons, and `on_close` leaves the deck from the nav's back arrow over the layer,
/// as the page's own back arrow does.
#[component]
pub(crate) fn DeckCardsLayer(
    // The deck's sections, each with its rows, in the page's order.
    sections: Vec<(DeckSection, Vec<RowInfo>)>,
    // List or Stacks.
    view: Signal<CardsView>,
    // The rows' price currency.
    currency: PriceCurrency,
    // The folded groups, the open row, its face and every card's face.
    collapsed: Signal<HashSet<String>>,
    selected: Signal<Option<Uuid>>,
    face: Signal<usize>,
    faces: Signal<HashMap<Uuid, usize>>,
    // Whether the rows show their art.
    show_art: Signal<bool>,
    // Each listed card's board.
    boards: HashMap<Uuid, Board>,
    // The stacks' reveal and drawer.
    details: StackDetails,
    // The store dialog a group's cart opens.
    group_buy: GroupBuy,
    // Whether the stacks deal their cards in.
    dealing: bool,
    // Whether the deck is grouped by type, so a type's group has its icon.
    by_type: bool,
    // Whether the deck's cards have arrived; until then the layer shows the saved view's ghost.
    loaded: bool,
    // Whether the deck has no main board cards to show.
    empty: bool,
    // Clears the filter, offered in place of the empty line when the filter emptied the list.
    on_clear_filter: Option<EventHandler<()>>,
    // The rows' edits; `None` for a shared deck.
    actions: Option<DeckEditActions>,
    // The rows' buttons.
    host: DeckRowHost,
    // The page's head (the name, its facts, the view switch and the featured cards) and its
    // controls.
    head: Element,
    controls: Element,
    // The floating icon bar's buttons.
    dock: Element,
    // Opens the Cards' hint from the title's `?`.
    on_hint: Callback<()>,
    on_close: Callback<()>,
    // Whether the layer is sliding out, and the end of each of its animations.
    leaving: bool,
    on_animation_end: Callback<String>,
) -> Element {
    let open = use_signal(|| true);
    let layer = use_overlay_back_action(open.into(), on_close);
    // Esc closes the sheets over the layer, never the layer itself.
    let esc_keeps = try_use_context::<EscKeeps>();
    use_effect(move || {
        if let Some(EscKeeps(mut kept)) = esc_keeps {
            kept.set(layer());
        }
    });
    use_drop(move || {
        if let Some(EscKeeps(mut kept)) = esc_keeps {
            kept.set(None);
        }
    });
    // Its deck's route entry is its history entry, so the overlay stack adds none.
    use_route_overlay();
    // The nav over the layer names the Cards, opens their hint and its back arrow leaves the deck.
    use_overlay_nav(
        open,
        use_memo(|| TITLE.to_owned()),
        false,
        on_hint,
        on_close,
    );
    let pointer = use_pointer();
    let touch = !pointer();
    let stacks_on = view() == CardsView::Stacks;
    let mut folds = collapsed;
    rsx! {
        div {
            class: if leaving { "screen web-cards-layer web-scroll-screen deck-cards-layer leaving" } else { "screen web-cards-layer web-scroll-screen deck-cards-layer" },
            onanimationend: move |event: AnimationEvent| on_animation_end.call(event.animation_name()),
            role: "dialog",
            "aria-modal": "true",
            "aria-label": TITLE,
            style: layer().map(|z| format!("--overlay-z: {z};")),
            div {
                class: "screen-content web-deck-cards-view",
                "data-settle-scope": "",
                // Any tap while touch stacks show can reveal a card or close one.
                "data-settle": (stacks_on && touch).then_some(""),
                // A tap off every card closes the reveal; a card's own tap stops at the card.
                onclick: move |_| {
                    if touch {
                        details.dismiss();
                    }
                },
                div { class: "web-deck-cards-controls",
                    {head}
                    {controls}
                }
                div { class: "web-deck-cards-list deck-list-groups",
                    if !loaded && stacks_on {
                        DeckStacksGhost { key: "{touch}", touch, by_type }
                    } else if !loaded {
                        components::DeckBandsGhost { by_type }
                    } else if stacks_on {
                        DeckStacks {
                            // A change of input lays the stacks out again for it.
                            key: "{touch}",
                            sections,
                            currency,
                            collapsed,
                            details,
                            faces,
                            group_buy,
                            dealing,
                            by_type,
                            touch,
                        }
                    } else {
                        for (section, rows) in sections {
                            GroupFold {
                                key: "{section.key}",
                                // Its rows settle inside it, as the wide page's do.
                                fold_key: section.key.clone(),
                                title: section.title.clone(),
                                pips: section.pips.clone(),
                                type_icon: TypeSymbol::of_group(&section.key, by_type),
                                open: !collapsed.read().contains(&section.key),
                                on_toggle: {
                                    let key = section.key.clone();
                                    move |()| {
                                        let mut set = folds.write();
                                        if !set.remove(&key) {
                                            set.insert(key.clone());
                                        }
                                    }
                                },
                                accessory: group_tail(TailPlace::List, section.title, rows.clone(), currency, group_buy),
                                for row in rows {
                                    {
                                        let card_id = row.card.scryfall_data.id;
                                        let board = boards.get(&card_id).copied().unwrap_or(Board::Deck);
                                        rsx! {
                                            DeckRow {
                                                key: "{card_id}",
                                                group: section.key.clone(),
                                                row,
                                                board,
                                                currency,
                                                selected,
                                                face,
                                                faces,
                                                show_art: Some(show_art),
                                                actions,
                                                host,
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if empty {
                        components::DeckEmpty { line: zwipe_ui::screens::deck_cards::NO_CARDS, on_clear: on_clear_filter }
                    }
                }
            }
            // It scrolls as a screen does and ends as one, with the site's footer.
            WebFooter {}
            div { class: "action-dock action-dock-right", {dock} }
        }
    }
}

#[cfg(test)]
mod tests {
    /// The settle slides a row within its group, and cross-fades one outside any that moves far.
    #[test]
    fn a_list_group_names_itself_for_the_settle() {
        let (_, list) = include_str!("cards_layer.rs")
            .split_once("GroupFold {")
            .expect("List's groups");
        let (group, _) = list.split_once("for row in rows").expect("its rows");
        assert!(group.contains("fold_key: section.key.clone()"), "{group}");
    }
}
