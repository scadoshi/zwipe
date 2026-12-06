//! Config's rules: the changes a client sends, the sparse update request
//! each one makes, the optimistic toggles that ignore stale replies and roll
//! back on failure, the Universes Beyond exception chips, and every toast
//! Config raises, in the app's words, kinds and bands.
//!
//! Six Config buttons are optimistic toggles: Dark/Light, pips, foil effect,
//! swipe style, swipe confirmations and Universes Beyond. Each shows its new value at once and sends it. Every
//! tap takes a [`Ticket`] from that toggle's own [`Generation`]; when the
//! reply lands, [`settle`] says what the toggle shows, or that a newer tap
//! has overtaken it. The Themes and Exceptions sheets save without the
//! guard and change nothing until the server answers.

use zwipe_core::domain::card::scryfall_data::universe;
use zwipe_core::domain::user::settings::{
    FoilEffect, PipStyle, SwipeConfirmations, SwipeStyle, UserSettings,
};
use zwipe_core::http::contracts::user::HttpUpdateSettings;

use crate::generation::{Generation, Ticket};
use crate::toast::{Toast, ToastKind};

/// A change to one setting, as Config sends it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SettingChange {
    /// A theme kept in the Themes sheet, in the mode it was picked in.
    Theme {
        /// The theme's slug.
        theme: String,
        /// Whether it is the dark variant.
        dark_mode: bool,
    },
    /// The Theme row's sun or moon toggle: the same theme in the other mode.
    DarkMode {
        /// The current theme's slug, sent along with the mode.
        theme: String,
        /// Whether the new mode is dark.
        dark_mode: bool,
    },
    /// The Pips button.
    Pips(PipStyle),
    /// The Swipe confirmations button.
    SwipeConfirmations(SwipeConfirmations),
    /// The Foil effect button.
    FoilEffect(FoilEffect),
    /// The Swipe style button.
    SwipeStyle(SwipeStyle),
    /// The Universes Beyond button: `true` hides them.
    HideUniversesBeyond(bool),
    /// The Exceptions sheet's Save: the whole list of franchise slugs.
    Exceptions(Vec<String>),
}

impl SettingChange {
    /// Writes the change into `settings`, the way the screen shows it
    /// before the server answers.
    pub fn apply(&self, settings: &mut UserSettings) {
        match self {
            Self::Theme { theme, dark_mode } | Self::DarkMode { theme, dark_mode } => {
                settings.theme.clone_from(theme);
                settings.dark_mode = *dark_mode;
            }
            Self::Pips(style) => settings.pip_style = *style,
            Self::SwipeConfirmations(value) => settings.swipe_confirmations = *value,
            Self::FoilEffect(value) => settings.foil_effect = *value,
            Self::SwipeStyle(value) => settings.swipe_style = *value,
            Self::HideUniversesBeyond(hide) => settings.exclude_universes_beyond = *hide,
            Self::Exceptions(slugs) => settings.universes_beyond_exceptions.clone_from(slugs),
        }
    }

    /// The settings a pick made signed out stands for: the defaults with
    /// this change applied. A client keeps them on the device and answers
    /// its own save with them, so the screen settles the way a server reply
    /// settles it; a profile's settings take over at login.
    #[must_use]
    pub fn kept_on_device(&self) -> UserSettings {
        let mut settings = UserSettings::default();
        self.apply(&mut settings);
        settings
    }

    /// The same setting as `settings` hold it now, so applying it puts
    /// back what this change replaces. Take it before [`apply`](Self::apply).
    #[must_use]
    pub fn undo(&self, settings: &UserSettings) -> Self {
        match self {
            Self::Theme { .. } => Self::Theme {
                theme: settings.theme.clone(),
                dark_mode: settings.dark_mode,
            },
            Self::DarkMode { .. } => Self::DarkMode {
                theme: settings.theme.clone(),
                dark_mode: settings.dark_mode,
            },
            Self::Pips(_) => Self::Pips(settings.pip_style),
            Self::SwipeConfirmations(_) => Self::SwipeConfirmations(settings.swipe_confirmations),
            Self::FoilEffect(_) => Self::FoilEffect(settings.foil_effect),
            Self::SwipeStyle(_) => Self::SwipeStyle(settings.swipe_style),
            Self::HideUniversesBeyond(_) => {
                Self::HideUniversesBeyond(settings.exclude_universes_beyond)
            }
            Self::Exceptions(_) => Self::Exceptions(settings.universes_beyond_exceptions.clone()),
        }
    }

