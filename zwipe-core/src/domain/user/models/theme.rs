//! The theme a user has chosen, and its shape on the wire.
//!
//! [`ChosenTheme`] is the one value the domain holds for a user's theme. The
//! wire and the database both carry it as two fields, a theme slug and a dark
//! mode flag, so each adapter reads the pair into a [`ChosenTheme`] and writes
//! the pair back out of one. [`ThemeConfig`] is the pair as the shared deck
//! response and the clients' theme stores carry it.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::settings::{UserSettings, is_dark_only};

/// The theme a new account starts in.
const DEFAULT_FAMILY: &str = "gruvbox";

/// Whether a theme draws dark or light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The dark palette.
    Dark,
    /// The light palette.
    Light,
}

impl Mode {
    /// The mode a dark mode flag stands for.
    #[must_use]
    pub const fn from_dark_flag(is_dark: bool) -> Self {
        if is_dark { Self::Dark } else { Self::Light }
    }

    /// The dark mode flag this mode is stored and sent as.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    /// The mode's part of a theme class: `dark` or `light`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// A light mode asked of a theme family that has none, carrying the family.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("theme {0:?} has no light mode")]
pub struct NoLightModeError(pub String);

/// A theme a user has chosen: a family and the mode it draws in.
///
/// A family with no light mode
/// ([`DARK_ONLY_THEMES`](super::settings::DARK_ONLY_THEMES)) is always dark
/// here. The fields are private and every way to make or change a value keeps
/// that, so such a family in light has no value. The family itself is not
/// checked against the theme list: a stored row may name a theme this build
/// does not know, and [`UpdateSettings`](super::settings::UpdateSettings)
/// checks the ones a request sets.
///
/// It serializes as the two wire fields, `theme` and `dark_mode`, and
/// deserializes from them the lenient way [`from_fields`](Self::from_fields)
/// reads them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "ThemeFields", into = "ThemeFields")]
pub struct ChosenTheme {
    family: String,
    mode: Mode,
}

impl ChosenTheme {
    /// The theme `family` in `mode`.
    ///
    /// # Errors
    ///
    /// Returns [`NoLightModeError`] when `mode` is light and the family has
    /// no light mode.
    pub fn try_new(family: &str, mode: Mode) -> Result<Self, NoLightModeError> {
        if mode == Mode::Light && is_dark_only(family) {
            return Err(NoLightModeError(family.to_owned()));
        }
        Ok(Self {
            family: family.to_owned(),
            mode,
        })
    }

    /// The theme the two stored or sent fields stand for. A family with no
    /// light mode reads as dark whatever the flag says, which is how a pair
    /// saved before the family lost its light mode, or sent by an app that
    /// still offers it, comes in.
    #[must_use]
    pub fn from_fields(family: &str, dark_mode: bool) -> Self {
        let mode = if is_dark_only(family) {
            Mode::Dark
        } else {
            Mode::from_dark_flag(dark_mode)
        };
        Self {
            family: family.to_owned(),
            mode,
        }
    }

    /// The theme family's slug, the `theme` field.
    #[must_use]
    pub fn family(&self) -> &str {
        &self.family
    }

    /// The mode the theme draws in.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// The `dark_mode` field.
    #[must_use]
    pub const fn is_dark(&self) -> bool {
        self.mode.is_dark()
    }

    /// This theme after `change`. Moving to a family with no light mode ends
    /// dark, and asking such a family for light leaves it dark.
    #[must_use]
    pub fn changed(&self, change: &ThemeChange) -> Self {
        match change {
            ThemeChange::Family(family) => Self::from_fields(family, self.is_dark()),
            ThemeChange::Mode(mode) => Self::from_fields(&self.family, mode.is_dark()),
            ThemeChange::Whole(theme) => theme.clone(),
        }
    }

    /// The CSS class for the screen root: `theme-{family}-{dark|light}`.
    #[must_use]
    pub fn css_class(&self) -> String {
        format!("theme-{}-{}", self.family, self.mode.as_str())
    }
}

impl Default for ChosenTheme {
    fn default() -> Self {
        Self {
            family: DEFAULT_FAMILY.to_owned(),
            mode: Mode::Dark,
        }
    }
}

/// What a settings update does to the chosen theme. An update may name the
/// family, the mode or both, and only the last says what the theme ends as
/// without the stored one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ThemeChange {
    /// A new family, keeping the stored mode where the family has it.
    Family(String),
    /// A new mode for the stored family, where the family has it.
    Mode(Mode),
    /// A new family and mode together.
    Whole(ChosenTheme),
}

