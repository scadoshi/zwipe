//! Cuts: swipe through the few cards a Tune run says the deck would miss least, each with its reason.
//!
//! Right cuts the card, left keeps it and down undoes, as on Remove. The deck, the pile and every
//! write belong to a [`remove_cards::State`] this model holds, dealt only the run's cuts in the
//! order they arrived, so a cut is Remove's own remove and its undo is Remove's own undo. This
//! model adds the run: asking for it, reading its progress until it ends, and telling the server
//! what the player did with each cut. A cut can be swiped while later ones are still on their way.
//! Nothing is asked of Tune until the deck is in, so a deck that can't load uses no run.
//!
//! A run left and come back to goes on as one read again would: a cut whose card left the main
//! board in between is dropped from the list, a card cut before the leave that the deck holds
//! again is offered again, and the other swipes made before the leave stay for Undo. A finished
//! list left with swipes made asks for the deck's cuts as any visit does, and has its swipes back
//! for Undo when the answer is the same run.

pub mod feedback;
#[cfg(test)]
mod tests;

use std::mem;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::http::contracts::tune::{
    HttpTuneCut, HttpTuneCuts, HttpTuneRating, HttpTuneRun, HttpTuneStatus, TuneAction,
    TuneFailure, TuneRunState, TuneStage, TuneVerdict,
};

use crate::deck::drawer::{self, DeckDrawer, Verb};
use crate::deck_signals::DeckFill;
use crate::generation::{Generation, Ticket};
use crate::hint::{Block, HintContent, Role, Span};
use crate::screens::remove_cards;
use crate::screens::remove_cards::parked::ParkedRemove;
use crate::screens::tune_cuts::feedback::{Attempt, Delivery, Sent};
use crate::stack::{NO_CARDS_LEFT, RemoveAction};

/// The screen's title.
pub const TITLE: &str = "Cuts";

/// The popup the deck page's wrench opens, and its title.
pub const TUNE: &str = "Tune";

/// A kind of Tune run, each a row of the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The cards the deck would miss least.
    Cuts,
    /// Cards for the deck's open slots.
    Adds,
    /// The skipped cards worth a second look.
    Skips,
    /// What holds the deck back.
    Problems,
}

impl Kind {
    /// The kinds built so far, in the popup's order. Listing one here gives it its row in the
    /// popup; listing [`Kind::Adds`] also puts its button on the end of Cuts.
    pub const BUILT: &[Self] = &[Self::Cuts];

    /// The word on the kind's button.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Cuts => TITLE,
            Self::Adds => "Adds",
            Self::Skips => "Skips",
            Self::Problems => "Problems",
        }
    }

    /// Whether the kind has a screen to open.
    #[must_use]
    pub fn is_built(self) -> bool {
        Self::BUILT.contains(&self)
    }
}

/// The status line while the server reads the deck.
pub const READING: &str = "Reading cards";

/// The status line while the first pass picks candidates.
pub const PICKING: &str = "Picking cuts";

/// The heading a run that failed shows in place of the card.
pub const DID_NOT_FINISH: &str = "Cuts didn't finish";

/// The button that asks for a run again.
pub const RETRY: &str = "Retry";

/// The line when the day's runs are used up.
pub const NO_RUNS_LEFT: &str = "No runs left today";

/// The line when the month's spend has paused Tune for everyone.
pub const PAUSED: &str = "Tune is paused for now";

/// The line when the AI provider is turning Tune's calls away, and the heading a run that it
/// turned away ends on.
pub const DOWN: &str = "Tune is down right now";

/// Under [`PAUSED`]: when Tune runs again.
pub const BACK_NEXT_MONTH: &str = "Back next month";

/// Under [`DOWN`] where no run was asked for: the day's runs are untouched.
pub const RUNS_KEPT: &str = "Your runs are kept";

/// Under [`DOWN`] on a run the provider turned away.
pub const RUN_NOT_USED: &str = "This didn't use a run. Your deck is unchanged.";

/// The words beside the popup's die, which carries the number.
pub const LEFT_TODAY: &str = "left today";

/// The button that tells the owner a player out of runs would like more.
pub const WANT_MORE: &str = "Want more";

/// What [`WANT_MORE`] says, disabled, once it was pressed that day.
pub const NOTED: &str = "Noted. Thanks";

/// The chip beside the popup's title while Tune is in beta.
pub const BETA: &str = "Beta";

/// The line when the server has Tune switched off.
pub const OFF: &str = "Tune is off";

/// The line when a run finished and found no card to cut.
pub const NO_CUTS: &str = "Nothing to cut here";

/// The button that leaves the screen from a line with nothing else to do.
pub const BACK: &str = "Back";

/// The button that leaves the screen once every cut is decided.
pub const DONE: &str = "Done";

/// The end screen's heading when every cut was kept.
pub const NOTHING_CUT: &str = "Nothing cut";

/// The word at the end of a clipped reason in the bubble.
pub const MORE: &str = "More";

/// The button that grows the reason's box to show a reason cut short, and its charts.
pub const SEE_MORE: &str = "See more";

/// The line over the charts in the grown box.
pub const RELEVANT_CHARTS: &str = "Relevant charts";

/// The button that shuts what [`SEE_MORE`] opened.
pub const SEE_LESS: &str = "See less";

/// The modal's left button: keeps the card, as a left swipe does.
pub const KEEP: &str = "Keep";

/// The modal's right button: cuts the card, as a right swipe does.
pub const CUT: &str = "Cut";

/// The `?` beside the popup's title: that Tune is in beta and how many runs a day that means
/// for this account (`runs_a_day`), what Tune is, that it uses AI and where the deck goes, that
/// a saved answer costs no run, and with `reset` when the runs come back.
#[must_use]
pub fn tune_hint(runs_a_day: u32, reset: Option<&Reset>) -> HintContent {
    let runs = if runs_a_day == 1 {
        "1 run".to_owned()
    } else {
        format!("{runs_a_day} runs")
    };
    let mut blocks = vec![
        Block::Line(vec![
            Span::Emph {
                text: "Tune is in beta.".to_owned(),
                role: Role::Primary,
            },
            Span::Text(format!(
                " You get {runs} a day for now and that number can change."
            )),
        ]),
        line("Tune uses AI to read a deck and suggest changes."),
        line("A run sends the deck's cards to Anthropic."),
        line("Cuts picks the cards the deck would miss least, each with a reason."),
        line("A deck that hasn't changed shows its saved answer, which costs no run."),
    ];
    if let Some(reset) = reset {
        blocks.push(line(&format!("Runs come back {}.", reset.when())));
    }
    HintContent {
        title: TUNE.to_owned(),
        blocks,
    }
}

/// When the day's runs come back, on the device's own clock: the next UTC midnight as the
/// device tells the time, in 12 or 24 hours as it is set.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reset {
    /// Whether that moment is still today where the device is.
    pub same_day: bool,
    /// The time of day as the device writes it: "4:00 PM", "16:00".
    pub time: String,
}

