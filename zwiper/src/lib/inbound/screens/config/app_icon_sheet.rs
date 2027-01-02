//! The App icon drawer: Match theme first, then every theme as a row, each with
//! the icon drawn in that theme's colors in the mode the icon is in now
//! (Config's App icon row flips the mode), laid out like the theme sheet. A
//! theme with no light mode is drawn, and picked, in dark.

use components::icons::CHECK;
use components::{
    DockAction, DrawerSheet, Logo, LogoArt, THEME_GROUPS, TOAST_QUICK, ThemeConfig, ToastOptions,
    use_overlay_back_action, use_toast,
};
use dioxus::prelude::*;
use zwipe_core::domain::user::settings;

use super::APP_ICON_FAILED;
use crate::outbound::app_icon;

/// The tile: the mark drawn in a theme's own class, so it has the colors
/// `zcripts/ios/icon.py` renders, with nothing bundled to show it. Its rows
/// sit at the logo's own spacing, a little looser than the icon file's.
#[component]
fn IconTile(theme: String, mode: String) -> Element {
    rsx! {
        div { class: "app-icon-tile theme-{theme}-{mode}",
            LogoArt { art: Logo::Z.art() }
        }
    }
}

/// One selectable row: label on the left, the icon on the right. `pick` is
/// the draft it stands for, `None` for Match theme.
#[component]
fn IconRow(
    label: String,
    pick: Option<String>,
    tile: ThemeConfig,
    mut draft: Signal<Option<String>>,
) -> Element {
    let is_selected = draft() == pick;
    let tile = tile.in_supported_mode();
    rsx! {
        button {
            class: if is_selected { "pref-row selected" } else { "pref-row" },
            onclick: move |_| draft.set(pick.clone()),
            div { class: "pref-row-inner",
                span { "{label}" }
                IconTile { theme: tile.name, mode: app_icon::mode(tile.is_dark) }
            }
        }
    }
}

/// The drawer for picking the home-screen icon's theme, or Match theme. The
/// pick is held until Save, which switches the icon and writes it to `icon`
/// and `follows`.
#[component]
pub fn AppIconSheet(
    mut open: Signal<bool>,
    mut icon: Signal<ThemeConfig>,
    mut follows: Signal<bool>,
) -> Element {
    let toast = use_toast();
    let app_theme: Signal<ThemeConfig> = use_context();
    // `None` is Match theme.
    let saved = move || (!follows()).then(|| icon().name);
    let mut draft = use_signal(saved);

    // Every open starts from the icon actually showing.
    use_effect(move || {
        if open() {
            icon.set(app_icon::current());
            follows.set(app_icon::follows_theme());
            draft.set(saved());
        }
    });

    let discard = use_callback(move |()| {
        if *draft.peek() != saved() {
            toast.info(
                "App icon unchanged".to_string(),
                ToastOptions::default().duration(TOAST_QUICK),
            );
        }
        open.set(false);
    });

    let mut save = move |()| {
        let picked = draft();
        let next = match &picked {
            None => app_theme(),
            Some(name) => ThemeConfig {
                name: name.clone(),
                is_dark: icon.peek().is_dark,
            }
            .in_supported_mode(),
        };
        let switched = app_icon::set_follows_theme(picked.is_none()).and_then(|()| {
            if app_icon::current() == next {
                Ok(())
            } else {
                app_icon::set(&next)
            }
        });
        match switched {
            Ok(()) => {
                icon.set(next);
                follows.set(picked.is_none());
            }
            Err(e) => {
                tracing::error!("failed to set app icon: {e}");
                toast.error(
                    components::carry_title(APP_ICON_FAILED),
                    ToastOptions::default(),
                );
            }
        }
        open.set(false);
    };

    let icon_mode = icon().is_dark;
    let layer = use_overlay_back_action(open.into(), discard);

    rsx! {
        DrawerSheet {
            layer: layer(),
            open,
            title: zwipe_ui::screens::config::APP_ICON,
            on_close: move |()| discard.call(()),
            // Save as the dock's checkmark, at the drawer's bottom right.
            dock: rsx! {
                DockAction {
                    label: "Save",
                    icon: CHECK,
                    disabled: draft() == saved(),
                    onclick: move |()| save(()),
                }
            },
            IconRow { label: "Match theme", pick: None, tile: app_theme(), draft }
            for group in THEME_GROUPS {
                div { class: "theme-group-label",
                    span { class: "theme-group-name", "{group.label}" }
                }
                for t in group.themes.iter().copied() {
                    IconRow {
                        label: settings::display_theme_name(t),
                        pick: Some(t.to_string()),
                        tile: ThemeConfig { name: t.to_string(), is_dark: icon_mode },
                        draft,
                    }
                }
            }
        }
    }
}
