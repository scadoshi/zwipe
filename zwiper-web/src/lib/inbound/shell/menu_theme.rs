//! The main menu's theme buttons, after the footer's icons: a palette that
//! opens the Themes sheet and the mode's sun or moon, which flips Dark/Light.
//!
//! Both save through Settings' own path (the sheet and the dark mode toggle
//! in `screens::config`), so the pair and Settings never disagree. The sheet
//! mounts beside the nav, outside the drawer, so `t` raises it with the
//! drawer closed; with the drawer open it rises over it.

use components::{ModeIcon, PaletteIcon, ThemeConfig};
use dioxus::prelude::*;

use crate::inbound::screens::config::{ThemesSheet, use_toggle_dark_mode};

/// Whether the menu's Themes sheet is up. Each nav provides it and mounts
/// [`MenuThemeSheet`] beside its bar, and the palette in its drawer sets it.
#[derive(Clone, Copy)]
pub(super) struct ThemeSheetOpen(pub(super) Signal<bool>);

/// The menu's theme buttons, two footer icons: the palette (and `t`, which
/// presses it) opens the Themes sheet, and the sun or moon names the mode in
/// use and flips it, saving at once.
#[component]
pub fn MenuTheme() -> Element {
    let theme: Signal<ThemeConfig> = use_context();
    let toggle = use_toggle_dark_mode();
    let ThemeSheetOpen(mut sheet_open) = use_context();
    let is_dark = theme.read().is_dark;
    rsx! {
        button {
            class: "btn-action nav-icon",
            "aria-label": "Theme",
            "data-action": components::data_action::THEMES,
            onclick: move |_| sheet_open.set(true),
            PaletteIcon {}
        }
        button {
            class: "btn-action nav-icon",
            "aria-label": if is_dark { "Switch to light" } else { "Switch to dark" },
            onclick: move |_| toggle.call(()),
            ModeIcon { dark: is_dark }
        }
    }
}

/// The Themes sheet the menu's palette raises, mounted beside the nav.
#[component]
pub fn MenuThemeSheet(open: Signal<bool>) -> Element {
    rsx! {
        ThemesSheet { open }
    }
}
