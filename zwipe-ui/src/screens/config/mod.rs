//! Config: the theme's sun or moon toggle and the Themes sheet, the game colors, Universes Beyond and its exceptions.
//!
//! The theme and the game colors are the client's live values, since every screen draws in them and the Themes sheet previews over them. The client hands them in on the action that changes them, and the model says what to draw through [`Effect::ShowTheme`], [`Effect::ShowGameColors`] and their saved forms. Universes Beyond and its exceptions are the model's: they wait for the settings to load, and stay off for the visit if the load fails.
//!
//! Dark/Light, game colors and Universes Beyond are optimistic toggles. Each tap shows its new value at once and takes a ticket from that toggle's own generation in [`Toggles`]; when the reply lands, [`settings::settle`] keeps the server's value, puts back the value from before that tap when the request failed, or ignores a reply a newer tap has overtaken. The Themes sheet saves without the guard, and every one of its replies lands. Whether it is up stays in the client: the model only says when to open or close it. An exception chip shows its tap at once too, and its saves go out one list at a time, in [`ExceptionPicks`].

#[cfg(test)]
mod tests;

use orangui_core::theme;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::domain::user::settings::{
    FoilEffect, GameColors, SwipeConfirmations, SwipeStyle, UserSettings,
};

use crate::generation::{Generation, Ticket};
use crate::settings::{self, ExceptionPicks, SettingChange, Toggle, Toggles};
use crate::toast::Toast;

/// The screen's title.
pub const TITLE: &str = "Settings";

/// The line over the lists when the account's settings fail to load; Retry fetches them again.
pub const LOAD_FAILED: &str = "Couldn't load your settings";

/// The header of the list with the theme and game colors.
pub const APPEARANCE: &str = "Appearance";

/// The header of the list with Universes Beyond and its exceptions.
pub const CARDS: &str = "Cards";

/// The Game colors row's label.
pub const GAME_COLORS: &str = "Game colors";

/// The Universes Beyond row's label.
pub const UNIVERSES_BEYOND: &str = "Universes Beyond";

/// The Exceptions row's label.
pub const EXCEPTIONS: &str = "Exceptions";

/// The App icon row's label, and its sheet's title.
pub const APP_ICON: &str = "App icon";

/// The App icon row's pencil, which opens the App icon sheet: its `aria-label` and tooltip.
pub const CHANGE_APP_ICON: &str = "Change app icon";

/// The Universes Beyond button while they are hidden.
pub const HIDE: &str = "Hide";

/// The Universes Beyond button while they show.
pub const SHOW: &str = "Show";

/// The Swipe confirmations row's label.
pub const SWIPE_CONFIRMATIONS: &str = "Swipe confirmations";

/// The Swipe confirmations button's text for `value`.
#[must_use]
pub fn swipe_confirmations_label(value: SwipeConfirmations) -> &'static str {
    match value {
        SwipeConfirmations::Chip => "Chip",
        SwipeConfirmations::Toasts => "Toasts",
        SwipeConfirmations::Off => "Off",
    }
}

/// The Font row's label: the typeface the app's words are set in, kept on the device.
pub const FONT: &str = "Font";

/// The Foil effect row's label: whether a lifted foil card draws as foil.
pub const FOIL_EFFECT: &str = "Foil effect";

/// The Foil effect button's text for `value`.
#[must_use]
pub fn foil_effect_label(value: FoilEffect) -> &'static str {
    match value {
        FoilEffect::On => "On",
        FoilEffect::Off => "Off",
    }
}

/// The Swipe style row's label: how a swipe stack's top card moves.
pub const SWIPE_STYLE: &str = "Swipe style";

/// The Swipe style button's text for `value`.
#[must_use]
pub fn swipe_style_label(value: SwipeStyle) -> &'static str {
    match value {
        SwipeStyle::Dynamic => "Dynamic",
        SwipeStyle::Classic => "Classic",
    }
}

/// The Game colors button's text for `style`.
#[must_use]
pub fn game_colors_label(style: GameColors) -> &'static str {
    match style {
        GameColors::Themed => "Themed",
        GameColors::Classic => "Classic",
    }
}

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// The screen the user came from, from Back. The app reaches Config from Home's bar and goes back there through its history.
    Previous,
}

