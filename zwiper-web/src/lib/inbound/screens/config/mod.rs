//! Settings (the `config` screen): the shared `Appearance` and `Cards` lists in one column. The
//! theme is set from the nav's palette, whose Themes sheet lives here.
//! The app's `App icon` row is left out, since a browser has no app icon.

mod themes;

use components::{Exception, Font, LoadFailed, Loaded, SettingsLists, Shown};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::models::settings::{GameColors, UserSettings};
use zwipe_core::http::contracts::user::HttpUpdateSettings;
use zwipe_ui::screens::config;
use zwipe_ui::settings::{self, ExceptionPicks, SettingChange, Toggles};
use zwipe_ui::stores::parked::AddStackCache;
use zwipe_ui::telemetry::vocabulary::{ProfileScreen, Screen};

use crate::inbound::caches::{Load, UbFranchises};
use crate::inbound::card_stores::CardStores;
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
pub(crate) use crate::inbound::screens::config::themes::ThemesSheet;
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

/// What every Config toggle shares: the account to save through, the session to mirror into, and
/// each toggle's taps.
#[derive(Clone, Copy)]
struct Toggler {
    authed: Authed,
    session: Signal<Option<Session>>,
    toggles: Signal<Toggles>,
    /// Add's parked piles, which a setting that reshapes the search leaves stale.
    stacks: Signal<AddStackCache>,
}

impl Toggler {
    /// Shows `next` in `shown` at once and saves it as `change(next)`. The server's answer, read
    /// with `read`, settles the toggle; a failure puts back the value from before the tap, and a
    /// reply a newer tap overtook changes nothing.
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
            mut stacks,
        } = self;
        let sent = change(next);
        // Universes Beyond decides which cards a search serves, so the piles parked under the
        // old value go now, for an Add opened before the save lands, and again when it has.
        let reshapes_piles = matches!(sent, SettingChange::HideUniversesBeyond(_));
        if reshapes_piles {
            stacks.write().clear();
        }
        let Some(toggle) = sent.toggle() else {
            return;
        };
        let prev = *shown.peek();
        shown.set(next);
        let ticket = toggles.write().next_ticket(toggle);
        let request = HttpUpdateSettings::from(sent);
        spawn(async move {
            let reply = authed
                .try_run_saying(
                    "update_preferences",
                    |e| e.user_message_or(config::SAVE_FAILED),
                    |c, s| async move { c.update_settings(request, &s).await },
                )
                .await
                .ok();
            if reshapes_piles {
                stacks.write().clear();
            }
            let saved = reply.as_ref().map(read);
            let generation = toggles.peek().generation(toggle);
            let Some(value) = settings::settle(generation, ticket, saved, prev) else {
                return;
            };
            shown.set(value);
            if reply.is_some() && mirror == Mirror::Session {
                let latest = session.peek().clone();
                if let Some(mut latest) = latest {
                    change(value).apply(&mut latest.settings);
                    SessionStore::browser().infallible_save(&latest);
                    session.set(Some(latest));
                }
            }
        });
    }
}

/// What the stored session holds for one setting, or its default signed out.
fn from_session<T: Default>(session: Signal<Option<Session>>, read: fn(&UserSettings) -> T) -> T {
    session
        .peek()
        .as_ref()
        .map_or_default(|s| read(&s.settings))
}

