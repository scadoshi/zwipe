//! User account HTTP request contracts.

use serde::{Deserialize, Serialize};
use serde_with::{DisplayFromStr, serde_as};

use crate::domain::user::settings::{FoilEffect, GameColors, SwipeConfirmations};

/// HTTP request body for updating settings.
///
/// Uses `Option<T>` for partial update semantics: absent fields are unchanged.
#[serde_as]
#[derive(Debug, Serialize, Deserialize)]
pub struct HttpUpdateSettings {
    /// Theme identifier, or absent to leave unchanged.
    pub theme: Option<String>,
    /// Dark mode setting, or absent to leave unchanged.
    pub dark_mode: Option<bool>,
    /// Universes Beyond exclusion, or absent to leave unchanged. serde
    /// defaults keep payloads from clients that predate the field.
    #[serde(default)]
    pub exclude_universes_beyond: Option<bool>,
    /// Exception franchise slugs (whole-list replace), or absent to leave
    /// unchanged.
    #[serde(default)]
    pub universes_beyond_exceptions: Option<Vec<String>>,
    /// Game colors, or absent to leave unchanged. serde defaults keep payloads
    /// from clients that predate the field. Read by [`GameColors`]'s `FromStr`,
    /// so only the current names, `themed` and `classic`, are taken: the earlier
    /// `theme` and `natural` are refused, though a client's stored copy still
    /// reads them through `GameColors`'s own aliases. The wire name is the
    /// older `pip_style` on purpose: every shipped client sends it.
    #[serde_as(as = "Option<DisplayFromStr>")]
    #[serde(default, rename = "pip_style")]
    pub game_colors: Option<GameColors>,
    /// Swipe confirmations, or absent to leave unchanged. serde defaults keep
    /// payloads from clients that predate the field.
    #[serde(default)]
    pub swipe_confirmations: Option<SwipeConfirmations>,
    /// Foil effect, or absent to leave unchanged. serde defaults keep payloads
    /// from clients that predate the field.
    #[serde(default)]
    pub foil_effect: Option<FoilEffect>,
}

/// HTTP request body for marking a one-time UI hint as shown.
///
/// Responds with the updated user so the client can sync its session in
/// place.
#[derive(Debug, Serialize, Deserialize)]
pub struct HttpMarkHintShown {
    /// Hint key (lowercase snake case, e.g. `"add_swipes"`).
    pub hint: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_colors(body: &str) -> Result<Option<GameColors>, serde_json::Error> {
        serde_json::from_str::<HttpUpdateSettings>(body).map(|request| request.game_colors)
    }

    #[test]
    fn the_request_takes_classic() {
        assert_eq!(
            game_colors(r#"{"pip_style":"classic"}"#).unwrap(),
            Some(GameColors::Classic)
        );
    }

    #[test]
    fn the_request_refuses_the_earlier_natural() {
        assert!(game_colors(r#"{"pip_style":"natural"}"#).is_err());
    }

    #[test]
    fn the_request_takes_themed() {
        assert_eq!(
            game_colors(r#"{"pip_style":"themed"}"#).unwrap(),
            Some(GameColors::Themed)
        );
    }

    #[test]
    fn the_request_refuses_the_earlier_theme() {
        assert!(game_colors(r#"{"pip_style":"theme"}"#).is_err());
    }

    #[test]
    fn the_request_writes_the_current_names() {
        let request = HttpUpdateSettings {
            theme: None,
            dark_mode: None,
            exclude_universes_beyond: None,
            universes_beyond_exceptions: None,
            game_colors: Some(GameColors::Classic),
            swipe_confirmations: None,
            foil_effect: None,
        };
        let body = serde_json::to_value(&request).unwrap();
        assert_eq!(body["pip_style"], "classic");
    }

    #[test]
    fn the_request_refuses_an_unknown_game_colors() {
        assert!(game_colors(r#"{"pip_style":"bogus"}"#).is_err());
    }

    #[test]
    fn an_absent_or_null_game_colors_leaves_it_unchanged() {
        assert_eq!(game_colors("{}").unwrap(), None);
        assert_eq!(game_colors(r#"{"pip_style":null}"#).unwrap(), None);
    }

    #[test]
    fn a_request_with_the_retired_swipe_style_still_parses() {
        let request: HttpUpdateSettings =
            serde_json::from_str(r#"{"theme":"gruvbox","swipe_style":"classic"}"#).unwrap();
        assert_eq!(request.theme.as_deref(), Some("gruvbox"));
    }
}