impl ThemeChange {
    /// The change the two optional update fields ask for, or `None` when
    /// neither is set.
    #[must_use]
    pub fn from_fields(family: Option<&str>, dark_mode: Option<bool>) -> Option<Self> {
        match (family, dark_mode) {
            (Some(family), Some(dark_mode)) => {
                Some(Self::Whole(ChosenTheme::from_fields(family, dark_mode)))
            }
            (Some(family), None) => Some(Self::Family(family.to_owned())),
            (None, Some(dark_mode)) => Some(Self::Mode(Mode::from_dark_flag(dark_mode))),
            (None, None) => None,
        }
    }
}

/// A chosen theme as its two wire fields.
#[derive(Serialize, Deserialize)]
struct ThemeFields {
    theme: String,
    dark_mode: bool,
}

impl From<ThemeFields> for ChosenTheme {
    fn from(fields: ThemeFields) -> Self {
        Self::from_fields(&fields.theme, fields.dark_mode)
    }
}

impl From<ChosenTheme> for ThemeFields {
    fn from(chosen: ChosenTheme) -> Self {
        Self {
            dark_mode: chosen.is_dark(),
            theme: chosen.family,
        }
    }
}

/// A theme as the shared deck response and the clients' theme stores carry
/// it: a name and a dark flag. Serializable so clients can cache the
/// last-used theme locally (see zwiper `theme_store`, zite `theme_store`) and
/// theme pre-auth screens before a session loads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeConfig {
    /// Theme identifier (e.g. "gruvbox", "dracula").
    pub name: String,
    /// Whether dark mode is active.
    pub is_dark: bool,
}

impl ThemeConfig {
    /// Returns the CSS class to apply to the screen root:
    /// `theme-{name}-{dark|light}`. A theme with no light mode gets its dark
    /// class whatever the flag says, so the class always names a palette.
    #[must_use]
    pub fn css_class(&self) -> String {
        ChosenTheme::from(self).css_class()
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::from(&ChosenTheme::default())
    }
}

impl From<&ThemeConfig> for ChosenTheme {
    fn from(config: &ThemeConfig) -> Self {
        Self::from_fields(&config.name, config.is_dark)
    }
}

impl From<&ChosenTheme> for ThemeConfig {
    fn from(chosen: &ChosenTheme) -> Self {
        Self {
            name: chosen.family().to_owned(),
            is_dark: chosen.is_dark(),
        }
    }
}

impl From<&UserSettings> for ThemeConfig {
    fn from(settings: &UserSettings) -> Self {
        Self::from(&settings.theme)
    }
}

#[cfg(test)]
mod tests {
    use super::super::settings::{ALLOWED_THEMES, DARK_ONLY_THEMES};
    use super::*;

    /// A family that has both modes.
    const BOTH_MODES: &str = "osaka-jade";

    #[test]
    fn a_dark_only_family_in_light_has_no_value() {
        for family in DARK_ONLY_THEMES {
            assert_eq!(
                ChosenTheme::try_new(family, Mode::Light),
                Err(NoLightModeError((*family).to_owned())),
                "{family}"
            );
            let dark = ChosenTheme::try_new(family, Mode::Dark).unwrap();
            assert_eq!((dark.family(), dark.mode()), (*family, Mode::Dark));
        }
    }

    #[test]
    fn every_other_family_has_both_modes() {
        for family in ALLOWED_THEMES
            .iter()
            .filter(|family| !DARK_ONLY_THEMES.contains(family))
        {
            for mode in [Mode::Dark, Mode::Light] {
                let theme = ChosenTheme::try_new(family, mode).unwrap();
                assert_eq!((theme.family(), theme.mode()), (*family, mode));
            }
        }
    }

    #[test]
    fn the_two_fields_read_a_dark_only_family_as_dark() {
        for family in DARK_ONLY_THEMES {
            for flag in [true, false] {
                let theme = ChosenTheme::from_fields(family, flag);
                assert_eq!(
                    (theme.family(), theme.is_dark()),
                    (*family, true),
                    "{family} sent with dark_mode {flag}"
                );
            }
        }
        assert!(
            ChosenTheme::from_fields("ristretto", false).is_dark(),
            "a retired slug answers for the family it became"
        );
    }

    #[test]
    fn the_two_fields_keep_the_mode_of_a_family_with_both() {
        assert!(!ChosenTheme::from_fields(BOTH_MODES, false).is_dark());
        assert!(ChosenTheme::from_fields(BOTH_MODES, true).is_dark());
        assert!(
            !ChosenTheme::from_fields("a-theme-this-build-does-not-know", false).is_dark(),
            "an unknown family is kept as stored"
        );
    }

