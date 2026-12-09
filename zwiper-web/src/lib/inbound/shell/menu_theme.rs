//! The main menu's theme button, after the footer's icons: a palette that
//! opens the Themes sheet, whose header holds light and dark.
//!
//! The sheet saves through Settings' own path (`screens::config`). The sheet
//! mounts beside the nav, outside the drawer, so `t` raises it with the
//! drawer closed; with the drawer open it rises over it.

use components::PaletteIcon;
use dioxus::prelude::*;

use crate::inbound::screens::config::ThemesSheet;

/// Whether the menu's Themes sheet is up. Each nav provides it and mounts
/// [`MenuThemeSheet`] beside its bar, and the palette in its drawer sets it.
#[derive(Clone, Copy)]
pub(super) struct ThemeSheetOpen(pub(super) Signal<bool>);

/// The menu's theme button, a footer icon: the palette (and `t`, which
/// presses it) opens the Themes sheet.
#[component]
pub fn MenuTheme() -> Element {
    let ThemeSheetOpen(mut sheet_open) = use_context();
    rsx! {
        button {
            class: "btn-action nav-icon",
            "aria-label": "Theme",
            "data-action": components::data_action::THEMES,
            onclick: move |_| sheet_open.set(true),
            PaletteIcon {}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_holds_the_palette_alone_with_no_light_or_dark() {
        fn app() -> Element {
            use_context_provider(|| ThemeSheetOpen(Signal::new(false)));
            rsx! { MenuTheme {} }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(html.matches("<button").count(), 1, "{html}");
        assert!(html.contains(r#"aria-label="Theme""#), "{html}");
    }
}
