//! A one-action Danger zone panel for the foot of a list screen.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::screens::deck_view::DANGER_ZONE;

/// The Danger zone panel with a single row: `label`, then a red `button`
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
        div { class: "settings-list danger-zone",
            div { class: "settings-list-header",
                span { class: "settings-list-title danger-zone-title", {DANGER_ZONE} }
            }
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
/// lines and its `button` in the button's own box, drawn invisible, so the panel lands at its size.
#[component]
pub fn DangerZoneGhost(label: &'static str, button: &'static str) -> Element {
    rsx! {
        div { class: "settings-list danger-zone",
            div { class: "settings-list-header",
                span { class: "settings-list-title danger-zone-title",
                    span { class: "skeleton-bar ghost-text", style: "width: {DANGER_ZONE.len()}ch;" }
                }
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