impl Reset {
    /// "at 4:00 PM", or "tomorrow at 9:00 AM".
    #[must_use]
    pub fn when(&self) -> String {
        if self.same_day {
            format!("at {}", self.time)
        } else {
            format!("tomorrow at {}", self.time)
        }
    }

    /// The line under [`NO_RUNS_LEFT`]: "More at 4:00 PM", or "More tomorrow at 9:00 AM".
    #[must_use]
    pub fn more(&self) -> String {
        format!("More {}", self.when())
    }
}

/// Whether the player can ask for more runs, where the popup offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WantMore {
    /// [`WANT_MORE`], pressable.
    Offered,
    /// [`NOTED`], disabled: the player asked today.
    Noted,
}

/// What the Tune popup shows under its title for one account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Popup {
    /// Why no run can start, which grays the rows. `None` while runs can start.
    pub stopped: Option<Stopped>,
    /// The number on the die's front face: the runs left today. `None` draws the die blank,
    /// once the day's runs are used.
    pub runs: Option<u32>,
    /// The line beside the die: [`LEFT_TODAY`], or why no run can start.
    pub line: &'static str,
    /// The line under it, when a stop has more to say. For [`Stopped::NoRunsLeft`] it is there
    /// once the device has told the time.
    pub sub: Option<String>,
    /// The Want more button, offered only when the account's own runs are used up.
    pub want_more: Option<WantMore>,
}

impl Popup {
    /// The popup for an account that stands as `status` says, with `reset` once the device has
    /// told when the runs come back, and `asked` when the player pressed Want more this visit.
    #[must_use]
    pub fn new(status: &HttpTuneStatus, reset: Option<&Reset>, asked: bool) -> Self {
        let stopped = Stopped::of(status);
        let noted = asked || status.wanted_more;
        Self {
            stopped,
            runs: Some(status.runs_left).filter(|runs| *runs > 0),
            line: stopped.map_or(LEFT_TODAY, Stopped::line),
            sub: stopped.and_then(|stopped| stopped.note(reset)),
            want_more: (stopped == Some(Stopped::NoRunsLeft)).then_some(if noted {
                WantMore::Noted
            } else {
                WantMore::Offered
            }),
        }
    }

    /// What the die and its lines say together, for a reader that can't see the die: "2 left
    /// today", or the stop's own line.
    #[must_use]
    pub fn spoken(&self) -> String {
        match (self.stopped, self.runs) {
            (None, Some(runs)) => runs_left(runs),
            (None, None) => runs_left(0),
            (Some(stopped), _) => stopped.line().to_owned(),
        }
    }
}

/// The `?` beside the Cuts title: the swipes, and where the suggestions come from.
#[must_use]
pub fn cuts_hint() -> HintContent {
    let swipe = |text: &str, role| Span::Emph {
        text: text.to_owned(),
        role,
    };
    let plain = |text: &str| Span::Text(text.to_owned());
    HintContent {
        title: TITLE.to_owned(),
        blocks: vec![
            Block::Line(vec![
                plain("Swipe "),
                swipe("right", Role::Error),
                plain(" to cut the card, "),
                swipe("left", Role::Plain),
                plain(" to keep it and "),
                swipe("down", Role::Plain),
                plain(" to undo."),
            ]),
            line("Press the reason to read all of it."),
            line(
                "The reasons are written by AI from the deck's cards, which are sent to Anthropic.",
            ),
        ],
    }
}

/// A line of plain text.
fn line(text: &str) -> Block {
    Block::Line(vec![Span::Text(text.to_owned())])
}

/// How many candidates the first pass is asked for, which fills the bar's second step.
const CANDIDATES_ASKED: u32 = 8;

/// How full the bar's first step draws while the deck is being read, in percent: the server
/// reports no count for that stage.
const READING_FILL: u8 = 60;

/// How many readings in a row the server answers with an error before the run reads as failed:
/// about ten seconds of them, a reading a second.
const FAILED_READS_LIMIT: u8 = 10;

/// The status line while the second pass checks reasons: "Checking 2/6".
#[must_use]
pub fn checking(checked: u32, to_check: u32) -> String {
    format!("Checking {}/{to_check}", checked.min(to_check))
}

/// The end screen's heading: "3 cut", or [`NOTHING_CUT`].
#[must_use]
pub fn cut_count(cut: usize) -> String {
    if cut == 0 {
        NOTHING_CUT.to_owned()
    } else {
        format!("{cut} cut")
    }
}

/// The end screen's line under its list for a deck short of its format's size: "3 open slots".
#[must_use]
pub fn open_slots(slots: i64) -> String {
    if slots == 1 {
        "1 open slot".to_owned()
    } else {
        format!("{slots} open slots")
    }
}

/// One row of the end screen's list: a card the player cut.
#[derive(Debug, Clone, PartialEq)]
pub enum CutRow {
    /// The card, with the copies the deck held of it when the visit last saw it there.
    Card {
        /// The card.
        card: Box<Card>,
        /// How many copies.
        copies: i32,
    },
    /// A card cut on an earlier visit, on its way in by [`Effect::FetchCard`]: a ghost row
    /// until it lands.
    Loading(Uuid),
}

impl CutRow {
    /// The printing the row stands for.
    #[must_use]
    pub fn id(&self) -> Uuid {
        match self {
            Self::Card { card, .. } => card.scryfall_data.id,
            Self::Loading(id) => *id,
        }
    }
}

/// The popup's runs line: "2 left today".
#[must_use]
pub fn runs_left(runs: u32) -> String {
    format!("{runs} left today")
}

/// One of the progress bar's three steps: read, pick, check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Step {
    /// How much of the step is filled, 0 to 100.
    pub percent: u8,
    /// Whether the step is finished, which turns it from the info color to the success color.
    pub done: bool,
}

impl Step {
    const EMPTY: Self = Self {
        percent: 0,
        done: false,
    };
    const DONE: Self = Self {
        percent: 100,
        done: true,
    };

    /// A running step `part` of `whole` full.
    fn part(part: u32, whole: u32) -> Self {
        let percent = part
            .min(whole)
            .saturating_mul(100)
            .checked_div(whole)
            .unwrap_or(0);
        Self {
            percent: u8::try_from(percent).unwrap_or(100),
            done: false,
        }
    }
}

/// Why no run was made, each a line with one way back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stopped {
    /// The day's runs are used up.
    NoRunsLeft,
    /// The month's spend paused Tune.
    Paused,
    /// The AI provider is turning Tune's calls away. The day's runs are untouched.
    Down,
    /// The server has Tune off.
    Off,
}

impl Stopped {
    /// Why no run can start for an account that stands as `status` says, or `None` when one
    /// can. A provider that is down comes before a pause, and a pause before the account's own
    /// runs, as the server answers a request for a run.
    #[must_use]
    pub fn of(status: &HttpTuneStatus) -> Option<Self> {
        if !status.enabled {
            Some(Self::Off)
        } else if status.down {
            Some(Self::Down)
        } else if status.paused {
            Some(Self::Paused)
        } else if status.runs_left == 0 {
            Some(Self::NoRunsLeft)
        } else {
            None
        }
    }