/// Config's sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// The Themes sheet, which previews a theme over the whole client.
    Themes,
}

/// A theme in one mode, as Config shows and sends it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Theme {
    /// The theme's slug.
    pub name: String,
    /// Whether it is the dark variant.
    pub dark_mode: bool,
}

/// Where the settings fetch stands. Only Universes Beyond and its exceptions wait on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// The fetch is out: the Universes Beyond buttons are off.
    Loading,
    /// The fetch failed: the Universes Beyond buttons stay off for the visit.
    Failed,
    /// The settings arrived: the Universes Beyond button is on, and the exception chips while they are hidden.
    Loaded,
}

/// One save in flight, as [`Effect::Save`] hands it out and [`Action::Saved`] or [`Action::SaveFailed`] hands it back. Compare nothing on it; the model does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SaveTicket {
    slot: Slot,
    ticket: Ticket,
}

/// Which control a save came from: a toggle, whose stale replies drop out, the Themes sheet, whose replies all land, or the exception chips, whose saves go out one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    Toggle(Toggle),
    Themes,
    Exceptions,
}

/// What a user does on Config, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Offers the screen's hint and fetches the settings, as the screen does when it opens. What has loaded stays shown.
    Load,
    /// The settings arrived for the fetch holding `ticket`.
    Loaded {
        /// The ticket from the [`Effect::FetchSettings`] this answers.
        ticket: Ticket,
        /// The account's settings.
        settings: Box<UserSettings>,
    },
    /// The fetch holding `ticket` failed. The client has already reported it; the app raises no toast for it.
    Failed {
        /// The ticket from the [`Effect::FetchSettings`] this answers.
        ticket: Ticket,
    },
    /// Presses the Theme row's sun or moon toggle.
    ToggleDarkMode {
        /// The theme the client draws in now.
        shown: Theme,
    },
    /// Presses the Theme row's Change.
    OpenThemes,
    /// Saves a theme picked in the Themes sheet, which stays open and keeps drawing in the pick.
    KeepTheme(Theme),
    /// Picks game colors.
    PickGameColors {
        /// The game colors the client draws in now.
        shown: GameColors,
        /// The style picked.
        picked: GameColors,
    },
    /// Picks a value of Swipe confirmations, Foil effect, Swipe style or Universes Beyond. Does nothing until the settings load, or for the value already shown.
    Pick(SettingChange),
    /// Taps the Exceptions row's chip for the franchise with this slug: picks or unpicks it at once and saves the whole list. Does nothing unless the settings loaded and Universes Beyond is hidden.
    ToggleException(String),
    /// The save holding `ticket` went through, and the server answered with `settings`.
    Saved {
        /// The ticket from the [`Effect::Save`] this answers.
        ticket: SaveTicket,
        /// The account's settings as the server holds them now.
        settings: Box<UserSettings>,
    },
    /// The save holding `ticket` failed. The client has already reported it and raised its error toast.
    SaveFailed {
        /// The ticket from the [`Effect::Save`] this answers.
        ticket: SaveTicket,
    },
    /// Goes back to the screen before.
    Back,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Fetches the settings and answers with [`Action::Loaded`] or [`Action::Failed`] carrying this ticket.
    FetchSettings(Ticket),
    /// Sends the change as its sparse update and answers with [`Action::Saved`] or [`Action::SaveFailed`] carrying this ticket.
    Save {
        /// The ticket to hand back.
        ticket: SaveTicket,
        /// What to send.
        change: SettingChange,
    },
    /// Draws the client in this theme: a Dark/Light tap's new mode, or the mode from before a tap whose save failed.
    ShowTheme(Theme),
    /// Draws mana pips and rarity chips in this style: a tap's new style, the loaded setting, or the style from before a tap whose save failed.
    ShowGameColors(GameColors),
    /// The server holds this theme: draw in it, resolved the way the client reads a theme from the account.
    ThemeSaved(Theme),
    /// The server holds this game colors value: draw in it and keep it with the stored session, so the next launch opens with it.
    GameColorsSaved(GameColors),
    /// The server took this swipe confirmations value: keep it where the swipe screens read it.
    SwipeConfirmationsSaved(SwipeConfirmations),
    /// The server took this foil effect value: keep it where lifted cards read it.
    FoilEffectSaved(FoilEffect),
    /// The server took this swipe style: keep it where the swipe stacks read it.
    SwipeStyleSaved(SwipeStyle),
    /// Opens this sheet.
    OpenSheet(Sheet),
    /// Closes this sheet.
    CloseSheet(Sheet),
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
}

