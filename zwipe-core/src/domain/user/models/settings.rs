//! User display settings (theme, dark mode, game colors).
//!
//! Settings are stored per-user and embedded in JWT claims for instant
//! application on login. Users without a settings row get defaults.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Allowed theme identifiers. Validated on update.
pub const ALLOWED_THEMES: &[&str] = &[
    "achromatopsia",
    "ayu",
    "bluloco",
    "catppuccin",
    "darcula",
    "deuteranopia",
    "docs-rs",
    "dracula",
    "eclipse",
    "ethereal",
    "everforest",
    "flexoki",
    "github",
    "github-high-contrast",
    "gruvbox",
    "hackerman",
    "kanagawa",
    "kanagawa-dragon",
    "material",
    "matte-black",
    "melange",
    "miasma",
    "modus",
    "monokai",
    "monokai-pro",
    "monokai-pro-machine",
    "monokai-pro-octagon",
    "monokai-pro-ristretto",
    "monokai-pro-spectrum",
    "neovim",
    "night-owl",
    "nightfox",
    "nord",
    "one-dark",
    "osaka-jade",
    "oxocarbon",
    "poimandres",
    "powershell",
    "protanopia",
    "rose-pine",
    "rustbox",
    "solarized",
    "synthwave-84",
    "terafox",
    "tokyo-night",
    "tritanopia",
    "vantablack",
    "vscode",
    "xcode",
    "zenburn",
];

/// Slugs missing from [`ALLOWED_THEMES`], each mapped to the theme its users
/// move to (a renamed theme's new slug, a removed theme's closest look), so an
/// outdated client keeps working until it updates. The server's migrations
/// move stored rows the same way.
pub const RENAMED_THEMES: &[(&str, &str)] = &[
    ("ristretto", "monokai-pro-ristretto"),
    ("visual-studio", "vscode"),
];

/// The themes with palettes adjusted for color-vision deficiency. Every theme
/// picker groups these in their own section at the bottom, so the list lives
/// here once.
pub const COLORBLIND_THEMES: &[&str] =
    &["protanopia", "deuteranopia", "tritanopia", "achromatopsia"];

/// Human-readable label for a theme slug: title-cased words, with the
/// accents and brand casings that title-casing cannot produce special-cased.
/// One copy here, beside the list it labels, so zwiper and the site cannot
/// drift on how a theme is spelled.
#[must_use]
pub fn display_theme_name(slug: &str) -> String {
    match slug {
        "rose-pine" => return "Rosé Pine".to_string(),
        "vscode" => return "VS Code".to_string(),
        "github" => return "GitHub".to_string(),
        "github-high-contrast" => return "GitHub High Contrast".to_string(),
        "synthwave-84" => return "Synthwave '84".to_string(),
        "powershell" => return "PowerShell".to_string(),
        "docs-rs" => return "docs.rs".to_string(),
        _ => {}
    }
    slug.split('-')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// How mana pips and rarity chips are colored, app-wide.
///
/// Serialized under its current name. Deserializing also takes the earlier
/// name each value had, because a client's stored copy (zite's `zwipe.pips`,
/// a stored session, the app's pending settings) was written under it and
/// still reads back. [`FromStr`] takes the current names only, which is what
/// the database holds and what a settings request may send.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameColors {
    /// The current theme's own mana and rarity colors. Stored and sent
    /// as `themed`; a stored `theme`, its earlier name, still reads.
    #[default]
    #[serde(alias = "theme")]
    Themed,
    /// The printed card colors, the same on every theme. Stored and
    /// sent as `classic`; a stored `natural`, its earlier name, still reads.
    #[serde(alias = "natural")]
    Classic,
}

impl GameColors {
    /// The stored name: `themed` or `classic`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Themed => "themed",
            Self::Classic => "classic",
        }
    }

    /// The other color, for a two-state toggle.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Themed => Self::Classic,
            Self::Classic => Self::Themed,
        }
    }
}

impl fmt::Display for GameColors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A game colors name that is neither `themed` nor `classic`. The earlier
/// `theme` and `natural` are refused too.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown pip color")]
pub struct ParseGameColorsError;