    #[test]
    fn a_theme_round_trips_through_its_two_fields() {
        let themes = ALLOWED_THEMES
            .iter()
            .flat_map(|family| [true, false].map(|flag| ChosenTheme::from_fields(family, flag)));
        for theme in themes {
            assert_eq!(
                ChosenTheme::from_fields(theme.family(), theme.is_dark()),
                theme
            );
            let json = serde_json::to_value(&theme).unwrap();
            assert_eq!(
                json,
                serde_json::json!({ "theme": theme.family(), "dark_mode": theme.is_dark() })
            );
            assert_eq!(serde_json::from_value::<ChosenTheme>(json).unwrap(), theme);
        }
    }

    #[test]
    fn a_dark_only_family_sent_as_light_deserializes_as_dark() {
        let theme: ChosenTheme =
            serde_json::from_str(r#"{"theme":"nord","dark_mode":false}"#).unwrap();
        assert_eq!(theme, ChosenTheme::try_new("nord", Mode::Dark).unwrap());
        assert_eq!(
            serde_json::to_string(&theme).unwrap(),
            r#"{"theme":"nord","dark_mode":true}"#
        );
    }

    #[test]
    fn a_theme_missing_either_field_does_not_deserialize() {
        assert!(serde_json::from_str::<ChosenTheme>(r#"{"theme":"nord"}"#).is_err());
        assert!(serde_json::from_str::<ChosenTheme>(r#"{"dark_mode":true}"#).is_err());
    }

    // == changes ==

    #[test]
    fn moving_to_a_dark_only_family_from_light_ends_dark() {
        let stored = ChosenTheme::from_fields(BOTH_MODES, false);
        for family in DARK_ONLY_THEMES {
            let change = ThemeChange::from_fields(Some(family), None).unwrap();
            assert_eq!(
                stored.changed(&change),
                ChosenTheme::try_new(family, Mode::Dark).unwrap()
            );
        }
    }

    #[test]
    fn asking_a_dark_only_family_for_light_stays_dark() {
        for family in DARK_ONLY_THEMES {
            let stored = ChosenTheme::from_fields(family, true);
            let change = ThemeChange::from_fields(None, Some(false)).unwrap();
            assert_eq!(stored.changed(&change), stored, "{family}");
        }
    }

    #[test]
    fn a_dark_only_family_sent_with_light_ends_dark() {
        let stored = ChosenTheme::from_fields(BOTH_MODES, false);
        for family in DARK_ONLY_THEMES {
            let change = ThemeChange::from_fields(Some(family), Some(false)).unwrap();
            assert_eq!(
                stored.changed(&change),
                ChosenTheme::try_new(family, Mode::Dark).unwrap()
            );
        }
    }

    #[test]
    fn a_family_with_both_modes_changes_one_field_at_a_time() {
        let stored = ChosenTheme::from_fields(BOTH_MODES, false);
        let family = ThemeChange::from_fields(Some("github"), None).unwrap();
        assert_eq!(
            stored.changed(&family),
            ChosenTheme::from_fields("github", false),
            "the stored light mode is kept"
        );
        let mode = ThemeChange::from_fields(None, Some(true)).unwrap();
        assert_eq!(
            stored.changed(&mode),
            ChosenTheme::from_fields(BOTH_MODES, true)
        );
        let whole = ThemeChange::from_fields(Some("github"), Some(true)).unwrap();
        assert_eq!(
            stored.changed(&whole),
            ChosenTheme::from_fields("github", true)
        );
        assert_eq!(ThemeChange::from_fields(None, None), None);
    }

    #[test]
    fn leaving_a_dark_only_family_keeps_dark() {
        let stored = ChosenTheme::from_fields("nord", true);
        let change = ThemeChange::from_fields(Some(BOTH_MODES), None).unwrap();
        assert_eq!(
            stored.changed(&change),
            ChosenTheme::from_fields(BOTH_MODES, true)
        );
    }

    // == classes ==

    #[test]
    fn a_dark_only_family_always_gets_its_dark_class() {
        for family in DARK_ONLY_THEMES {
            for is_dark in [true, false] {
                let config = ThemeConfig {
                    name: (*family).to_owned(),
                    is_dark,
                };
                assert_eq!(config.css_class(), format!("theme-{family}-dark"));
            }
        }
        let light = ThemeConfig {
            name: BOTH_MODES.to_owned(),
            is_dark: false,
        };
        assert_eq!(light.css_class(), format!("theme-{BOTH_MODES}-light"));
    }

    #[test]
    fn the_default_theme_is_gruvbox_dark() {
        let config = ThemeConfig::default();
        assert_eq!((config.name.as_str(), config.is_dark), ("gruvbox", true));
        assert_eq!(config.css_class(), "theme-gruvbox-dark");
    }
}