/// The Settings screen. The lists' chips are ghosts while the account's settings load. If the
/// load fails, the rows show what this browser has under the failure and a Retry, with the
/// account's own settings off until a load lands. A chip saves at once; a failure puts back the
/// value from before that click, and a reply overtaken by a newer click is ignored. An exception
/// chip shows its click at once too, and the list goes out one save at a time, so quick clicks
/// reach the server in the order they were made.
#[component]
pub fn Config() -> Element {
    telemetry::use_telemetry_screen(Screen::Profile(ProfileScreen::Settings));
    let mut game_colors: Signal<GameColors> = use_context();
    let mut font: Signal<Font> = use_context();
    let session: Signal<Option<Session>> = use_context();
    let authed = use_authed();
    let hint_open = use_one_time_hint(OneTimeHint::Config);
    let client: Signal<ZwipeClient> = use_context();
    let franchises: UbFranchises = use_context();
    use_hook(move || franchises.ensure(client));
    let stores: CardStores = use_context();

    let mut ub_hint_open = use_signal(|| false);
    let mut ub_hide = use_signal(|| false);
    let mut ub_exceptions = use_signal(ExceptionPicks::default);
    let mut fetch = use_signal(|| config::Status::Loading);
    let mut foil_effect = use_signal(|| from_session(session, |s| s.foil_effect));

    let load = use_callback(move |()| {
        fetch.set(config::Status::Loading);
        spawn(async move {
            let Some(loaded) = authed
                .run_quiet("load_preferences", |c, s| async move {
                    c.fetch_settings(&s).await
                })
                .await
            else {
                fetch.set(config::Status::Failed);
                return;
            };
            ub_hide.set(loaded.exclude_universes_beyond);
            ub_exceptions
                .write()
                .load(loaded.universes_beyond_exceptions);
            fetch.set(config::Status::Loaded);
            game_colors.set(loaded.game_colors);
            foil_effect.set(loaded.foil_effect);
        });
    });
    use_hook(move || load.call(()));

    let toggler = Toggler {
        authed,
        session,
        toggles: use_signal(Toggles::default),
        stacks: stores.stacks,
    };
    let pick = move |change: SettingChange| match change {
        SettingChange::GameColors(next) => {
            toggler.flip(
                game_colors,
                next,
                SettingChange::GameColors,
                |s| s.game_colors,
                Mirror::Session,
            );
        }
        SettingChange::FoilEffect(next) => toggler.flip(
            foil_effect,
            next,
            SettingChange::FoilEffect,
            |s| s.foil_effect,
            Mirror::Session,
        ),
        SettingChange::HideUniversesBeyond(next) => toggler.flip(
            ub_hide,
            next,
            SettingChange::HideUniversesBeyond,
            |s| s.exclude_universes_beyond,
            Mirror::Nowhere,
        ),
        SettingChange::Theme { .. }
        | SettingChange::DarkMode { .. }
        | SettingChange::Exceptions(_) => {}
    };

    let toggle_exception = move |slug: String| {
        let Some(first) = ub_exceptions.write().toggle(&slug) else {
            return;
        };
        let mut stacks = stores.stacks;
        stacks.write().clear();
        spawn(async move {
            let mut next = Some(first);
            while let Some(slugs) = next {
                let request = HttpUpdateSettings::from(SettingChange::Exceptions(slugs));
                let reply = authed
                    .try_run_saying(
                        "update_preferences",
                        |e| e.user_message_or(config::SAVE_FAILED),
                        |c, s| async move { c.update_settings(request, &s).await },
                    )
                    .await
                    .ok()
                    .map(|saved| saved.universes_beyond_exceptions);
                next = ub_exceptions.write().settle(reply);
            }
            stacks.write().clear();
        });
    };

    // Served, not compiled, and already sorted by the server. The row's chips stay ghosts while
    // the list loads.
    let franchises_failed = matches!(*franchises.0.read(), Load::Failed);
    let picks = ub_exceptions.read();
    let exceptions: Vec<Exception> = franchises.0.read().loaded().map_or_default(|offered| {
        offered
            .iter()
            .map(|franchise| Exception {
                slug: franchise.slug.clone(),
                name: franchise.name.clone(),
                picked: picks.shown().contains(&franchise.slug),
            })
            .collect()
    });
    drop(picks);
    let shown = Shown {
        game_colors: game_colors(),
        foil: foil_effect(),
        hide_universes_beyond: ub_hide(),
        exceptions,
    };
    let loaded = match fetch() {
        config::Status::Loading => Loaded::Waiting,
        config::Status::Failed => Loaded::Failed,
        config::Status::Loaded => Loaded::Yes,
    };

    rsx! {
        ScreenFrame {
            title: config::TITLE,
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            div { class: "screen-content content-enter",
                if loaded == Loaded::Failed {
                    LoadFailed {
                        message: config::LOAD_FAILED,
                        on_retry: move |()| load.call(()),
                        class: "settings-load-failed",
                    }
                }
                SettingsLists {
                    shown,
                    loaded,
                    on_pick: pick,
                    font: font(),
                    on_font: move |face| font.set(face),
                    on_exception: toggle_exception,
                    on_exceptions_hint: move |()| ub_hint_open.set(true),
                    on_retry_exceptions: franchises_failed
                        .then(|| EventHandler::new(move |()| franchises.ensure(client))),
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::Config, open: hint_open }
        OneTimeHintDialog { hint: OneTimeHint::UniversesBeyondExceptions, open: ub_hint_open }
    }
}
