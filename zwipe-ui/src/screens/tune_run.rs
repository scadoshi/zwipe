//! A Tune run as one screen follows it: asking for it, reading it until it ends, and the ratings
//! the player sends for what it found.
//!
//! [`Run`] holds no pile and no deck. The screen that owns one asks it for each request, hands
//! it each reply, and maps the [`Effect`]s it returns into its own. A reply is only taken when
//! [`Run::take`] says its ticket is the awaited one.

use uuid::Uuid;
use zwipe_core::http::contracts::tune::{
    HttpTuneCut, HttpTuneRating, HttpTuneRun, HttpTuneStatus, TuneAction, TuneFailure,
    TuneRunState, TuneStage, TuneVerdict,
};

use crate::generation::{Generation, Ticket};
use crate::screens::tune_cuts::feedback::{Attempt, Delivery, Sent};

/// The status line while the server reads the deck.
pub const READING: &str = "Reading cards";

/// The line when the day's runs are used up.
pub const NO_RUNS_LEFT: &str = "No runs left today";

/// The line when the month's spend has paused Tune for everyone.
pub const PAUSED: &str = "Workshop is paused for now";

/// The line when the AI provider is turning Tune's calls away, and the heading a run that it
/// turned away ends on.
pub const DOWN: &str = "Workshop is down right now";

/// Under [`PAUSED`]: when Tune runs again.
pub const BACK_NEXT_MONTH: &str = "Back next month";

/// Under [`DOWN`] where no run was asked for: the day's runs are untouched.
pub const RUNS_KEPT: &str = "Your runs are kept";

/// The line when the account must verify its email before it gets runs.
pub const VERIFY_EMAIL: &str = "Verify your email in Account to use Workshop";

/// The line when the server has Tune switched off.
pub const OFF: &str = "Workshop is off";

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

/// The popup's runs line: "2 left today".
#[must_use]
pub fn runs_left(runs: u32) -> String {
    format!("{runs} left today")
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
    /// The account gets no runs until its email is verified.
    UnverifiedEmail,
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
    /// can. An email to verify comes first, then a provider that is down, a pause, and the
    /// account's own runs, as the server answers a request for a run.
    #[must_use]
    pub fn of(status: &HttpTuneStatus) -> Option<Self> {
        if status.needs_verified_email {
            Some(Self::UnverifiedEmail)
        } else if !status.enabled {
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
            Self::UnverifiedEmail => VERIFY_EMAIL,
            Self::NoRunsLeft => NO_RUNS_LEFT,
            Self::Paused => PAUSED,
            Self::Down => DOWN,
            Self::Off => OFF,
        }
    }

    /// The line under it: when the runs come back, once `reset` is known, or what the stop
    /// means for the player's runs. [`Stopped::UnverifiedEmail`] and
    /// [`Stopped::Off`] have nothing more to say.
    #[must_use]
    pub fn note(self, reset: Option<&Reset>) -> Option<String> {
        match self {
            Self::NoRunsLeft => reset.map(Reset::more),
            Self::Paused => Some(BACK_NEXT_MONTH.to_owned()),
            Self::Down => Some(RUNS_KEPT.to_owned()),
            Self::UnverifiedEmail | Self::Off => None,
        }
    }
}

/// What a [`Run`] asks the client to do, for the screen that owns it to map into its own
/// effects.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Asks the server for the deck's run.
    Ask {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
    },
    /// Reads the run, after about a second when `wait` is set.
    Read {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The run.
        run_id: Uuid,
        /// Whether to wait a second first, as every reading after the first does.
        wait: bool,
    },
    /// Tells the server what the player did with one of the run's cards.
    Record {
        /// The run.
        run_id: Uuid,
        /// The card.
        card_id: Uuid,
        /// What the player did.
        action: TuneAction,
    },
    /// Tells the server what the player thought of one of the run's cards.
    Rate {
        /// The run.
        run_id: Uuid,
        /// The rating, which names the card.
        rating: HttpTuneRating,
    },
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
pub enum Phase {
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

/// Which of a run's two lists a [`Run`] reads. A run of each is asked for with its own call,
/// which the screen that owns the [`Run`] picks when it maps [`Effect::Ask`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum List {
    /// The cards the deck would miss least.
    #[default]
    Cuts,
    /// The cards suggested for the deck.
    Adds,
}

