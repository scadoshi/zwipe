//! A one-action Danger zone for the foot of a list screen, straight on the page as the deck
//! page's actions are.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::screens::deck_view::DANGER_ZONE;

/// The Danger zone, an `h2` over a single row: `label`, then a red `button`
/// that calls `onclick`, which opens the action's confirmation. `disabled`
/// turns the button off while there is nothing for it to act on.
#[component]
pub fn DangerZoneAction(
    label: &'static str,
    button: &'static str,
    onclick: EventHandler<()>,
    #[props(default)] disabled: bool,
) -> Element {
    rsx! {
        section { class: "deck-actions",
            h2 { class: "danger-zone-title", {DANGER_ZONE} }
            div { class: "settings-row",
                span { class: "settings-row-label", {label} }
                div { class: "settings-row-value",
                    Button {
                        variant: ButtonVariant::Action,
                        danger: true,
                        disabled,
                        onclick: move |_| onclick.call(()),
                        {button}
                    }
                }
            }
        }
    }
}

/// [`DangerZoneAction`] while its screen loads: its title and `label` as ghost bars in their own
/// lines and its `button` in the button's own box, drawn invisible, so the section lands at its size.
#[component]
pub fn DangerZoneGhost(label: &'static str, button: &'static str) -> Element {
    rsx! {
        section { class: "deck-actions",
            div { class: "deck-actions-head",
                span { class: "skeleton-bar ghost-text", style: "width: {DANGER_ZONE.len()}ch;" }
            }
            div { class: "settings-row",
                span { class: "settings-row-label",
                    span { class: "skeleton-bar ghost-text", style: "width: {label.len()}ch;" }
                }
                div { class: "settings-row-value",
                    span { class: "btn-action btn-action-danger ghost-box", {button} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_danger_zone_is_a_heading_over_one_row_with_its_button() {
        let mut dom = VirtualDom::new(|| {
            rsx! { DangerZoneAction { label: "Clear skips", button: "Clear", onclick: |()| {}, disabled: true } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let head = html
            .find(r#"<h2 class="danger-zone-title">Danger zone</h2>"#)
            .unwrap_or(usize::MAX);
        let label = html.find("Clear skips").unwrap_or(usize::MAX);
        let button = html.find("disabled").unwrap_or(usize::MAX);
        assert!(
            head < label && label < button && button < usize::MAX,
            "{html}"
        );
        assert!(
            html.starts_with(r#"<section class="deck-actions">"#),
            "no box: {html}"
        );
    }
}
