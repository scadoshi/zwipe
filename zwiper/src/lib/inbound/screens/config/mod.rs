//! Config screen and its sheet: how the app looks (game colors, app icon) and
//! which cards it serves (Universes Beyond and its exceptions). The theme is
//! set from the menu's palette.

/// App icon bottom sheet.
pub mod app_icon_sheet;

use app_icon_sheet::AppIconSheet;
use components::{
    DarkModeButton, Exception, Font, IconButton, LoadFailed, Loaded, SettingRow, SettingsLists,
    Shown, ThemeConfig, ToastOptions, Toasts, icons, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::domain::user::settings::{GameColors, UserSettings};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::config::{self as model, Action, Destination, Effect, Sheet, State, Status};
use zwipe_ui::settings::SettingChange;
use zwipe_ui::stores::catalog::Kind;

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::OneTimeHintDialog;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::vocabulary::{ProfileScreen, Screen};
use crate::inbound::components::{hint_dialog, theme_save, ui_toast};
use crate::inbound::screens::deck::card::components::add_stack_cache::AddStackCache;
use crate::outbound::session::Persist;
use crate::outbound::{app_icon, font_store};

/// The toast when the OS turns down an app icon change.
pub(crate) const APP_ICON_FAILED: &str = "Couldn't change the app icon";

/// Config's model with the handles that perform its effects. Copy, so every
/// handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    game_colors: Signal<GameColors>,
    config_hint_open: Signal<bool>,
    ub_hint_open: Signal<bool>,
    stack_cache: AddStackCache,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let Self {
            navigator,
            toast,
            authed,
            session,
            client,
            mut game_colors,
            ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => {
                let open = match hint {
                    OneTimeHint::UniversesBeyondExceptions => self.ub_hint_open,
                    OneTimeHint::FirstLogin
                    | OneTimeHint::Profile
                    | OneTimeHint::Config
                    | OneTimeHint::DeckList
                    | OneTimeHint::CreateDeck
                    | OneTimeHint::EditDeck
                    | OneTimeHint::FirstDeck
                    | OneTimeHint::DeckCards
                    | OneTimeHint::AddDeckCards
                    | OneTimeHint::RemoveDeckCards
                    | OneTimeHint::Filter
                    | OneTimeHint::Import
                    | OneTimeHint::Export
                    | OneTimeHint::OracleTagDictionary
                    | OneTimeHint::OtagExamples
                    | OneTimeHint::CommanderMaybeboard
                    | OneTimeHint::SuggestedCommanders
                    | OneTimeHint::Activity
                    | OneTimeHint::Commanders
                    | OneTimeHint::SetList
                    | OneTimeHint::SwipeSelect => self.config_hint_open,
                };
                hint_dialog::open_and_record_hint(hint.key(), session, client, open);
            }
            Effect::FetchSettings(ticket) => {
                spawn(async move {
                    // Quiet on failure: the screen says it with a Retry, and the
                    // failure still reaches telemetry through the facade.
                    let reply = authed
                        .run_quiet("load_preferences", |c, s| async move {
                            c.fetch_settings(&s).await
                        })
                        .await;
                    self.dispatch(match reply {
                        Some(settings) => Action::Loaded {
                            ticket,
                            settings: Box::new(settings),
                        },
                        None => Action::Failed { ticket },
                    });
                });
            }
            Effect::Save { ticket, change } => {
                // Add's parked piles hold cards picked under the old Universes Beyond setting,
                // so a change drops them: now for an Add opened before the save lands, and when
                // the reply does for one opened while it was out.
                let reshapes_piles = matches!(
                    change,
                    SettingChange::HideUniversesBeyond(_) | SettingChange::Exceptions(_)
                );
                let stack_cache = self.stack_cache;
                if reshapes_piles {
                    let mut cache = stack_cache;
                    cache.clear();
                }
                theme_save::save(authed, session, ticket, change, move |action| {
                    if reshapes_piles {
                        let mut cache = stack_cache;
                        cache.clear();
                    }
                    self.dispatch(action);
                });
            }
            // Config sends no theme change: the menu's palette owns the theme. The Themes sheet
            // is the menu's too, which drives a model of its own.
            Effect::ShowTheme(_) | Effect::ThemeSaved(_) | Effect::OpenSheet(Sheet::Themes) => {}
            Effect::ShowGameColors(style) => game_colors.set(style),
            Effect::GameColorsSaved(style) => {
                game_colors.set(style);
                // The stored session keeps the saved style so the next launch opens with it.
                keep_in_session(session, |s| s.game_colors = style);
            }
            // The stored session keeps it, where the app shell's lifted cards and the swipe
            // stacks read it.
            Effect::FoilEffectSaved(value) => keep_in_session(session, |s| s.foil_effect = value),
            Effect::Navigate(Destination::Previous) => navigator.go_back(),
            Effect::Toast(raised) => ui_toast::raise(toast, raised),
        }
    }
}

/// Writes a saved setting into the stored session and saves it.
fn keep_in_session(mut session: Signal<Option<Session>>, write: impl FnOnce(&mut UserSettings)) {
    let current = session.peek().clone();
    if let Some(mut current) = current {
        write(&mut current.settings);
        current.infallible_save();
        session.set(Some(current));
    }
}