impl FromStr for GameColors {
    type Err = ParseGameColorsError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "themed" => Ok(Self::Themed),
            "classic" => Ok(Self::Classic),
            _ => Err(ParseGameColorsError),
        }
    }
}

/// What the swipe screens say after a swipe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SwipeConfirmations {
    /// A quiet chip at the top left that holds the last action.
    #[default]
    Chip,
    /// A toast for each action.
    Toasts,
    /// Nothing.
    Off,
}

impl SwipeConfirmations {
    /// Every value, in the order the setting offers them.
    pub const ALL: [Self; 3] = [Self::Chip, Self::Toasts, Self::Off];

    /// The next value, for a button that cycles through them.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Chip => Self::Toasts,
            Self::Toasts => Self::Off,
            Self::Off => Self::Chip,
        }
    }

    /// The stored and wire name: `chip`, `toasts` or `off`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Chip => "chip",
            Self::Toasts => "toasts",
            Self::Off => "off",
        }
    }
}

impl fmt::Display for SwipeConfirmations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A swipe confirmations name that is none of `chip`, `toasts` or `off`,
/// carrying the name refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown swipe confirmations {0:?}")]
pub struct ParseSwipeConfirmationsError(pub String);

impl FromStr for SwipeConfirmations {
    type Err = ParseSwipeConfirmationsError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|value| value.as_str() == s)
            .ok_or_else(|| ParseSwipeConfirmationsError(s.to_owned()))
    }
}

/// Whether a lifted card printed in foil draws with the foil's moving light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FoilEffect {
    /// A foil printing draws as foil.
    #[default]
    On,
    /// Every printing draws as plain paper.
    Off,
}

impl FoilEffect {
    /// Both values, in the order the setting offers them.
    pub const ALL: [Self; 2] = [Self::On, Self::Off];

    /// The other value, for a button that toggles it.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }

    /// The stored and wire name: `on` or `off`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

impl fmt::Display for FoilEffect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A foil effect name that is neither `on` nor `off`, carrying the name refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown foil effect {0:?}")]
pub struct ParseFoilEffectError(pub String);

impl FromStr for FoilEffect {
    type Err = ParseFoilEffectError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|value| value.as_str() == s)
            .ok_or_else(|| ParseFoilEffectError(s.to_owned()))
    }
}

/// How a swipe stack's top card moves under a swipe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SwipeStyle {
    /// The card follows the finger and turns like a card in the hand, and a throw flies it off.
    #[default]
    Dynamic,
    /// The card slides along a track and leaves by a keyframe exit.
    Classic,
}

impl SwipeStyle {
    /// Both values, in the order the setting offers them.
    pub const ALL: [Self; 2] = [Self::Dynamic, Self::Classic];

    /// The other value, for a button that toggles it.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Dynamic => Self::Classic,
            Self::Classic => Self::Dynamic,
        }
    }

    /// The stored and wire name: `dynamic` or `classic`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dynamic => "dynamic",
            Self::Classic => "classic",
        }
    }
}

impl fmt::Display for SwipeStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A swipe style name that is neither `dynamic` nor `classic`, carrying the name refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown swipe style {0:?}")]
pub struct ParseSwipeStyleError(pub String);

impl FromStr for SwipeStyle {
    type Err = ParseSwipeStyleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|value| value.as_str() == s)
            .ok_or_else(|| ParseSwipeStyleError(s.to_owned()))
    }
}

