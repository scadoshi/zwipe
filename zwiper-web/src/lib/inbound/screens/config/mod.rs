//! Settings (the `config` screen): the `Appearance` and `Cards` lists side
//! by side on a wide window,
//! Themes as a side panel and Exceptions as a modal. The app's `App icon`
//! row is left out, since a browser has no app icon.

mod exceptions;
mod themes;

use components::{
    Button, ButtonVariant, DarkModeButton, IconButton, LoadFailed, TOAST_NORMAL, ThemeConfig, icons,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::models::settings::{self as user_settings, PipStyle, UserSettings};
use zwipe_core::http::contracts::user::HttpUpdateSettings;
use zwipe_ui::screens::config;
use zwipe_ui::settings::{self, SettingChange, Toggles};
use zwipe_ui::telemetry::vocabulary::{ProfileScreen, Screen};

use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::ghost::{
    GhostButton, GhostHint, GhostIconButton, GhostList, GhostText,
};
use crate::inbound::chrome::hint_topic::{HintTopic, InfoButton};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::screens::config::exceptions::ExceptionsSheet;
pub(crate) use crate::inbound::screens::config::themes::{ThemesSheet, use_toggle_dark_mode};
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::session_store::SessionStore;

/// Whether a saved toggle is also written into the stored session, for the settings the rest of
/// the web reads from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mirror {
    /// Written into the session and saved with it.
    Session,
    /// Kept on the server only.
    Nowhere,
}

/// What every Config toggle shares: the account to save through, the session to mirror into, each
/// toggle's taps, and the toast that says what a save did.
#[derive(Clone, Copy)]
struct Toggler {
    authed: Authed,
    session: Signal<Option<Session>>,
    toggles: Signal<Toggles>,
    said: Callback<&'static str>,
}

impl Toggler {
    /// Shows `next` in `shown` at once and saves it as `change(next)`. The server's answer, read
    /// with `read`, settles the toggle; a failure puts back the value from before the tap, and a
    /// reply a newer tap overtook changes nothing. A save says what it did.
    fn flip<T: Copy + 'static>(
        self,
        mut shown: Signal<T>,
        next: T,
        change: fn(T) -> SettingChange,
        read: fn(&UserSettings) -> T,
        mirror: Mirror,
    ) {
        let Self {
            authed,
            mut session,
            mut toggles,
            said,
        } = self;
        let sent = change(next);
        let Some(toggle) = sent.toggle() else {
            return;
        };
        let prev = *shown.peek();
        shown.set(next);
        let ticket = toggles.write().next_ticket(toggle);
        let request = HttpUpdateSettings::from(sent.clone());
        spawn(async move {
            let reply = authed
                .try_run("update_preferences", |c, s| async move {
                    c.update_settings(request, &s).await
                })
                .await
                .ok();
            let saved = reply.as_ref().map(read);
            let generation = toggles.peek().generation(toggle);
            let Some(value) = settings::settle(generation, ticket, saved, prev) else {
                return;
            };
            shown.set(value);
            let Some(reply) = reply else {
                return;
            };
            if mirror == Mirror::Session {
                let latest = session.peek().clone();
                if let Some(mut latest) = latest {
                    change(value).apply(&mut latest.settings);
                    SessionStore::browser().infallible_save(&latest);
                    session.set(Some(latest));
                }
            }
            if let Some(message) = sent.saved_message(&reply) {
                said.call(message);
            }
        });
    }
}

