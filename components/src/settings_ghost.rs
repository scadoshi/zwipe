//! Settings while the account's settings load: both lists in their own boxes, every row's label
//! a ghost bar its constant's width, its `?` and controls their own boxes drawn invisible, so
//! nothing moves when the settings land. The app and the web draw this one.

use dioxus::prelude::*;
use zwipe_core::domain::user::settings::{FoilEffect, PipStyle, SwipeConfirmations, SwipeStyle};
use zwipe_ui::screens::config;

/// The app icon row's label, which only the app shows.
const APP_ICON: &str = "App icon";

/// The theme row's value, as wide as a theme's name.
const THEME_VALUE_CHARS: usize = 8;

/// The app icon row's value, as wide as "Matches theme".
const APP_ICON_VALUE_CHARS: usize = 13;

/// Both settings lists while they load. `app_icon` adds the app icon row the app shows where the
/// platform can change its icon.
#[component]
pub fn SettingsGhost(
    #[props(default)] app_icon: bool,
    #[props(default)] class: Option<String>,
) -> Element {
    let class = class.map_or_else(
        || "settings-sections".to_owned(),
        |c| format!("settings-sections {c}"),
    );
    rsx! {
        div { class, "aria-hidden": "true",
            GhostList { title: config::APPEARANCE,
                GhostRow { label: config::THEME,
                    GhostText { chars: THEME_VALUE_CHARS }
                    GhostIconButton {}
                    GhostIconButton {}
                }
                GhostRow { label: config::PIPS,
                    GhostButton { label: config::pips_label(PipStyle::default()) }
                }
                GhostRow { label: config::FOIL_EFFECT,
                    GhostButton { label: config::foil_effect_label(FoilEffect::default()) }
                }
                if app_icon {
                    GhostRow { label: APP_ICON,
                        GhostText { chars: APP_ICON_VALUE_CHARS }
                        GhostIconButton {}
                    }
                }
            }
            GhostList { title: config::CARDS,
                GhostRow { label: config::SWIPE_STYLE,
                    GhostButton { label: config::swipe_style_label(SwipeStyle::default()) }
                }
                GhostRow { label: config::SWIPE_CONFIRMATIONS,
                    GhostButton { label: config::swipe_confirmations_label(SwipeConfirmations::default()) }
                }
                GhostRow { label: config::UNIVERSES_BEYOND,
                    GhostButton { label: config::SHOW }
                }
                GhostRow { label: config::EXCEPTIONS, GhostIconButton {} }
            }
        }
    }
}

/// A line of text `chars` wide, as a ghost bar inside the element that holds the text.
#[component]
fn GhostText(chars: usize) -> Element {
    rsx! {
        span { class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
    }
}

/// A settings list: its title as a ghost bar over `children`.
#[component]
fn GhostList(title: &'static str, children: Element) -> Element {
    rsx! {
        div { class: "settings-list",
            div { class: "settings-list-header",
                span { class: "settings-list-title",
                    GhostText { chars: title.len() }
                }
            }
            {children}
        }
    }
}

/// A settings row: its label as a ghost bar and its `?`, then `children`.
#[component]
fn GhostRow(label: &'static str, children: Element) -> Element {
    rsx! {
        div { class: "settings-row",
            span { style: "display:flex;align-items:center;",
                span { class: "settings-row-label",
                    GhostText { chars: label.len() }
                }
                span { class: "info-button ghost-box", "?" }
            }
            div { class: "settings-row-value", {children} }
        }
    }
}

/// An action button: its own box around `label`, drawn invisible, at a button's line height,
/// being no button itself.
#[component]
fn GhostButton(label: &'static str) -> Element {
    rsx! {
        span { class: "btn-action ghost-box", style: "line-height: normal;", {label} }
    }
}

/// An icon button: its own box, drawn invisible.
#[component]
fn GhostIconButton() -> Element {
    rsx! {
        span { class: "btn-action btn-icon ghost-box" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app_icon: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            SettingsGhost,
            SettingsGhostProps {
                app_icon,
                class: None,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn every_row_ghosts_its_label_at_the_label_s_width_with_no_real_text() {
        let html = render(false);
        for label in [
            config::THEME,
            config::PIPS,
            config::FOIL_EFFECT,
            config::SWIPE_STYLE,
            config::SWIPE_CONFIRMATIONS,
            config::UNIVERSES_BEYOND,
            config::EXCEPTIONS,
        ] {
            assert!(
                html.contains(&format!("width: {}ch;", label.len())),
                "{label}: {html}"
            );
            assert!(
                !html.contains(&format!(">{label}<")),
                "{label} drawn as text: {html}"
            );
        }
        assert_eq!(html.matches("class=\"settings-row\"").count(), 7, "{html}");
        assert_eq!(html.matches("info-button ghost-box").count(), 7, "{html}");
    }

    #[test]
    fn a_ghost_button_takes_a_button_s_line_height() {
        let html = render(false);
        let buttons = html.matches("class=\"btn-action ghost-box\"").count();
        assert_eq!(buttons, 5, "{html}");
        assert_eq!(
            html.matches("class=\"btn-action ghost-box\" style=\"line-height: normal;\"")
                .count(),
            buttons,
            "{html}"
        );
    }

    #[test]
    fn the_app_icon_row_shows_only_where_asked() {
        let rows = |html: &str| html.matches("class=\"settings-row\"").count();
        assert_eq!(rows(&render(true)), rows(&render(false)) + 1);
    }
}
