//! A set's swipe mode on zwipe.net, as the web app's set page draws it signed out: the card in the
//! middle, its details and stats docked at the right on a wide window, the eye opening them in a
//! drawer on a phone, with Next and Back one and the eye in the dock, and the swipe screens' keys.
//! There is no Send to, since zwipe.net has no decks. The page's model holds the pile; this draws
//! it and hands every move back.

use std::collections::HashMap;

use components::keys::{
    Shortcut, ShortcutsList, swipe_screen_shortcut, use_offer_shortcuts, use_page_keys_through,
};
use components::swipe_stack::{
    Swipe, SwipeControl, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    CardDetailsPanel, CardDetailsSheet, CardGhost, CardSkeleton, CardStatsFolds, DockButtonGhost,
    DockEye, LastRow, MeldSource, PanelSide, PrintingSheet, Remount, SwipePanel, SwipePile,
    focus_card_search, share_face, turn_face, use_details_eye, use_shared_face, use_wide,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::stack::browse::{self, Pile};
use zwipe_ui::{shortcuts, stack};

use crate::components::card_grid::without_send_to;
use crate::components::card_sources::use_printings_source;

/// The class of the card's details drawer, which [`THROUGH_DRAWER_KEYS`] pass through.
const DETAILS_DRAWER_CLASS: &str = "card-details-drawer";

/// The keys swipe mode hears through its open details drawer: the card keys the demo has (`p`,
/// `i`, `v`, `d`; no Send to), as with the drawer shut.
const THROUGH_DRAWER_KEYS: [&str; 7] = ["p", "i", "I", "v", "V", "d", "D"];

/// What a browse pile shows: the model's answers, read once a render.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BrowseView {
    /// What the pile shows.
    pub(crate) pile: Pile,
    /// The cards the swipe stack draws, the one on screen first.
    pub(crate) window: Vec<Card>,
    /// Whether Back one has a card to step back to.
    pub(crate) can_back_one: bool,
    /// The line when the pile has no card at all.
    pub(crate) message: &'static str,
    /// The line when the next page failed, beside Retry.
    pub(crate) failed: &'static str,
}

impl BrowseView {
    /// The card on screen.
    fn current(&self) -> Option<Card> {
        self.window
            .first()
            .cloned()
            .filter(|_| self.pile == Pile::Showing)
    }
}

/// The keys the shortcuts sheet lists in swipe mode: the web app's, less Send to, and less `d`
/// where the details stand beside the card (`wide`).
fn browse_shortcuts(wide: bool) -> ShortcutsList {
    let mut groups = without_send_to(shortcuts::browse_swipe_groups());
    if wide {
        for group in &mut groups {
            group.rows.retain(|row| row.0 != ["d"]);
        }
    }
    ShortcutsList {
        groups,
        note: None,
        claims_steps: true,
    }
}

