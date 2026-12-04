//! Settings (the `config` screen): the `Appearance` and `Cards` lists side
//! by side on a wide window,
//! Themes as a side panel and Exceptions as a modal. The app's `App icon`
//! row is left out, since a browser has no app icon.

mod exceptions;
mod themes;

use components::{
    Button, ButtonVariant, DarkModeButton, IconButton, TOAST_NORMAL, ThemeConfig, icons,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::models::settings::{
    self as user_settings, FoilEffect, PipStyle, SwipeConfirmations,
};
use zwipe_core::http::contracts::user::HttpUpdateSettings;
use zwipe_ui::screens::config;
use zwipe_ui::telemetry::vocabulary::{ProfileScreen, Screen};

use crate::domain::settings::{self, RequestSeq};
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::hint_topic::{HintTopic, InfoButton};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::screens::config::exceptions::ExceptionsSheet;
pub(crate) use crate::inbound::screens::config::themes::{ThemesSheet, use_toggle_dark_mode};
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::session_store::SessionStore;

/// The update that changes only what `edit` sets.
fn update(edit: impl FnOnce(&mut HttpUpdateSettings)) -> HttpUpdateSettings {
    let mut request = HttpUpdateSettings {
        theme: None,
        dark_mode: None,
        exclude_universes_beyond: None,
        universes_beyond_exceptions: None,
        pip_style: None,
        swipe_confirmations: None,
        foil_effect: None,
    };
    edit(&mut request);
    request
}

/// The Settings screen. Theme and pips show at once from what this browser
/// has; the Universes Beyond controls wait for the account's settings,
/// and stay disabled for the visit if that load fails. Every toggle flips at
/// once, saves, and says what it did; a failure puts back the value from
/// before that click, and a reply overtaken by a newer click is ignored.
#[component]
pub fn Config() -> Element {
    telemetry::use_telemetry_screen(Screen::Profile(ProfileScreen::Settings));
    let theme: Signal<ThemeConfig> = use_context();
    let mut pip_style: Signal<PipStyle> = use_context();
    let mut session: Signal<Option<Session>> = use_context();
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
    let mut ub_loaded = use_signal(|| false);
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

    use_hook(move || {
        spawn(async move {
            if let Some(loaded) = authed
                .run_quiet("load_preferences", |c, s| async move {
                    c.fetch_settings(&s).await
                })
                .await
            {
                ub_hide.set(loaded.exclude_universes_beyond);
                ub_exceptions.set(loaded.universes_beyond_exceptions);
                ub_loaded.set(true);
                pip_style.set(loaded.pip_style);
                swipe_confirmations.set(loaded.swipe_confirmations);
                foil_effect.set(loaded.foil_effect);
            }
        });
    });

    let toggle_dark_mode = use_toggle_dark_mode();

    let mut pip_seq = use_signal(RequestSeq::default);
    let toggle_pips = move |_| {
        let prev = *pip_style.peek();
        let next = prev.toggled();
        pip_style.set(next);
        let mine = pip_seq.write().begin();
        let request = update(|r| r.pip_style = Some(next));
        spawn(async move {
            let saved = authed
                .try_run("update_preferences", |c, s| async move {
                    c.update_settings(request, &s).await
                })
                .await
                .ok()
                .map(|r| r.pip_style);
            let Some(shown) = settings::settle(*pip_seq.peek(), mine, saved, prev) else {
                return;
            };
            pip_style.set(shown);
            if saved.is_some() {
                let latest = session.peek().clone();
                if let Some(mut latest) = latest {
                    latest.settings.pip_style = shown;
                    SessionStore::browser().infallible_save(&latest);
                    session.set(Some(latest));
                }
                said.call(match shown {
                    PipStyle::Themed => "Pips in themed colors",
                    PipStyle::Classic => "Pips in classic colors",
                });
            }
        });
    };

    let mut foil_seq = use_signal(RequestSeq::default);
    let toggle_foil_effect = move |_| {
        let prev = *foil_effect.peek();
        let next = prev.toggled();
        foil_effect.set(next);
        let mine = foil_seq.write().begin();
        let request = update(|r| r.foil_effect = Some(next));
        spawn(async move {
            let saved = authed
                .try_run("update_preferences", |c, s| async move {
                    c.update_settings(request, &s).await
                })
                .await
                .ok()
                .map(|r| r.foil_effect);
            let Some(shown) = settings::settle(*foil_seq.peek(), mine, saved, prev) else {
                return;
            };
            foil_effect.set(shown);
            if saved.is_some() {
                let latest = session.peek().clone();
                if let Some(mut latest) = latest {
                    latest.settings.foil_effect = shown;
                    SessionStore::browser().infallible_save(&latest);
                    session.set(Some(latest));
                }
                said.call(match shown {
                    FoilEffect::On => "Foil effect on",
                    FoilEffect::Off => "Foil effect off",
                });
            }
        });
    };

    let mut ub_seq = use_signal(RequestSeq::default);
    let toggle_universes_beyond = move |_| {
        let prev = *ub_hide.peek();
        let next = !prev;
        ub_hide.set(next);
        let mine = ub_seq.write().begin();
        let request = update(|r| r.exclude_universes_beyond = Some(next));
        spawn(async move {
            let saved = authed
                .try_run("update_preferences", |c, s| async move {
                    c.update_settings(request, &s).await
                })
                .await
                .ok()
                .map(|r| r.exclude_universes_beyond);
            let Some(shown) = settings::settle(*ub_seq.peek(), mine, saved, prev) else {
                return;
            };
            ub_hide.set(shown);
            if saved.is_some() {
                said.call(if shown {
                    "Universes Beyond hidden"
                } else {
                    "Universes Beyond shown"
                });
            }
        });
    };

    let mut swipe_seq = use_signal(RequestSeq::default);
    let cycle_swipe_confirmations = move |_| {
        let prev = *swipe_confirmations.peek();
        let next = prev.next();
        swipe_confirmations.set(next);
        let mine = swipe_seq.write().begin();
        let request = update(|r| r.swipe_confirmations = Some(next));
        spawn(async move {
            let saved = authed
                .try_run("update_preferences", |c, s| async move {
                    c.update_settings(request, &s).await
                })
                .await
                .ok()
                .map(|r| r.swipe_confirmations);
            let Some(shown) = settings::settle(*swipe_seq.peek(), mine, saved, prev) else {
                return;
            };
            swipe_confirmations.set(shown);
            if saved.is_some() {
                let latest = session.peek().clone();
                if let Some(mut latest) = latest {
                    latest.settings.swipe_confirmations = shown;
                    SessionStore::browser().infallible_save(&latest);
                    session.set(Some(latest));
                }
                said.call(match shown {
                    SwipeConfirmations::Chip => "Swipes confirmed in a chip",
                    SwipeConfirmations::Toasts => "Swipes confirmed in toasts",
                    SwipeConfirmations::Off => "Swipe confirmations off",
                });
            }
        });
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