    /// Which optimistic toggle sent this change; `None` for the two sheets'
    /// saves, which are not optimistic.
    #[must_use]
    pub fn toggle(&self) -> Option<Toggle> {
        match self {
            Self::DarkMode { .. } => Some(Toggle::DarkMode),
            Self::Pips(_) => Some(Toggle::Pips),
            Self::SwipeConfirmations(_) => Some(Toggle::SwipeConfirmations),
            Self::FoilEffect(_) => Some(Toggle::FoilEffect),
            Self::SwipeStyle(_) => Some(Toggle::SwipeStyle),
            Self::HideUniversesBeyond(_) => Some(Toggle::UniversesBeyond),
            Self::Theme { .. } | Self::Exceptions(_) => None,
        }
    }

    /// The words the app says once the server takes the change, read from
    /// `saved`, the settings it answered with. A theme pick and the dark
    /// mode toggle say nothing: the screen repaints, which says it.
    #[must_use]
    pub fn saved_message(&self, saved: &UserSettings) -> Option<&'static str> {
        match self {
            Self::Theme { .. } | Self::DarkMode { .. } => None,
            Self::Pips(_) => Some(match saved.pip_style {
                PipStyle::Themed => "Pips in themed colors",
                PipStyle::Classic => "Pips in classic colors",
            }),
            Self::SwipeConfirmations(_) => Some(match saved.swipe_confirmations {
                SwipeConfirmations::Chip => "Swipes confirmed in a chip",
                SwipeConfirmations::Toasts => "Swipes confirmed in toasts",
                SwipeConfirmations::Off => "Swipe confirmations off",
            }),
            Self::FoilEffect(_) => Some(match saved.foil_effect {
                FoilEffect::On => "Foil effect on",
                FoilEffect::Off => "Foil effect off",
            }),
            Self::SwipeStyle(_) => Some(match saved.swipe_style {
                SwipeStyle::Dynamic => "Dynamic swipes",
                SwipeStyle::Classic => "Classic swipes",
            }),
            Self::HideUniversesBeyond(_) if saved.exclude_universes_beyond => {
                Some("Universes Beyond hidden")
            }
            Self::HideUniversesBeyond(_) => Some("Universes Beyond shown"),
            Self::Exceptions(_) => Some("Exceptions saved"),
        }
    }

    /// The toast once the server takes the change, when it says anything
    /// (see [`saved_message`](Self::saved_message)): success. A sheet's save
    /// is up for [`QUICK`](crate::toast::QUICK); a toggle's is up for
    /// [`NORMAL`](crate::toast::NORMAL), since it changes something Config
    /// cannot show.
    #[must_use]
    pub fn saved_toast(&self, saved: &UserSettings) -> Option<Toast> {
        let message = self.saved_message(saved)?;
        Some(match self.toggle() {
            Some(_) => Toast::normal(ToastKind::Success, message),
            None => Toast::quick(ToastKind::Success, message),
        })
    }
}