/// The settings fetch as the last reply left it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Load {
    #[default]
    Loading,
    Failed,
    Loaded,
}

/// Whether the visit has offered a one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// A save the server has not answered yet.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Waiting {
    ticket: SaveTicket,
    change: SettingChange,
    /// The same setting as it stood before the change, put back if a toggle's save fails. The Themes sheet's save and an exception chip's never read it and keep their own change here.
    undo: SettingChange,
}

/// Config for one visit. Starts loading with Universes Beyond shown and no exceptions; send [`Action::Load`] to start the fetch.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    load: Load,
    swipe_confirmations: SwipeConfirmations,
    foil_effect: FoilEffect,
    swipe_style: SwipeStyle,
    hide_universes_beyond: bool,
    exceptions: ExceptionPicks,
    hint: HintOffer,
    generation: Generation,
    toggles: Toggles,
    themes: Generation,
    exception_saves: Generation,
    waiting: Vec<Waiting>,
}

impl State {
    /// The screen as it first draws: loading, Universes Beyond shown, no exceptions.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// A fetch reply whose ticket a newer [`Action::Load`] has replaced changes nothing, and so does a toggle's save reply that a newer tap on the same toggle has overtaken. Config's hint is offered once per visit as the screen opens.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load => self.load(),
            Action::Loaded { ticket, settings } => self.loaded(ticket, *settings),
            Action::Failed { ticket } => {
                if self.generation.is_current(ticket) && self.load == Load::Loading {
                    self.load = Load::Failed;
                }
                Vec::new()
            }
            Action::ToggleDarkMode { shown } => self.toggle_dark_mode(shown),
            Action::OpenThemes => vec![Effect::OpenSheet(Sheet::Themes)],
            Action::KeepTheme(theme) => {
                let change = SettingChange::Theme {
                    theme: theme.name,
                    dark_mode: theme.dark_mode,
                };
                vec![self.send(Slot::Themes, change.clone(), change)]
            }
            Action::PickGameColors { shown, picked } if picked != shown => vec![
                Effect::ShowGameColors(picked),
                self.send(
                    Slot::Toggle(Toggle::GameColors),
                    SettingChange::GameColors(picked),
                    SettingChange::GameColors(shown),
                ),
            ],
            Action::PickGameColors { .. } => Vec::new(),
            Action::Pick(change) => self.pick(change),
            Action::ToggleException(slug) => self.toggle_exception(&slug),
            Action::Saved { ticket, settings } => self.settle(ticket, Some(&settings)),
            Action::SaveFailed { ticket } => self.settle(ticket, None),
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
        }
    }

    /// Where the settings fetch stands.
    #[must_use]
    pub fn status(&self) -> Status {
        match self.load {
            Load::Loading => Status::Loading,
            Load::Failed => Status::Failed,
            Load::Loaded => Status::Loaded,
        }
    }

    /// Whether the Universes Beyond button can be pressed: once the settings loaded.
    #[must_use]
    pub fn universes_beyond_enabled(&self) -> bool {
        self.load == Load::Loaded
    }

    /// What the Swipe confirmations button shows.
    #[must_use]
    pub fn swipe_confirmations(&self) -> SwipeConfirmations {
        self.swipe_confirmations
    }

    /// What the Foil effect button shows.
    #[must_use]
    pub fn foil_effect(&self) -> FoilEffect {
        self.foil_effect
    }

    /// What the Swipe style button shows.
    #[must_use]
    pub fn swipe_style(&self) -> SwipeStyle {
        self.swipe_style
    }

    /// Whether Universes Beyond cards are hidden, as the button shows it.
    #[must_use]
    pub fn hides_universes_beyond(&self) -> bool {
        self.hide_universes_beyond
    }

    /// The Universes Beyond button's text: [`HIDE`] while they are hidden, else [`SHOW`].
    #[must_use]
    pub fn universes_beyond_label(&self) -> &'static str {
        if self.hide_universes_beyond {
            HIDE
        } else {
            SHOW
        }
    }

    /// Whether the Exceptions row's chips can be tapped: once the settings loaded, while Universes Beyond is hidden.
    #[must_use]
    pub fn exceptions_enabled(&self) -> bool {
        self.universes_beyond_enabled() && self.hide_universes_beyond
    }

    /// Whether the Exceptions row and its chips draw muted: while Universes Beyond shows, since the exceptions do nothing then.
    #[must_use]
    pub fn exceptions_muted(&self) -> bool {
        !self.hide_universes_beyond
    }

    /// The picked exceptions' slugs as the row shows them: every tap at once, and the server's own order once a save settles.
    #[must_use]
    pub fn exceptions(&self) -> &[String] {
        self.exceptions.shown()
    }

    /// Starts a fetch, offering the hint the first time.
    fn load(&mut self) -> Vec<Effect> {
        if self.load == Load::Failed {
            self.load = Load::Loading;
        }
        let mut effects = Vec::new();
        if self.hint == HintOffer::Waiting {
            self.hint = HintOffer::Offered;
            effects.push(Effect::OfferHint(OneTimeHint::Config));
        }
        effects.push(Effect::FetchSettings(self.generation.next_ticket()));
        effects
    }

    /// Lands the settings fetched under `ticket`, unless a newer fetch has replaced it.
    fn loaded(&mut self, ticket: Ticket, settings: UserSettings) -> Vec<Effect> {
        if !self.generation.is_current(ticket) {
            return Vec::new();
        }
        self.load = Load::Loaded;
        self.swipe_confirmations = settings.swipe_confirmations;
        self.foil_effect = settings.foil_effect;
        self.swipe_style = settings.swipe_style;
        self.hide_universes_beyond = settings.exclude_universes_beyond;
        self.exceptions.load(settings.universes_beyond_exceptions);
        vec![Effect::ShowGameColors(settings.game_colors)]
    }

    /// Shows `shown` in the other mode at once and saves it. A theme with no light mode
    /// stays as it is, with nothing sent.
    fn toggle_dark_mode(&mut self, shown: Theme) -> Vec<Effect> {
        if shown.dark_mode && theme::is_dark_only(&shown.name) {
            return Vec::new();
        }
        let next = Theme {
            name: shown.name.clone(),
            dark_mode: !shown.dark_mode,
        };
        let change = SettingChange::DarkMode {
            theme: next.name.clone(),
            dark_mode: next.dark_mode,
        };
        let undo = SettingChange::DarkMode {
            theme: shown.name,
            dark_mode: shown.dark_mode,
        };
        vec![
            Effect::ShowTheme(next),
            self.send(Slot::Toggle(Toggle::DarkMode), change, undo),
        ]
    }

    /// Shows the picked value of one of the model's own settings at once and saves it, once the settings loaded.
    fn pick(&mut self, change: SettingChange) -> Vec<Effect> {
        if self.load != Load::Loaded {
            return Vec::new();
        }
        let shown = match change {
            SettingChange::SwipeConfirmations(_) => {
                SettingChange::SwipeConfirmations(self.swipe_confirmations)
            }
            SettingChange::FoilEffect(_) => SettingChange::FoilEffect(self.foil_effect),
            SettingChange::SwipeStyle(_) => SettingChange::SwipeStyle(self.swipe_style),
            SettingChange::HideUniversesBeyond(_) => {
                SettingChange::HideUniversesBeyond(self.hide_universes_beyond)
            }
            SettingChange::Theme { .. }
            | SettingChange::DarkMode { .. }
            | SettingChange::GameColors(_)
            | SettingChange::Exceptions(_) => return Vec::new(),
        };
        let Some(toggle) = change.toggle().filter(|_| change != shown) else {
            return Vec::new();
        };
        let _ = self.show(change.clone(), /* saved */ false);
        vec![self.send(Slot::Toggle(toggle), change, shown)]
    }

    /// Shows the tap on the chip for `slug` at once and saves the list, unless a save is out: that save's answer sends what changed since.
    fn toggle_exception(&mut self, slug: &str) -> Vec<Effect> {
        if !self.exceptions_enabled() {
            return Vec::new();
        }
        let list = self.exceptions.toggle(slug);
        self.send_exceptions(list)
    }

    /// The save of `list`, when there is one to send.
    fn send_exceptions(&mut self, list: Option<Vec<String>>) -> Vec<Effect> {
        let Some(slugs) = list else {
            return Vec::new();
        };
        let change = SettingChange::Exceptions(slugs);
        vec![self.send(Slot::Exceptions, change.clone(), change)]
    }

    /// Takes a ticket for a save from `slot`, keeps the change and its undo for the reply, and returns the effect that sends it.
    fn send(&mut self, slot: Slot, change: SettingChange, undo: SettingChange) -> Effect {
        let ticket = SaveTicket {
            slot,
            ticket: match slot {
                Slot::Toggle(toggle) => self.toggles.next_ticket(toggle),
                Slot::Themes => self.themes.next_ticket(),
                Slot::Exceptions => self.exception_saves.next_ticket(),
            },
        };
        self.waiting.push(Waiting {
            ticket,
            change: change.clone(),
            undo,
        });
        Effect::Save { ticket, change }
    }

    /// Lands the reply to the save holding `ticket`: `saved` is the server's settings, or `None` when the save failed.
    fn settle(&mut self, ticket: SaveTicket, saved: Option<&UserSettings>) -> Vec<Effect> {
        let Some(at) = self.waiting.iter().position(|w| w.ticket == ticket) else {
            return Vec::new();
        };
        let waiting = self.waiting.remove(at);
        // `undo` read from the reply is the change as the server holds it.
        let held = saved.map(|settings| waiting.change.undo(settings));
        let shown = match ticket.slot {
            Slot::Toggle(toggle) => {
                let generation = self.toggles.generation(toggle);
                settings::settle(generation, ticket.ticket, held, waiting.undo)
            }
            // The sheet's save changes nothing on failure, and every reply lands.
            Slot::Themes => held,
            Slot::Exceptions => {
                let reply = saved.map(|settings| settings.universes_beyond_exceptions.clone());
                let list = self.exceptions.settle(reply);
                return self.send_exceptions(list);
            }
        };
        let Some(shown) = shown else {
            return Vec::new();
        };
        self.show(shown, /* saved */ saved.is_some())
            .into_iter()
            .collect()
    }

    /// Puts `change` on screen: the model's own settings change here, the client's come back as an effect. `saved` says the server holds it.
    fn show(&mut self, change: SettingChange, saved: bool) -> Option<Effect> {
        match change {
            SettingChange::Theme { theme, dark_mode }
            | SettingChange::DarkMode { theme, dark_mode } => {
                let theme = Theme {
                    name: theme,
                    dark_mode,
                };
                Some(if saved {
                    Effect::ThemeSaved(theme)
                } else {
                    Effect::ShowTheme(theme)
                })
            }
            SettingChange::GameColors(style) => Some(if saved {
                Effect::GameColorsSaved(style)
            } else {
                Effect::ShowGameColors(style)
            }),
            SettingChange::SwipeConfirmations(value) => {
                self.swipe_confirmations = value;
                saved.then_some(Effect::SwipeConfirmationsSaved(value))
            }
            SettingChange::FoilEffect(value) => {
                self.foil_effect = value;
                saved.then_some(Effect::FoilEffectSaved(value))
            }
            SettingChange::SwipeStyle(value) => {
                self.swipe_style = value;
                saved.then_some(Effect::SwipeStyleSaved(value))
            }
            SettingChange::HideUniversesBeyond(hide) => {
                self.hide_universes_beyond = hide;
                None
            }
            // The picks settle their own saves.
            SettingChange::Exceptions(_) => None,
        }
    }
}
