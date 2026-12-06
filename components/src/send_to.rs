//! Send to: a card added to another of the user's decks from wherever it shows. The Send to
//! button sits in a card's details, the deck page's opened rows and the card page's dock; the
//! dock (or the button, outside a dock) turns into a small popup that leads with the boards as
//! chips and wraps the decks under them as chips, most recently changed first. A tap on a deck sends
//! the card and closes the popup. The client provides [`SendTo`] above its signed-in screens and
//! does the fetching and the write; where it isn't provided, as on zwipe.net, the button draws
//! nothing.
//!
//! The copy sent has a finish. A deck's page registers its copies' finishes with
//! [`use_send_to_copies`], so a card sent from it goes in the finish its copy has; elsewhere it
//! goes in the printing's default. Where the printing comes in more than one finish, the popup's
//! head shows them as chips under the boards ([`crate::FinishChips`]).

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::deck::Board;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_ui::send_to::{self, BOARDS, LOADING, NO_DECKS, TITLE, Target};

use crate::popout::{Align, Popout, use_popout};
use crate::{CardIconButton, Chip, CopyFinishes, FinishChips, Panel, use_overlay_back_action};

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
    /// The finish the copy goes in, as the popup's finish chips last set it; `None` for the
    /// printing's default.
    pub finish: Signal<Option<CardFinish>>,
    /// The copies' finishes of the deck page showing, which [`use_send_to_copies`] registers.
    pub copies: Signal<Option<CopyFinishes>>,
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
            mut finish,
            copies,
        } = self;
        // A card on the deck page showing goes in its copy's finish.
        let copy = (*copies.peek())
            .and_then(|CopyFinishes(map)| map.peek().get(&card.scryfall_data.id).copied());
        finish.set(copy);
        sending.set(Some(card));
        naming.set(picked);
        open.set(true);
    }

    /// The add that sends one copy of `card` to `board`, in the finish chosen where the printing
    /// is sold in it, else the printing's default.
    #[must_use]
    pub fn request(self, card: &Card, board: Board) -> HttpCreateDeckCard {
        let finish = CardFinish::or_default_for(*self.finish.peek(), &card.scryfall_data);
        HttpCreateDeckCard::new(
            &card.scryfall_data,
            1,
            Some(board.display_name().to_owned()),
        )
        .with_finish(Some(finish))
    }
}

/// Registers `finishes`, a deck page's copies, with the [`SendTo`] above it while the page is
/// mounted, so a card sent from the page goes in its copy's finish. Does nothing where the client
/// provides no [`SendTo`].
pub fn use_send_to_copies(finishes: CopyFinishes) {
    let send_to = try_use_context::<SendTo>();
    use_hook(move || {
        if let Some(SendTo { mut copies, .. }) = send_to {
            copies.set(Some(finishes));
        }
    });
    use_drop(move || {
        // A page mounted after this one keeps what it registered.
        if let Some(SendTo { mut copies, .. }) = send_to
            && *copies.peek() == Some(finishes)
        {
            copies.set(None);
        }
    });
}

/// The board the next send goes to: the one last picked, kept for the session.
static BOARD: GlobalSignal<Board> = Signal::global(|| Board::Deck);

/// The button's `data-action`. Every button that opens Send to carries it, which is how the
/// popup finds the button (and the dock around it) to open out of.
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

/// Starts a new deck with a card as its commander, through the client's create gate. A client provides it beside [`SendTo`] so every card's details carry Create deck next to Send to.
#[derive(Clone, Copy)]
#[expect(
    missing_debug_implementations,
    reason = "a context holding a callback, which has no Debug"
)]
pub struct CreateDeckFrom(pub Callback<Card>);

/// The label of the button that starts a deck with the card as commander.
pub const CREATE_DECK: &str = "Create deck";

/// Create deck for `card`, when [`CreateDeckFrom`] is provided and the card can lead a Commander deck; nothing otherwise.
#[component]
pub fn CreateDeckButton(card: Card) -> Element {
    let Some(create) = try_use_context::<CreateDeckFrom>() else {
        return rsx! {};
    };
    if !zwipe_ui::deck::can_lead(&card) {
        return rsx! {};
    }
    rsx! {
        CardIconButton {
            label: CREATE_DECK,
            path: crate::USER_PLUS,
            action: "create-deck",
            on_click: move |()| create.0.call(card.clone()),
        }
    }
}

/// How many decks the popup listed the last time it loaded them, kept for the session: its ghost
/// rows draw that many, so its size holds as the decks arrive.
static LISTED: GlobalSignal<Option<usize>> = Signal::global(|| None);

/// The popup, as the popout shell runs it: it opens out of the action dock when its button sits
/// in one, else the button itself, lined up on the source's right edge. The close button, the
/// click-away layer and a deck close it.
const POPUP: Popout = Popout {
    id: "send-to-popup",
    action: SEND_TO_ACTION,
    dock: ".action-dock",
    body: ".send-to-body",
    closers: ".send-to-close, .send-to-backdrop, .send-to-list .chip:not(.send-to-ghost)",
    align: Align::End,
};

