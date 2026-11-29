//! Expandable card row: a compact grid line (qty, name, price, color pips)
//! that eases open to the card's full detail (cost, type, rarity, keywords,
//! oracle text, stats) plus an optional action row.
//!
//! One component for every surface: the app passes edit callbacks (quantity,
//! printing, star, move-to-board); a read-only page like a shared deck
//! passes only what it supports (e.g. `on_image`). Every action is an
//! `Option`; `None` simply omits the control. Under a screen's
//! [`HoverStack`] a row shows a mouse its card's image there while no row is open.

use std::cell::Cell;
use std::rc::Rc;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ImageSize;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{Board, deck_metrics};

use crate::card_actions::{BoardMoveButtons, CardMarkButtons, CardStepper};
use crate::hover_stack::{HeldEntry, HoverStack};
use crate::meld::use_meld;
use crate::{CardDetails, CardProxy, drawer_swap};

/// Whether hovering a row shows its preview, with `open` the row whose detail is open: only
/// while no row is open, since the preview covers an open row's text.
fn previews_on_hover(open: Option<Uuid>) -> bool {
    open.is_none()
}

/// Opens the row's detail, letting go of its hover preview, or shuts it
/// when it is open.
fn toggle(
    mut expanded_card: Signal<Option<Uuid>>,
    row_key: Uuid,
    hover_stack: Option<HoverStack>,
    held: &HeldEntry,
) {
    if expanded_card() == Some(row_key) {
        expanded_card.set(None);
    } else {
        if let (Some(stack), Some(id)) = (hover_stack, held.take()) {
            stack.leave(id);
        }
        expanded_card.set(Some(row_key));
    }
}

