//! A browse pile's swipe mode on the web, which a set's page and the card search results both open from a card in their grid.
//!
//! It draws as Add does: the card, its details and stats docked at the right on a wide window, the eye opening them in a drawer on a phone, with Next and Back one in the swipes' dock, Send to and the eye in the action dock beside it, and the swipe screens' keys. The screen's model holds the pile; this draws it and hands every move back.

use std::collections::HashMap;

use components::icons::{DockIcon, SEND};
use components::keys::use_page_keys_through;
use components::swipe_stack::{
    Swipe, SwipeControl, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    CardGhost, CardSkeleton, DockButtonGhost, DockEye, LastRow, MeldSource, PanelSide,
    PrintingsFace, SEND_TO_ACTION, SendTo, SwipePanel, SwipePile, focus_card_search,
    open_on_shown_face, share_face, turn_face, use_details_eye, use_wide,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::stack;
use zwipe_ui::stack::browse::{self, Pile};

use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_screen::{SwipeBottomRow, SwipeScreenBody};
use crate::inbound::chrome::shortcuts::{self, Shortcut, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::screens::deck::cards::{SwipeDetailsGhost, SwipeDetailsPanel};

/// What a browse pile shows: the model's answers, read once a render.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseView {
    /// What the pile shows.
    pub pile: Pile,
    /// The cards the swipe stack draws, the one on screen first.
    pub window: Vec<Card>,
    /// Whether Back one has a card to step back to.
    pub can_back_one: bool,
    /// The line when the pile has no card at all.
    pub message: &'static str,
    /// The line when the next page failed, beside Retry.
    pub failed: &'static str,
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

/// The page's swipe mode over `view`. `entering` is the top card's entrance after a step back until the stack says it has come in, and `card_on_top` reads from the model, when a key lands, whether a card is on screen. A left swipe calls `on_next`, a down swipe `on_back_one`, Send to `on_send_to` and Retry `on_retry`.
#[component]
pub fn BrowseSwipe(
    view: BrowseView,
    entering: Signal<Option<stack::Direction>>,
    card_on_top: Callback<(), bool>,
    on_next: EventHandler<()>,
    on_back_one: EventHandler<()>,
    on_send_to: EventHandler<()>,
    on_retry: EventHandler<()>,
) -> Element {
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);
    let docked = use_wide();
    // The face each card shows, the front where it has none: its stack image, its docked details
    // and its drawer show it, and Flip and `v` turn it.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let handed = try_use_context::<PrintingsFace>();
    let melds = try_use_context::<MeldSource>();
    let mut printing_open = use_signal(|| false);
    let control = use_swipe_control();
    // Signed out there are no decks to send to, so the dock leaves Send to out.
    let send_offered = try_use_context::<SendTo>().is_some_and(SendTo::offered);

    let current = view.current();
    let next = view.window.get(1).cloned();
    let ended = view.pile == Pile::End;
    let has_card = current.is_some();
    let window = view.window.clone();
    // While the first card is on its way, with none to step back to, the dock is a ghost too.
    let ghost = view.pile == Pile::Loading && !view.can_back_one;

    // The swipe screen's keys, as on Add: the arrows and `hjkl` move through the cards, `i` lifts
    // the card, `v` flips it, `d` shows its details, `p` its printings, Shift+P sends it, and `/`
    // goes to the card search.
    let back_one = use_callback(move |()| on_back_one.call(()));
    let on_screen = current.clone();
    let on_key = use_callback(move |key: String| {
        let on_top = card_on_top.call(());
        match shortcuts::swipe_screen_shortcut(&key) {
            Some(Shortcut::Image) => control.lift(),
            Some(Shortcut::Flip) if on_top => {
                if let Some(card) = &on_screen {
                    turn_face(faces, card, melds);
                }
            }
            Some(Shortcut::Details) if on_top => eye.press(),
            Some(Shortcut::Printings) if on_top => {
                if let Some(card) = &on_screen {
                    open_on_shown_face(handed, faces, card.scryfall_data.id, printing_open);
                }
            }
            Some(Shortcut::SendTo) if on_top => on_send_to.call(()),
            // No filter here, so `/` is the card search, as on the card page.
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
        SwipeScreenBody {
            focusable: true,
            // A browse pile has no sources and says nothing after a swipe; its top row keeps
            // the line anyway, so the card stands where every swipe screen's does.
            top: rsx! {
                LastRow { said: None }
            },
            card: rsx! {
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
            },
            // Past the last card the details keep their place unseen, so the page keeps its
            // layout around the pile's end without a skeleton that reads as still loading.
            if let Some(card) = current.clone().filter(|_| docked()) {
                SwipePanel { side: PanelSide::Right,
                    components::Remount { id: "{card.scryfall_data.id}",
                        SwipeDetailsPanel {
                            card,
                            next,
                            send_to: false,
                            on_printings: move |()| printing_open.set(true),
                            on_image: move |()| control.lift(),
                            faces: Some(faces),
                            describe_tag: None,
                        }
                    }
                }
            } else if ended && docked() {
                SwipePanel { side: PanelSide::Right, hidden: true,
                    SwipeDetailsGhost { leads: false }
                }
            }
        }
        BrowseSwipeKeys { control, card_on_top, on_undo: back_one, on_key }
        SwipeBottomRow {
            SwipeDock {
                control,
                buttons: vec![(Swipe::Left, browse::NEXT), (Swipe::Down, browse::BACK_ONE)],
                card_on_top: has_card,
                can_undo: view.can_back_one,
                ghost,
                on_undo: move |()| on_back_one.call(()),
                // Send to and the eye in their own dock, as Add's actions sit beside the arrows
                // on a wide window and under them on a phone.
                div { class: "action-dock",
                    if ghost {
                        DockButtonGhost {}
                    } else if send_offered {
                        button {
                            class: "action-dock-btn",
                            "aria-label": zwipe_ui::send_to::TITLE,
                            title: zwipe_ui::send_to::TITLE,
                            "data-action": SEND_TO_ACTION,
                            disabled: !has_card,
                            onclick: move |_| on_send_to.call(()),
                            DockIcon { path: SEND }
                        }
                    }
                    DockEye { eye, disabled: !has_card, ghost }
                }
            }
        }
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
            PrintingSheet { card, open: printing_open, mode: PrintingsMode::View }
        }
    }
}

/// A browse pile's keys, mounted only while it shows, and its shortcuts sheet. The arrows and
/// `hjkl` play their swipe on `control` as a drag that way does: left and `h` go Next, down, `j`
/// and `u` go Back one (calling `on_undo` past the last card, as the dock's Back one does), and up
/// and right, which no drag or dock button plays here, do nothing. The letters go to `on_key`,
/// `v` still reaching it from the open details drawer.
#[component]
fn BrowseSwipeKeys(
    control: SwipeControl,
    card_on_top: Callback<(), bool>,
    on_undo: Callback<()>,
    on_key: Callback<String>,
) -> Element {
    use_offer_shortcuts(ShortcutsScreen::BrowseSwipe);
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
const FOCUS_PILE_JS: &str = "requestAnimationFrame(() => { const main = document.querySelector('.web-cards-swipe-main'); const at = document.activeElement; if (main && (!at || at === document.body)) main.focus({ preventScroll: true }); });";
