//! Config's rules: the changes a client sends, the sparse update request
//! each one makes, the optimistic toggles that ignore stale replies and roll
//! back on failure, and the Exceptions row's picks, which save one list at a
//! time.
//!
//! Six Config buttons are optimistic toggles: Dark/Light, game colors, foil effect,
//! swipe style, swipe confirmations and Universes Beyond. Each shows its new value at once and sends it. Every
//! tap takes a [`Ticket`] from that toggle's own [`Generation`]; when the
//! reply lands, [`settle`] says what the toggle shows, or that a newer tap
//! has overtaken it. The Themes sheet saves without the guard and changes
//! nothing until the server answers. The Exceptions row keeps its own order
//! in [`ExceptionPicks`].

use std::mem;

use zwipe_core::domain::user::settings::{
    FoilEffect, GameColors, SwipeConfirmations, SwipeStyle, UserSettings,
};
use zwipe_core::domain::user::theme::ChosenTheme;
use zwipe_core::http::contracts::user::HttpUpdateSettings;

use crate::filter::fields;
use crate::generation::{Generation, Ticket};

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
    /// The Game colors button.
    GameColors(GameColors),
    /// The Swipe confirmations button.
    SwipeConfirmations(SwipeConfirmations),
    /// The Foil effect button.
    FoilEffect(FoilEffect),
    /// The Swipe style button.
    SwipeStyle(SwipeStyle),
    /// The Universes Beyond button: `true` hides them.
    HideUniversesBeyond(bool),
    /// A tap on one of the Exceptions row's chips: the whole list of franchise slugs.
    Exceptions(Vec<String>),
}

impl SettingChange {
    /// Writes the change into `settings`, the way the screen shows it
    /// before the server answers.
    pub fn apply(&self, settings: &mut UserSettings) {
        match self {
            Self::Theme { theme, dark_mode } | Self::DarkMode { theme, dark_mode } => {
                settings.theme = ChosenTheme::from_fields(theme, *dark_mode);
            }
            Self::GameColors(style) => settings.game_colors = *style,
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
                theme: settings.theme.family().to_owned(),
                dark_mode: settings.theme.is_dark(),
            },
            Self::DarkMode { .. } => Self::DarkMode {
                theme: settings.theme.family().to_owned(),
                dark_mode: settings.theme.is_dark(),
            },
            Self::GameColors(_) => Self::GameColors(settings.game_colors),
            Self::SwipeConfirmations(_) => Self::SwipeConfirmations(settings.swipe_confirmations),
            Self::FoilEffect(_) => Self::FoilEffect(settings.foil_effect),
            Self::SwipeStyle(_) => Self::SwipeStyle(settings.swipe_style),
            Self::HideUniversesBeyond(_) => {
                Self::HideUniversesBeyond(settings.exclude_universes_beyond)
            }
            Self::Exceptions(_) => Self::Exceptions(settings.universes_beyond_exceptions.clone()),
        }
    }

    /// Which optimistic toggle sent this change; `None` for the Themes
    /// sheet's save and the Exceptions row's, which settle their own way.
    #[must_use]
    pub fn toggle(&self) -> Option<Toggle> {
        match self {
            Self::DarkMode { .. } => Some(Toggle::DarkMode),
            Self::GameColors(_) => Some(Toggle::GameColors),
            Self::SwipeConfirmations(_) => Some(Toggle::SwipeConfirmations),
            Self::FoilEffect(_) => Some(Toggle::FoilEffect),
            Self::SwipeStyle(_) => Some(Toggle::SwipeStyle),
            Self::HideUniversesBeyond(_) => Some(Toggle::UniversesBeyond),
            Self::Theme { .. } | Self::Exceptions(_) => None,
        }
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
            game_colors: None,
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
            SettingChange::GameColors(style) => request.game_colors = Some(style),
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
    /// The Game colors button.
    GameColors,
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
    game_colors: Generation,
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
            Toggle::GameColors => self.game_colors,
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
            Toggle::GameColors => self.game_colors.next_ticket(),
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

/// The Exceptions row's picks while its chips save on tap.
///
/// A tap shows at once. One save is out at a time and carries the whole list
/// as it stood when it left; a tap made while it is out waits for its answer
/// and then goes with the list as it stands by then. The server so takes the
/// lists in the order they were made, and the last one it takes is the last
/// one shown, however fast the taps come.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct ExceptionPicks {
    shown: Vec<String>,
    /// The list the server last answered with.
    saved: Vec<String>,
    /// The list the save now out carries.
    sent: Option<Vec<String>>,
}

impl ExceptionPicks {
    /// Takes the account's list as a fetch brought it.
    pub fn load(&mut self, saved: Vec<String>) {
        self.shown.clone_from(&saved);
        self.saved = saved;
    }

    /// The picked franchises' slugs as the row shows them.
    #[must_use]
    pub fn shown(&self) -> &[String] {
        &self.shown
    }

    /// Picks or unpicks `slug`. Returns the list to send now, or `None`
    /// while a save is out: [`settle`](Self::settle) hands the list on once
    /// that save is answered.
    #[must_use = "the client sends the list"]
    pub fn toggle(&mut self, slug: &str) -> Option<Vec<String>> {
        self.shown = fields::toggled(mem::take(&mut self.shown), slug);
        self.send()
    }