/// User display settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserSettings {
    /// Theme identifier (e.g. "gruvbox", "dracula").
    pub theme: String,
    /// Whether dark mode is active.
    pub dark_mode: bool,
    /// Hide Universes Beyond cards (no in-universe printing) from card
    /// serving and commander select. Claims and payloads without the field
    /// read as `false`.
    #[serde(default)]
    pub exclude_universes_beyond: bool,
    /// Franchise slugs served anyway while the exclusion is on
    /// (`card::scryfall_data::universe::FRANCHISES`). Kept when the exclusion
    /// is toggled off so re-enabling restores the whitelist.
    #[serde(default)]
    pub universes_beyond_exceptions: Vec<String>,
    /// How mana pips and rarity chips are colored. Claims and payloads
    /// without the field read as [`GameColors::Themed`]. The wire name is the
    /// older `pip_style` on purpose: every shipped client reads and writes it.
    #[serde(default, rename = "pip_style")]
    pub game_colors: GameColors,
    /// What the swipe screens say after a swipe. Claims and payloads without
    /// the field, every client before 1.18.1 and every row before the
    /// column, read as [`SwipeConfirmations::Chip`].
    #[serde(default)]
    pub swipe_confirmations: SwipeConfirmations,
    /// Whether a lifted foil card draws as foil. Claims and payloads without
    /// the field, and every row before the column, read as [`FoilEffect::On`].
    #[serde(default)]
    pub foil_effect: FoilEffect,
    /// How a swipe stack's top card moves. Claims and payloads without the
    /// field, and every row before the column, read as [`SwipeStyle::Dynamic`].
    #[serde(default)]
    pub swipe_style: SwipeStyle,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            theme: "gruvbox".to_string(),
            dark_mode: true,
            exclude_universes_beyond: false,
            universes_beyond_exceptions: Vec::new(),
            game_colors: GameColors::Themed,
            swipe_confirmations: SwipeConfirmations::Chip,
            foil_effect: FoilEffect::On,
            swipe_style: SwipeStyle::Dynamic,
        }
    }
}

/// Validated request to update a user's settings.
///
/// Uses `Option<T>` for partial update semantics: `None` means unchanged.
#[derive(Debug)]
pub struct UpdateSettings {
    /// User to update.
    pub user_id: Uuid,
    /// New theme identifier, or `None` to leave unchanged.
    pub theme: Option<String>,
    /// New dark mode setting, or `None` to leave unchanged.
    pub dark_mode: Option<bool>,
    /// New Universes Beyond exclusion, or `None` to leave unchanged.
    pub exclude_universes_beyond: Option<bool>,
    /// New exception whitelist (replaces the whole list), or `None` to leave
    /// unchanged. Slugs are validated against `universe::FRANCHISES`.
    pub universes_beyond_exceptions: Option<Vec<String>>,
    /// New game colors, or `None` to leave unchanged.
    pub game_colors: Option<GameColors>,
    /// New swipe confirmations, or `None` to leave unchanged.
    pub swipe_confirmations: Option<SwipeConfirmations>,
    /// New foil effect, or `None` to leave unchanged.
    pub foil_effect: Option<FoilEffect>,
    /// New swipe style, or `None` to leave unchanged.
    pub swipe_style: Option<SwipeStyle>,
}

impl UpdateSettings {
    /// Starts an update for `user_id` that changes nothing. Set what
    /// changes, then [`build`](UpdateSettingsBuilder::build) it.
    #[must_use]
    pub fn builder(user_id: Uuid) -> UpdateSettingsBuilder {
        UpdateSettingsBuilder {
            user_id,
            theme: None,
            dark_mode: None,
            exclude_universes_beyond: None,
            universes_beyond_exceptions: None,
            game_colors: None,
            swipe_confirmations: None,
            foil_effect: None,
            swipe_style: None,
        }
    }
}

/// Builds an [`UpdateSettings`]: each setter takes the new value, or `None`
/// to leave that setting unchanged, and [`build`](Self::build) validates the
/// whole request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSettingsBuilder {
    user_id: Uuid,
    theme: Option<String>,
    dark_mode: Option<bool>,
    exclude_universes_beyond: Option<bool>,
    universes_beyond_exceptions: Option<Vec<String>>,
    game_colors: Option<GameColors>,
    swipe_confirmations: Option<SwipeConfirmations>,
    foil_effect: Option<FoilEffect>,
    swipe_style: Option<SwipeStyle>,
}

impl UpdateSettingsBuilder {
    /// The theme's slug.
    #[must_use]
    pub fn theme(mut self, theme: Option<&str>) -> Self {
        self.theme = theme.map(ToString::to_string);
        self
    }

    /// Whether dark mode is on.
    #[must_use]
    pub fn dark_mode(mut self, dark_mode: Option<bool>) -> Self {
        self.dark_mode = dark_mode;
        self
    }