/// The Settings screen. Ghosts stand in while the account's settings load. If
/// the load fails, the rows show what this browser has under the failure and a
/// Retry, with the Universes Beyond controls disabled until a load lands. Every toggle flips at
/// once, saves, and says what it did; a failure puts back the value from
/// before that click, and a reply overtaken by a newer click is ignored.
#[component]
pub fn Config() -> Element {
    telemetry::use_telemetry_screen(Screen::Profile(ProfileScreen::Settings));
    let theme: Signal<ThemeConfig> = use_context();
    let mut pip_style: Signal<PipStyle> = use_context();
    let session: Signal<Option<Session>> = use_context();
    let authed = use_authed();
    let toast = use_toast();
    let hint_open = use_one_time_hint(OneTimeHint::Config);

    let said = use_callback(move |what: &'static str| {
        toast.success(
            what.to_string(),
            ToastOptions::default().duration(TOAST_NORMAL),
        );
    });

    let mut themes_open = use_signal(|| false);
    let mut exceptions_open = use_signal(|| false);
    let mut ub_hint_open = use_signal(|| false);
    let mut ub_hide = use_signal(|| false);
    let mut ub_exceptions: Signal<Vec<String>> = use_signal(Vec::new);
    let mut fetch = use_signal(|| Fetch::Loading);
    let mut swipe_confirmations = use_signal(|| {
        session
            .peek()
            .as_ref()
            .map_or_default(|s| s.settings.swipe_confirmations)
    });
    let mut foil_effect = use_signal(|| {
        session
            .peek()
            .as_ref()
            .map_or_default(|s| s.settings.foil_effect)
    });
    let mut swipe_style = use_signal(|| {
        session
            .peek()
            .as_ref()
            .map_or_default(|s| s.settings.swipe_style)
    });

    let load = use_callback(move |()| {
        fetch.set(Fetch::Loading);
        spawn(async move {
            let Some(loaded) = authed
                .run_quiet("load_preferences", |c, s| async move {
                    c.fetch_settings(&s).await
                })
                .await
            else {
                fetch.set(Fetch::Failed);
                return;
            };
            ub_hide.set(loaded.exclude_universes_beyond);
            ub_exceptions.set(loaded.universes_beyond_exceptions);
            fetch.set(Fetch::Loaded);
            pip_style.set(loaded.pip_style);
            swipe_confirmations.set(loaded.swipe_confirmations);
            foil_effect.set(loaded.foil_effect);
            swipe_style.set(loaded.swipe_style);
        });
    });
    use_hook(move || load.call(()));
    let ub_loaded = move || fetch().landed();

    let toggle_dark_mode = use_toggle_dark_mode();

    let toggler = Toggler {
        authed,
        session,
        toggles: use_signal(Toggles::default),
        said,
    };
    let toggle_pips = move |_| {
        let next = pip_style.peek().toggled();
        toggler.flip(
            pip_style,
            next,
            SettingChange::Pips,
            |s| s.pip_style,
            Mirror::Session,
        );
    };
    let toggle_foil_effect = move |_| {
        let next = foil_effect.peek().toggled();
        toggler.flip(
            foil_effect,
            next,
            SettingChange::FoilEffect,
            |s| s.foil_effect,
            Mirror::Session,
        );
    };
    let toggle_swipe_style = move |_| {
        let next = swipe_style.peek().toggled();
        toggler.flip(
            swipe_style,
            next,
            SettingChange::SwipeStyle,
            |s| s.swipe_style,
            Mirror::Session,
        );
    };
    let toggle_universes_beyond = move |_| {
        let next = !*ub_hide.peek();
        toggler.flip(
            ub_hide,
            next,
            SettingChange::HideUniversesBeyond,
            |s| s.exclude_universes_beyond,
            Mirror::Nowhere,
        );
    };
    let cycle_swipe_confirmations = move |_| {
        let next = swipe_confirmations.peek().next();
        toggler.flip(
            swipe_confirmations,
            next,
            SettingChange::SwipeConfirmations,
            |s| s.swipe_confirmations,
            Mirror::Session,
        );
    };

    let names = settings::exception_names(&ub_exceptions());

    rsx! {
        ScreenFrame {
            title: config::TITLE,
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            div { class: "screen-content content-enter",
                if fetch().ghosts() {
                    SettingsGhost {}
                } else {
                    if fetch().failed() {
                        LoadFailed {
                            message: config::LOAD_FAILED,
                            on_retry: move |()| load.call(()),
                            class: "settings-load-failed",
                        }
                    }
                    div { class: "settings-sections web-settings-pair",
                        div { class: "settings-list",
                            div { class: "settings-list-header",
                                span { class: "settings-list-title", "Appearance" }
                            }
                            div { class: "settings-row",
                                RowLabel { label: "Theme", topic: HintTopic::Theme }
                                div { class: "settings-row-value",
                                    span { {user_settings::display_theme_name(&theme().name)} }
                                    DarkModeButton { is_dark: theme().is_dark, onclick: move |_| toggle_dark_mode.call(()) }
                                    IconButton {
                                        label: config::CHANGE_THEME,
                                        path: icons::PENCIL,
                                        onclick: move |_| themes_open.set(true),
                                    }
                                }
                            }
                            div { class: "settings-row",
                                RowLabel { label: "Pips", topic: HintTopic::Pips }
                                div { class: "settings-row-value",
                                    Button {
                                        variant: ButtonVariant::Action,
                                        onclick: toggle_pips,
                                        match pip_style() {
                                            PipStyle::Themed => "Themed",
                                            PipStyle::Classic => "Classic",
                                        }
                                    }
                                }
                            }
                            div { class: "settings-row",
                                RowLabel { label: config::FOIL_EFFECT, topic: HintTopic::FoilEffect }
                                div { class: "settings-row-value",
                                    Button {
                                        variant: ButtonVariant::Action,
                                        onclick: toggle_foil_effect,
                                        {config::foil_effect_label(foil_effect())}
                                    }
                                }
                            }
                        }
                        div { class: "settings-list",
                            div { class: "settings-list-header",
                                span { class: "settings-list-title", "Cards" }
                            }
                            div { class: "settings-row",
                                RowLabel { label: config::SWIPE_STYLE, topic: HintTopic::SwipeStyle }
                                div { class: "settings-row-value",
                                    Button {
                                        variant: ButtonVariant::Action,
                                        onclick: toggle_swipe_style,
                                        {config::swipe_style_label(swipe_style())}
                                    }
                                }
                            }
                            div { class: "settings-row",
                                RowLabel { label: config::SWIPE_CONFIRMATIONS, topic: HintTopic::SwipeConfirmations }
                                div { class: "settings-row-value",
                                    Button {
                                        variant: ButtonVariant::Action,
                                        onclick: cycle_swipe_confirmations,
                                        {config::swipe_confirmations_label(swipe_confirmations())}
                                    }
                                }
                            }
                            div { class: "settings-row",
                                RowLabel { label: "Universes Beyond", topic: HintTopic::UniversesBeyond }
                                div { class: "settings-row-value",
                                    Button {
                                        variant: ButtonVariant::Action,
                                        disabled: !ub_loaded(),
                                        onclick: toggle_universes_beyond,
                                        if ub_hide() { "Hide" } else { "Show" }
                                    }
                                }
                            }
                            div {
                                class: if ub_hide() { "settings-row ub-exceptions-row" } else { "settings-row ub-exceptions-row ub-chips-disabled" },
                                span { style: "display:flex;align-items:center;",
                                    span { class: "settings-row-label", "Exceptions" }
                                    button {
                                        class: "info-button",
                                        r#type: "button",
                                        "aria-label": "What is this?",
                                        onclick: move |event| {
                                            event.stop_propagation();
                                            ub_hint_open.set(true);
                                        },
                                        "?"
                                    }
                                }
                                div { class: "settings-row-value",
                                    IconButton {
                                        label: config::CHANGE_EXCEPTIONS,
                                        path: icons::PENCIL,
                                        disabled: !ub_loaded() || !ub_hide(),
                                        onclick: move |_| exceptions_open.set(true),
                                    }
                                }
                                if !names.is_empty() {
                                    div { class: "ub-exception-chips",
                                        for (i , name) in names.into_iter().enumerate() {
                                            span {
                                                key: "{name}",
                                                class: "stat-chip stat-chip-muted ub-exception-chip chip-in",
                                                style: "animation-delay: {i.saturating_mul(45)}ms",
                                                "{name}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::Config, open: hint_open }
        OneTimeHintDialog { hint: OneTimeHint::UniversesBeyondExceptions, open: ub_hint_open }
        ThemesSheet { open: themes_open }
        ExceptionsSheet {
            open: exceptions_open,
            exceptions: ub_exceptions,
            hint_open: ub_hint_open,
        }
    }
}

/// The account's settings fetch as its last reply left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fetch {
    /// In flight; ghosts stand in for the lists.
    Loading,
    /// Failed; the lists show under the failure and its Retry.
    Failed,
    /// Landed.
    Loaded,
}

impl Fetch {
    /// Whether ghosts stand in for the lists: only while the fetch is in flight.
    fn ghosts(self) -> bool {
        self == Self::Loading
    }

    /// Whether the failure and its Retry show over the lists.
    fn failed(self) -> bool {
        self == Self::Failed
    }

    /// Whether the account's settings landed, which the Universes Beyond controls need.
    fn landed(self) -> bool {
        self == Self::Loaded
    }
}

/// Both lists while the settings load, each row's label, `?` and controls as ghosts in their own
/// boxes, so nothing moves when the settings land.
#[component]
fn SettingsGhost() -> Element {
    rsx! {
        div { class: "settings-sections web-settings-pair",
            GhostList { chars: 10,
                GhostRow { label: 5,
                    GhostText { chars: 8 }
                    GhostIconButton {}
                    GhostIconButton {}
                }
                GhostRow { label: 4, GhostButton { chars: 7 } }
                GhostRow { label: 11, GhostButton { chars: 2 } }
            }
            GhostList { chars: 5,
                GhostRow { label: 11, GhostButton { chars: 7 } }
                GhostRow { label: 19, GhostButton { chars: 5 } }
                GhostRow { label: 16, GhostButton { chars: 4 } }
                GhostRow { label: 10, GhostIconButton {} }
            }
        }
    }
}

/// A settings row while it loads: its label `label` wide and its `?`, then `children`.
#[component]
fn GhostRow(label: u8, children: Element) -> Element {
    rsx! {
        div { class: "settings-row",
            span { style: "display:flex;align-items:center;",
                span { class: "settings-row-label", GhostText { chars: label } }
                GhostHint {}
            }
            div { class: "settings-row-value", {children} }
        }
    }
}

/// A row label with its `?`.
#[component]
fn RowLabel(label: String, topic: HintTopic) -> Element {
    rsx! {
        span { style: "display:flex;align-items:center;",
            span { class: "settings-row-label", "{label}" }
            InfoButton { topic }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Fetch;

    #[test]
    fn a_failed_load_shows_the_lists_with_a_retry_not_ghosts() {
        assert!(!Fetch::Failed.ghosts());
        assert!(Fetch::Failed.failed());
        assert!(!Fetch::Failed.landed(), "Universes Beyond stays off");
    }

    #[test]
    fn ghosts_stand_in_only_while_the_load_is_in_flight() {
        assert!(Fetch::Loading.ghosts());
        assert!(!Fetch::Loading.failed());
        assert!(!Fetch::Loaded.ghosts());
        assert!(!Fetch::Loaded.failed());
        assert!(Fetch::Loaded.landed());
    }
}