    /// Lands the answer to the save that is out: the server's list in
    /// `reply`, or `None` when the save failed. Returns the next list to
    /// send when taps changed the picks while that save was out. With no
    /// taps since, the row shows what the server holds, so a failed save puts
    /// back the list from before it.
    #[must_use = "the client sends the list"]
    pub fn settle(&mut self, reply: Option<Vec<String>>) -> Option<Vec<String>> {
        let sent = self.sent.take();
        if let Some(saved) = reply {
            self.saved = saved;
        }
        if sent.is_some_and(|sent| !fields::same_set(&sent, &self.shown)) {
            return self.send();
        }
        self.shown.clone_from(&self.saved);
        None
    }

    /// Marks the shown list as out and returns it, unless a save already is.
    fn send(&mut self) -> Option<Vec<String>> {
        if self.sent.is_some() {
            return None;
        }
        self.sent = Some(self.shown.clone());
        self.sent.clone()
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn settings() -> UserSettings {
        UserSettings {
            theme: ChosenTheme::from_fields("gruvbox", true),
            exclude_universes_beyond: false,
            universes_beyond_exceptions: vec!["a".to_owned()],
            game_colors: GameColors::Themed,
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
            SettingChange::GameColors(GameColors::Classic),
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
        let game_colors = toggles.next_ticket(Toggle::GameColors);
        toggles.next_ticket(Toggle::UniversesBeyond);
        assert!(toggles.is_current(Toggle::DarkMode, dark));
        assert!(toggles.is_current(Toggle::GameColors, game_colors));
        let newer = toggles.next_ticket(Toggle::DarkMode);
        assert!(!toggles.is_current(Toggle::DarkMode, dark));
        assert!(toggles.is_current(Toggle::DarkMode, newer));
        assert!(
            toggles.is_current(Toggle::GameColors, game_colors),
            "game colors went stale"
        );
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
                Some(Toggle::GameColors),
                Some(Toggle::UniversesBeyond),
                None,
            ]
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
        assert_eq!(request.game_colors, None);

        let request = HttpUpdateSettings::from(SettingChange::Theme {
            theme: "dracula".to_owned(),
            dark_mode: true,
        });
        assert_eq!(request.theme.as_deref(), Some("dracula"));
        assert_eq!(request.dark_mode, Some(true));
        assert_eq!(request.game_colors, None);

        let request = HttpUpdateSettings::from(SettingChange::GameColors(GameColors::Classic));
        assert_eq!(request.game_colors, Some(GameColors::Classic));
        assert_eq!((request.theme, request.dark_mode), (None, None));
        assert_eq!(request.exclude_universes_beyond, None);
        assert_eq!(request.universes_beyond_exceptions, None);

        let request = HttpUpdateSettings::from(SettingChange::HideUniversesBeyond(true));
        assert_eq!(request.exclude_universes_beyond, Some(true));
        assert_eq!((request.theme, request.dark_mode), (None, None));
        assert_eq!(request.universes_beyond_exceptions, None);
        assert_eq!(request.game_colors, None);

        let request = HttpUpdateSettings::from(SettingChange::Exceptions(slugs(&["b"])));
        assert_eq!(request.universes_beyond_exceptions, Some(slugs(&["b"])));
        assert_eq!((request.theme, request.dark_mode), (None, None));
        assert_eq!(request.exclude_universes_beyond, None);
        assert_eq!(request.game_colors, None);
    }

    #[test]
    fn quick_taps_go_out_one_list_at_a_time_and_end_with_every_tap_saved() {
        let mut picks = ExceptionPicks::default();
        picks.load(slugs(&["a"]));
        assert_eq!(picks.toggle("b"), Some(slugs(&["a", "b"])));
        assert_eq!(picks.toggle("c"), None, "a save is out");
        assert_eq!(picks.toggle("a"), None);
        assert_eq!(picks.shown(), slugs(&["b", "c"]), "every tap shows at once");
        assert_eq!(
            picks.settle(Some(slugs(&["a", "b"]))),
            Some(slugs(&["b", "c"])),
            "the taps made meanwhile go as one list"
        );
        assert_eq!(
            picks.shown(),
            slugs(&["b", "c"]),
            "an older answer hides no tap"
        );
        assert_eq!(picks.settle(Some(slugs(&["c", "b"]))), None);
        assert_eq!(picks.shown(), slugs(&["c", "b"]), "the server's own order");
    }

    #[test]
    fn a_failed_save_puts_back_the_last_list_the_server_held() {
        let mut picks = ExceptionPicks::default();
        picks.load(slugs(&["a"]));
        let _ = picks.toggle("b");
        assert_eq!(picks.settle(None), None);
        assert_eq!(picks.shown(), slugs(&["a"]));
    }

    #[test]
    fn a_failed_save_with_taps_since_sends_the_list_again() {
        let mut picks = ExceptionPicks::default();
        let _ = picks.toggle("a");
        let _ = picks.toggle("b");
        assert_eq!(picks.settle(None), Some(slugs(&["a", "b"])));
        assert_eq!(picks.settle(None), None, "and gives up when that fails too");
        assert_eq!(picks.shown(), [""; 0]);
    }

    #[test]
    fn taps_that_cancel_out_send_nothing_more() {
        let mut picks = ExceptionPicks::default();
        let _ = picks.toggle("a");
        let _ = picks.toggle("b");
        let _ = picks.toggle("b");
        assert_eq!(picks.settle(Some(slugs(&["a"]))), None);
        assert_eq!(picks.shown(), slugs(&["a"]));
    }
}