/// One visit's Tune run. Starts with nothing asked; [`Run::ask`] asks for one, and
/// [`Run::resume`] picks up one left at work.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Run {
    /// The list of the run this one reads.
    list: List,
    phase: Phase,
    id: Option<Uuid>,
    /// The run's cuts as last read.
    cuts: Vec<HttpTuneCut>,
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
    generation: Generation,
    /// The ticket of the request whose reply is awaited.
    awaited: Option<Ticket>,
}

impl Run {
    /// A run with nothing asked that reads `list`. [`Run::default`] reads [`List::Cuts`].
    #[must_use]
    pub fn of(list: List) -> Self {
        Self {
            list,
            ..Self::default()
        }
    }

    /// A run with nothing asked, for a visit that opens after this one: its tickets go on from
    /// this one's, so a reply to the earlier visit is never taken.
    #[must_use]
    pub fn reopened(&self) -> Self {
        Self {
            list: self.list,
            generation: self.generation,
            ..Self::default()
        }
    }

    /// Picks up the run `run_id`, left at work. [`Run::read_run`] reads it.
    pub fn resume(&mut self, run_id: Uuid) {
        self.phase = Phase::Running;
        self.id = Some(run_id);
    }

    /// Forgets the run and everything read or rated of it, ahead of asking for a new one.
    pub fn start_over(&mut self) {
        self.cuts.clear();
        self.rated.clear();
        self.given.clear();
        self.ratings.clear();
        self.id = None;
        self.progress = None;
        self.failure = None;
        self.failed_reads = 0;
        self.phase = Phase::Asking;
        self.awaited = None;
    }

    /// Asks for `deck_id`'s run.
    pub fn ask(&mut self, deck_id: Uuid) -> Effect {
        self.phase = Phase::Asking;
        let ticket = self.generation.next_ticket();
        self.awaited = Some(ticket);
        Effect::Ask { ticket, deck_id }
    }

    /// Reads the run, when there is one.
    pub fn read_run(&mut self, wait: bool) -> Vec<Effect> {
        let Some(run_id) = self.id else {
            return Vec::new();
        };
        let ticket = self.generation.next_ticket();
        self.awaited = Some(ticket);
        vec![Effect::Read {
            ticket,
            run_id,
            wait,
        }]
    }

    /// Whether `ticket` is the awaited reply, which is then no longer awaited.
    pub fn take(&mut self, ticket: Ticket) -> bool {
        if self.awaited == Some(ticket) {
            self.awaited = None;
            true
        } else {
            false
        }
    }

    /// Asking for the run failed.
    pub fn ask_failed(&mut self) {
        self.phase = Phase::Failed;
    }

    /// The server answered with the finished run `run_id` and its `cuts`.
    pub fn finished(&mut self, run_id: Uuid, cuts: Vec<HttpTuneCut>) {
        self.id = Some(run_id);
        self.phase = Phase::Done;
        self.take_cuts(cuts);
    }

    /// The server answered that the run `run_id` is at work, which is then read.
    pub fn began(&mut self, run_id: Uuid) -> Vec<Effect> {
        self.id = Some(run_id);
        self.phase = Phase::Running;
        self.progress = Some(Progress {
            stage: TuneStage::Reading,
            candidates: 0,
            checks: Checks::default(),
        });
        self.read_run(/* wait */ false)
    }

    /// The server made no run, for the reason `why`.
    pub fn stop(&mut self, why: Stopped) {
        self.phase = Phase::Stopped(why);
    }

    /// Takes a reading of the run, and reads again while the run is at work.
    pub fn read(&mut self, run: HttpTuneRun) -> Vec<Effect> {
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
        self.take_cuts(match self.list {
            List::Cuts => run.cuts,
            List::Adds => run.adds,
        });
        match run.state {
            TuneRunState::Running => self.read_run(/* wait */ true),
            TuneRunState::Done => {
                self.phase = Phase::Done;
                Vec::new()
            }
            TuneRunState::Failed => {
                self.phase = Phase::Failed;
                self.failure = run.failure;
                Vec::new()
            }
        }
    }