impl From<SettingChange> for HttpUpdateSettings {
    /// The sparse update that sends only what the change sets. A theme and
    /// a mode always go together.
    fn from(change: SettingChange) -> Self {
        let mut request = Self {
            theme: None,
            dark_mode: None,
            exclude_universes_beyond: None,
            universes_beyond_exceptions: None,
            pip_style: None,
            swipe_confirmations: None,
            foil_effect: None,
            swipe_style: None,
        };
        match change {
            SettingChange::Theme { theme, dark_mode }
            | SettingChange::DarkMode { theme, dark_mode } => {
                request.theme = Some(theme);
                request.dark_mode = Some(dark_mode);
            }
            SettingChange::Pips(style) => request.pip_style = Some(style),
            SettingChange::SwipeConfirmations(value) => request.swipe_confirmations = Some(value),
            SettingChange::FoilEffect(value) => request.foil_effect = Some(value),
            SettingChange::SwipeStyle(value) => request.swipe_style = Some(value),
            SettingChange::HideUniversesBeyond(hide) => {
                request.exclude_universes_beyond = Some(hide);
            }
            SettingChange::Exceptions(slugs) => {
                request.universes_beyond_exceptions = Some(slugs);
            }
        }
        request
    }
}

/// One of Config's optimistic toggles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Toggle {
    /// The Theme row's sun or moon toggle.
    DarkMode,
    /// The Pips button.
    Pips,
    /// The Swipe confirmations button.
    SwipeConfirmations,
    /// The Foil effect button.
    FoilEffect,
    /// The Swipe style button.
    SwipeStyle,
    /// The Universes Beyond Show/Hide button.
    UniversesBeyond,
}

/// Each toggle's own [`Generation`], for a client that keeps them together.
/// A tap on one toggle never makes another toggle's reply stale.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Toggles {
    dark_mode: Generation,
    pips: Generation,
    swipe_confirmations: Generation,
    foil_effect: Generation,
    swipe_style: Generation,
    universes_beyond: Generation,
}

impl Toggles {
    /// The generation `toggle`'s taps count in.
    #[must_use]
    pub fn generation(self, toggle: Toggle) -> Generation {
        match toggle {
            Toggle::DarkMode => self.dark_mode,
            Toggle::Pips => self.pips,
            Toggle::SwipeConfirmations => self.swipe_confirmations,
            Toggle::FoilEffect => self.foil_effect,
            Toggle::SwipeStyle => self.swipe_style,
            Toggle::UniversesBeyond => self.universes_beyond,
        }
    }

    /// Takes a ticket for a new tap on `toggle`, which is now its latest.
    pub fn next_ticket(&mut self, toggle: Toggle) -> Ticket {
        match toggle {
            Toggle::DarkMode => self.dark_mode.next_ticket(),
            Toggle::Pips => self.pips.next_ticket(),
            Toggle::SwipeConfirmations => self.swipe_confirmations.next_ticket(),
            Toggle::FoilEffect => self.foil_effect.next_ticket(),
            Toggle::SwipeStyle => self.swipe_style.next_ticket(),
            Toggle::UniversesBeyond => self.universes_beyond.next_ticket(),
        }
    }

    /// Whether `ticket` is still `toggle`'s latest tap.
    #[must_use]
    pub fn is_current(self, toggle: Toggle, ticket: Ticket) -> bool {
        self.generation(toggle).is_current(ticket)
    }
}

/// What a toggle shows once the request holding `ticket` answers: the
/// server's value in `reply`, or `prev` (the value from before that tap)
/// when the request failed. `None` leaves the toggle alone, since a newer
/// tap's request owns it now.
#[must_use]
pub fn settle<T>(generation: Generation, ticket: Ticket, reply: Option<T>, prev: T) -> Option<T> {
    generation.is_current(ticket).then(|| reply.unwrap_or(prev))
}

/// The saved exceptions as the Exceptions row's chips show them: franchise
/// names, alphabetical, with slugs this build does not know dropped.
#[must_use]
pub fn exception_names<S: AsRef<str>>(slugs: &[S]) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = slugs
        .iter()
        .filter_map(|slug| universe::franchise_by_slug(slug.as_ref()))
        .map(|franchise| franchise.name)
        .collect();
    names.sort_unstable();
    names
}

