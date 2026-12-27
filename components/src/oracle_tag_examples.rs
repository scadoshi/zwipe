//! Oracle tag examples: real cards that carry one tag, most played first, browsed one at a time.
//! Not a route; it opens over the screen that asked.
//!
//! The app swipes left for the next card and down to go back one. Here the card still drags, and
//! ← and ↓ (or `Next` and `Back one`) do the same. On a wide window it is a large modal with the
//! card's details beside it; below the breakpoint it is the app's full-screen overlay.
//!
//! Components never call the API. The host provides an [`ExamplesSource`], which fetches a page
//! of a tag's examples and replies with it, and a [`PrintingsSource`](crate::PrintingsSource)
//! for the Printings sheet.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::{Card, oracle_tag};
use zwipe_core::domain::user::models::hints::OneTimeHint;
use zwipe_ui::hint::one_time;
use zwipe_ui::screens::oracle_tag_examples as model;
use zwipe_ui::shortcuts::{self, CardReadKey};
use zwipe_ui::stack::{CardStack, Direction, StackAction};
use zwipe_ui::timing::{EXAMPLES_MAX_CARDS, LOAD_MORE_AT, PAGE_SIZE};

use crate::card_skeleton::CardSkeleton;
use crate::details_eye::{DockEye, use_details_eye};
use crate::hint::{ContentHintDialog, guide_for_one_time};
use crate::keys::{self, ShortcutsList, use_keyed_modal_keys_through, use_offer_shortcuts};
use crate::media::use_wide;
use crate::swipe_stack::{Swipe, SwipeDock, SwipeStack, use_browse_keys, use_swipe_control};
use crate::{
    CardDetailsPanelSkeleton, CardDetailsSheet, CardStatsFolds, DockedDetails, LoadFailed,
    MeldSource, PrintingSheet, PrintingsFace, open_on_shown_face, share_face, turn_face, use_kept,
    use_overlay_back,
};

/// One page of a tag's examples the screen asks its host for: the tag's slug, how many examples
/// come before the page, and where the host replies with the page's cards, or `None` when the
/// fetch failed.
#[derive(Clone, PartialEq)]
#[expect(
    missing_debug_implementations,
    reason = "a callback, which has no Debug"
)]
pub struct ExamplesPage {
    /// The tag.
    pub slug: String,
    /// How many examples come before this page.
    pub offset: u32,
    /// Takes the page's cards, most played first and no tokens, at most
    /// [`PAGE_SIZE`](zwipe_ui::timing::PAGE_SIZE) of them; `None` when the fetch failed.
    pub reply: Callback<Option<Vec<Card>>>,
}

/// The class of the card's details drawer, the one sheet the card keys pass through.
const DETAILS_DRAWER_CLASS: &str = "card-details-drawer";

/// The host's examples: fetches the page it is handed and replies with it.
#[derive(Clone, Copy, PartialEq)]
#[expect(
    missing_debug_implementations,
    reason = "a callback, which has no Debug"
)]
pub struct ExamplesSource {
    /// Fetches one page.
    pub fetch: Callback<ExamplesPage>,
}

/// A step forward through the examples. It leaves to the left, so a step back brings the card in
/// from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Next;

impl StackAction for Next {
    fn exited(&self) -> Direction {
        Direction::Left
    }
}