    /// Whether Universes Beyond cards are hidden.
    #[must_use]
    pub fn exclude_universes_beyond(mut self, exclude: Option<bool>) -> Self {
        self.exclude_universes_beyond = exclude;
        self
    }

    /// The franchise slugs served while Universes Beyond is hidden.
    #[must_use]
    pub fn universes_beyond_exceptions(mut self, slugs: Option<Vec<String>>) -> Self {
        self.universes_beyond_exceptions = slugs;
        self
    }

    /// How mana pips and rarity chips are colored.
    #[must_use]
    pub fn game_colors(mut self, game_colors: Option<GameColors>) -> Self {
        self.game_colors = game_colors;
        self
    }

    /// What the swipe screens say after a swipe.
    #[must_use]
    pub fn swipe_confirmations(mut self, swipe_confirmations: Option<SwipeConfirmations>) -> Self {
        self.swipe_confirmations = swipe_confirmations;
        self
    }

    /// Whether a lifted foil card draws as foil.
    #[must_use]
    pub fn foil_effect(mut self, foil_effect: Option<FoilEffect>) -> Self {
        self.foil_effect = foil_effect;
        self
    }

    /// How a swipe stack's top card moves.
    #[must_use]
    pub fn swipe_style(mut self, swipe_style: Option<SwipeStyle>) -> Self {
        self.swipe_style = swipe_style;
        self
    }

    /// Validates the request. A slug in [`RENAMED_THEMES`] becomes the theme
    /// it maps to.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidUpdateSettings::InvalidTheme`] when the theme is not
    /// in [`ALLOWED_THEMES`], and
    /// [`InvalidUpdateSettings::InvalidFranchise`] when an exception slug
    /// names no known Universes Beyond franchise.
    pub fn build(self) -> Result<UpdateSettings, InvalidUpdateSettings> {
        let theme = self.theme.as_deref().map(|t| {
            RENAMED_THEMES
                .iter()
                .find(|(from, _)| *from == t)
                .map_or(t, |(_, to)| to)
        });
        if let Some(theme) = theme
            && !ALLOWED_THEMES.contains(&theme)
        {
            return Err(InvalidUpdateSettings::InvalidTheme);
        }
        if let Some(slugs) = &self.universes_beyond_exceptions
            && slugs.iter().any(|s| {
                crate::domain::card::scryfall_data::universe::franchise_by_slug(s).is_none()
            })
        {
            return Err(InvalidUpdateSettings::InvalidFranchise);
        }
        Ok(UpdateSettings {
            user_id: self.user_id,
            theme: theme.map(ToString::to_string),
            dark_mode: self.dark_mode,
            exclude_universes_beyond: self.exclude_universes_beyond,
            universes_beyond_exceptions: self.universes_beyond_exceptions,
            game_colors: self.game_colors,
            swipe_confirmations: self.swipe_confirmations,
            foil_effect: self.foil_effect,
            swipe_style: self.swipe_style,
        })
    }
}

/// Validation error for setting updates.
#[derive(Debug, Error)]
pub enum InvalidUpdateSettings {
    /// Theme is not in the allowed list.
    #[error("invalid theme")]
    InvalidTheme,
    /// An exception slug is not a known Universes Beyond franchise.
    #[error("invalid franchise")]
    InvalidFranchise,
}

#[cfg(test)]
mod tests {
    use super::*;

    // == default ==

    #[test]
    fn theme_names_title_case_and_keep_brand_spellings() {
        assert_eq!(display_theme_name("tokyo-night"), "Tokyo Night");
        assert_eq!(display_theme_name("gruvbox"), "Gruvbox");
        assert_eq!(display_theme_name("rose-pine"), "Rosé Pine");
        assert_eq!(display_theme_name("vscode"), "VS Code");
        assert_eq!(display_theme_name("docs-rs"), "docs.rs");
    }

    #[test]
    fn every_colorblind_theme_is_allowed() {
        for slug in COLORBLIND_THEMES {
            assert!(ALLOWED_THEMES.contains(slug), "{slug}");
        }
    }

