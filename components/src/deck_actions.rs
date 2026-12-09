//! A deck page's action sections at its foot, Data and Danger zone, straight on the page.

use dioxus::prelude::*;
use zwipe_ui::screens::deck_view::MoreItem;

use crate::{Button, ButtonVariant};

/// One titled section of a deck's actions: an `h2`, red for `danger`, over a row per item, its
/// name then its button, red for a destructive one. `items` pairs each with whether it can run,
/// and a press goes out through `on_pick`. `settle_key` names the section for the page's settle.
#[component]
pub fn DeckActions(
    title: &'static str,
    #[props(default)] danger: bool,
    items: Vec<(MoreItem, bool)>,
    on_pick: EventHandler<MoreItem>,
    #[props(default)] settle_key: Option<&'static str>,
) -> Element {
    rsx! {
        section { class: "deck-actions", "data-settle-key": settle_key,
            h2 { class: if danger { "danger-zone-title" } else { "" }, {title} }
            for (item, enabled) in items {
                div { key: "{item.label()}", class: "settings-row",
                    span { class: "settings-row-label", {item.label()} }
                    div { class: "settings-row-value",
                        Button {
                            variant: ButtonVariant::Action,
                            disabled: !enabled,
                            danger: item.is_danger(),
                            onclick: move |_| on_pick.call(item),
                            {item.short_label()}
                        }
                    }
                }
            }
        }
    }
}

/// [`DeckActions`] while the deck loads: its title `title` characters wide, then a row per entry
/// of `rows` (its label's and button's widths in characters) as ghosts.
#[component]
pub fn DeckActionsGhost(title: usize, rows: Vec<(usize, usize)>) -> Element {
    rsx! {
        section { class: "deck-actions", "aria-hidden": "true",
            div { class: "deck-actions-head",
                span { class: "skeleton-bar ghost-text", style: "width: {title}ch;" }
            }
            for (i, (label, button)) in rows.into_iter().enumerate() {
                div { key: "{i}", class: "settings-row",
                    span { class: "settings-row-label",
                        span { class: "skeleton-bar ghost-text", style: "width: {label}ch;" }
                    }
                    div { class: "settings-row-value",
                        span { class: "btn-action ghost-box", style: "width: {button}ch;", "\u{a0}" }
                    }
                }
            }
        }
    }
}
/// The Data list while the deck loads: Import and Export, a button each.
#[component]
pub fn DataGhost() -> Element {
    rsx! {
        DeckActionsGhost { title: 4, rows: vec![(12, 6), (12, 6)] }
    }
}

/// The Danger zone while the deck loads: Clear skips and Delete deck, a button each.
#[component]
pub fn DangerGhost() -> Element {
    rsx! {
        DeckActionsGhost { title: 11, rows: vec![(11, 5), (11, 6)] }
    }
}
