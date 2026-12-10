//! The account's settings fetched and applied: the game colors, the swipe
//! confirmations, the foil effect and the swipe style as they are, and the theme by
//! [`zwipe_ui::theme_sync::reconcile`], so the latest choice wins between
//! this device and the server. Home runs it as it loads, and the root
//! each time the app comes back to the foreground, so a theme chosen on
//! another device shows without waiting for Home.
//!
//! A change the app died before saving goes first (see
//! [`zwipe_ui::pending_settings`]): its reply stands in for the fetch, and
//! while it cannot go up the device keeps showing it and takes nothing from
//! the server.

use components::ThemeConfig;
use dioxus::prelude::*;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::models::settings::{GameColors, UserSettings};
use zwipe_core::http::contracts::user::HttpUpdateSettings;
use zwipe_ui::theme_sync::{ThemeSync, reconcile};

use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::outbound::session::Persist;
use crate::outbound::{app_icon, pending_settings_store, theme_store};

/// Fetches the settings and applies them, when a session is held. It waits
/// for a usable access token first. A failure logs and changes nothing.
pub fn sync_settings(
    mut session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    mut theme: Signal<ThemeConfig>,
    mut game_colors: Signal<GameColors>,
) {
    if session.peek().is_none() {
        return;
    }
    spawn(async move {
        let current = match session.ensure_fresh(client).await {
            Ok(current) => current,
            Err(e) => {
                tracing::warn!("settings fetch skipped: {e}");
                return;
            }
        };
        let http = client.peek().clone();
        let resent = match pending_settings_store::load().and_then(|p| p.of(current.user.id)) {
            None => None,
            Some(pending) => match http.update_settings(pending.update(), &current).await {
                Ok(saved) => {
                    pending_settings_store::store(None);
                    Some(saved)
                }
                // The server refuses the change itself: drop it rather than
                // send it on every launch.
                Err(e @ (ClientError::BadRequest(_) | ClientError::UnprocessableEntity(_))) => {
                    tracing::warn!("pending settings refused; dropped: {e}");
                    pending_settings_store::store(None);
                    None
                }
                Err(e) => {
                    tracing::warn!("pending settings not sent; kept: {e}");
                    return;
                }
            },
        };
        let settings = match resent {
            Some(saved) => saved,
            None => match http.fetch_settings(&current).await {
                Ok(settings) => settings,
                Err(e) => {
                    tracing::warn!("settings fetch failed: {e}");
                    return;
                }
            },
        };
        game_colors.set(settings.game_colors);
        let held = session.peek().clone();
        if let Some(mut held) = held
            && take_session_reads(&mut held.settings, &settings)
        {
            held.infallible_save();
            session.set(Some(held));
        }
        let fetched = components::theme_from_settings(&settings);
        let shown = theme.peek().clone();
        match reconcile(&shown, theme_store::load_server_seen().as_ref(), &fetched) {
            ThemeSync::Keep => theme_store::save_server_seen(&fetched),
            ThemeSync::Apply(newer) => {
                theme_store::save_server_seen(&newer);
                app_icon::follow(&newer);
                theme.set(newer);
            }
            ThemeSync::Push(newer) => {
                let request = HttpUpdateSettings {
                    theme: Some(newer.name.clone()),
                    dark_mode: Some(newer.is_dark),
                    exclude_universes_beyond: None,
                    universes_beyond_exceptions: None,
                    game_colors: None,
                    swipe_confirmations: None,
                    foil_effect: None,
                    swipe_style: None,
                };
                match http.update_settings(request, &current).await {
                    Ok(saved) => {
                        theme_store::save_server_seen(&components::theme_from_settings(&saved));
                    }
                    Err(e) => tracing::warn!("theme push failed: {e}"),
                }
            }
        }
    });
}

/// Copies into `held` the fetched choices the app reads from the stored
/// session (swipe confirmations, the foil effect and the swipe style), so a
/// choice made on another device takes effect here. Whether any changed.
fn take_session_reads(held: &mut UserSettings, fetched: &UserSettings) -> bool {
    let changed = held.swipe_confirmations != fetched.swipe_confirmations
        || held.foil_effect != fetched.foil_effect
        || held.swipe_style != fetched.swipe_style;
    held.swipe_confirmations = fetched.swipe_confirmations;
    held.foil_effect = fetched.foil_effect;
    held.swipe_style = fetched.swipe_style;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_style_chosen_elsewhere_reaches_the_session() {
        let mut held = UserSettings::default();
        let fetched = UserSettings {
            swipe_style: held.swipe_style.toggled(),
            foil_effect: held.foil_effect.toggled(),
            ..UserSettings::default()
        };
        assert!(take_session_reads(&mut held, &fetched));
        assert_eq!(held.swipe_style, fetched.swipe_style);
        assert_eq!(held.foil_effect, fetched.foil_effect);
    }

    #[test]
    fn the_same_choices_save_nothing() {
        let mut held = UserSettings::default();
        assert!(!take_session_reads(&mut held, &UserSettings::default()));
    }
}
