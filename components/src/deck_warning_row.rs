//! The deck page's Warnings rows, the same on the app and the web: each warning a box of its own
//! with an attention marker before its text and its fixes on the right, the Unpriced entry, and
//! the line left once the last warning is fixed.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_ui::deck::warning::{self, Fix};

use crate::{Button, ButtonVariant, Chip};

/// The small button's destructive tone at low strength: error ink on a faint error tint.
const FIX_DANGER: &str = "btn-danger-soft";

/// What a [`DeckWarningRow`] holds, which picks its marker and its text's ink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningRowKind {
    /// A warning to act on: the attention marker, then its text.
    Warning,
    /// A line among the warnings that asks for nothing: no marker.
    Note,
    /// The line Warnings keeps once a fix clears the last warning: no marker, muted text.
    NoneLeft,
}

/// One row of Warnings: a box with its `text` and, after it, `children` such as the warning's
/// fixes, which sit on the right and wrap under the text when the row is narrow.
#[component]
pub fn DeckWarningRow(kind: WarningRowKind, text: String, children: Element) -> Element {
    let text_class = match kind {
        WarningRowKind::Warning | WarningRowKind::Note => "deck-warning-text",
        WarningRowKind::NoneLeft => "deck-warning-text text-muted",
    };
    rsx! {
        div { class: "settings-row deck-warning-row",
            if kind == WarningRowKind::Warning {
                span { class: "deck-warning-mark", "aria-hidden": "true", "!" }
            }
            span { class: text_class, "{text}" }
            {children}
        }
    }
}

/// One of a warning's fix buttons: the plain small button, or the soft destructive one when
/// `fix` takes something out of the deck.
#[component]
pub fn DeckWarningFix(fix: Fix, label: String, onclick: EventHandler<MouseEvent>) -> Element {
    let class = match fix {
        Fix::ClearCommander | Fix::Remove { .. } => Some(FIX_DANGER.to_owned()),
        Fix::BelowMinimum | Fix::Quantity { .. } => None,
    };
    rsx! {
        Button { variant: ButtonVariant::Small, class, onclick, "{label}" }
    }
}

/// The Unpriced entry, a warning like the rest: the attention marker, how many cards have no
/// price in `currency`, and where a warning's fixes sit a Show button that, reading Hide, lays the
/// cards out as chips under it in its row, as a role's tag chips reveal theirs. It starts unselected. A tap on a card calls `on_open` with its
/// printing ID.
#[component]
pub fn DeckUnpricedRow(
    cards: Vec<Card>,
    currency: PriceCurrency,
    on_open: EventHandler<Uuid>,
) -> Element {
    let mut shown = use_signal(|| false);
    let line = warning::unpriced_line(cards.len(), currency);
    rsx! {
        // One row, marked and laid out as every warning is: Show sits where a warning's fixes
        // do, and the chips wrap onto their own line under it, inside the row.
        DeckWarningRow { kind: WarningRowKind::Warning, text: line,
            span { class: "deck-warning-fixes",
                Button { variant: ButtonVariant::Small, onclick: move |_| shown.toggle(),
                    if shown() { {warning::HIDE_UNPRICED} } else { {warning::SHOW_UNPRICED} }
                }
            }
            // The tag chips' reveal, so the cards ease open and shut; shut, they take no focus.
            div {
                class: if shown() { "keyword-reveal open deck-unpriced-fold" } else { "keyword-reveal deck-unpriced-fold" },
                inert: (!shown()).then_some("true"),
                div { class: "keyword-reveal-inner",
                    // Each chip opens its card's details: they crossfade from an open card's.
                    div { class: "chip-row deck-unpriced-chips", "data-swap": "card",
                        for card in cards {
                            Chip {
                                key: "{card.scryfall_data.id}",
                                selected: false,
                                onclick: move |_| on_open.call(card.scryfall_data.id),
                                "{card.scryfall_data.name}"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_warning_wears_the_hidden_marker_before_its_text() {
        let html = render(|| {
            rsx! {
                DeckWarningRow { kind: WarningRowKind::Warning, text: "Too many copies" }
            }
        });
        let want = r#"<div class="settings-row deck-warning-row"><span class="deck-warning-mark" aria-hidden="true">!</span><span class="deck-warning-text">Too many copies</span>"#;
        assert!(html.contains(want), "{html}");
    }

    #[test]
    fn a_note_and_the_none_left_line_have_no_marker() {
        let note = render(|| {
            rsx! {
                DeckWarningRow { kind: WarningRowKind::Note, text: "3 unpriced" }
            }
        });
        assert!(!note.contains("deck-warning-mark"), "{note}");
        assert!(
            note.contains(r#"<span class="deck-warning-text">3 unpriced</span>"#),
            "{note}"
        );
        let none_left = render(|| {
            rsx! {
                DeckWarningRow { kind: WarningRowKind::NoneLeft, text: "No warnings left" }
            }
        });
        assert!(!none_left.contains("deck-warning-mark"), "{none_left}");
        assert!(
            none_left.contains(r#"<span class="deck-warning-text text-muted">"#),
            "{none_left}"
        );
    }

    #[test]
    fn a_fix_that_takes_something_out_is_the_soft_danger_button() {
        let html = render(|| {
            rsx! {
                DeckWarningFix { fix: Fix::ClearCommander, label: "Clear", onclick: |_| {} }
                DeckWarningFix { fix: Fix::BelowMinimum, label: "Add cards", onclick: |_| {} }
            }
        });
        assert!(html.contains(r#"class="btn-xs btn-danger-soft""#), "{html}");
        assert!(html.contains(r#"class="btn-xs""#), "{html}");
        assert!(
            !html.contains("border-warning"),
            "no warning outline: {html}"
        );
    }
}