    /// The line the screen says.
    #[must_use]
    pub fn line(self) -> &'static str {
        match self {
            Self::NoRunsLeft => NO_RUNS_LEFT,
            Self::Paused => PAUSED,
            Self::Down => DOWN,
            Self::Off => OFF,
        }
    }

    /// The line under it: when the runs come back, once `reset` is known, or what the stop
    /// means for the player's runs. [`Stopped::Off`] has nothing more to say.
    #[must_use]
    pub fn note(self, reset: Option<&Reset>) -> Option<String> {
        match self {
            Self::NoRunsLeft => reset.map(Reset::more),
            Self::Paused => Some(BACK_NEXT_MONTH.to_owned()),
            Self::Down => Some(RUNS_KEPT.to_owned()),
            Self::Off => None,
        }
    }
}

/// What the screen draws under its header.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    /// No card to show yet: the ghost bubble and ghost card, the swipe buttons off.
    Waiting,
    /// A cut to decide: its card on top of [`State::window`] and its reason in the bubble.
    Card(Box<HttpTuneCut>),
    /// The deck failed to load: [`crate::screens::deck_cards::LOAD_FAILED`] with a Retry that
    /// sends [`Action::Retry`].
    DeckFailed,
    /// The run failed, or asking for it did, with no cut left to decide: [`DID_NOT_FINISH`] and
    /// a Retry that sends [`Action::Retry`].
    Failed,
    /// The AI provider turned the run away, with no cut left to decide: [`DOWN`],
    /// [`RUN_NOT_USED`] and [`DONE`], which leaves the screen. Asking again would fail the same
    /// way, so there is no Retry.
    Down,
    /// No run was made: [`Stopped::line`], [`Stopped::note`] under it and [`BACK`].
    Stopped(Stopped),
    /// The run finished with nothing to cut: [`NO_CUTS`] and [`DONE`], which leaves the screen.
    /// Asking again would be answered the same, so there is no Retry.
    NoCuts,
    /// Every cut is decided: [`cut_count`] of this many, the cards cut ([`State::cut_rows`],
    /// as many), [`State::open_slots`] and [`DONE`]. Undo still works. A cut whose card left
    /// the main board on an earlier visit is decided, and counted.
    End {
        /// How many of the run's cuts the player cut.
        cut: usize,
    },
}

/// A run left mid-visit, for the client to hand back when the deck's Cuts opens again.
#[derive(Debug, Clone, PartialEq)]
pub struct Parked {
    /// The run.
    pub run_id: Uuid,
    /// The cuts shown so far, in order.
    pub shown: Vec<Uuid>,
    /// How many of them were decided.
    pub decided: usize,
    /// The pile's place with the visit's swipes, so Undo takes them back after the return as
    /// it does on Remove. `None` when nothing was swiped.
    pub pile: Option<Box<ParkedRemove>>,
}

/// What a deck's Cuts leaves behind for its next visit.
#[derive(Debug, Clone, PartialEq)]
pub enum Left {
    /// A run under way or cuts undecided, from [`State::parked`].
    Run(Parked),
    /// A finished list with swipes still to undo, from [`State::ended`].
    End(Parked),
}

/// The action that opens `deck_id`'s Cuts on what its last visit `left`.
#[must_use]
pub fn open(deck_id: Uuid, left: Option<Left>) -> Action {
    match left {
        Some(Left::End(ended)) => Action::Reopen { deck_id, ended },
        Some(Left::Run(parked)) => Action::Open {
            deck_id,
            parked: Some(parked),
        },
        None => Action::Open {
            deck_id,
            parked: None,
        },
    }
}

/// What a user does on Cuts, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens the screen for `deck_id`, picking up `parked` when this deck's Cuts was left with a
    /// run under way or cuts undecided.
    Open {
        /// The deck.
        deck_id: Uuid,
        /// The place this deck's Cuts was left.
        parked: Option<Parked>,
    },
    /// Opens the screen for `deck_id`, whose Cuts was left with every cut decided. The cuts are
    /// asked for as on any visit, so a deck changed since gets a new run; when the answer is
    /// the run `ended` names, its swipes come back for Undo.
    Reopen {
        /// The deck.
        deck_id: Uuid,
        /// The finished list as it was left.
        ended: Parked,
    },
    /// The server answered the [`Effect::AskCuts`] holding `ticket`.
    Asked {
        /// The ticket from the request this answers.
        ticket: Ticket,
        /// The answer.
        reply: Box<HttpTuneCuts>,
    },
    /// The [`Effect::AskCuts`] holding `ticket` failed.
    AskFailed {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The run's state arrived for the [`Effect::ReadRun`] holding `ticket`.
    Read {
        /// The ticket from the request this answers.
        ticket: Ticket,
        /// The reading.
        run: Box<HttpTuneRun>,
    },
    /// The [`Effect::ReadRun`] holding `ticket` failed; `gone` when the server has no such run.
    ReadFailed {
        /// The ticket from the request this answers.
        ticket: Ticket,
        /// Whether the server answered that the run doesn't exist.
        gone: bool,
        /// Whether the server answered at all, rather than the connection failing or timing out.
        answered: bool,
    },
    /// Keeps the card on top, as its left exit commits or the modal's Keep is pressed.
    Keep,
    /// Cuts the card on top, as its right exit commits or the modal's Cut is pressed.
    Cut,
    /// Undoes the newest decision.
    Undo,
    /// The full reason was opened for the card on top.
    More,
    /// The player rated the cut of the card on top.
    Rate(Sent),
    /// The [`Effect::Rate`] for the cut of `card_id` was answered.
    Rated {
        /// The cut's card.
        card_id: Uuid,
        /// Whether the server stored the rating.
        accepted: bool,
    },
    /// Asks for a run again after one failed, or fetches the deck again after its load failed.
    /// Either way the deck is fetched first and the run asked for once it is in.
    Retry,
    /// A card asked for by [`Effect::FetchCard`] arrived.
    Fetched(Box<Card>),
    /// A reply or event for the pile: a deck that loaded, a write that landed, an undo log entry
    /// taken, the connection coming back, Back.
    Pile(Box<remove_cards::Action>),
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Asks the server for the deck's cuts and answers with [`Action::Asked`] or
    /// [`Action::AskFailed`].
    AskCuts {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
    },
    /// Reads the run and answers with [`Action::Read`] or [`Action::ReadFailed`], after about a
    /// second when `wait` is set.
    ReadRun {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The run.
        run_id: Uuid,
        /// Whether to wait a second first, as every reading after the first does.
        wait: bool,
    },
    /// Tells the server what the player did with a cut. A failure is ignored.
    Record {
        /// The run the cut belongs to.
        run_id: Uuid,
        /// The cut's card.
        card_id: Uuid,
        /// What the player did.
        action: TuneAction,
    },
    /// Tells the server what the player thought of a cut and answers with [`Action::Rated`],
    /// also once the screen has gone.
    Rate {
        /// The run the cut belongs to.
        run_id: Uuid,
        /// The rating, which names the cut's card.
        rating: HttpTuneRating,
    },
    /// Fetches the card `card_id` for the end screen's list and answers with
    /// [`Action::Fetched`]. A failure is ignored: the row stays a ghost.
    FetchCard {
        /// The printing.
        card_id: Uuid,
    },
    /// One of the pile's own effects, performed as Remove performs it.
    Pile(remove_cards::Effect),
}

