//! Send to: a card added to another of the user's decks from wherever it shows. The Send to
//! button sits in a card's details, the deck page's opened rows and the card page's dock; it
//! opens a small popup by the button, in the kit's nav dropdown look, that leads with the boards
//! as chips and lists the decks under them, most recently changed first. A tap on a deck sends
//! the card and closes the popup. The client provides [`SendTo`] above its signed-in screens and
//! does the fetching and the write; where it isn't provided, as on zwipe.net, the button draws
//! nothing.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::Board;
use zwipe_ui::send_to::{
    self, BOARDS, LOADING, NO_DECKS, NO_MATCH, SEARCH_PLACEHOLDER, TITLE, Target,
};

use crate::keys::focus_by_id;
use crate::{
    CardIconButton, Chip, PickerChoice, PickerSearch, use_overlay_back_action, use_picker_search,
    use_pointer,
};

/// The open Send to: whether the popup is open, and the card it sends. Provided by the client
/// above its signed-in screens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SendTo {
    /// Whether the popup is open.
    pub open: Signal<bool>,
    /// The card the popup sends.
    pub card: Signal<Option<Card>>,
    /// Whether the card is a printing picked over its default, which the sent toast names by
    /// its set.
    pub picked: Signal<bool>,
}

impl SendTo {
    /// Opens the popup to send `card`, as its Send to button does.
    pub fn open_for(self, card: Card) {
        self.open_with(card, /* picked */ false);
    }

    /// Opens the popup to send `card`, a printing picked over its default when `picked`.
    pub fn open_with(self, card: Card, picked: bool) {
        let Self {
            mut open,
            card: mut sending,
            picked: mut naming,
        } = self;
        sending.set(Some(card));
        naming.set(picked);
        open.set(true);
    }
}

/// The board the next send goes to: the one last picked, kept for the session.
static BOARD: GlobalSignal<Board> = Signal::global(|| Board::Deck);

/// The search field's id.
const SEARCH_ID: &str = "send-to-search";

/// The button's `data-action`. Every button that opens Send to carries it, which is how the
/// popup finds the button to sit by.
pub const SEND_TO_ACTION: &str = "send-to";

/// The Send to button for `card`, in a row of the card's actions: the kit's paper plane, named
/// [`TITLE`] for a screen reader and a tooltip. Draws nothing where the client has not provided
/// [`SendTo`].
#[component]
pub fn SendToButton(card: Card) -> Element {
    let Some(send_to) = try_use_context::<SendTo>() else {
        return rsx! {};
    };
    rsx! {
        CardIconButton {
            label: TITLE,
            path: orangui::icons::SEND,
            action: SEND_TO_ACTION,
            on_click: move |()| send_to.open_for(card.clone()),
        }
    }
}

/// How many decks the popup listed the last time it loaded them, kept for the session: its ghost
/// rows draw that many, so its size holds as the decks arrive.
static LISTED: GlobalSignal<Option<usize>> = Signal::global(|| None);

/// The popup's id, which [`PLACE_JS`] finds it by.
const POPUP_ID: &str = "send-to-popup";

/// Notes the Send to button last pressed, in the capture phase ahead of every handler, so the
/// popup can open by it. Installed once per page.
const ANCHOR_JS: &str = r#"if (!window.__zwipeSendToAnchor) { window.__zwipeSendToAnchor = { el: null, at: 0 }; const mark = (e) => { const button = e.target instanceof Element ? e.target.closest('[data-action="send-to"]') : null; if (button) window.__zwipeSendToAnchor = { el: button, at: performance.now() }; }; document.addEventListener('pointerdown', mark, true); document.addEventListener('click', mark, true); }"#;