/// Config screen: the account's appearance and card settings. Game colors and
/// Universes Beyond save through the settings API; the app icon is a device
/// setting and only shows where the platform supports it.
///
/// If the settings fail to load, the failure and a Retry sit over the lists,
/// with the account's own settings off until a load lands.
///
/// What the screen knows and does is `zwipe_ui::screens::config`; this file
/// performs its effects. The app icon row is the app's own.
#[component]
pub fn Config() -> Element {
    let game_colors: Signal<GameColors> = use_context();
    let mut font: Signal<Font> = use_context();
    let toast = use_toast();

    let mut app_icon_open = use_signal(|| false);
    let mut app_icon_theme = use_signal(app_icon::current);
    let app_icon_follows = use_signal(app_icon::follows_theme);

    let driver = Driver {
        model: use_signal(State::new),
        navigator: use_navigator(),
        toast,
        authed: use_authed(Screen::Profile(ProfileScreen::Settings)),
        session: use_context(),
        client: use_context(),
        game_colors,
        // Config explainer: auto-opens on this user's first visit, the "?" by
        // the title reopens it.
        config_hint_open: use_signal(|| false),
        // Exceptions explainer, which the row's "?" opens.
        ub_hint_open: use_signal(|| false),
        stack_cache: use_context(),
    };
    let mut config_hint_open = driver.config_hint_open;
    let mut ub_hint_open = driver.ub_hint_open;
    use_hook(move || driver.dispatch(Action::Load));

    // Server-driven franchise catalog; no compiled fallback. A failed fetch
    // says so in the row with Retry: a chip writes a setting, so it needs the
    // server regardless of what it could draw.
    let cache: CatalogCache = use_context();
    use_effect(move || cache.ensure(&[Kind::UbFranchises], driver.client));

    // The home-screen icon's own mode, apart from the app's. A theme with no light mode keeps
    // its dark icon.
    let toggle_app_icon_dark = move |_| {
        let prev = app_icon_theme.read().clone();
        let next = ThemeConfig {
            name: prev.name.clone(),
            is_dark: !prev.is_dark,
        }
        .in_supported_mode();
        if next == prev {
            return;
        }
        match app_icon::set(&next) {
            Ok(()) => app_icon_theme.set(next),
            Err(e) => {
                tracing::error!("failed to set app icon: {e}");
                toast.error(
                    components::carry_title(APP_ICON_FAILED),
                    ToastOptions::default(),
                );
            }
        }
    };

    let franchises_failed = cache.0.read().ub_franchises.answer() == Some(None);
    let state = driver.model.read();
    let shown = Shown {
        game_colors: game_colors(),
        foil: state.foil_effect(),
        hide_universes_beyond: state.hides_universes_beyond(),
        // Served, not compiled: a new crossover release becomes selectable
        // on a deploy. Already sorted by the server.
        exceptions: cache
            .0
            .read()
            .ub_franchises
            .ready()
            .map_or_default(|offered| {
                offered
                    .iter()
                    .map(|franchise| Exception {
                        slug: franchise.slug.clone(),
                        name: franchise.name.clone(),
                        picked: state.exceptions().contains(&franchise.slug),
                    })
                    .collect()
            }),
    };
    let loaded = match state.status() {
        Status::Loading => Loaded::Waiting,
        Status::Failed => Loaded::Failed,
        Status::Loaded => Loaded::Yes,
    };
    drop(state);

    let app_icon_row = app_icon::SUPPORTED.then(|| {
        rsx! {
            SettingRow { label: model::APP_ICON, topic: HintTopic::AppIcon,
                div { class: "settings-row-value",
                    if app_icon_follows() {
                        span { "Matches theme" }
                    } else {
                        span { { user::settings::display_theme_name(&app_icon_theme().name) } }
                        DarkModeButton {
                            is_dark: app_icon_theme().is_dark,
                            dark_only: app_icon_theme().is_dark_only(),
                            onclick: toggle_app_icon_dark,
                        }
                    }
                    IconButton {
                        label: model::CHANGE_APP_ICON,
                        path: icons::PENCIL,
                        onclick: move |_| app_icon_open.set(true),
                    }
                }
            }
        }
    });

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: move |()| driver.dispatch(Action::Back),
                title: model::TITLE,
                on_hint: move |()| config_hint_open.set(true),
            }
            OneTimeHintDialog { open: config_hint_open, hint: OneTimeHint::Config }
            div { class: "screen-content content-enter",
                if loaded == Loaded::Failed {
                    LoadFailed {
                        message: model::LOAD_FAILED,
                        on_retry: move |()| driver.dispatch(Action::Load),
                        class: "settings-load-failed",
                    }
                }
                SettingsLists {
                    shown,
                    loaded,
                    on_pick: move |change| {
                        driver.dispatch(if let SettingChange::GameColors(picked) = change {
                            Action::PickGameColors { shown: *game_colors.peek(), picked }
                        } else {
                            Action::Pick(change)
                        });
                    },
                    font: font(),
                    on_font: move |face| {
                        font.set(face);
                        font_store::infallible_save(face);
                    },
                    on_exception: move |slug| driver.dispatch(Action::ToggleException(slug)),
                    on_exceptions_hint: move |()| ub_hint_open.set(true),
                    on_retry_exceptions: franchises_failed
                        .then(|| {
                            EventHandler::new(move |()| {
                                cache.ensure(&[Kind::UbFranchises], driver.client);
                            })
                        }),
                    app_icon: app_icon_row,
                }
            }
            AppIconSheet { open: app_icon_open, icon: app_icon_theme, follows: app_icon_follows }
            OneTimeHintDialog { open: ub_hint_open, hint: OneTimeHint::UniversesBeyondExceptions }
        }
    }
}