/// Sizes the ghost chips to the deck list's height the last time it loaded, ahead of each
/// opening, so the popup opens at the size the decks take.
const GHOSTS_JS: &str = r"(() => { const ghosts = document.querySelector('#send-to-popup .send-to-ghosts'), S = window.__zwipeSendTo; if (ghosts && S && S.listHeight) ghosts.style.height = S.listHeight + 'px'; })();";

/// Notes the deck list's height once the decks have loaded, so the next opening's ghost chips
/// hold that height and the popup keeps its size as the decks arrive.
const RECORD_JS: &str = r"requestAnimationFrame(() => {
  const list = document.querySelector('#send-to-popup .send-to-list');
  if (!list || list.querySelector('.send-to-ghosts')) return;
  const s = getComputedStyle(list);
  const S = window.__zwipeSendTo || (window.__zwipeSendTo = {});
  S.listHeight = list.getBoundingClientRect().height - parseFloat(s.paddingTop) - parseFloat(s.paddingBottom);
});";

/// The Send to popup, open while `open`: a small [`Panel`] on the panel background that grows out
/// of what opened it (the dock, or the button) and runs back into it as it closes, with a
/// click-away layer under it. Its head is a panel head: the close button (as Escape does), the
/// [`TITLE`] and the board chips (Main by default, then the last one picked). Under the panel's
/// rule come `decks` (`None` while they load) less `current`, the deck the user is on, as chips
/// that wrap centered, in the order given. While the decks load it draws ghost chips that hold
/// the height the decks took last time, so its size doesn't jump as they arrive. Its decks scroll
/// once it reaches the room it has. A tap on a deck calls `on_send` with it and the board. It
/// stays mounted while closed so it can run back in.
#[component]
pub fn SendToPopup(
    open: Signal<bool>,
    decks: Option<Vec<Target>>,
    current: Option<Uuid>,
    on_send: EventHandler<(Target, Board)>,
    /// The card it sends and the finish chosen for its copy, for the finish chips; left out, the
    /// popup offers no finish.
    #[props(default)]
    card: Option<Card>,
    #[props(default)] finish: Option<Signal<Option<CardFinish>>>,
) -> Element {
    let shown_finish = card
        .as_ref()
        .zip(finish)
        .map(|(c, f)| CardFinish::or_default_for(f(), &c.scryfall_data));
    let choose = use_callback(move |picked: CardFinish| {
        if let Some(mut finish) = finish {
            finish.set(Some(picked));
        }
    });
    let mut board = BOARD.signal();
    let close = Callback::new(move |()| {
        let mut open = open;
        open.set(false);
    });
    let layer = use_overlay_back_action(open.into(), close);
    use_popout(POPUP, open.into(), GHOSTS_JS);
    let listed = decks
        .as_deref()
        .map(|decks| send_to::listed(decks, current));
    use_effect(use_reactive!(|listed| {
        if let Some(listed) = listed {
            document::eval(RECORD_JS);
            if *LISTED.peek() != Some(listed) {
                *LISTED.write() = Some(listed);
            }
        }
    }));
    let shown = decks
        .as_deref()
        .map(|decks| send_to::targets(decks, current, ""));
    let ghosts = send_to::ghost_rows(LISTED());
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    rsx! {
        div { class: if open() { "send-to nav-dropdown-open" } else { "send-to" }, style: z,
            if open() {
                div { class: "nav-dropdown-backdrop send-to-backdrop", onclick: move |_| close.call(()) }
            }
            div {
                id: POPUP.id,
                class: "popout send-to-popup",
                role: "dialog",
                "aria-label": TITLE,
                "aria-hidden": if open() { "false" } else { "true" },
                Panel {
                    class: "send-to-body",
                    title_bar: rsx! {
                        div { class: "send-to-head",
                            button {
                                r#type: "button",
                                class: "sheet-close send-to-close",
                                "aria-label": "Close",
                                onclick: move |_| close.call(()),
                                "\u{00d7}"
                            }
                            h2 { class: "panel-title", {TITLE} }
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
                            if let (Some(card), Some(finish)) = (card, shown_finish) {
                                FinishChips { card, finish, on_choose: choose }
                            }
                        }
                    },
                    div { class: "send-to-list",
                        match shown {
                            None => rsx! {
                                div { class: "send-to-ghosts", "aria-busy": "true", "aria-label": LOADING,
                                    for row in 0..ghosts {
                                        span { key: "{row}", class: "chip skeleton-bar skeleton-chip send-to-ghost" }
                                    }
                                }
                            },
                            Some(shown) if shown.is_empty() => rsx! {
                                span { class: "chip-unselected send-to-empty", {NO_DECKS} }
                            },
                            Some(shown) => rsx! {
                                {shown.into_iter().map(|target| {
                                    let id = target.id;
                                    let name = target.name.clone();
                                    rsx! {
                                        Chip {
                                            key: "{id}",
                                            selected: false,
                                            onclick: move |_| on_send.call((target.clone(), board())),
                                            "{name}"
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
}
