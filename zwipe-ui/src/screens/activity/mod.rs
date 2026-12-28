//! Activity: how the user picks, read from their swipes. Totals, the Card roles and Oracle tags tables, the Most skipped cards, and the year's heatmap last.
//!
//! The client keeps a [`State`] while the screen is up and drops it on leaving. The numbers come from [`crate::activity`]; the model decides what shows and which line stands in for an empty part. The heatmap's picked day and its release after [`crate::timing::HEAT_PICK`], the table row a tap opens, and every sweep stay in the client: they are layout and animation.

#[cfg(test)]
mod tests;

use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::suggestions::{HttpActivity, HttpHardPass};

use crate::activity::{self, Bar, HeatLayout, OutcomeRow};
use crate::generation::{Generation, Ticket};

/// The screen's title.
pub const TITLE: &str = "Activity";

/// The line in place of the sections when the activity failed to load.
pub const LOAD_FAILED: &str = "Couldn't load your activity";

/// The line in place of the sections when the account has nothing to show yet.
pub const NOTHING_YET: &str = "Swipe some cards to see your activity";

/// The Totals chart's title, under the counts.
pub const TOTALS: &str = "Totals";

/// Words as wide as a typical loaded year's readout tags, four-digit counts, which the loading
/// ghost draws invisible in each tag's box, so the readout keeps its lines when the year lands.
pub const READOUT_GHOST_TAGS: [&str; 2] = ["0,000 swipes", "0,000 searches"];

/// The header over the tables' split bars: the cards dealt, by what the swipe did with them.
pub const SWIPES_COLUMN: &str = "Swipes";

/// The header over the tables' removed bars.
pub const REMOVED_COLUMN: &str = "Removed";

/// The header over the Card roles table's names.
pub const ROLE_COLUMN: &str = "Role";

/// The header over the Oracle tags table's names.
pub const TAG_COLUMN: &str = "Tag";

/// The Most skipped group's header.
pub const PASSES_TITLE: &str = "Most skipped";

/// The label over the commanders an open Most skipped row was skipped under.
pub const SKIPPED_UNDER: &str = "Skipped under";

/// The Back button, to the screen before.
pub const BACK: &str = "Back";

/// Whether the user's counts keep their place over the screen: not while the activity has `failed`
/// and no counts are `held`, when [`LOAD_FAILED`] alone speaks for the whole screen and its Retry
/// fetches the counts too.
#[must_use]
pub const fn shows_counts(failed: bool, held: bool) -> bool {
    held || !failed
}

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// The screen the user came from, from Back. The app reaches Activity from Home's counters and goes back there through its history.
    Previous,
}

/// One of the screen's three headed sections, in the order they draw. Totals sits over them under the counts with no heading, and Most skipped comes between Oracle tags and the year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    /// The share per card role.
    Roles,
    /// The oracle tags whose share stands out from other players'.
    Tags,
    /// The year's heatmap, the screen's last section.
    Year,
}

impl Section {
    /// Every section, top to bottom.
    pub const ALL: [Self; 3] = [Self::Roles, Self::Tags, Self::Year];

    /// The section's header.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Roles => "Card roles",
            Self::Tags => "Oracle tags",
            Self::Year => "Last year",
        }
    }
}

/// Where the activity fetch stands, for the client to pick what it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// The fetch is out: the sections ghost and the counters keep rolling.
    Loading,
    /// The fetch failed: [`LOAD_FAILED`].
    Failed,
    /// Nothing swiped or searched yet: [`NOTHING_YET`].
    Empty,
    /// Something to draw: the sections and Most skipped.
    Loaded,
}

/// What a rate section draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rates {
    /// No row to draw: this line alone.
    Empty(&'static str),
    /// The table's rows, never empty.
    Charted(Vec<OutcomeRow>),
}

/// What a user does on Activity, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Fetches the activity, as the screen does when it opens.
    Load,
    /// The activity arrived for the fetch holding `ticket`.
    Loaded {
        /// The ticket from the [`Effect::FetchActivity`] this answers.
        ticket: Ticket,
        /// The user's activity.
        activity: Box<HttpActivity>,
    },
    /// The fetch holding `ticket` failed. The client has already reported it, and raised its error toast unless the page says it.
    Failed {
        /// The ticket from the [`Effect::FetchActivity`] this answers.
        ticket: Ticket,
    },
    /// Goes back to the screen before.
    Back,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Fetches the activity and answers with [`Action::Loaded`] or [`Action::Failed`] carrying this ticket.
    FetchActivity(Ticket),
    /// Goes to this screen.
    Navigate(Destination),
}

/// The activity as the last fetch left it.
#[derive(Debug, Default, Clone, PartialEq)]
enum Load {
    #[default]
    Loading,
    Failed,
    Empty,
    /// Always has something to draw: a reply with nothing is [`Load::Empty`].
    Loaded(Box<HttpActivity>),
}

/// Whether the visit has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// Activity for one visit. Starts loading; send [`Action::Load`] to start the fetch.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    load: Load,
    hint: HintOffer,
    generation: Generation,
}