/// Places the open popup by its button: the button just pressed, else (a key opened it) the
/// last Send to button on screen, else the middle of the window a fifth of the way down. It
/// lines up with the button's left edge when the button sits in the window's left half and its
/// right edge otherwise, and opens downward unless its list wouldn't fit below and there is more
/// room above, as by the phone's action dock. `--send-to-room` caps its height to the room it
/// has. It follows the button through scrolls and resizes until it closes.
const PLACE_JS: &str = r#"(() => {
  const pop = document.getElementById('send-to-popup');
  if (!pop) return;
  const onScreen = (el) => { if (!el || !el.isConnected) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth; };
  const pressed = window.__zwipeSendToAnchor;
  let anchor = pressed && pressed.el && performance.now() - pressed.at < 2000 && onScreen(pressed.el) ? pressed.el : null;
  if (!anchor) { const all = [...document.querySelectorAll('[data-action="send-to"]')].filter(onScreen); anchor = all[all.length - 1] || null; }
  const GAP = 6, EDGE = 8;
  const place = () => {
    if (!pop.closest('.nav-dropdown-open')) return false;
    const vw = document.documentElement.clientWidth, vh = innerHeight;
    const list = pop.querySelector('.send-to-list');
    const natural = pop.offsetHeight + (list ? list.scrollHeight - list.clientHeight : 0);
    const w = pop.offsetWidth;
    let left, top = null, bottom = null, room, up = false;
    if (anchor && onScreen(anchor)) {
      const r = anchor.getBoundingClientRect();
      left = r.left + r.width / 2 < vw / 2 ? r.left : r.right - w;
      const below = vh - r.bottom - GAP - EDGE, above = r.top - GAP - EDGE;
      up = natural > below && above > below;
      room = up ? above : below;
      if (up) bottom = vh - r.top + GAP; else top = r.bottom + GAP;
    } else {
      left = (vw - w) / 2; top = Math.round(vh / 5); room = vh - top - EDGE;
    }
    left = Math.max(EDGE, Math.min(left, vw - w - EDGE));
    pop.style.left = left + 'px';
    pop.style.top = top === null ? 'auto' : top + 'px';
    pop.style.bottom = bottom === null ? 'auto' : bottom + 'px';
    pop.style.setProperty('--send-to-room', Math.max(120, Math.floor(room)) + 'px');
    pop.classList.toggle('send-to-up', up);
    return true;
  };
  if (window.__zwipeSendToFollow) { removeEventListener('resize', window.__zwipeSendToFollow); removeEventListener('scroll', window.__zwipeSendToFollow, true); }
  const follow = () => { if (!place()) { removeEventListener('resize', follow); removeEventListener('scroll', follow, true); window.__zwipeSendToFollow = null; } };
  window.__zwipeSendToFollow = follow;
  place();
  addEventListener('resize', follow);
  addEventListener('scroll', follow, true);
})();"#;