/// The toast when the Exceptions sheet closes on a draft that differs from
/// the saved list: info, up for [`QUICK`](crate::toast::QUICK). A draft that
/// matches says nothing.
#[must_use]
pub fn exceptions_unchanged() -> Toast {
    Toast::quick(ToastKind::Info, "Exceptions unchanged")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::toast::{NORMAL, QUICK};

    fn settings() -> UserSettings {
        UserSettings {
            theme: "gruvbox".to_owned(),
            dark_mode: true,
            exclude_universes_beyond: false,
            universes_beyond_exceptions: vec!["a".to_owned()],
            pip_style: PipStyle::Themed,
            swipe_confirmations: SwipeConfirmations::Chip,
            foil_effect: FoilEffect::On,
            swipe_style: SwipeStyle::Dynamic,
        }
    }

    fn slugs(items: &[&str]) -> Vec<String> {
        items.iter().map(ToString::to_string).collect()
    }

    fn every_change() -> Vec<SettingChange> {
        vec![
            SettingChange::Theme {
                theme: "dracula".to_owned(),
                dark_mode: false,
            },
            SettingChange::DarkMode {
                theme: "gruvbox".to_owned(),
                dark_mode: false,
            },
            SettingChange::Pips(PipStyle::Classic),
            SettingChange::HideUniversesBeyond(true),
            SettingChange::Exceptions(slugs(&["b", "c"])),
        ]
    }

    #[test]
    fn a_reply_overtaken_by_a_newer_tap_changes_nothing() {
        let mut generation = Generation::default();
        let first = generation.next_ticket();
        let second = generation.next_ticket();
        assert_eq!(
            settle(generation, second, Some(false), true),
            Some(false),
            "the newest reply lands"
        );
        assert_eq!(
            settle(generation, first, Some(true), false),
            None,
            "a late older reply is dropped"
        );
        assert_eq!(
            settle(generation, first, None, false),
            None,
            "and so is a late older failure"
        );
    }

    #[test]
    fn the_latest_failure_rolls_back_to_the_value_before_its_tap() {
        let mut generation = Generation::default();
        let _first = generation.next_ticket();
        let second = generation.next_ticket();
        assert_eq!(settle(generation, second, None, true), Some(true));
    }

    #[test]
    fn toggles_count_their_taps_apart() {
        let mut toggles = Toggles::default();
        let dark = toggles.next_ticket(Toggle::DarkMode);
        let pips = toggles.next_ticket(Toggle::Pips);
        toggles.next_ticket(Toggle::UniversesBeyond);
        assert!(toggles.is_current(Toggle::DarkMode, dark));
        assert!(toggles.is_current(Toggle::Pips, pips));
        let newer = toggles.next_ticket(Toggle::DarkMode);
        assert!(!toggles.is_current(Toggle::DarkMode, dark));
        assert!(toggles.is_current(Toggle::DarkMode, newer));
        assert!(toggles.is_current(Toggle::Pips, pips), "pips went stale");
    }

    #[test]
    fn undo_puts_back_what_the_change_replaced() {
        for change in every_change() {
            let before = settings();
            let undo = change.undo(&before);
            let mut shown = before.clone();
            change.apply(&mut shown);
            assert_ne!(shown, before, "{change:?} changed nothing");
            undo.apply(&mut shown);
            assert_eq!(shown, before, "{change:?}");
        }
    }

    #[test]
    fn only_the_three_buttons_are_toggles() {
        let toggles: Vec<Option<Toggle>> =
            every_change().iter().map(SettingChange::toggle).collect();
        assert_eq!(
            toggles,
            [
                None,
                Some(Toggle::DarkMode),
                Some(Toggle::Pips),
                Some(Toggle::UniversesBeyond),
                None,
            ]
        );
    }

    #[test]
    fn each_saved_toast_has_the_apps_words_kind_and_band() {
        let mut on = settings();
        on.dark_mode = true;
        on.pip_style = PipStyle::Themed;
        on.exclude_universes_beyond = true;
        let mut off = settings();
        off.dark_mode = false;
        off.pip_style = PipStyle::Classic;
        off.exclude_universes_beyond = false;

        let theme = SettingChange::Theme {
            theme: "dracula".to_owned(),
            dark_mode: true,
        };
        let dark = SettingChange::DarkMode {
            theme: "gruvbox".to_owned(),
            dark_mode: true,
        };
        let pips = SettingChange::Pips(PipStyle::Themed);
        let universes = SettingChange::HideUniversesBeyond(true);
        let exceptions = SettingChange::Exceptions(Vec::new());
        for (change, saved) in [(&theme, &on), (&dark, &on), (&dark, &off)] {
            assert_eq!(change.saved_toast(saved), None, "{change:?}");
        }
        let cases: [(&SettingChange, &UserSettings, &str, Duration); 6] = [
            (&pips, &on, "Pips in themed colors", NORMAL),
            (&pips, &off, "Pips in classic colors", NORMAL),
            (&universes, &on, "Universes Beyond hidden", NORMAL),
            (&universes, &off, "Universes Beyond shown", NORMAL),
            (&exceptions, &on, "Exceptions saved", QUICK),
            (&exceptions, &off, "Exceptions saved", QUICK),
        ];
        for (change, saved, words, band) in cases {
            assert_eq!(
                change.saved_toast(saved),
                Some(Toast::new(ToastKind::Success, words, band)),
                "{change:?}"
            );
        }
    }

    #[test]
    fn the_saved_words_follow_the_reply_not_the_request() {
        let mut saved = settings();
        saved.exclude_universes_beyond = false;
        let asked_to_hide = SettingChange::HideUniversesBeyond(true);
        assert_eq!(
            asked_to_hide.saved_message(&saved),
            Some("Universes Beyond shown")
        );
    }

    #[test]
    fn the_unchanged_toast_has_the_apps_words_kind_and_band() {
        assert_eq!(
            exceptions_unchanged(),
            Toast::new(ToastKind::Info, "Exceptions unchanged", QUICK)
        );
    }

    #[test]
    fn each_change_sends_only_its_own_fields() {
        let request = HttpUpdateSettings::from(SettingChange::DarkMode {
            theme: "gruvbox".to_owned(),
            dark_mode: false,
        });
        assert_eq!(request.theme.as_deref(), Some("gruvbox"));
        assert_eq!(request.dark_mode, Some(false));
        assert_eq!(request.exclude_universes_beyond, None);
        assert_eq!(request.universes_beyond_exceptions, None);
        assert_eq!(request.pip_style, None);

        let request = HttpUpdateSettings::from(SettingChange::Theme {
            theme: "dracula".to_owned(),
            dark_mode: true,
        });
        assert_eq!(request.theme.as_deref(), Some("dracula"));
        assert_eq!(request.dark_mode, Some(true));
        assert_eq!(request.pip_style, None);

        let request = HttpUpdateSettings::from(SettingChange::Pips(PipStyle::Classic));
        assert_eq!(request.pip_style, Some(PipStyle::Classic));
        assert_eq!((request.theme, request.dark_mode), (None, None));
        assert_eq!(request.exclude_universes_beyond, None);
        assert_eq!(request.universes_beyond_exceptions, None);

        let request = HttpUpdateSettings::from(SettingChange::HideUniversesBeyond(true));
        assert_eq!(request.exclude_universes_beyond, Some(true));
        assert_eq!((request.theme, request.dark_mode), (None, None));
        assert_eq!(request.universes_beyond_exceptions, None);
        assert_eq!(request.pip_style, None);

        let request = HttpUpdateSettings::from(SettingChange::Exceptions(slugs(&["b"])));
        assert_eq!(request.universes_beyond_exceptions, Some(slugs(&["b"])));
        assert_eq!((request.theme, request.dark_mode), (None, None));
        assert_eq!(request.exclude_universes_beyond, None);
        assert_eq!(request.pip_style, None);
    }

    #[test]
    fn unknown_slugs_drop_out_of_the_chips() {
        assert_eq!(
            exception_names(&slugs(&["not-a-franchise"])),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn known_slugs_show_by_name_in_order() {
        let mut known: Vec<String> = universe::selectable_franchises()
            .take(3)
            .map(|f| f.slug.to_owned())
            .collect();
        known.reverse();
        known.push("not-a-franchise".to_owned());
        let names = exception_names(&known);
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.is_sorted(), "{names:?}");
    }
}
