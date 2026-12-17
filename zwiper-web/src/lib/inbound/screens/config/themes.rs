//! The Themes sheet, a side panel on a wide window so the preview repaints
//! the page beside it, and the dark mode toggle. The main menu's theme pair
//! draws both, so the menu and the Theme row save through one path. Signed
//! out, a pick is kept on this device (the root stores every theme change)
//! and a profile's theme takes over at login.

use components::keys::{self, ShortcutsList};
use components::{ModeSwitch, SheetFrame, SheetWide, ThemeConfig, ThemeSheet};
use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::user::HttpUpdateSettings;
use zwipe_ui::generation::Generation;
use zwipe_ui::settings::{self, SettingChange};
use zwipe_ui::shortcuts;

use crate::inbound::chrome::authed::use_authed;
use crate::outbound::theme_store::ThemeStore;

/// Flips Dark/Light at once and saves it, with no toast, since the page
/// repaints; a failure puts back the mode from before the click, and a
/// reply overtaken by a newer click is ignored. A theme with no light mode
/// stays dark, with nothing saved.
pub(crate) fn use_toggle_dark_mode() -> Callback<()> {
    let mut theme: Signal<ThemeConfig> = use_context();
    let session: Signal<Option<Session>> = use_context();
    let authed = use_authed();
    let mut dark_taps = use_signal(Generation::default);
    use_callback(move |()| {
        let prev = theme.peek().clone();
        let next = ThemeConfig {
            name: prev.name.clone(),
            is_dark: !prev.is_dark,
        }
        .in_supported_mode();
        if next == prev {
            return;
        }
        ThemeStore::browser().save(&next);
        theme.set(next.clone());
        if !signed_in(session) {
            return;
        }
        let mine = dark_taps.write().next_ticket();
        let request = HttpUpdateSettings::from(SettingChange::DarkMode {
            theme: next.name,
            dark_mode: next.is_dark,
        });
        spawn(async move {
            let reply = authed
                .try_run("update_preferences", |c, s| async move {
                    c.update_settings(request, &s).await
                })
                .await
                .ok();
            let synced = reply.is_some();
            let saved = reply.map(|r| components::theme_from_settings(&r));
            let Some(shown) = settings::settle(*dark_taps.peek(), mine, saved, prev) else {
                return;
            };
            if synced {
                ThemeStore::browser().save_synced(&shown);
            }
            theme.set(shown);
        });
    })
}

/// The kit's theme sheet, saving a kept pick to the account. A click
/// previews a row. On a computer the arrows and `h` `j` `k` `l` move focus
/// through the rows and Enter picks the focused one (the kit's theme cursor);
/// elsewhere the arrows move the preview. Esc is `Back`. A kept pick says nothing, since the
/// page already shows it; a failed save toasts and leaves the preview
/// applied, as the app does, and a discarded pick wipes back out.
#[component]
pub(crate) fn ThemesSheet(open: Signal<bool>) -> Element {
    let mut theme: Signal<ThemeConfig> = use_context();
    let session: Signal<Option<Session>> = use_context();
    let authed = use_authed();
    let toggle = use_toggle_dark_mode();
    // The sheet and its mode switch follow the theme the shell shows, which the wipe moves
    // inside its sweep, so they change with the page.
    let shown: ReadSignal<ThemeConfig> = try_use_context::<components::ThemeFollow>()
        .map_or_else(|| theme.into(), |follow| follow.shown.into());
    let is_dark = shown.read().is_dark;
    let dark_only = shown.read().is_dark_only();

    let save = move |picked: ThemeConfig| {
        ThemeStore::browser().save(&picked);
        if !signed_in(session) {
            theme.set(picked);
            return;
        }
        let request = HttpUpdateSettings::from(SettingChange::Theme {
            theme: picked.name,
            dark_mode: picked.is_dark,
        });
        spawn(async move {
            if let Some(settings) = authed
                .run("update_preferences", |c, s| async move {
                    c.update_settings(request, &s).await
                })
                .await
            {
                let saved = components::theme_from_settings(&settings);
                ThemeStore::browser().save_synced(&saved);
                theme.set(saved);
            }
        });
    };

    rsx! {
        if open() {
            ThemesShortcuts {}
        }
        div { class: "web-theme-sheet",
            SheetFrame { wide: SheetWide::Drawer,
                ThemeSheet {
                    open,
                    theme,
                    shown,
                    on_save: save,
                    trailing: rsx! { ModeSwitch { is_dark, dark_only, on_toggle: toggle } },
                }
            }
        }
    }
}

/// Offers the theme sheet's own keys to the shortcuts sheet while it is mounted, so Shift+H over
/// an open theme sheet lists them rather than the page's.
#[component]
fn ThemesShortcuts() -> Element {
    keys::use_offer_shortcuts(ShortcutsList {
        groups: shortcuts::themes_groups(),
        note: None,
        claims_steps: false,
    });
    rsx! {}
}

/// Whether a live session is on, so a theme pick saves to the profile.
fn signed_in(session: Signal<Option<Session>>) -> bool {
    session.peek().as_ref().is_some_and(|s| !s.is_expired())
}