impl Effect {
    /// Whether the client must still perform this once the screen has gone: a landed write's
    /// bookkeeping, as [`remove_cards::Effect::outlives_screen`] has it.
    #[must_use]
    pub fn outlives_screen(&self) -> bool {
        match self {
            Self::Pile(effect) => effect.outlives_screen(),
            Self::Record { .. } | Self::Rate { .. } => true,
            Self::AskCuts { .. } | Self::ReadRun { .. } | Self::FetchCard { .. } => false,
        }
    }
}

/// A rating sent on this visit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rating {
    /// The cut's card.
    card_id: Uuid,
    /// Which rating of the visit this is, from one.
    number: u32,
    /// How it stands.
    delivery: Delivery,
    /// Whether the cut had no rating on this visit before this one.
    first: bool,
    /// Which way it rates the cut.
    verdict: TuneVerdict,
}

/// Where the run stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Run {
    /// The server hasn't answered yet.
    #[default]
    Asking,
    /// A run is at work and being read.
    Running,
    /// The cuts are final.
    Done,
    /// The run failed; the cuts that arrived stay.
    Failed,
    /// No run was made.
    Stopped(Stopped),
}

/// What the visit still has to ask of Tune once the deck is in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// Nothing: the request went out, or none is wanted.
    #[default]
    Nothing,
    /// The deck's cuts.
    Cuts,
    /// The first reading of a parked run.
    Reading,
}

/// A parked place between [`Action::Open`] and the deck coming in.
#[derive(Debug, Clone, PartialEq)]
struct Returning {
    /// How many of the shown cuts were decided at the leave.
    decided: usize,
    /// The pile's place with the swipes made before the leave.
    pile: Option<Box<ParkedRemove>>,
}

/// The newest reading's progress numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Progress {
    stage: TuneStage,
    candidates: u32,
    /// The checks landed and started, as the bar's third step and the status line show them:
    /// the fullest fraction read while checking. A run that asks for more cuts starts more
    /// checks, which would take the fraction back; it holds until the count passes it.
    checks: Checks,
}

/// How many of a run's checks have landed, of how many started.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Checks {
    checked: u32,
    to_check: u32,
}

impl Checks {
    /// Whether this fraction is at least as full as `other`. No checks started is empty.
    fn at_least(self, other: Self) -> bool {
        if other.to_check == 0 || self.to_check == 0 {
            return other.to_check == 0;
        }
        let scaled = |part: u32, whole: u32| u64::from(part).saturating_mul(u64::from(whole));
        let ours = scaled(self.checked.min(self.to_check), other.to_check);
        let theirs = scaled(other.checked.min(other.to_check), self.to_check);
        ours >= theirs
    }
}

/// Cuts for one visit. Starts waiting with no card; send [`Action::Open`] with the deck.
///
/// A reply whose ticket is older than the newest request changes nothing.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    deck_id: Option<Uuid>,
    pile: remove_cards::State,
    run: Run,
    run_id: Option<Uuid>,
    /// The request held back until the deck is in.
    pending: Pending,
    /// The run's cuts as last read.
    cuts: Vec<HttpTuneCut>,
    /// The cuts dealt to the pile, in order: each one's card was on the main board when it arrived.
    shown: Vec<Uuid>,
    /// How many cuts were decided on earlier visits whose swipes didn't come back with the pile.
    base: usize,
    /// The place the visit came back to, held until the deck is in and the list can be checked
    /// against it.
    returning: Option<Returning>,
    /// The finished list the visit opened on, held until the cuts are answered.
    ended: Option<Parked>,
    /// The cuts made before a leave whose card the deck still held when it was read on the way
    /// back, the delete not having landed yet. Each stays cut: out of the pile and counted.
    standing: Vec<Uuid>,
    /// The cuts rated on this visit, by card. A reading taken before a rating landed doesn't
    /// know of it, so these stay rated whatever the newest reading says. A rating the server
    /// didn't take is struck off again.
    rated: Vec<Uuid>,
    /// Which way each rating the server took on this visit went, by card, the newest for a card
    /// in place of any before it.
    given: Vec<(Uuid, TuneVerdict)>,
    /// The newest rating sent for each cut on this visit and how it stands.
    ratings: Vec<Rating>,
    /// The progress of a run that was read while it worked; `None` for a saved answer.
    progress: Option<Progress>,
    /// Why the run failed, when the server said.
    failure: Option<TuneFailure>,
    /// How many readings the server has answered with an error since the last good one. A lost
    /// connection neither counts nor starts the count over.
    failed_reads: u8,
    /// The cuts' cards with their copies, each kept from the deck's rows while it held the
    /// card or from the swipe that cut it, for the end screen's list once the card is gone.
    cards: Vec<(Card, i32)>,
    /// The cards asked for by [`Effect::FetchCard`].
    fetching: Vec<Uuid>,
    generation: Generation,
    /// The ticket of the request whose reply is awaited.
    awaited: Option<Ticket>,
}