/// The examples for `slug`, over the screen while `open`, from the [`ExamplesSource`] in context.
/// Mount it fresh per tag. `hint_open` opens its hint, which the header's `?` opens again;
/// `describe_tag` names the tags in the card's details; `on_first` runs when Back one is pressed
/// on the first card.
#[component]
pub fn OracleTagExamples(
    mut open: Signal<bool>,
    slug: String,
    hint_open: Signal<bool>,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_first: Option<Callback<()>>,
) -> Element {
    let layer = use_overlay_back(open);
    // The panel takes focus as it opens and gives it back to its opener as it closes.
    keys::use_sheet_focus(open.into(), ".examples-overlay");
    // Its dim is a sheet's, which the kit holds a double tap on already.
    orangui::use_press_hold(".examples-overlay > .sheet-header > .sheet-close");
    let source = try_use_context::<ExamplesSource>();
    let mut hint_again = hint_open;
    let tag = use_signal(|| slug.clone());
    let title = format!("{} examples", oracle_tag::display_name(&slug));

    // The pile outlives a page opened over it (a set chip), so Back finds the same card.
    let slot = |name: &str| format!("otag-examples {slug} {name}");
    let mut stack: Signal<CardStack<Next>> = use_kept(&slot("stack"), CardStack::default);
    let mut offset = use_kept(&slot("offset"), || 0_u32);
    let mut loading_more = use_signal(|| false);
    let mut loading = use_signal(|| stack.peek().is_empty());
    let mut exhausted = use_kept(&slot("exhausted"), || false);
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);
    // The face each card shows, the front where it has none: its stack image, its docked details
    // and its drawer show it, and Flip and `v` turn it.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let handed = try_use_context::<PrintingsFace>();
    let melds = try_use_context::<MeldSource>();
    let mut printing_open = use_signal(|| false);
    let control = use_swipe_control();

    let reply = use_callback(move |(at, fetched): (u32, Option<Vec<Card>>)| {
        if let Some(cards) = fetched {
            if cards.is_empty() {
                exhausted.set(true);
            } else {
                match at.checked_add(PAGE_SIZE) {
                    Some(next) => offset.set(next),
                    None => exhausted.set(true),
                }
                stack.write().append(cards);
            }
        }
        loading_more.set(false);
        loading.set(false);
    });

    let mut load_more = move || {
        if *loading_more.peek() || *exhausted.peek() {
            return;
        }
        if stack.peek().len() >= EXAMPLES_MAX_CARDS {
            exhausted.set(true);
            loading.set(false);
            return;
        }
        let Some(source) = source else {
            loading.set(false);
            return;
        };
        loading_more.set(true);
        let at = *offset.peek();
        source.fetch.call(ExamplesPage {
            slug: tag.peek().clone(),
            offset: at,
            reply: Callback::new(move |fetched: Option<Vec<Card>>| reply.call((at, fetched))),
        });
    };

    use_hook(move || {
        if stack.peek().is_empty() {
            load_more();
        }
    });

    let go_back = use_callback(move |()| {
        let mut s = stack.write();
        let Some(action) = s.pop_action() else {
            drop(s);
            if let Some(on_first) = on_first {
                on_first.call(());
            }
            return;
        };
        if !s.step_back(&action) {
            s.record(action);
        }
    });
    // Shift+H lists the modal's keys while it is open.
    use_offer_shortcuts(ShortcutsList {
        groups: shortcuts::examples_groups(),
        claims_steps: true,
        note: None,
    });
    // The card keys every card answers ([`shortcuts::card_read_key`]), for the top card: `p` its
    // Printings, Shift+P Send to, `i` the lift, `v` the other face or its meld and `d` its
    // details, as on every swipe screen, the open details drawer included.
    let send_to = try_use_context::<crate::SendTo>();
    use_keyed_modal_keys_through(
        DETAILS_DRAWER_CLASS,
        &shortcuts::CARD_READ_KEYS,
        Callback::new(move |key: String| {
            let Some(pressed) = shortcuts::card_read_key(&key) else {
                return;
            };
            let Some(card) = stack.peek().current().cloned() else {
                return;
            };
            match pressed {
                CardReadKey::Printings => {
                    open_on_shown_face(handed, faces, card.scryfall_data.id, printing_open);
                }
                CardReadKey::SendTo => {
                    if let Some(send_to) = send_to {
                        send_to.open_for(card);
                    }
                }
                CardReadKey::Image => control.lift(),
                CardReadKey::Flip => turn_face(faces, &card, melds),
                CardReadKey::Details => eye.press(),
            }
        }),
    );
    use_browse_keys(
        control,
        Callback::new(move |()| stack.peek().current().is_some()),
        go_back,
    );

    let on_swipe = move |(swipe, _card): (Swipe, Card)| match swipe {
        Swipe::Left => {
            let near_end = {
                let mut s = stack.write();
                s.record(Next);
                let total = s.len();
                s.advance()
                    && s.index()
                        .checked_add(1)
                        .is_some_and(|seen| seen >= total.saturating_sub(LOAD_MORE_AT))
            };
            if near_end {
                load_more();
            }
        }
        Swipe::Down => go_back.call(()),
        Swipe::Right | Swipe::Up => {}
    };

    let (current, next, window, entering, past_end, empty, has_history) = {
        let s = stack.read();
        (
            s.current().cloned(),
            s.next().cloned(),
            s.window().to_vec(),
            s.entering(),
            !s.is_empty() && s.index() >= s.len(),
            s.is_empty(),
            s.has_history(),
        )
    };

    let has_card = current.is_some();
    // On wide the card's stats end the details beside it; narrower, the drawer holds them.
    let docked = use_wide();

    rsx! {
        // On a wide window the modal sits over the page as a sheet does: the page dims and
        // blurs behind it, and a click outside closes it.
        div {
            class: "sheet-backdrop show examples-backdrop",
            style: layer().map(|z| format!("--overlay-z: {z};")),
            onclick: move |_| open.set(false),
        }
        div {
            class: "screen examples-overlay web-examples web-large-modal",
            style: layer().map(|z| format!("--overlay-z: {z};")),
            tabindex: "-1",
            // Tab goes round the panel's own controls, never the screen under it.
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Tab {
                    event.prevent_default();
                    document::eval(&keys::tab_round_js(".examples-overlay", event.modifiers().shift()));
                }
            },
            // The container header: the tag's name and its ? on the left, the close x alone on
            // the right.
            div { class: "sheet-header", style: "position: relative;",
                span { class: "sheet-title", "{title}" }
                // The kit's Button takes no label, and a lone "?" needs one.
                button {
                    class: "btn-action page-header-corner",
                    r#type: "button",
                    "aria-label": "What is this?",
                    onclick: move |_| hint_again.set(true),
                    "?"
                }
                // Last in the markup as on the line, so Tab reaches the ? first.
                button {
                    class: "sheet-close",
                    "aria-label": "Close",
                    onclick: move |_| open.set(false),
                    "\u{00d7}"
                }
            }
            div { class: "screen-content card-swipe content-enter web-examples-body",
                div { class: "form-container web-examples-card",
                    if current.is_some() {
                        SwipeStack {
                            cards: window,
                            allowed: vec![Swipe::Left, Swipe::Down],
                            control,
                            entering,
                            on_entered: move |()| stack.write().cancel_entering(),
                            on_swipe,
                            faces,
                        }
                    } else if past_end {
                        if loading_more() {
                            CardSkeleton {}
                        } else {
                            div { class: "flex-col flex-center", style: "flex: 1; min-height: 0; width: 100%;",
                                // Each step near the end asks for more, so a pile that has not
                                // ended with no page out had its page fail.
                                if exhausted() {
                                    div { class: "dict-empty",
                                        span { class: "chip-note", {model::END} }
                                    }
                                } else {
                                    LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| load_more() }
                                }
                            }
                        }
                    } else if loading() || (empty && loading_more()) {
                        CardSkeleton {}
                    } else if source.is_some() && !exhausted() {
                        // Only a landed page with no cards ends an empty pile.
                        LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| load_more() }
                    } else {
                        div { class: "dict-empty",
                            span { class: "chip-note", "No examples yet" }
                        }
                    }
                }
                if let Some(card) = current.clone() {
                    div { class: "web-examples-details",
                        crate::Remount { id: "{card.scryfall_data.id}",
                            DockedDetails {
                                card,
                                next,
                                faces,
                                stats: docked(),
                                describe_tag,
                                on_printings: move |()| printing_open.set(true),
                                on_image: move |()| control.lift(),
                            }
                        }
                    }
                } else if loading() || (empty && loading_more()) {
                    div { class: "web-examples-details",
                        CardDetailsPanelSkeleton {}
                    }
                }
            }
            // The swipes, a rule and the details eye as one dock; Back is the header's arrow.
            SwipeDock {
                control,
                buttons: vec![(Swipe::Left, "Next"), (Swipe::Down, "Back one")],
                card_on_top: has_card,
                on_undo: move |()| go_back.call(()),
                can_undo: has_history,
                tail: rsx! {
                    DockEye { eye, disabled: !has_card }
                },
            }
            ExamplesHint { open: hint_open }
            if let Some(card) = current {
                CardDetailsSheet {
                    class: DETAILS_DRAWER_CLASS,
                    on_image: move |_| control.lift(),
                    open: show_details,
                    card: card.clone(),
                    on_printings: move |()| printing_open.set(true),
                    face: faces.read().get(&card.scryfall_data.id).copied().unwrap_or(0),
                    on_face_change: share_face(Some(faces), card.scryfall_data.id),
                    describe_tag,
                    body_end: rsx! {
                        div { class: "card-details-stats",
                            CardStatsFolds { card: card.clone(), active: show_details() }
                        }
                    },
                }
                PrintingSheet {
                    card,
                    open: printing_open,
                }
            }
        }
    }
}

/// The examples' hint.
#[component]
fn ExamplesHint(open: Signal<bool>) -> Element {
    let Some(content) = one_time::content_for(OneTimeHint::OtagExamples) else {
        return rsx! {};
    };
    let actions = guide_for_one_time(OneTimeHint::OtagExamples);
    rsx! {
        ContentHintDialog { open, content, actions }
    }
}