impl State {
    /// The screen as it first draws: loading.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// A reply whose ticket a newer [`Action::Load`] has replaced changes nothing. The hint is offered once per visit, with the first fetch, as the screen opens.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load => {
                self.load = Load::Loading;
                let mut effects = Vec::new();
                if self.hint == HintOffer::Waiting {
                    self.hint = HintOffer::Offered;
                    effects.push(Effect::OfferHint(OneTimeHint::Activity));
                }
                effects.push(Effect::FetchActivity(self.generation.next_ticket()));
                return effects;
            }
            Action::Loaded {
                ticket,
                mut activity,
            } => {
                if self.generation.is_current(ticket) {
                    activity::order_passes(&mut activity);
                    self.load = if activity::has_anything(&activity) {
                        Load::Loaded(activity)
                    } else {
                        Load::Empty
                    };
                }
            }
            Action::Failed { ticket } => {
                if self.generation.is_current(ticket) {
                    self.load = Load::Failed;
                }
            }
            Action::Back => return vec![Effect::Navigate(Destination::Previous)],
        }
        Vec::new()
    }

    /// Where the fetch stands.
    #[must_use]
    pub fn status(&self) -> Status {
        match self.load {
            Load::Loading => Status::Loading,
            Load::Failed => Status::Failed,
            Load::Empty => Status::Empty,
            Load::Loaded(_) => Status::Loaded,
        }
    }

    /// The activity as the client handed it in, once it has something to draw.
    #[must_use]
    pub fn activity(&self) -> Option<&HttpActivity> {
        match &self.load {
            Load::Loaded(found) => Some(found),
            Load::Loading | Load::Failed | Load::Empty => None,
        }
    }

    /// Whether the user's counters may stop rolling: once the fetch settles either way, so they resolve with the rest of the screen.
    #[must_use]
    pub fn counts_ready(&self) -> bool {
        self.status() != Status::Loading
    }

    /// The line in place of the sections: [`LOAD_FAILED`] or [`NOTHING_YET`]. `None` while loading or once there is something to draw.
    #[must_use]
    pub fn message(&self) -> Option<&'static str> {
        match self.load {
            Load::Failed => Some(LOAD_FAILED),
            Load::Empty => Some(NOTHING_YET),
            Load::Loading | Load::Loaded(_) => None,
        }
    }

    /// The sections that draw, in order. The year is left out with no day; Card roles and Oracle tags stay, with a line saying what fills them. Empty until the activity loads.
    #[must_use]
    pub fn sections(&self) -> Vec<Section> {
        if self.activity().is_none() {
            return Vec::new();
        }
        Section::ALL
            .into_iter()
            .filter(|&section| section != Section::Year || self.shows_heatmap())
            .collect()
    }

    /// Whether the heatmap draws: some day had a swipe or a search.
    #[must_use]
    pub fn shows_heatmap(&self) -> bool {
        self.activity().is_some_and(|a| !a.days.is_empty())
    }

    /// Whether Totals draws: some swipe came to something.
    #[must_use]
    pub fn shows_totals(&self) -> bool {
        self.activity()
            .is_some_and(|a| activity::has_outcomes(&a.outcomes))
    }

    /// The year laid out as the heatmap's grid, while [`Self::shows_heatmap`].
    #[must_use]
    pub fn heat(&self) -> Option<HeatLayout> {
        self.activity()
            .filter(|a| !a.days.is_empty())
            .map(|a| activity::heat_layout(a.through, &a.days))
    }

    /// The heatmap's resting tags: the year's swipes and its searches.
    #[must_use]
    pub fn year_tags(&self) -> [String; 2] {
        activity::year_tags(self.activity().map_or(&[], |a| &a.days))
    }

    /// The heatmap's year in words, for screen readers.
    #[must_use]
    pub fn year_line(&self) -> String {
        activity::year_line(self.activity().map_or(&[], |a| &a.days))
    }

    /// Totals' four columns, while [`Self::shows_totals`]; empty otherwise.
    #[must_use]
    pub fn totals(&self) -> Vec<Bar> {
        self.activity()
            .filter(|a| activity::has_outcomes(&a.outcomes))
            .map_or_default(|a| activity::outcome_bars(&a.outcomes))
    }

    /// Card roles: a row per role with a dealt card, or the line saying what fills the section.
    #[must_use]
    pub fn role_rates(&self) -> Rates {
        let rows = self
            .activity()
            .map_or_default(|a| activity::role_rows(&a.roles));
        if rows.is_empty() {
            Rates::Empty(activity::ROLES_EMPTY)
        } else {
            Rates::Charted(rows)
        }
    }

    /// Oracle tags: the tags that stand out from other players. With none swiped the line says what fills the section, and with none standing out it says so.
    #[must_use]
    pub fn tag_rates(&self) -> Rates {
        let Some(found) = self.activity().filter(|a| !a.tags.is_empty()) else {
            return Rates::Empty(activity::TAGS_EMPTY);
        };
        let rows = activity::tag_rows(&found.tags);
        if rows.is_empty() {
            Rates::Empty(activity::NO_TAG_STANDS_OUT)
        } else {
            Rates::Charted(rows)
        }
    }

    /// The user's swiped tags under `role`, in the server's order: what a revealed role shows.
    #[must_use]
    pub fn tags_under(&self, role: &str) -> Vec<String> {
        self.activity()
            .map_or_default(|a| activity::tags_under(role, &a.tags))
    }

    /// The cards the user keeps passing on, most skipped against other players first. Empty until the activity loads.
    #[must_use]
    pub fn passes(&self) -> &[HttpHardPass] {
        self.activity().map_or(&[], |a| &a.passes)
    }

    /// The line under Most skipped's header with no pass to list.
    #[must_use]
    pub fn passes_line(&self) -> Option<&'static str> {
        self.passes().is_empty().then_some(activity::PASSES_EMPTY)
    }
}

/// A pass's tag where a deck list puts copies: "1 skip", "12 skips".
#[must_use]
pub fn skips(pass: &HttpHardPass) -> String {
    activity::counted(pass.skipped, "skip", "skips")
}
