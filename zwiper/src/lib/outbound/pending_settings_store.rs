//! The settings changes sent with no reply yet, kept across launches so one
//! the app died before hearing back about goes up on the next launch (see
//! [`zwipe_ui::pending_settings`]).
//!
//! Same backends as [`theme_store`]: the keyring on Apple and desktop, a
//! file in Android private storage. Stored as the user's id beside the
//! sparse update the record sends and the time it was stored.
//!
//! [`theme_store`]: crate::outbound::theme_store

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::domain::user::settings::GameColors;
use zwipe_core::http::contracts::user::HttpUpdateSettings;
use zwipe_ui::pending_settings::PendingSettings;

use crate::outbound::device_store;

/// The stored form.
fn to_stored(pending: &PendingSettings) -> anyhow::Result<Vec<u8>> {
    let stored = json!({
        "user_id": pending.user_id(),
        "update": pending.update(),
        "made_at": Utc::now(),
    });
    Ok(serde_json::to_vec(&stored)?)
}

/// Reads the stored form; `None` when it holds nothing to send.
fn from_stored(bytes: &[u8]) -> anyhow::Result<Option<PendingSettings>> {
    let mut stored: Value = serde_json::from_slice(bytes)?;
    let mut field = |name: &str| stored.get_mut(name).map_or_default(Value::take);
    let user_id: Uuid = serde_json::from_value(field("user_id"))?;
    let mut update = field("update");
    // A change stored by an earlier build may name its game colors the earlier
    // way. The type's own serde still reads that name; the request takes only
    // the current one, so the color is written back under it first.
    if let Some(game_colors) = update.get_mut("pip_style")
        && let Ok(style) = serde_json::from_value::<GameColors>(game_colors.clone())
    {
        *game_colors = Value::from(style.as_str());
    }
    let update: HttpUpdateSettings = serde_json::from_value(update)?;
    Ok(PendingSettings::from_update(user_id, update))
}

/// How long a change waits to go up. The account may hold a newer choice after that.
const KEPT: TimeDelta = TimeDelta::days(1);

/// Whether the stored form was made longer than [`KEPT`] before `now`. One stored by an earlier
/// build says no time and isn't old.
fn is_old(bytes: &[u8], now: DateTime<Utc>) -> bool {
    let made_at = serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|stored| {
            stored
                .get("made_at")?
                .as_str()?
                .parse::<DateTime<Utc>>()
                .ok()
        });
    made_at.is_some_and(|made_at| now.signed_duration_since(made_at) > KEPT)
}

/// The pending changes, or `None` when there are none, they are over a day old or they
/// cannot be read.
pub fn load() -> Option<PendingSettings> {
    let read = device_store::load(KEY).and_then(|bytes| match bytes {
        Some(bytes) if !is_old(&bytes, Utc::now()) => from_stored(&bytes),
        Some(_) | None => Ok(None),
    });
    match read {
        Ok(pending) => pending,
        Err(e) => {
            tracing::error!("failed to load the pending settings: {e}");
            None
        }
    }
}

/// Stores `pending`, or clears the store for `None`, logging a failure.
pub fn store(pending: Option<&PendingSettings>) {
    let written = match pending {
        Some(pending) => to_stored(pending).and_then(|bytes| device_store::save(KEY, &bytes)),
        None => device_store::delete(KEY),
    };
    if let Err(e) = written {
        tracing::error!("failed to store the pending settings: {e}");
    }
}

/// Where the unanswered changes are kept.
const KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-pending-settings"),
    file: "pending_settings.json",
};

#[cfg(test)]
mod tests {
    use zwipe_ui::settings::SettingChange;

    use super::*;

    #[test]
    fn a_record_reads_back_as_it_was_stored() {
        let user = Uuid::new_v4();
        let pending = PendingSettings::record(
            None,
            user,
            SettingChange::DarkMode {
                theme: "nord".to_owned(),
                dark_mode: true,
            },
        );
        let back = from_stored(&to_stored(&pending).unwrap()).unwrap();
        assert_eq!(back, Some(pending));
    }
    #[test]
    fn a_pip_color_stored_under_its_earlier_name_still_reads() {
        let user = Uuid::new_v4();
        for (stored, current) in [
            ("natural", GameColors::Classic),
            ("theme", GameColors::Themed),
        ] {
            let bytes = serde_json::to_vec(&json!({
                "user_id": user,
                "update": { "pip_style": stored },
            }))
            .unwrap();
            let back = from_stored(&bytes).unwrap().expect("a change to send");
            assert_eq!(back.update().game_colors, Some(current), "stored {stored}");
        }
    }

    #[test]
    fn a_change_kept_over_a_day_is_old() {
        let pending = PendingSettings::record(
            None,
            Uuid::new_v4(),
            SettingChange::DarkMode {
                theme: "nord".to_owned(),
                dark_mode: true,
            },
        );
        let bytes = to_stored(&pending).unwrap();
        let now = Utc::now();
        assert!(!is_old(&bytes, now + TimeDelta::hours(23)));
        assert!(is_old(&bytes, now + TimeDelta::hours(25)));
    }

    #[test]
    fn a_change_stored_without_a_time_is_not_old() {
        let bytes = serde_json::to_vec(&json!({
            "user_id": Uuid::new_v4(),
            "update": { "theme": "nord", "dark_mode": true },
        }))
        .unwrap();
        assert!(!is_old(&bytes, Utc::now()));
        assert!(from_stored(&bytes).unwrap().is_some());
    }
}