impl State {
    /// The screen as it first draws: waiting, no card.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let mut effects = self.apply(action);
        effects.extend(self.come_back());
        effects.extend(self.start());
        self.deal();
        effects.extend(self.fetch_cut_cards());
        effects.retain(|effect| !is_remove_chrome(effect));
        effects
    }

    fn apply(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Open { deck_id, parked } => self.open(deck_id, parked),
            Action::Reopen { deck_id, ended } => {
                let effects = self.open(deck_id, None);
                self.ended = Some(ended);
                effects
            }
            Action::Asked { ticket, reply } if self.take(ticket) => self.asked(*reply),
            Action::AskFailed { ticket } if self.take(ticket) => {
                self.run = Run::Failed;
                Vec::new()
            }
            Action::Read { ticket, run } if self.take(ticket) => self.read(*run),
            Action::ReadFailed {
                ticket,
                gone,
                answered,
            } if self.take(ticket) => {
                if answered {
                    self.failed_reads = self.failed_reads.saturating_add(1);
                }
                if gone || self.failed_reads >= FAILED_READS_LIMIT {
                    self.run = Run::Failed;
                    return Vec::new();
                }
                // A reading lost on the way is read again; the run itself is still at work.
                self.read_run(/* wait */ true)
            }
            Action::Asked { .. }
            | Action::AskFailed { .. }
            | Action::Read { .. }
            | Action::ReadFailed { .. } => Vec::new(),
            Action::Keep => self.decide(remove_cards::Action::Keep, TuneAction::Keep),
            Action::Cut => self.decide(remove_cards::Action::Remove, TuneAction::Cut),
            Action::Undo => self.undo(),
            Action::More => {
                let card = self.current_cut().map(|cut| cut.scryfall_data_id);
                self.record(card, TuneAction::More).into_iter().collect()
            }
            Action::Rate(sent) => self.rate(sent).into_iter().collect(),
            Action::Rated { card_id, accepted } => {
                self.rated(card_id, accepted);
                Vec::new()
            }
            Action::Retry => self.retry(),
            Action::Fetched(card) => {
                self.keep_card(&card, 1);
                Vec::new()
            }
            Action::Pile(action) => {
                let undo_taken = matches!(*action, remove_cards::Action::Taken { .. });
                let effects = self.pile(*action);
                if undo_taken {
                    self.release_undone();
                }
                effects
            }
        }
    }

    /// Starts the visit: the deck is fetched, and once it is in the cuts are asked for or a
    /// parked run is picked up and read.
    fn open(&mut self, deck_id: Uuid, parked: Option<Parked>) -> Vec<Effect> {
        *self = Self {
            deck_id: Some(deck_id),
            generation: self.generation,
            ..Self::default()
        };
        if let Some(parked) = parked {
            self.run = Run::Running;
            self.run_id = Some(parked.run_id);
            self.returning = Some(Returning {
                decided: parked.decided.min(parked.shown.len()),
                pile: parked.pile,
            });
            self.shown = parked.shown;
            self.pending = Pending::Reading;
        } else {
            self.pending = Pending::Cuts;
        }
        self.pile(remove_cards::Action::Load {
            deck_id,
            filter: CardQueryBuilder::default(),
        })
    }

    /// Picks the parked place up once the deck is in, as a list read again would stand: a cut
    /// whose card has left the main board is dropped from the list, with its keep if it was
    /// kept, so the count, the card on top and Undo all speak of cards the pile can deal.
    ///
    /// A card cut before the leave is gone by its own delete, and the cut stays. One the deck
    /// holds again was put back while the screen was away: its cut goes, with its place in
    /// Undo, and the card is offered again next. Only a cut whose delete was still out at the
    /// leave stays against the deck's row, since the deck may have been read before it landed.
    fn come_back(&mut self) -> Vec<Effect> {
        if matches!(
            self.pile.status(),
            remove_cards::Status::Loading | remove_cards::Status::Failed
        ) {
            return Vec::new();
        }
        let Some(Returning { decided, mut pile }) = self.returning.take() else {
            return Vec::new();
        };
        let swipes = pile.as_mut().map(|pile| mem::take(&mut pile.history));
        let swipes = swipes.unwrap_or_default();
        for swipe in &swipes {
            if let RemoveAction::Remove { card, quantity, .. } = swipe {
                self.keep_card(card, *quantity);
            }
        }
        let mut swipes = swipes.into_iter();
        let unlanded = pile.as_mut().map(|pile| mem::take(&mut pile.unlanded));
        let unlanded = unlanded.unwrap_or_default();
        // The swipes are the newest decisions, one for each decided cut after the first `base`.
        let base = decided.saturating_sub(swipes.len());
        let shown = mem::take(&mut self.shown);
        let mut still_decided = Vec::new();
        let mut put_back = Vec::new();
        let mut undecided = Vec::new();
        let mut standing = Vec::new();
        let mut dropped_keeps = Vec::new();
        let mut history = Vec::with_capacity(swipes.len());
        for (at, id) in shown.into_iter().enumerate() {
            let on_board = self.in_deck(id);
            let swipe = if (base..decided).contains(&at) {
                swipes.next()
            } else {
                None
            };
            let stays = match &swipe {
                Some(RemoveAction::Remove { .. }) if on_board && !unlanded.contains(&id) => {
                    put_back.push(id);
                    continue;
                }
                Some(RemoveAction::Remove { .. }) => {
                    if on_board {
                        standing.push(id);
                    }
                    true
                }
                Some(RemoveAction::Keep) => {
                    if !on_board {
                        dropped_keeps.push(id);
                    }
                    on_board
                }
                Some(RemoveAction::MoveBoard { .. }) | None => on_board,
            };
            if !stays {
                continue;
            }
            history.extend(swipe);
            if at < decided {
                still_decided.push(id);
            } else {
                undecided.push(id);
            }
        }
        self.base = still_decided.len().saturating_sub(history.len());
        self.shown = still_decided;
        self.shown.extend(put_back);
        self.shown.extend(undecided);
        self.standing = standing;
        let mut effects = Vec::new();
        if let Some(mut pile) = pile.filter(|_| !history.is_empty()) {
            pile.history = history;
            pile.kept.retain(|(_, id)| !dropped_keeps.contains(id));
            effects.extend(self.pile(remove_cards::Action::Resume(pile)));
        }
        self.deal_shown();
        effects
    }

    /// Sends the request held for the deck, once the deck is in. While the deck loads or has
    /// failed to, nothing is asked: a run is only spent on a deck the screen can show.
    fn start(&mut self) -> Vec<Effect> {
        if matches!(
            self.pile.status(),
            remove_cards::Status::Loading | remove_cards::Status::Failed
        ) {
            return Vec::new();
        }
        match mem::take(&mut self.pending) {
            Pending::Nothing => Vec::new(),
            Pending::Cuts => (self.deck_id.map(|deck_id| self.ask(deck_id)))
                .into_iter()
                .collect(),
            Pending::Reading => self.read_run(/* wait */ false),
        }
    }

    fn ask(&mut self, deck_id: Uuid) -> Effect {
        self.run = Run::Asking;
        let ticket = self.generation.next_ticket();
        self.awaited = Some(ticket);
        Effect::AskCuts { ticket, deck_id }
    }

    fn read_run(&mut self, wait: bool) -> Vec<Effect> {
        let Some(run_id) = self.run_id else {
            return Vec::new();
        };
        let ticket = self.generation.next_ticket();
        self.awaited = Some(ticket);
        vec![Effect::ReadRun {
            ticket,
            run_id,
            wait,
        }]
    }

    /// Whether `ticket` is the awaited reply, which is then no longer awaited.
    fn take(&mut self, ticket: Ticket) -> bool {
        if self.awaited == Some(ticket) {
            self.awaited = None;
            true
        } else {
            false
        }
    }

    fn asked(&mut self, reply: HttpTuneCuts) -> Vec<Effect> {
        // A finished list comes back only under the run it was left with.
        let ended = self.ended.take();
        match reply {
            HttpTuneCuts::Cuts { run_id, cuts, .. } => {
                self.run_id = Some(run_id);
                self.run = Run::Done;
                self.take_cuts(cuts);
                if let Some(ended) = ended.filter(|ended| ended.run_id == run_id) {
                    self.returning = Some(Returning {
                        decided: ended.decided.min(ended.shown.len()),
                        pile: ended.pile,
                    });
                    self.shown = ended.shown;
                }
                Vec::new()
            }
            HttpTuneCuts::Running { run_id, .. } => {
                self.run_id = Some(run_id);
                self.run = Run::Running;
                self.progress = Some(Progress {
                    stage: TuneStage::Reading,
                    candidates: 0,
                    checks: Checks::default(),
                });
                self.read_run(/* wait */ false)
            }
            HttpTuneCuts::NoRunsLeft => self.stop(Stopped::NoRunsLeft),
            HttpTuneCuts::Paused => self.stop(Stopped::Paused),
            HttpTuneCuts::Down => self.stop(Stopped::Down),
            HttpTuneCuts::Off => self.stop(Stopped::Off),
        }
    }

    fn stop(&mut self, why: Stopped) -> Vec<Effect> {
        self.run = Run::Stopped(why);
        Vec::new()
    }

    fn read(&mut self, run: HttpTuneRun) -> Vec<Effect> {
        self.failed_reads = 0;
        // A run only moves forward, so a reading never takes the bar back.
        let before = self.progress;
        let stage = before.map_or(run.stage, |p| later(p.stage, run.stage));
        let shown = before.map_or_default(|p| p.checks);
        let read = Checks {
            checked: run.checked,
            to_check: run.to_check,
        };
        // Checks start while the run still picks; their fraction is only shown once it checks.
        let checking = stage == TuneStage::Checking && run.stage == TuneStage::Checking;
        self.progress = Some(Progress {
            stage,
            candidates: before.map_or(run.candidates, |p| p.candidates.max(run.candidates)),
            checks: if checking && read.at_least(shown) {
                read
            } else {
                shown
            },
        });
        self.take_cuts(run.cuts);
        match run.state {
            TuneRunState::Running => self.read_run(/* wait */ true),
            TuneRunState::Done => {
                self.run = Run::Done;
                Vec::new()
            }
            TuneRunState::Failed => {
                self.run = Run::Failed;
                self.failure = run.failure;
                Vec::new()
            }
        }
    }

    /// Takes the run's cuts as now read. The list only grows on the server; one shorter than the
    /// list held is ignored.
    fn take_cuts(&mut self, cuts: Vec<HttpTuneCut>) {
        if cuts.len() >= self.cuts.len() {
            self.cuts = cuts;
        }
    }

    /// Brings the pile in line with the cuts: each one whose card the main board holds joins the
    /// pile once, in order, and the first undecided one sits on top. A cut whose card has left
    /// the main board is never dealt, and one dealt whose card has gone since is taken out, so
    /// a list read again after some of it was cut or moved goes on with the rest.
    fn deal(&mut self) {
        if self.pile.status() == remove_cards::Status::Loading
            || self.pile.status() == remove_cards::Status::Failed
        {
            return;
        }
        let before = self.shown.len();
        self.drop_gone();
        self.keep_cut_cards();
        for cut in &self.cuts {
            let id = cut.scryfall_data_id;
            if !self.shown.contains(&id) && self.in_deck(id) {
                self.shown.push(id);
            }
        }
        let top = self.shown.get(self.decided()).copied();
        let on_top = self.pile.current().map(|c| c.scryfall_data.id);
        if self.shown.len() != before || (top.is_some() && top != on_top) {
            self.deal_shown();
        }
    }

    /// Drops the undecided cuts whose card has gone from the deck's rows with no write or undo
    /// of it still out: a card that left the deck elsewhere, which the deck read again after a
    /// refused cut shows. The list goes on with the next cut.
    fn drop_gone(&mut self) {
        let decided = self.decided();
        let shown = mem::take(&mut self.shown);
        let dealable = shown
            .into_iter()
            .enumerate()
            .filter(|(at, id)| *at < decided || self.in_deck(*id) || self.pile.unsettled(*id));
        self.shown = dealable.map(|(_, id)| id).collect();
    }

    /// Deals the pile the shown cuts with the first undecided one on top. A cut that stands
    /// against the deck's rows is left out, so the pile can't deal a card already cut.
    fn deal_shown(&mut self) {
        let standing = &self.standing;
        let shown = self.shown.iter().copied();
        let only = shown.filter(|id| !standing.contains(id)).collect();
        let top = self.shown.get(self.decided()).copied();
        // Dealing asks the client for nothing.
        drop(self.pile.update(remove_cards::Action::Deal { only, top }));
    }

    /// Lets go of a standing cut once its undo has gone through the pile, which by then has put
    /// the card back on top or found the deck's row and left the pile alone. From here the card
    /// is dealt as any other.
    fn release_undone(&mut self) {
        let decided = self.decided();
        let shown = &self.shown;
        self.standing
            .retain(|id| shown.iter().take(decided).any(|cut| cut == id));
    }

    /// How many of the shown cuts are decided.
    fn decided(&self) -> usize {
        let decided = match &self.returning {
            Some(back) => back.decided,
            None => self.base.saturating_add(self.pile.swipes()),
        };
        decided.min(self.shown.len())
    }

    fn decide(&mut self, swipe: remove_cards::Action, said: TuneAction) -> Vec<Effect> {
        let Some(card_id) = self.current_cut().map(|cut| cut.scryfall_data_id) else {
            return Vec::new();
        };
        let mut effects = self.pile(swipe);
        effects.extend(self.record(Some(card_id), said));
        effects
    }

    fn undo(&mut self) -> Vec<Effect> {
        let decided = self.decided();
        let undone = (self.pile.can_undo())
            .then(|| decided.checked_sub(1).and_then(|at| self.shown.get(at)))
            .flatten()
            .copied();
        let mut effects = self.pile(remove_cards::Action::Undo);
        effects.extend(self.record(undone, TuneAction::Undo));
        effects
    }

    fn retry(&mut self) -> Vec<Effect> {
        if self.pile.status() == remove_cards::Status::Failed {
            return self.pile(remove_cards::Action::Retry);
        }
        let (Run::Failed, Some(deck_id)) = (self.run, self.deck_id) else {
            return Vec::new();
        };
        // A new run is a new list: the cuts decided so far stay decided in the deck.
        self.cuts.clear();
        self.rated.clear();
        self.given.clear();
        self.ratings.clear();
        self.shown.clear();
        self.base = 0;
        self.returning = None;
        self.standing.clear();
        self.run_id = None;
        self.progress = None;
        self.failure = None;
        self.failed_reads = 0;
        self.run = Run::Asking;
        self.awaited = None;
        self.pending = Pending::Cuts;
        self.pile(remove_cards::Action::Load {
            deck_id,
            filter: CardQueryBuilder::default(),
        })
    }

    fn pile(&mut self, action: remove_cards::Action) -> Vec<Effect> {
        let effects = self.pile.update(action);
        effects.into_iter().map(Effect::Pile).collect()
    }

    fn record(&self, card_id: Option<Uuid>, action: TuneAction) -> Option<Effect> {
        Some(Effect::Record {
            run_id: self.run_id?,
            card_id: card_id?,
            action,
        })
    }

    /// Marks the cut on top rated and asks for the rating to be sent.
    fn rate(&mut self, sent: Sent) -> Option<Effect> {
        let run_id = self.run_id?;
        let card_id = self.current_cut()?.scryfall_data_id;
        let first = !self.rated.contains(&card_id);
        if first {
            self.rated.push(card_id);
        }
        let newest = self.ratings.iter().map(|rating| rating.number).max();
        let number = newest.map_or(1, |newest| newest.saturating_add(1));
        self.ratings.retain(|rating| rating.card_id != card_id);
        self.ratings.push(Rating {
            card_id,
            number,
            delivery: Delivery::Sending,
            first,
            verdict: sent.verdict,
        });
        Some(Effect::Rate {
            run_id,
            rating: HttpTuneRating {
                scryfall_data_id: card_id,
                verdict: sent.verdict,
                reason: sent.reason,
                note: sent.note,
            },
        })
    }

    /// Takes the server's answer to the newest rating of the cut of `card_id`. A rating the
    /// server didn't take leaves the cut as it was before it: a cut with no earlier rating on
    /// this visit reads as unrated again.
    fn rated(&mut self, card_id: Uuid, accepted: bool) {
        let Some(rating) = self.ratings.iter_mut().find(|r| r.card_id == card_id) else {
            return;
        };
        if rating.delivery != Delivery::Sending {
            return;
        }
        rating.delivery = if accepted {
            Delivery::Accepted
        } else {
            Delivery::Failed
        };
        let verdict = rating.verdict;
        if !accepted && rating.first {
            self.rated.retain(|id| *id != card_id);
        }
        if accepted {
            self.given.retain(|(id, _)| *id != card_id);
            self.given.push((card_id, verdict));
        }
    }

    /// How the newest rating of the cut on top stands, when one was sent on this visit.
    #[must_use]
    pub fn rating(&self) -> Option<Attempt> {
        let on_top = self.current_cut()?.scryfall_data_id;
        self.ratings
            .iter()
            .find(|rating| rating.card_id == on_top)
            .map(|rating| Attempt {
                number: rating.number,
                delivery: rating.delivery,
            })
    }

    /// The cut waiting to be decided, once its card is on top of the pile.
    fn current_cut(&self) -> Option<&HttpTuneCut> {
        let id = *self.shown.get(self.decided())?;
        let on_top = self.pile.current()?.scryfall_data.id;
        if on_top != id {
            return None;
        }
        self.cuts.iter().find(|cut| cut.scryfall_data_id == id)
    }

    /// What the screen draws under its header.
    #[must_use]
    pub fn view(&self) -> View {
        if self.pile.status() == remove_cards::Status::Failed {
            return View::DeckFailed;
        }
        if let Run::Stopped(why) = self.run {
            return View::Stopped(why);
        }
        if let Some(cut) = self.current_cut() {
            let rated = cut.rated || self.rated.contains(&cut.scryfall_data_id);
            // A rating taken on this visit is newer than any the run was read with.
            let here = self
                .given
                .iter()
                .find(|(id, _)| *id == cut.scryfall_data_id);
            let verdict = here.map(|(_, verdict)| *verdict).or(cut.verdict);
            return View::Card(Box::new(HttpTuneCut {
                rated,
                verdict,
                ..cut.clone()
            }));
        }
        let deck_in = self.pile.status() != remove_cards::Status::Loading;
        match self.run {
            Run::Failed => match self.failure {
                Some(TuneFailure::ProviderDown) => View::Down,
                None => View::Failed,
            },
            Run::Done if deck_in && self.cuts.is_empty() => View::NoCuts,
            Run::Done if deck_in => View::End {
                cut: self.cut_so_far(),
            },
            Run::Asking | Run::Running | Run::Done | Run::Stopped(_) => View::Waiting,
        }
    }

    /// How many of the run's cuts have left the main board.
    fn cut_so_far(&self) -> usize {
        self.cut_ids().len()
    }

    /// The run's cuts that have left the main board, in the order they went: the ones not in
    /// the list because their card had gone before the deck was last read, then the decided
    /// ones. A cut that stands against the deck's rows counts as gone; one undone, kept or put
    /// back is in the deck and not here.
    fn cut_ids(&self) -> Vec<Uuid> {
        let decided = self.shown.iter().take(self.decided()).copied();
        let cuts = self.cuts.iter().map(|cut| cut.scryfall_data_id);
        let never_dealt = cuts.filter(|id| !self.shown.contains(id));
        never_dealt
            .chain(decided)
            .filter(|id| !self.in_deck(*id) || self.standing.contains(id))
            .collect()
    }

    /// The end screen's list: the cards cut, in the order they went, as many as
    /// [`View::End`] counts.
    #[must_use]
    pub fn cut_rows(&self) -> Vec<CutRow> {
        let row = |id: Uuid| {
            let kept = self
                .cards
                .iter()
                .find(|(card, _)| card.scryfall_data.id == id);
            kept.map_or(CutRow::Loading(id), |(card, copies)| CutRow::Card {
                card: Box::new(card.clone()),
                copies: *copies,
            })
        };
        self.cut_ids().into_iter().map(row).collect()
    }

    /// How many cards the deck is short of its format's fixed size: `None` at or over it, when
    /// the format has no fixed size, and before the deck is in.
    #[must_use]
    pub fn open_slots(&self) -> Option<i64> {
        let profile = self.pile.profile()?;
        let count = drawer::card_count(profile, self.pile.entries());
        let fill = DeckFill::new(profile.format, count)?;
        Some(fill.limit.saturating_sub(fill.count)).filter(|open| *open > 0)
    }

    /// Keeps `card` and its `copies` for the end screen's list.
    fn keep_card(&mut self, card: &Card, copies: i32) {
        let id = card.scryfall_data.id;
        self.fetching.retain(|asked| *asked != id);
        if !self.holds_card(id) {
            self.cards.push((card.clone(), copies));
        }
    }

    /// Whether the card `id` is kept for the end screen's list.
    fn holds_card(&self, id: Uuid) -> bool {
        self.cards
            .iter()
            .any(|(card, _)| card.scryfall_data.id == id)
    }

    /// Keeps the card of each cut the deck's rows hold, while they hold it.
    fn keep_cut_cards(&mut self) {
        let cuts = &self.cuts;
        let entries = self.pile.entries().iter();
        let found: Vec<(Card, i32)> = entries
            .filter(|e| {
                let id = e.card.scryfall_data.id;
                !self.holds_card(id) && cuts.iter().any(|cut| cut.scryfall_data_id == id)
            })
            .map(|e| (e.card.clone(), *e.deck_card.quantity))
            .collect();
        self.cards.extend(found);
    }

    /// Asks for each card the end screen lists and the visit never held, once.
    fn fetch_cut_cards(&mut self) -> Vec<Effect> {
        if !matches!(self.view(), View::End { .. }) {
            return Vec::new();
        }
        let mut effects = Vec::new();
        for row in self.cut_rows() {
            if let CutRow::Loading(card_id) = row
                && !self.fetching.contains(&card_id)
            {
                self.fetching.push(card_id);
                effects.push(Effect::FetchCard { card_id });
            }
        }
        effects
    }

    /// Whether the board the pile deals holds the printing `id` now. A card moved to another
    /// board is as gone as one removed: the pile would never deal it.
    fn in_deck(&self, id: Uuid) -> bool {
        let board = self.pile.board();
        let mut entries = self.pile.entries().iter();
        entries.any(|e| e.card.scryfall_data.id == id && board.holds(e.deck_card.board))
    }

    /// The count beside the title, the card on top's place and how many cuts there are: `None`
    /// until the run is done, since more may come.
    #[must_use]
    pub fn count(&self) -> Option<(usize, usize)> {
        if self.run != Run::Done || self.shown.is_empty() {
            return None;
        }
        let at = self.decided().saturating_add(1).min(self.shown.len());
        Some((at, self.shown.len()))
    }

    /// What the run is doing, in words, until its first cut lands.
    #[must_use]
    pub fn status_line(&self) -> Option<String> {
        if !matches!(self.run, Run::Asking | Run::Running) || !self.cuts.is_empty() {
            return None;
        }
        Some(match self.progress {
            None => READING.to_owned(),
            Some(p) => match p.stage {
                TuneStage::Reading => READING.to_owned(),
                TuneStage::Picking => PICKING.to_owned(),
                TuneStage::Checking => checking(p.checks.checked, p.checks.to_check),
            },
        })
    }

    /// Whether a run is being waited on, which shows the bar.
    #[must_use]
    pub fn running(&self) -> bool {
        matches!(self.run, Run::Asking | Run::Running)
    }

    /// The progress bar's three steps (read, pick, check): `None` when no run was read while it
    /// worked, as with a saved answer. Once every step is done the bar fades.
    #[must_use]
    pub fn steps(&self) -> Option<[Step; 3]> {
        let progress = self.progress?;
        if self.run == Run::Done {
            return Some([Step::DONE; 3]);
        }
        Some(match progress.stage {
            TuneStage::Reading => [
                Step {
                    percent: READING_FILL,
                    done: false,
                },
                Step::EMPTY,
                Step::EMPTY,
            ],
            TuneStage::Picking => [
                Step::DONE,
                Step::part(progress.candidates, CANDIDATES_ASKED),
                Step::EMPTY,
            ],
            TuneStage::Checking => [
                Step::DONE,
                Step::DONE,
                Step::part(progress.checks.checked, progress.checks.to_check),
            ],
        })
    }

    /// The pile's cards from the one on top, for the swipe stack. Draw them only under
    /// [`View::Card`].
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.pile.window()
    }

    /// The card on top, under [`View::Card`].
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.current_cut().and_then(|_| self.pile.current())
    }

    /// Whether a decision this visit can still be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.pile.can_undo()
    }

    /// The pile: the deck, its drawer and its entries, as Remove reads them.
    #[must_use]
    pub fn pile_state(&self) -> &remove_cards::State {
        &self.pile
    }

    /// What the Deck drawer shows: the pile's deck under Cuts' own verb. `None` before the deck
    /// is in.
    #[must_use]
    pub fn drawer(&self) -> Option<DeckDrawer> {
        let drawer = self.pile.drawer()?;
        Some(DeckDrawer {
            verb: Verb::CutsFrom,
            ..drawer
        })
    }

    /// The run being shown.
    #[must_use]
    pub fn run_id(&self) -> Option<Uuid> {
        self.run_id
    }

    /// The place to come back to: `None` once there is nothing left to pick up, when the run
    /// was never made, failed, or has every cut decided.
    #[must_use]
    pub fn parked(&self) -> Option<Parked> {
        let run_id = self.run_id?;
        let open = match self.run {
            Run::Running => true,
            Run::Done => self.decided() < self.shown.len(),
            Run::Asking | Run::Failed | Run::Stopped(_) => false,
        };
        // Left again before the deck came in, the place is the one the visit came back to.
        let pile = match &self.returning {
            Some(back) => back.pile.clone(),
            None => (self.pile.parked())
                .filter(|pile| !pile.history.is_empty())
                .map(Box::new),
        };
        open.then(|| Parked {
            run_id,
            shown: self.shown.clone(),
            decided: self.decided(),
            pile,
        })
    }

    /// The finished list to come back to, for [`Action::Reopen`]: `None` unless the run is done,
    /// every cut is decided and a swipe can still be undone. A list still waiting for its cuts
    /// to be answered stays as it was.
    #[must_use]
    pub fn ended(&self) -> Option<Parked> {
        if let Some(ended) = &self.ended {
            return Some(ended.clone());
        }
        let run_id = self.run_id.filter(|_| self.run == Run::Done)?;
        if self.decided() < self.shown.len() {
            return None;
        }
        let pile = match &self.returning {
            Some(back) => back.pile.clone(),
            None => (self.pile.parked())
                .filter(|pile| !pile.history.is_empty())
                .map(Box::new),
        };
        Some(Parked {
            run_id,
            shown: self.shown.clone(),
            decided: self.decided(),
            pile: Some(pile?),
        })
    }

    /// What the visit leaves behind for the next: the run to pick up, or the finished list.
    #[must_use]
    pub fn left(&self) -> Option<Left> {
        let run = self.parked().map(Left::Run);
        run.or_else(|| self.ended().map(Left::End))
    }
}

/// The later of two stages.
fn later(a: TuneStage, b: TuneStage) -> TuneStage {
    let rank = |stage| match stage {
        TuneStage::Reading => 0,
        TuneStage::Picking => 1,
        TuneStage::Checking => 2,
    };
    if rank(b) > rank(a) { b } else { a }
}

/// Whether `effect` is something Remove's own screen shows and Cuts doesn't: its one-time hint,
/// the word its Boards row says after a swipe, and the toast for a pile that ran out, which the
/// end screen says here.
fn is_remove_chrome(effect: &Effect) -> bool {
    match effect {
        Effect::Pile(
            remove_cards::Effect::OfferHint(_)
            | remove_cards::Effect::Confirm(_)
            | remove_cards::Effect::Quiet(_),
        ) => true,
        Effect::Pile(remove_cards::Effect::Toast(toast)) => toast.text == NO_CARDS_LEFT,
        Effect::Pile(_)
        | Effect::AskCuts { .. }
        | Effect::ReadRun { .. }
        | Effect::FetchCard { .. }
        | Effect::Record { .. }
        | Effect::Rate { .. } => false,
    }
}