    #[test]
    fn every_allowed_theme_has_its_label() {
        let labels: Vec<String> = ALLOWED_THEMES
            .iter()
            .map(|t| display_theme_name(t))
            .collect();
        assert_eq!(
            labels,
            [
                "Achromatopsia",
                "Ayu",
                "Bluloco",
                "Catppuccin",
                "Darcula",
                "Deuteranopia",
                "docs.rs",
                "Dracula",
                "Eclipse",
                "Ethereal",
                "Everforest",
                "Flexoki",
                "GitHub",
                "GitHub High Contrast",
                "Gruvbox",
                "Hackerman",
                "Kanagawa",
                "Kanagawa Dragon",
                "Material",
                "Matte Black",
                "Melange",
                "Miasma",
                "Modus",
                "Monokai",
                "Monokai Pro",
                "Monokai Pro Machine",
                "Monokai Pro Octagon",
                "Monokai Pro Ristretto",
                "Monokai Pro Spectrum",
                "Neovim",
                "Night Owl",
                "Nightfox",
                "Nord",
                "One Dark",
                "Osaka Jade",
                "Oxocarbon",
                "Poimandres",
                "PowerShell",
                "Protanopia",
                "Rosé Pine",
                "Rustbox",
                "Solarized",
                "Synthwave '84",
                "Terafox",
                "Tokyo Night",
                "Tritanopia",
                "Vantablack",
                "VS Code",
                "Xcode",
                "Zenburn",
            ]
        );
    }

    #[test]
    fn every_allowed_theme_has_a_non_empty_label() {
        for slug in ALLOWED_THEMES {
            assert!(!display_theme_name(slug).is_empty(), "{slug}");
        }
    }

    #[test]
    fn default_is_gruvbox_dark() {
        let settings = UserSettings::default();
        assert_eq!(settings.theme, "gruvbox");
        assert!(settings.dark_mode);
    }

    // == valid theme names ==

    #[test]
    fn accepts_all_allowed_themes() {
        let id = Uuid::new_v4();
        for theme in ALLOWED_THEMES {
            let result = UpdateSettings::builder(id)
                .theme(Some(theme))
                .dark_mode(Some(true))
                .build();
            assert!(result.is_ok(), "should accept theme: {theme}");
        }
    }

