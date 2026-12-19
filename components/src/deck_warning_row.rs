//! The deck page's Warnings rows, the same on the app and the web: each warning a box of its own
//! with an attention marker before its text and its fixes on the right, the Unpriced entry, and
//! the line left once the last warning is fixed.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_ui::deck::warning;

use crate::{Button, ButtonVariant, Chip};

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
/// fixes, which sit on the right while the text fits in four lines beside them and wrap under it past that.
#[component]
pub fn DeckWarningRow(kind: WarningRowKind, text: String, children: Element) -> Element {
    let text_class = match kind {
        WarningRowKind::Warning | WarningRowKind::Note => "deck-warning-text",
        WarningRowKind::NoneLeft => "deck-warning-text text-muted",
    };
    // The text's length lets the row judge, in CSS, whether the fixes fit beside four lines of it.
    let chars = text.chars().count();
    rsx! {
        div { class: "settings-row deck-warning-row",
            if kind == WarningRowKind::Warning {
                span { class: "deck-warning-mark", "aria-hidden": "true", "!" }
            }
            span { class: text_class, style: "--warning-chars: {chars}", "{text}" }
            {children}
        }
    }
}

/// One of a warning's fix buttons: the plain small button for every fix, the ones that take a
/// card out included, since red is kept for a destructive confirm.
#[component]
pub fn DeckWarningFix(label: String, onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        Button { variant: ButtonVariant::Small, onclick, "{label}" }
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
        let want = r#"<div class="settings-row deck-warning-row"><span class="deck-warning-mark" aria-hidden="true">!</span><span class="deck-warning-text" style="--warning-chars: 15">Too many copies</span>"#;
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
            note.contains(
                r#"<span class="deck-warning-text" style="--warning-chars: 10">3 unpriced</span>"#
            ),
            "{note}"
        );
        let none_left = render(|| {
            rsx! {
                DeckWarningRow { kind: WarningRowKind::NoneLeft, text: "No warnings left" }
            }
        });
        assert!(!none_left.contains("deck-warning-mark"), "{none_left}");
        assert!(
            none_left.contains(
                r#"<span class="deck-warning-text text-muted" style="--warning-chars: 16">"#
            ),
            "{none_left}"
        );
    }

    #[test]
    fn every_fix_is_the_plain_small_button() {
        let html = render(|| {
            rsx! {
                DeckWarningFix { label: "Remove", onclick: |_| {} }
                DeckWarningFix { label: "Add cards", onclick: |_| {} }
            }
        });
        assert_eq!(html.matches(r#"class="btn-xs""#).count(), 2, "{html}");
        assert!(!html.contains("danger"), "no red fix: {html}");
    }
}