/// The page's swipe mode over `view`. `entering` is the top card's entrance after a step back until
/// the stack says it has come in, and `card_on_top` reads from the model, when a key lands, whether
/// a card is on screen. A left swipe calls `on_next`, a down swipe `on_back_one` and Retry
/// `on_retry`.
#[component]
pub(crate) fn BrowseSwipe(
    view: BrowseView,
    entering: Signal<Option<stack::Direction>>,
    card_on_top: Callback<(), bool>,
    on_next: EventHandler<()>,
    on_back_one: EventHandler<()>,
    on_retry: EventHandler<()>,
) -> Element {
    use_printings_source();
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);
    let docked = use_wide();
    // The face each card shows, the front where it has none: its stack image, its docked details
    // and its drawer show it, and Flip and `v` turn it.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let melds = try_use_context::<MeldSource>();
    let mut printing_open = use_signal(|| false);
    let control = use_swipe_control();

    let current = view.current();
    let next = view.window.get(1).cloned();
    let has_card = current.is_some();
    let window = view.window.clone();
    // While the first card is on its way, with none to step back to, the dock is a ghost too.
    let ghost = view.pile == Pile::Loading && !view.can_back_one;

    // The swipe screen's keys, as on the web: the arrows and `hjkl` move through the cards, `i`
    // lifts the card, `v` flips it, `d` shows its details, `p` its printings, and `/` goes to the
    // card search.
    let back_one = use_callback(move |()| on_back_one.call(()));
    let on_screen = current.clone();
    let on_key = use_callback(move |key: String| {
        let on_top = card_on_top.call(());
        match swipe_screen_shortcut(&key) {
            Some(Shortcut::Image) => control.lift(),
            Some(Shortcut::Flip) if on_top => {
                if let Some(card) = &on_screen {
                    turn_face(faces, card, melds);
                }
            }
            Some(Shortcut::Details) if on_top => eye.press(),
            Some(Shortcut::Printings) if on_top => printing_open.set(true),
            Some(Shortcut::FilterByName) => focus_card_search(),
            Some(
                Shortcut::Swipe(_)
                | Shortcut::Flip
                | Shortcut::Details
                | Shortcut::Printings
                | Shortcut::SendTo
                | Shortcut::Filter
                | Shortcut::Refresh
                | Shortcut::Synergy,
            )
            | None => {}
        }
    });

    // The focus moves into the pile as it opens, so a keyboard user's next Tab starts here and
    // not at the page's top.
    use_hook(|| {
        document::eval(FOCUS_PILE_JS);
    });

    rsx! {
        div { class: "zite-swipe",
            div { class: "zite-swipe-main", tabindex: "-1",
                div { class: "form-container web-set-swipe",
                    // The web app's top row, kept empty, so the card starts where Add's does.
                    LastRow { said: None }
                    SwipePile {
                        pile: view.pile,
                        message: view.message,
                        failed: view.failed,
                        on_back_one: move |()| on_back_one.call(()),
                        on_retry: move |()| on_retry.call(()),
                        loading: rsx! { CardSkeleton {} },
                        end: rsx! { CardGhost { note: browse::END.to_owned() } },
                        stack: rsx! {
                            SwipeStack {
                                cards: window,
                                allowed: vec![Swipe::Left, Swipe::Down],
                                control,
                                entering: entering(),
                                on_entered: move |()| {
                                    let mut entering = entering;
                                    entering.set(None);
                                },
                                on_swipe: move |(swipe, _card): (Swipe, _)| match swipe {
                                    Swipe::Left => on_next.call(()),
                                    Swipe::Down => on_back_one.call(()),
                                    Swipe::Right | Swipe::Up => {}
                                },
                                faces,
                            }
                        },
                    }
                }
            }
            if let Some(card) = current.clone().filter(|_| docked()) {
                SwipePanel { side: PanelSide::Right,
                    Remount { id: "{card.scryfall_data.id}",
                        DockedDetails {
                            card,
                            next,
                            faces,
                            on_printings: move |()| printing_open.set(true),
                            on_image: move |()| control.lift(),
                        }
                    }
                }
            }
            div { class: "swipe-bottom-row",
                SwipeDock {
                    control,
                    buttons: vec![(Swipe::Left, browse::NEXT), (Swipe::Down, browse::BACK_ONE)],
                    card_on_top: has_card,
                    can_undo: view.can_back_one,
                    ghost,
                    on_undo: move |()| on_back_one.call(()),
                    tail: rsx! {
                        if ghost {
                            DockButtonGhost {}
                        }
                        DockEye { eye, disabled: !has_card, ghost }
                    },
                }
            }
        }
        BrowseSwipeKeys { control, card_on_top, on_undo: back_one, on_key }
        div { class: "zite-layer",
            if let Some(card) = current {
                if !docked() {
                    CardDetailsSheet {
                        open: show_details,
                        card: card.clone(),
                        on_image: move |_| control.lift(),
                        on_printings: move |()| printing_open.set(true),
                        face: faces.read().get(&card.scryfall_data.id).copied().unwrap_or(0),
                        on_face_change: share_face(Some(faces), card.scryfall_data.id),
                    }
                }
                PrintingSheet { card, open: printing_open }
            }
        }
    }
}

/// The card's details docked beside it, on the face `faces` holds for it, which their Flip turns,
/// with the card's stats at their end, as on the web. `next`, the card under it, has its stats
/// fetched too.
#[component]
fn DockedDetails(
    card: Card,
    next: Option<Card>,
    faces: Signal<HashMap<Uuid, usize>>,
    on_printings: EventHandler<()>,
    on_image: EventHandler<()>,
) -> Element {
    let id = card.scryfall_data.id;
    let face = use_shared_face(Some(faces), id);
    rsx! {
        CardDetailsPanel {
            card: card.clone(),
            send_to: false,
            on_printings,
            on_image,
            face,
            on_face_change: share_face(Some(faces), id),
            body_end: rsx! {
                div { class: "card-details-stats",
                    CardStatsFolds { card, next }
                }
            },
        }
    }
}

/// Swipe mode's keys, mounted only while it shows, and its shortcuts sheet. The arrows and `hjkl`
/// play their swipe on `control` as a drag that way does: left and `h` go Next, down, `j` and `u`
/// go Back one (calling `on_undo` past the last card, as the dock's Back one does). The letters go
/// to `on_key`, `v` still reaching it from the open details drawer.
#[component]
fn BrowseSwipeKeys(
    control: SwipeControl,
    card_on_top: Callback<(), bool>,
    on_undo: Callback<()>,
    on_key: Callback<String>,
) -> Element {
    let wide = use_wide();
    use_offer_shortcuts(browse_shortcuts(wide()));
    use_swipe_keys_or_undo(
        control,
        vec![Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down],
        card_on_top,
        on_undo,
    );
    use_page_keys_through(DETAILS_DRAWER_CLASS, &THROUGH_DRAWER_KEYS, on_key);
    rsx! {}
}

/// Focuses the swipe screen's main column once it draws, unless a control already has the focus.
const FOCUS_PILE_JS: &str = "requestAnimationFrame(() => { const main = document.querySelector('.zite-swipe-main'); const at = document.activeElement; if (main && (!at || at === document.body)) main.focus({ preventScroll: true }); });";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swipe_mode_lists_no_send_to() {
        let rows = shortcuts::rows_of(&browse_shortcuts(false).groups);
        assert!(!rows.contains(&shortcuts::SEND_TO_ROW), "{rows:?}");
        assert!(rows.iter().any(|row| row.0 == ["d"]), "{rows:?}");
        let wide = shortcuts::rows_of(&browse_shortcuts(true).groups);
        assert!(!wide.iter().any(|row| row.0 == ["d"]), "{wide:?}");
    }
}