    #[test]
    fn an_old_slug_updates_to_its_current_theme() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .theme(Some("ristretto"))
            .build();
        assert_eq!(
            result.unwrap().theme.as_deref(),
            Some("monokai-pro-ristretto")
        );
    }

    #[test]
    fn a_removed_theme_updates_to_its_closest_one() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .theme(Some("visual-studio"))
            .build();
        assert_eq!(result.unwrap().theme.as_deref(), Some("vscode"));
    }

    #[test]
    fn rejects_unknown_theme() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .theme(Some("not-a-theme"))
            .dark_mode(Some(true))
            .build();
        assert!(matches!(result, Err(InvalidUpdateSettings::InvalidTheme)));
    }

    #[test]
    fn rejects_empty_theme() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .theme(Some(""))
            .dark_mode(Some(true))
            .build();
        assert!(matches!(result, Err(InvalidUpdateSettings::InvalidTheme)));
    }

    // == partial update (None) ==

    #[test]
    fn none_theme_passes_through() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .dark_mode(Some(false))
            .build()
            .unwrap();
        assert!(result.theme.is_none());
        assert_eq!(result.dark_mode, Some(false));
    }

    #[test]
    fn none_dark_mode_passes_through() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .theme(Some("dracula"))
            .build()
            .unwrap();
        assert_eq!(result.theme.as_deref(), Some("dracula"));
        assert!(result.dark_mode.is_none());
    }

    #[test]
    fn both_none_is_valid() {
        let result = UpdateSettings::builder(Uuid::new_v4()).build().unwrap();
        assert!(result.theme.is_none());
        assert!(result.dark_mode.is_none());
    }

    // == universes beyond ==

    #[test]
    fn accepts_known_franchise_slugs() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .exclude_universes_beyond(Some(true))
            .universes_beyond_exceptions(Some(vec![
                "middle-earth".to_string(),
                "final-fantasy".to_string(),
            ]))
            .build()
            .unwrap();
        assert_eq!(result.exclude_universes_beyond, Some(true));
        assert_eq!(
            result
                .universes_beyond_exceptions
                .as_deref()
                .map(<[String]>::len),
            Some(2)
        );
    }

    #[test]
    fn rejects_unknown_franchise_slug() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .exclude_universes_beyond(Some(true))
            .universes_beyond_exceptions(Some(vec!["not-a-franchise".to_string()]))
            .build();
        assert!(matches!(
            result,
            Err(InvalidUpdateSettings::InvalidFranchise)
        ));
    }

    #[test]
    fn old_payload_without_ub_fields_deserializes_with_defaults() {
        // JWT claims and wire payloads minted before the fields existed.
        let settings: UserSettings =
            serde_json::from_str(r#"{"theme":"gruvbox","dark_mode":true}"#).unwrap();
        assert!(!settings.exclude_universes_beyond);
        assert_eq!(settings.universes_beyond_exceptions, Vec::<String>::new());
        assert_eq!(settings.game_colors, GameColors::Themed);
    }

    // == game colors ==

    #[test]
    fn game_colors_round_trips_through_its_name() {
        for color in [GameColors::Themed, GameColors::Classic] {
            assert_eq!(color.as_str().parse::<GameColors>(), Ok(color));
            let json = serde_json::to_string(&color).unwrap();
            assert_eq!(serde_json::from_str::<GameColors>(&json).unwrap(), color);
        }
        assert_eq!("bogus".parse::<GameColors>(), Err(ParseGameColorsError));
    }

    #[test]
    fn classic_stores_and_writes_as_classic() {
        assert_eq!(GameColors::Classic.as_str(), "classic");
        assert_eq!("classic".parse::<GameColors>(), Ok(GameColors::Classic));
        assert_eq!(
            serde_json::to_string(&GameColors::Classic).unwrap(),
            "\"classic\""
        );
        assert_eq!(
            serde_json::from_str::<GameColors>("\"classic\"").unwrap(),
            GameColors::Classic
        );
    }

    #[test]
    fn the_earlier_natural_name_no_longer_parses() {
        assert_eq!("natural".parse::<GameColors>(), Err(ParseGameColorsError));
    }

    #[test]
    fn a_stored_natural_still_reads_as_classic() {
        assert_eq!(
            serde_json::from_str::<GameColors>("\"natural\"").unwrap(),
            GameColors::Classic
        );
        let settings: UserSettings =
            serde_json::from_str(r#"{"theme":"gruvbox","dark_mode":true,"pip_style":"natural"}"#)
                .unwrap();
        assert_eq!(settings.game_colors, GameColors::Classic);
        assert!(
            serde_json::to_string(&settings)
                .unwrap()
                .contains(r#""pip_style":"classic""#),
            "it writes back under the current name"
        );
    }

    #[test]
    fn themed_stores_and_writes_as_themed() {
        assert_eq!(GameColors::Themed.as_str(), "themed");
        assert_eq!("themed".parse::<GameColors>(), Ok(GameColors::Themed));
        assert_eq!(
            serde_json::to_string(&GameColors::Themed).unwrap(),
            "\"themed\""
        );
    }

    #[test]
    fn the_earlier_theme_name_no_longer_parses() {
        assert_eq!("theme".parse::<GameColors>(), Err(ParseGameColorsError));
    }

    #[test]
    fn a_stored_theme_still_reads_as_themed() {
        assert_eq!(
            serde_json::from_str::<GameColors>("\"theme\"").unwrap(),
            GameColors::Themed
        );
        let settings: UserSettings =
            serde_json::from_str(r#"{"theme":"gruvbox","dark_mode":true,"pip_style":"theme"}"#)
                .unwrap();
        assert_eq!(settings.game_colors, GameColors::Themed);
        assert!(
            serde_json::to_string(&settings)
                .unwrap()
                .contains(r#""pip_style":"themed""#),
            "it writes back under the current name"
        );
    }

    /// The pip enum as the client floor, 1.18.1, carries it: each value
    /// under either of its names.
    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum FloorGameColors {
        #[serde(rename = "theme", alias = "themed")]
        Themed,
        #[serde(rename = "natural", alias = "classic")]
        Classic,
    }

    /// The settings as 1.18.1 reads them.
    #[derive(Deserialize)]
    struct FloorSettings {
        pip_style: FloorGameColors,
    }

    #[test]
    fn every_settings_value_parses_as_the_floor_client_reads_it() {
        for (style, floor) in [
            (GameColors::Themed, FloorGameColors::Themed),
            (GameColors::Classic, FloorGameColors::Classic),
        ] {
            let settings = UserSettings {
                game_colors: style,
                ..UserSettings::default()
            };
            let json = serde_json::to_string(&settings).unwrap();
            let read: FloorSettings = serde_json::from_str(&json).unwrap();
            assert_eq!(read.pip_style, floor, "{json}");
        }
    }

    // == foil effect ==

    #[test]
    fn a_payload_without_foil_effect_reads_as_on() {
        let settings: UserSettings =
            serde_json::from_str(r#"{"theme":"gruvbox","dark_mode":true}"#).unwrap();
        assert_eq!(settings.foil_effect, FoilEffect::On);
    }

    #[test]
    fn foil_effect_round_trips_through_its_names() {
        for value in FoilEffect::ALL {
            assert_eq!(value.as_str().parse::<FoilEffect>(), Ok(value));
            let json = serde_json::to_string(&value).unwrap();
            assert_eq!(json, format!("\"{}\"", value.as_str()));
            assert_eq!(value.toggled().toggled(), value);
        }
        assert_eq!(
            "bogus".parse::<FoilEffect>(),
            Err(ParseFoilEffectError("bogus".to_owned()))
        );
    }

    // == swipe style ==

    #[test]
    fn a_payload_without_swipe_style_reads_as_dynamic() {
        let settings: UserSettings =
            serde_json::from_str(r#"{"theme":"gruvbox","dark_mode":true}"#).unwrap();
        assert_eq!(settings.swipe_style, SwipeStyle::Dynamic);
    }

    #[test]
    fn swipe_style_round_trips_through_its_names() {
        for value in SwipeStyle::ALL {
            assert_eq!(value.as_str().parse::<SwipeStyle>(), Ok(value));
            let json = serde_json::to_string(&value).unwrap();
            assert_eq!(json, format!("\"{}\"", value.as_str()));
            assert_eq!(value.toggled().toggled(), value);
        }
        assert_eq!(
            "bogus".parse::<SwipeStyle>(),
            Err(ParseSwipeStyleError("bogus".to_owned()))
        );
    }

    // == swipe confirmations ==

    #[test]
    fn a_payload_without_swipe_confirmations_reads_as_chip() {
        let settings: UserSettings =
            serde_json::from_str(r#"{"theme":"gruvbox","dark_mode":true,"pip_style":"theme"}"#)
                .unwrap();
        assert_eq!(settings.swipe_confirmations, SwipeConfirmations::Chip);
    }

    #[test]
    fn swipe_confirmations_round_trip_through_their_names() {
        for value in SwipeConfirmations::ALL {
            assert_eq!(value.as_str().parse::<SwipeConfirmations>(), Ok(value));
            let json = serde_json::to_string(&value).unwrap();
            assert_eq!(json, format!("\"{}\"", value.as_str()));
            assert_eq!(
                serde_json::from_str::<SwipeConfirmations>(&json).unwrap(),
                value
            );
        }
        assert_eq!(
            "bogus".parse::<SwipeConfirmations>(),
            Err(ParseSwipeConfirmationsError("bogus".to_owned()))
        );
    }

    #[test]
    fn game_colors_toggles_between_the_two() {
        assert_eq!(GameColors::Themed.toggled(), GameColors::Classic);
        assert_eq!(GameColors::Classic.toggled(), GameColors::Themed);
    }

    #[test]
    fn game_colors_passes_through_the_update() {
        let result = UpdateSettings::builder(Uuid::new_v4())
            .game_colors(Some(GameColors::Classic))
            .build()
            .unwrap();
        assert_eq!(result.game_colors, Some(GameColors::Classic));
    }
}
