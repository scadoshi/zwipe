//! A browse pile's swipe mode on the web, which a set's page and the card search results both open from a card in their grid.
//!
//! It draws as Add does: the stats column at the left from its width up, the card, its details docked on a wide window, the eye opening them in a drawer on a phone, with Next and Back one, Send to, Create deck for a card that can lead and the eye in the dock, and the swipe screens' keys. The page's title sits at the window's top left or, from the full header up, on the line over the card, never on it. The screen's model holds the pile; this draws it and hands every move back.

use components::icons::{DockIcon, SEND};
use components::keys::use_page_keys_through;
use components::swipe_stack::{
    self, Swipe, SwipeControl, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    CREATE_DECK, CardDetailsPanel, CardGhost, CardSkeleton, CardStatsFolds, CreateDeckFrom,
    DockEye, SEND_TO_ACTION, SheetFrame, SheetWide, Surface, SwipePile, USER_PLUS, use_details_eye,
    use_min_width, use_wide,
};
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::hint::Role;
use zwipe_ui::stack;
use zwipe_ui::stack::browse::{self, Pile};

use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_confirm::SwipeScreenChips;
use crate::inbound::chrome::media::{FULL_NAV_PX, STATS_COLUMN_PX};
use crate::inbound::chrome::shortcuts::{self, Shortcut, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::screens::deck::cards::{SwipeDetailsGhost, SwipeStats};

/// What a browse pile shows: the model's answers, read once a render.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseView {
    /// What the pile shows.
    pub pile: Pile,
    /// The cards the swipe stack draws, the one on screen first.
    pub window: Vec<Card>,
    /// Whether Back one has a card to step back to.
    pub can_back_one: bool,
    /// Whether Create deck shows for the card on screen.
    pub offers_create: bool,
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

/// The page's swipe mode over `view`, titled `title`. `entering` is the top card's entrance after a step back until the stack says it has come in, and `card_on_top` reads from the model, when a key lands, whether a card is on screen. A left swipe calls `on_next`, a down swipe `on_back_one`, Send to `on_send_to` and Retry `on_retry`.
#[component]
pub fn BrowseSwipe(
    title: String,
    view: BrowseView,
    entering: Signal<Option<stack::Direction>>,
    card_on_top: Callback<(), bool>,
    on_next: EventHandler<()>,
    on_back_one: EventHandler<()>,
    on_send_to: EventHandler<()>,
    on_retry: EventHandler<()>,
) -> Element {
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details, Surface::Window);
    let docked = use_wide();
    let mut printing_open = use_signal(|| false);
    let control = use_swipe_control();
    let column = use_min_width(STATS_COLUMN_PX);
    // From the full header up the title sits on the line over the card.
    let titled = use_min_width(FULL_NAV_PX);
    let create_from: Option<CreateDeckFrom> = try_use_context();

    let current = view.current();
    let next = view.window.get(1).cloned();
    let ended = view.pile == Pile::End;
    let has_card = current.is_some();
    let window = view.window.clone();

    // The swipe screen's keys, as on Add: the arrows and `hjkl` move through the cards, `i` lifts
    // the card, `v` flips it, `d` shows its details, `p` its printings, Shift+P sends it.
    let back_one = use_callback(move |()| on_back_one.call(()));
    let on_key = use_callback(move |key: String| {
        let on_top = card_on_top.call(());
        match shortcuts::swipe_screen_shortcut(&key) {
            Some(Shortcut::Image) => control.lift(),
            Some(Shortcut::Flip) => swipe_stack::flip_top_card(),
            Some(Shortcut::Details) if on_top => eye.press(),
            Some(Shortcut::Printings) if on_top => printing_open.set(true),
            Some(Shortcut::SendTo) if on_top => on_send_to.call(()),
            Some(
                Shortcut::Swipe(_)
                | Shortcut::Details
                | Shortcut::Printings
                | Shortcut::SendTo
                | Shortcut::Filter
                | Shortcut::FilterByName
                | Shortcut::Refresh
                | Shortcut::Synergy,
            )
            | None => {}
        }
    });

    rsx! {
        div { class: "screen-content card-swipe content-enter web-cards-swipe {eye.body_class()}",
            if !titled() {
                SwipeScreenChips { title: title.clone(), tone: Role::Primary, confirm: None }
            }
            div { class: "web-cards-swipe-main",
                div { class: "form-container web-set-swipe",
                    if titled() {
                        SwipeScreenChips { title, tone: Role::Primary, confirm: None }
                    }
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
                            }
                        },
                    }
                }
            }
            // Past the last card the stats and details hold their ghosts, so the page keeps its
            // layout around the pile's end.
            SwipeStats { card: current.clone(), next, loading: ended }
            if let Some(card) = current.clone().filter(|_| docked()) {
                div { class: "web-swipe-details",
                    components::Remount { id: "{card.scryfall_data.id}",
                        CardDetailsPanel {
                            card: card.clone(),
                            send_to: false,
                            on_printings: move |()| printing_open.set(true),
                            on_image: move |()| control.lift(),
                            // Docked but too narrow for the stats column, the stats end the
                            // details, as on Add.
                            body_end: rsx! {
                                if !column() {
                                    div { class: "card-details-stats",
                                        CardStatsFolds { card }
                                    }
                                }
                            },
                        }
                    }
                }
            } else if ended && docked() {
                div { class: "web-swipe-details", SwipeDetailsGhost { leads: false } }
            }
        }
        BrowseSwipeKeys { control, card_on_top, on_undo: back_one, on_key }
        SwipeDock {
            control,
            buttons: vec![(Swipe::Left, browse::NEXT), (Swipe::Down, browse::BACK_ONE)],
            card_on_top: has_card,
            can_undo: view.can_back_one,
            on_undo: move |()| on_back_one.call(()),
            tail: rsx! {
                button {
                    class: "action-dock-btn",
                    "aria-label": zwipe_ui::send_to::TITLE,
                    title: zwipe_ui::send_to::TITLE,
                    "data-action": SEND_TO_ACTION,
                    disabled: !has_card,
                    onclick: move |_| on_send_to.call(()),
                    DockIcon { path: SEND }
                }
                if let (Some(create), Some(card)) = (create_from.filter(|_| view.offers_create), current.clone()) {
                    button {
                        class: "action-dock-btn",
                        "aria-label": CREATE_DECK,
                        title: CREATE_DECK,
                        onclick: move |_| create.0.call(card.clone()),
                        DockIcon { path: USER_PLUS }
                    }
                }
                DockEye { eye, disabled: !has_card }
            },
        }
        if let Some(card) = current {
            if !docked() {
                SheetFrame { wide: SheetWide::Modal,
                    CardDetailsSheet {
                        open: show_details,
                        card: card.clone(),
                        on_image: move |_| control.lift(),
                        on_printings: move |()| printing_open.set(true),
                    }
                }
            }
            PrintingSheet { card, open: printing_open }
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