    /// A reading failed: `gone` when the server has no such run, `answered` when the server
    /// answered at all. The run is read again until it is gone or too many readings in a row
    /// were answered with an error.
    pub fn read_failed(&mut self, gone: bool, answered: bool) -> Vec<Effect> {
        if answered {
            self.failed_reads = self.failed_reads.saturating_add(1);
        }
        if gone || self.failed_reads >= FAILED_READS_LIMIT {
            self.phase = Phase::Failed;
            return Vec::new();
        }
        // A reading lost on the way is read again; the run itself is still at work.
        self.read_run(/* wait */ true)
    }

    /// Takes the run's cuts as now read. The list only grows on the server; one shorter than the
    /// list held is ignored.
    fn take_cuts(&mut self, cuts: Vec<HttpTuneCut>) {
        if cuts.len() >= self.cuts.len() {
            self.cuts = cuts;
        }
    }

    /// What tells the server the player did `action` with `card_id`: `None` without a run or a
    /// card.
    #[must_use]
    pub fn record(&self, card_id: Option<Uuid>, action: TuneAction) -> Option<Effect> {
        Some(Effect::Record {
            run_id: self.id?,
            card_id: card_id?,
            action,
        })
    }

    /// Marks the cut of `card_id` rated and asks for the rating to be sent.
    pub fn rate(&mut self, card_id: Uuid, sent: Sent) -> Option<Effect> {
        let run_id = self.id?;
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
    pub fn rated(&mut self, card_id: Uuid, accepted: bool) {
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

    /// How the newest rating of the cut of `card_id` stands, when one was sent on this visit.
    #[must_use]
    pub fn rating(&self, card_id: Uuid) -> Option<Attempt> {
        self.ratings
            .iter()
            .find(|rating| rating.card_id == card_id)
            .map(|rating| Attempt {
                number: rating.number,
                delivery: rating.delivery,
            })
    }

    /// Whether the cut of `card_id` was rated on this visit.
    #[must_use]
    pub fn rated_here(&self, card_id: Uuid) -> bool {
        self.rated.contains(&card_id)
    }

    /// Which way the newest rating the server took on this visit rated the cut of `card_id`.
    #[must_use]
    pub fn given(&self, card_id: Uuid) -> Option<TuneVerdict> {
        let here = self.given.iter().find(|(id, _)| *id == card_id);
        here.map(|(_, verdict)| *verdict)
    }

    /// Where the run stands.
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The run being shown.
    #[must_use]
    pub fn run_id(&self) -> Option<Uuid> {
        self.id
    }

    /// The run's cuts as last read, or its adds for a run that reads [`List::Adds`].
    #[must_use]
    pub fn cuts(&self) -> &[HttpTuneCut] {
        &self.cuts
    }

    /// Why the run failed, when the server said.
    #[must_use]
    pub fn failure(&self) -> Option<TuneFailure> {
        self.failure
    }

    /// What the run is doing, in words, until its first cut lands. `picking` is the line while
    /// the first pass picks candidates, which the screen words.
    #[must_use]
    pub fn status_line(&self, picking: &str) -> Option<String> {
        if !matches!(self.phase, Phase::Asking | Phase::Running) || !self.cuts.is_empty() {
            return None;
        }
        Some(match self.progress {
            None => READING.to_owned(),
            Some(p) => match p.stage {
                TuneStage::Reading => READING.to_owned(),
                TuneStage::Picking => picking.to_owned(),
                TuneStage::Checking => checking(p.checks.checked, p.checks.to_check),
            },
        })
    }

    /// Whether a run is being waited on, which shows the bar.
    #[must_use]
    pub fn running(&self) -> bool {
        matches!(self.phase, Phase::Asking | Phase::Running)
    }

    /// The progress bar's three steps (read, pick, check): `None` when no run was read while it
    /// worked, as with a saved answer. Once every step is done the bar fades.
    #[must_use]
    pub fn steps(&self) -> Option<[Step; 3]> {
        let progress = self.progress?;
        if self.phase == Phase::Done {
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