/// Expandable card row with compact view and optional actions.
#[component]
pub fn CardRow(
    card: Card,
    qty: i32,
    mut expanded_card: Signal<Option<Uuid>>,
    /// Image action: the button renders when the card has art and a handler is
    /// provided; what "view image" means (fullscreen preview, overlay) is the
    /// host's business.
    on_image: Option<EventHandler<()>>,
    /// Fires with the new face index when the expanded detail is flipped, so a
    /// host can mirror the shown side (e.g. zite's image overlay).
    on_face_change: Option<EventHandler<usize>>,
    /// The face the row shows, when the host keeps it: its art, its hover
    /// preview (swapped in place while the cursor is on the row) and its
    /// detail follow it, and Flip hands the next face to `on_face_change`.
    /// Left out, the row starts on the front and its detail keeps its own.
    #[props(default)]
    face: Option<usize>,
    on_qty_change: Option<EventHandler<i32>>,
    on_move_to: Option<EventHandler<Board>>,
    current_board: Option<Board>,
    /// The line's accessible name in place of its text, such as a deck row's name with its copies
    /// and board.
    #[props(default)]
    label: Option<String>,
    on_printing: Option<EventHandler<Card>>,
    /// MVP star state: `Some(true)` filled, `Some(false)` outline, `None` = no
    /// star rendered (non-mainboard rows, tokens, command zone).
    mvp: Option<bool>,
    /// Host-specific word buttons in the expanded bar's words block, after
    /// Printings (e.g. the commander maybeboard's Create deck / Remove pair).
    /// The host supplies `card-action-btn` buttons that stop propagation
    /// themselves.
    #[props(default)]
    extra_actions: Option<Element>,
    /// Flag state for the Flag toggle in the opened row's bar: `Some` with `on_toggle_flag`
    /// draws it. The flag on the row itself follows [`crate::Flagged`].
    #[props(default)]
    flagged: Option<bool>,
    /// Toggles the row's Flag.
    #[props(default)]
    on_toggle_flag: Option<EventHandler<()>>,
    /// A Send to button among the opened row's icons, where the client provides
    /// [`crate::SendTo`]: the deck page's rows have one.
    #[props(default)]
    send_to: bool,
    on_toggle_mvp: Option<EventHandler<()>>,
    /// Cursor enters/leaves the compact row. Never fires on touch devices
    /// (no mouseenter), so touch hosts can omit them. The screen's
    /// [`HoverStack`], when there is one, follows the cursor without them.
    on_hover_enter: Option<EventHandler<()>>,
    on_hover_leave: Option<EventHandler<()>>,
    /// Currency for the compact-row price, from the deck's price-target
    /// setting. Defaults to USD.
    #[props(default)]
    price_currency: PriceCurrency,
    /// Opt-in: render the card's classification beside the keywords: the coarse
    /// roles it fulfills, each drilling down to its grouped oracle tags, plus an
    /// "Other tags" bucket. Off by default so read-only/embed hosts (e.g. the
    /// portfolio) are unaffected.
    #[props(default)]
    show_classification: bool,
    /// Resolve an oracle tag's description, making exposed tags tappable-to-reveal
    /// their definition. Forwarded to `CardDetails` → `CardRoleChips`.
    #[props(default)]
    describe_tag: Option<Callback<String, Option<String>>>,
    /// Open the example-cards browse for a tag slug. Forwarded to `CardDetails` →
    /// `CardRoleChips`; shows an "Examples" button on an expanded tag.
    #[props(default)]
    on_examples: Option<Callback<String>>,
    /// Opt-in: an art-crop thumbnail at the far left of the compact row
    /// (lazy-loaded; rows without an art crop render as before). `None`
    /// (default) renders no art DOM at all, so existing hosts are unaffected;
    /// `Some(visible)` keeps the thumb mounted and eases it in/out, so a host
    /// toggle animates instead of clipping.
    #[props(default)]
    show_art: Option<bool>,
    /// Host content rendered under the expanded detail's chips, before its
    /// action bar. Forwarded to `CardDetails`.
    #[props(default)]
    footer: Option<Element>,
    /// Tags drawn in place of the leading `qty`, each in the P/T tag's
    /// grammar (Playstyle's staples show their deck share there). Empty
    /// (default) keeps the plain qty.
    #[props(default)]
    qty_tags: Vec<String>,
    /// The opened row's details end with the card's stats, every fold shut at first, fetched as
    /// the row opens. On by default; a host with no [`crate::CardStatsSource`] shows none.
    #[props(default = true)]
    stats: bool,
    /// What the row opens and shuts by in `expanded_card`, for a list that holds one printing in
    /// more than one row (a collection's foil and nonfoil copies). Left out, the card's id.
    #[props(default)]
    row_key: Option<Uuid>,
) -> Element {
    let card_id = card.scryfall_data.id;
    let stats = stats && try_use_context::<crate::CardStatsSource>().is_some();
    let row_key = row_key.unwrap_or(card_id);
    let missing_ctx = try_use_context::<crate::MissingCopies>();
    // Only a row of the deck the user plays (the main board, or the command zone, which has no
    // board) is missing copies; a maybeboard or sideboard row never is, even of a card the main
    // board is short of.
    let missing = match current_board {
        Some(Board::Deck) | None => crate::missing_copies(&card),
        Some(Board::Maybeboard | Board::Sideboard) => 0,
    };
    let missing_card = card.clone();
    // A memo, so the other rows sharing `expanded_card` render again only
    // when their own open state flips.
    let is_expanded = use_memo(use_reactive!(|row_key| expanded_card() == Some(row_key)))();
    // The card details' crossfade, installed the first time the row opens, so its flip or meld
    // eases on every screen that shows rows.
    let swap_installed: Rc<Cell<bool>> = use_hook(|| Rc::new(Cell::new(false)));
    use_effect(use_reactive!(|is_expanded| {
        if is_expanded && !swap_installed.replace(true) {
            drawer_swap::install();
        }
    }));
    // The screen's hover preview: a row shows the face it shows while the cursor is on it and
    // no row is open, and lets go on leave, expand or unmount.
    let hover_stack = try_use_context::<HoverStack>();
    let held: HeldEntry = use_hook(|| Rc::new(Cell::new(None)));
    let shown_face: Rc<Cell<usize>> = use_hook(|| Rc::new(Cell::new(0)));
    let held_on_drop = Rc::clone(&held);
    use_drop(move || {
        if let (Some(stack), Some(id)) = (hover_stack, held_on_drop.take()) {
            stack.leave(id);
        }
    });
    let held_on_enter = Rc::clone(&held);
    let held_on_click = Rc::clone(&held);
    let held_on_key = Rc::clone(&held);
    // A meld half with its Meld on shows its melded card in the thumbnail
    // and the hover preview, as everywhere else it shows.
    let meld = use_meld(&card.scryfall_data);
    let melded = meld.shown().is_some();
    let shown = meld
        .shown()
        .cloned()
        .unwrap_or_else(|| card.scryfall_data.clone());
    // The held preview follows a face the host turns, or the half's Meld,
    // while the cursor is on the row.
    let held_on_face = Rc::clone(&held);
    let face_on_change = Rc::clone(&shown_face);
    use_effect(use_reactive!(|face, shown, melded| {
        let face = if melded {
            0
        } else {
            face.unwrap_or_else(|| face_on_change.get())
        };
        if let Some(stack) = hover_stack
            && let Some(url) = shown.shown_face_image_url(face, ImageSize::Normal)
            && let Some(stale) = held_on_face.take()
        {
            held_on_face.set(Some(stack.enter(url.to_string(), shown.name.clone())));
            stack.leave(stale);
        }
    }));
    let held_on_leave = held;
    let face_on_enter = Rc::clone(&shown_face);
    let face_on_flip = shown_face;
    let sd_on_enter = shown.clone();
    let face_change = EventHandler::new(move |face: usize| {
        face_on_flip.set(face);
        if let Some(handler) = on_face_change {
            handler.call(face);
        }
    });
    let sd = &card.scryfall_data;

    let name = sd.name.clone();
    let art_url = show_art
        .is_some()
        .then(|| {
            shown
                .face_art_crop_url(if melded { 0 } else { face.unwrap_or(0) })
                .map(str::to_string)
        })
        .flatten();
    // The art crop that failed to load, which then leaves the card's name in
    // the thumbnail's box.
    let mut art_failed: Signal<Option<String>> = use_signal(|| None);
    let art_url = art_url.filter(|url| art_failed.read().as_deref() != Some(url.as_str()));
    let proxy_sd = (show_art.is_some() && art_url.is_none()).then(|| shown.clone());
    let art_class = if show_art == Some(true) {
        "card-row-art"
    } else {
        "card-row-art art-hidden"
    };
    // Compact-row price: the printing's own price in the deck's currency;
    // `None` (no price in that currency) omits the tag entirely.
    let price_display =
        deck_metrics::card_price(sd, price_currency).map(|p| price_currency.format_amount(p));
    // A multi-faced card keeps its stats on its faces; the row shows the
    // front face's, as its detail opens on it.
    let front = sd.card_faces.as_ref().and_then(|faces| faces.first());
    let power = sd
        .power
        .as_ref()
        .or_else(|| front.and_then(|f| f.power.as_ref()));
    let toughness = sd
        .toughness
        .as_ref()
        .or_else(|| front.and_then(|f| f.toughness.as_ref()));
    let pt_display = match (power, toughness) {
        (Some(p), Some(t)) => format!("{p}/{t}"),
        _ => String::new(),
    };
    // Color identity is an unordered set; sort to canonical WUBRG order
    // (Color's Ord follows its WUBRG variant declaration).
    let mut colors = sd.color_identity.iter().copied().collect::<Vec<_>>();
    colors.sort();
    let color_codes = colors
        .iter()
        .map(|c| c.to_short_name().to_lowercase())
        .collect::<Vec<_>>();
    let loyalty_display = sd
        .loyalty
        .clone()
        .or_else(|| front.and_then(|f| f.loyalty.clone()))
        .unwrap_or_default();
    // The shared detail's bar, one wrapping line: Send to, Star and Flag join
    // its icons, the stepper follows them, then Printings, the host's buttons
    // and the moves. Image is a `CardDetails` default.
    let send_to = send_to && try_use_context::<crate::SendTo>().is_some();
    let flag_shown = crate::is_flagged(card.scryfall_data.id);
    let has_slot_actions = on_qty_change.is_some()
        || on_printing.is_some()
        || (mvp.is_some() && on_toggle_mvp.is_some())
        || on_move_to.is_some()
        || extra_actions.is_some()
        || (flagged.is_some() && on_toggle_flag.is_some())
        || send_to;
    let has_words = on_printing.is_some() || extra_actions.is_some() || on_move_to.is_some();
    // Always mounted; the `.open` class drives the grid-rows + opacity collapse
    // so the detail eases open and closed instead of popping.
    let collapse_class = if is_expanded {
        "card-row-collapse open"
    } else {
        "card-row-collapse"
    };

    rsx! {
        div {
            key: "{row_key}",
            class: if is_expanded { "card-row expanded" } else { "card-row" },

            div {
                class: "card-row-compact",
                onmouseenter: move |_| {
                    if let Some(stack) = hover_stack
                        && previews_on_hover(expanded_card())
                        && let Some(url) = sd_on_enter.shown_face_image_url(if melded { 0 } else { face.unwrap_or_else(|| face_on_enter.get()) }, ImageSize::Normal)
                        && let Some(stale) = held_on_enter.replace(Some(stack.enter(url.to_string(), sd_on_enter.name.clone())))
                    {
                        stack.leave(stale);
                    }
                    if let Some(handler) = on_hover_enter {
                        handler.call(());
                    }
                },
                onmouseleave: move |_| {
                    if let (Some(stack), Some(id)) = (hover_stack, held_on_leave.take()) {
                        stack.leave(id);
                    }
                    if let Some(handler) = on_hover_leave {
                        handler.call(());
                    }
                },
                role: "button",
                tabindex: "0",
                "aria-expanded": "{is_expanded}",
                "aria-label": label,
                onclick: move |_| toggle(expanded_card, row_key, hover_stack, &held_on_click),
                onkeydown: move |evt: KeyboardEvent| {
                    if evt.key() == Key::Enter || evt.key() == Key::Character(" ".into()) {
                        evt.prevent_default();
                        toggle(expanded_card, row_key, hover_stack, &held_on_key);
                    }
                },
                if let Some(url) = art_url {
                    // The name sits beside the art, so the art has no alt of its own.
                    img {
                        class: "{art_class}",
                        src: "{url}",
                        loading: "lazy",
                        draggable: false,
                        alt: "",
                        onerror: move |_| art_failed.set(Some(url.clone())),
                    }
                } else if let Some(sd) = proxy_sd {
                    CardProxy { sd, face: face.unwrap_or(0), class: "{art_class}" }
                }
                // The name's head and its tags flow beside the art; the tags
                // wrap under the head when the line is short (see the CSS).
                div { class: "card-row-body",
                    div { class: "card-row-head",
                        span { class: "card-row-arrow", "▸" }
                        if qty_tags.is_empty() {
                            span { class: "card-row-qty", "{qty}" }
                        }
                        for tag in qty_tags {
                            span { class: "card-row-stat", "{tag}" }
                        }
                        span { class: "card-row-name",
                            // MVP star: indicator only, rendered solely on starred
                            // rows (an outline star on every row is 97% noise).
                            // Toggling lives on the expanded view's Star button.
                            if mvp == Some(true) {
                                span { class: "card-row-mvp", "★" }
                            }
                            if flag_shown {
                                crate::FlagMark { class: "card-row-flag" }
                            }
                            "{name}"
                        }
                    }
                    // The color identity, the price, then the stat: P/T
                    // (always slashed, e.g. 4/5) for a creature, else a bare
                    // loyalty number for a planeswalker.
                    div { class: "card-row-tags",
                        span { class: "card-row-colors",
                            for code in color_codes.iter() {
                                i { key: "{code}", class: "ms ms-{code} ms-cost ms-shadow" }
                            }
                        }
                        if let Some(price) = price_display {
                            span { class: "card-row-price", "{price}" }
                        }
                        if !pt_display.is_empty() {
                            span { class: "card-row-stat", "{pt_display}" }
                        } else if !loyalty_display.is_empty() {
                            span { class: "card-row-stat", "{loyalty_display}" }
                        }
                        // The copies the collection is short, where the deck page asks: a tap
                        // buys them, and leaves the row as it is.
                        if missing > 0 {
                            button {
                                r#type: "button",
                                class: "card-row-stat card-row-missing",
                                onclick: move |event: MouseEvent| {
                                    event.stop_propagation();
                                    if let Some(crate::MissingCopies { on_buy, .. }) = missing_ctx {
                                        on_buy.call((missing_card.clone(), missing));
                                    }
                                },
                                onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
                                {zwipe_ui::deck_cards::missing::missing_label(missing)}
                            }
                        }
                    }
                }
            }

            // A shut detail is inert, so Tab and screen readers pass over it.
            div { class: "{collapse_class}", inert: (!is_expanded).then_some(true),
                div { class: "card-row-collapse-inner",
                hr { class: "card-row-rule" }
                CardDetails {
                    card: card.clone(),
                    show_classification,
                    describe_tag,
                    on_examples,
                    on_image,
                    on_face_change: Some(face_change),
                    face,
                    footer: if stats {
                        Some(rsx! {
                            {footer}
                            div { class: "card-details-stats",
                                crate::CardStatsFolds { card: card.clone(), active: is_expanded }
                            }
                        })
                    } else {
                        footer
                    },
                    has_actions: has_slot_actions,
                    actions: rsx! {
                        if send_to {
                            crate::SendToButton { card: card.clone() }
                        }
                        CardMarkButtons { mvp, on_toggle_mvp, flagged, on_toggle_flag }
                    },
                    action_end: rsx! {
                        if let Some(on_qty_change) = on_qty_change {
                            CardStepper { qty, on_qty_change }
                        }
                    },
                    action_words: rsx! {
                        if has_words {
                            Fragment {
                                if let Some(handler) = on_printing {
                                    {
                                        let card_clone = card.clone();
                                        rsx! {
                                            button {
                                                class: "card-action-btn",
                                                "data-action": crate::data_action::PRINTINGS,
                                                onclick: move |evt| {
                                                    evt.stop_propagation();
                                                    handler.call(card_clone.clone());
                                                },
                                                "Printings"
                                            }
                                        }
                                    }
                                }
                                {extra_actions}
                                if let Some(handler) = on_move_to {
                                    BoardMoveButtons { current_board, on_move_to: handler }
                                }
                            }
                        }
                    },
                }
                hr { class: "card-row-rule card-row-rule-bottom" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hover_shows_no_preview_while_any_row_is_open() {
        let (open, other) = (Some(Uuid::from_u128(1)), Some(Uuid::from_u128(2)));
        assert!(previews_on_hover(None), "nothing open: the preview shows");
        assert!(
            !previews_on_hover(open) && !previews_on_hover(other),
            "any open row, the hovered one or another, holds it back"
        );
    }

    const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

    /// Two rows of one printing, keyed apart, with the second's key open.
    fn two_rows_of_one_printing() -> Element {
        let card: Card = serde_json::from_str(CARD_JSON).unwrap();
        let open = Uuid::from_u128(2);
        let expanded_card = use_signal(|| Some(open));
        rsx! {
            CardRow { card: card.clone(), qty: 1, expanded_card, row_key: Uuid::from_u128(1) }
            CardRow { card, qty: 2, expanded_card, row_key: open }
        }
    }

    /// The same card short on the main board, listed on the main board, the maybeboard, the
    /// sideboard and in the command zone (no board).
    fn one_card_on_every_board() -> Element {
        let card: Card = serde_json::from_str(CARD_JSON).unwrap();
        let oracle = card.scryfall_data.oracle_id.unwrap();
        let short = use_signal(move || std::collections::HashMap::from([(oracle, 2_u32)]));
        use_context_provider(|| crate::MissingCopies {
            short: short.into(),
            on_buy: Callback::new(|_: (Card, u32)| {}),
        });
        let expanded_card = use_signal(|| None);
        rsx! {
            for (i, board) in [Some(Board::Deck), Some(Board::Maybeboard), Some(Board::Sideboard), None].into_iter().enumerate() {
                CardRow {
                    key: "{i}",
                    card: card.clone(),
                    qty: 1,
                    expanded_card,
                    row_key: Uuid::from_u128(u128::try_from(i).unwrap()),
                    current_board: board,
                }
            }
        }
    }

    #[test]
    fn only_main_board_and_command_zone_rows_say_missing() {
        let mut dom = VirtualDom::new(one_card_on_every_board);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches("card-row-missing").count(),
            2,
            "the main board's row and the command zone's, never the maybe or side row: {html}"
        );
        assert!(html.contains("Missing 2"), "{html}");
    }

    /// Rows of one printing (a foil and a nonfoil row in a collection) open and shut on their own
    /// keys, not together on the card's id.
    #[test]
    fn rows_of_one_printing_open_by_their_own_keys() {
        let mut dom = VirtualDom::new(two_rows_of_one_printing);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches(r#"class="card-row expanded""#).count(),
            1,
            "{html}"
        );
        assert_eq!(html.matches(r#"class="card-row""#).count(), 1, "{html}");
    }
}