/// The Send to popup, open while `open`: a small panel by the button that opened it, in the
/// kit's nav dropdown look, with its title as a label chip and each deck a chip, fading and scaling in from that side, with a click-away layer under
/// it. It leads with the board chips, Main by default and then the last one picked; past
/// [`send_to::FILTER_PAST`] decks a filter field follows; then `decks` (`None` while they load)
/// less `current`, the deck the user is on, in the order given. While the decks load it draws
/// ghost rows, as many as it listed last time, so its size doesn't jump as they arrive. Its list
/// scrolls once it reaches the room it has. A tap on a deck calls `on_send` with it and the
/// board; Enter in the filter sends to its first match, and Escape there closes the popup. It stays mounted while closed so it can
/// fade out.
#[component]
pub fn SendToPopup(
    open: Signal<bool>,
    decks: Option<Vec<Target>>,
    current: Option<Uuid>,
    on_send: EventHandler<(Target, Board)>,
) -> Element {
    let query = use_picker_search(open.into());
    let mut board = BOARD.signal();
    let pointer = use_pointer();
    let close = Callback::new(move |()| {
        let mut open = open;
        open.set(false);
    });
    let layer = use_overlay_back_action(open.into(), close);
    use_hook(|| {
        document::eval(ANCHOR_JS);
    });
    let listed = decks
        .as_deref()
        .map(|decks| send_to::listed(decks, current));
    use_effect(use_reactive!(|listed| {
        if let Some(listed) = listed
            && *LISTED.peek() != Some(listed)
        {
            *LISTED.write() = Some(listed);
        }
    }));
    let filter = send_to::shows_filter(listed.unwrap_or_else(|| LISTED().unwrap_or_default()));
    use_effect(use_reactive!(|filter| {
        if open() {
            document::eval(PLACE_JS);
            if filter && *pointer.peek() {
                focus_by_id(SEARCH_ID);
            }
        }
    }));
    let shown = decks
        .as_deref()
        .map(|decks| send_to::targets(decks, current, &query()));
    // The list, its highlight and Enter all read the filter through the same rules.
    let target_id = decks
        .as_deref()
        .and_then(|decks| send_to::target_on_enter(decks, current, &query()))
        .map(|target| target.id);
    // Enter sends to the first deck for the filter as typed, which can be ahead of the list.
    let all_decks = decks.unwrap_or_default();
    let send_target = move |typed: String| {
        if let Some(target) = send_to::target_on_enter(&all_decks, current, &typed) {
            on_send.call((target, board()));
        }
    };
    let empty_line = if query().trim().is_empty() {
        NO_DECKS
    } else {
        NO_MATCH
    };
    let ghosts = send_to::ghost_rows(LISTED());
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    rsx! {
        div { class: if open() { "send-to nav-dropdown-open" } else { "send-to" }, style: z,
            if open() {
                div { class: "nav-dropdown-backdrop send-to-backdrop", onclick: move |_| close.call(()) }
            }
            div {
                id: POPUP_ID,
                class: "nav-dropdown-content send-to-popup",
                role: "dialog",
                "aria-label": TITLE,
                "aria-hidden": if open() { "false" } else { "true" },
                div { class: "send-to-head",
                    span { class: "stat-chip stat-chip-p1 chip-row-label", {TITLE} }
                    div { class: "chip-row send-to-boards",
                        for choice in BOARDS {
                            Chip {
                                key: "{send_to::chip_label(choice)}",
                                selected: board() == choice,
                                onclick: move |_| board.set(choice),
                                {send_to::chip_label(choice)}
                            }
                        }
                    }
                }
                if filter {
                    div {
                        class: "send-to-filter",
                        // The page's own Escape only lets go of a field, so Escape here closes the
                        // popup in one press.
                        onkeydown: move |event: KeyboardEvent| {
                            if event.key() == Key::Escape {
                                close.call(());
                            }
                        },
                        PickerSearch {
                            id: SEARCH_ID,
                            placeholder: SEARCH_PLACEHOLDER,
                            query,
                            on_enter: send_target,
                        }
                    }
                }
                div { class: "send-to-list",
                    match shown {
                        None => rsx! {
                            div { class: "send-to-ghosts", "aria-busy": "true", "aria-label": LOADING,
                                for row in 0..ghosts {
                                    span { key: "{row}", class: "chip send-to-ghost",
                                        span { class: "skeleton-bar send-to-ghost-bar" }
                                    }
                                }
                            }
                        },
                        Some(shown) if shown.is_empty() => rsx! {
                            span { class: "chip-unselected send-to-empty", {empty_line} }
                        },
                        Some(shown) => rsx! {
                            {shown.into_iter().map(|target| {
                                let id = target.id;
                                let name = target.name.clone();
                                rsx! {
                                    PickerChoice { key: "{id}", target: target_id == Some(id),
                                        Chip {
                                            selected: false,
                                            onclick: move |_| on_send.call((target.clone(), board())),
                                            "{name}"
                                        }
                                    }
                                }
                            })}
                        },
                    }
                }
            }
        }
    }
}
