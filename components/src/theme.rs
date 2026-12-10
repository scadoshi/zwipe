//! The theme a user saved, as the theme the UI kit displays.
//!
//! The hosts hold one theme type, orangui's [`ThemeConfig`], since every theme
//! hook and picker takes it. zwipe-core keeps its own copy of the theme list
//! because zerver validates a saved theme against it and core cannot depend on
//! a UI crate. It keeps the themes the kit cut, so a test below holds the
//! kit's list inside it. A `From` impl cannot
//! join two foreign types (the orphan rule), so the conversion is a function.

use orangui::ThemeConfig;
use zwipe_core::domain::user::models::settings::{FoilEffect, GameColors, UserSettings};

/// The theme a user's saved settings select. A retired slug moves to its
/// replacement, one this build does not know (a cut theme, or one added
/// after it) falls back to the default theme in the same mode, and a theme
/// with no light mode reads as dark whatever mode was saved with it.
#[must_use]
pub fn theme_from_settings(settings: &UserSettings) -> ThemeConfig {
    ThemeConfig {
        name: settings.theme.family().to_owned(),
        is_dark: settings.theme.is_dark(),
    }
    .resolve()
}

/// The class the game colors add beside the theme class: `pips-classic` puts
/// back the classic fills in `magic.css`, and the theme's own colors need no
/// class.
#[must_use]
pub const fn game_colors_class(color: GameColors) -> &'static str {
    match color {
        GameColors::Themed => "",
        GameColors::Classic => "pips-classic",
    }
}

/// The class the foil effect adds beside the theme class: `foil-effect-off`
/// draws every lifted card as a nonfoil, and the default needs no class.
#[must_use]
pub const fn foil_effect_class(effect: FoilEffect) -> &'static str {
    match effect {
        FoilEffect::On => "",
        FoilEffect::Off => "foil-effect-off",
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::user::settings as core;
    use zwipe_core::domain::user::theme::ChosenTheme;

    #[test]
    fn only_the_classic_pips_add_a_class() {
        assert_eq!(
            super::game_colors_class(core::GameColors::Classic),
            "pips-classic"
        );
        assert_eq!(super::game_colors_class(core::GameColors::Themed), "");
    }

    /// The server keeps the themes the kit cut, so apps that still offer
    /// them can save them; every theme the kit draws is one the server takes.
    #[test]
    fn the_server_takes_every_orangui_theme() {
        for theme in orangui::ALLOWED_THEMES {
            assert!(core::ALLOWED_THEMES.contains(theme), "{theme}");
        }
        assert_eq!(core::COLORBLIND_THEMES, orangui::COLORBLIND_THEMES);
        assert_eq!(core::RENAMED_THEMES, orangui::RETIRED_THEMES);
    }

    /// The server refuses to hold a theme with no light mode in light, from
    /// its own copy of the list.
    #[test]
    fn the_server_and_orangui_agree_on_the_dark_only_themes() {
        assert_eq!(core::DARK_ONLY_THEMES, orangui::DARK_ONLY_THEMES);
        for theme in core::ALLOWED_THEMES {
            assert_eq!(
                core::is_dark_only(theme),
                orangui::is_dark_only(theme),
                "{theme}"
            );
        }
        for (retired, _) in core::RENAMED_THEMES {
            assert_eq!(
                core::is_dark_only(retired),
                orangui::is_dark_only(retired),
                "{retired}"
            );
        }
    }

    /// zerver draws share preview images from its own copy of the theme
    /// palettes, since it can't depend on orangui. The copy holds every theme
    /// the server takes, the ones the kit cut included, and each theme the kit
    /// draws reads exactly as orangui's block; after `cargo update -p orangui`,
    /// copy the changed blocks over.
    #[test]
    fn the_share_preview_themes_match_orangui() {
        let vendored = include_str!("../../zerver/assets/share_preview/themes.css");
        let block = |css: &'static str, class: &str| {
            css.split_once(&format!(".{class} {{"))
                .and_then(|(_, rest)| rest.split_once('}'))
                .map(|(body, _)| body)
        };
        for class in orangui::theme_classes() {
            let kit = block(orangui::THEMES_CSS, &class);
            assert!(kit.is_some(), "orangui has no {class}");
            assert_eq!(
                block(vendored, &class),
                kit,
                "zerver/assets/share_preview/themes.css' {class} differs from orangui's"
            );
        }
    }

    #[test]
    fn saved_settings_always_name_a_theme_with_a_palette() {
        let settings = |theme: &str, dark_mode: bool| core::UserSettings {
            theme: ChosenTheme::from_fields(theme, dark_mode),
            ..core::UserSettings::default()
        };
        let read = |theme: &str, dark: bool| {
            let shown = super::theme_from_settings(&settings(theme, dark));
            (shown.name, shown.is_dark)
        };
        assert_eq!(read("github", false), ("github".to_string(), false));
        assert_eq!(read("osaka-jade", false), ("osaka-jade".to_string(), false));
        for slug in orangui::DARK_ONLY_THEMES {
            assert_eq!(
                read(slug, false),
                ((*slug).to_string(), true),
                "a light mode saved with a dark-only theme reads as that theme in dark"
            );
            assert_eq!(
                super::theme_from_settings(&settings(slug, false)).css_class(),
                format!("theme-{slug}-dark")
            );
        }
        assert_eq!(read("visual-studio", true), ("vscode".to_string(), true));
        assert_eq!(
            read("flexoki", false),
            ("gruvbox".to_string(), false),
            "a cut theme the server still holds keeps its mode"
        );
        assert_eq!(
            read("a-theme-from-a-newer-build", true),
            ("gruvbox".to_string(), true)
        );
    }

    #[test]
    fn core_theme_names_match_orangui() {
        for slug in orangui::ALLOWED_THEMES {
            assert_eq!(
                core::display_theme_name(slug),
                orangui::display_theme_name(slug),
                "{slug}"
            );
        }
    }
}
