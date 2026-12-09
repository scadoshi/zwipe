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
