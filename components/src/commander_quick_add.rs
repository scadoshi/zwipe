//! The Maybeboard's Quick add, the first control under its heading: a commander-name search
//! whose results sit under it in the page's flow, each a chip that adds its card.

use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::screens::commander_maybeboard::{
    NO_RESULTS, QUICK_ADD, QUICK_ADD_PLACEHOLDER, QuickAddResults, SEARCHING,
};

use crate::ClearWrap;

/// The Quick add row: its label, the field `id` holding `query` (each edit to `on_type`), then
/// `results` while a search runs. A result chip hands its card to `on_add`; the one at `lit` is
/// lit, and `on_key` takes the field's keys for a client that steps through them.
#[component]
pub fn CommanderQuickAdd(
    id: &'static str,
    query: String,
    on_type: EventHandler<String>,
    results: Option<QuickAddResults>,
    on_add: EventHandler<Card>,
    #[props(default)] lit: Option<usize>,
    #[props(default)] on_key: Option<EventHandler<KeyboardEvent>>,
) -> Element {
    rsx! {
        div { class: "quick-add",
            div { class: "chip-row",
                label { class: "stat-chip stat-chip-p1 chip-row-label", r#for: id, {QUICK_ADD} }
                ClearWrap {
                    filled: !query.is_empty(),
                    on_clear: move |()| on_type.call(String::new()),
                    label: "Clear the search".to_string(),
                    input {
                        class: "input input-compact",
                        id,
                        r#type: "text",
                        placeholder: QUICK_ADD_PLACEHOLDER,
                        value: "{query}",
                        autocapitalize: "none",
                        autocorrect: "off",
                        spellcheck: "false",
                        oninput: move |event| on_type.call(event.value()),
                        onkeydown: move |event| {
                            if let Some(on_key) = on_key {
                                on_key.call(event);
                            }
                        },
                    }
                }
            }
            // The results sit under the bar in the page's flow, as the deck page's Quick add's
            // do, so the rows below move down rather than hide under them.
            if let Some(results) = results {
                div { class: "card-filter-results quick-add-results",
                    match results {
                        QuickAddResults::Searching => rsx! {
                            div { class: "chip-unselected card-filter-result", {SEARCHING} }
                        },
                        QuickAddResults::Empty => rsx! {
                            div { class: "chip-unselected card-filter-result", {NO_RESULTS} }
                        },
                        QuickAddResults::Found(found) => rsx! {
                            for (i, card) in found.into_iter().enumerate() {
                                button {
                                    r#type: "button",
                                    class: if lit == Some(i) { "chip-unselected card-filter-result card-filter-highlight" } else { "chip-unselected card-filter-result" },
                                    style: "animation-delay: {i.saturating_mul(40)}ms;",
                                    // Keeps the field's focus, so the keys still step the chips.
                                    onmousedown: move |event| event.prevent_default(),
                                    onclick: move |_| on_add.call(card.clone()),
                                    "{card.scryfall_data.name}"
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

/// [`CommanderQuickAdd`] while the list loads: its label and an empty field as ghosts.
#[component]
pub fn CommanderQuickAddGhost() -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label ghost-box", {QUICK_ADD} }
            // An empty field ghosts empty; the space keeps a typed field's height.
            div { class: "input-clear-wrap quick-add-ghost",
                div { class: "input input-compact input-placeholder", style: "line-height: normal;", "\u{a0}" }
            }
        }
    }
}
