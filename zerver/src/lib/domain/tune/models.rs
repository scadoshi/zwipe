//! What a Tune run is made of: its key, its limits, its stored answer and how it can end.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zwipe_core::http::contracts::tune::{
    HttpTuneRating, NOTE_MAX_CHARS, TuneChart, TuneRatingReason, TuneVerdict,
};

use crate::domain::deck::models::deck::get_deck::GetDeckError;
use crate::domain::tune::pace::Spend;
use crate::domain::tune::ports::{AdvisorError, Checking, Efforts};

/// How long one model call of a run may take. No request waits on a call, so this only bounds
/// the run's own task.
pub const CALL_LIMIT: Duration = Duration::from_secs(120);

/// How long a run may stay pending: every call it makes and the work between them. A pending run
/// older than this was lost with its task, reads as failed, and no longer counts against the
/// account's day.
pub const RUN_LIMIT: Duration = Duration::from_secs(300);

/// The fewest cards a deck holds besides its commanders for Cuts to run on it. With fewer there
/// is too little deck to weigh one card against, so the answer is no cuts and no run is used.
pub const MIN_CARDS_FOR_CUTS: usize = 10;

/// A Tune feature. Every feature draws on the same daily runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// The cards the deck would miss least.
    Cuts,
    /// The cards the deck is missing.
    Adds,
}

impl Feature {
    /// The name a run is stored under.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cuts => "cuts",
            Self::Adds => "adds",
        }
    }
}

/// Tokens one model call used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TokenUsage {
    /// Tokens read, cached ones included.
    pub tokens_in: u32,
    /// Tokens written.
    pub tokens_out: u32,
}

impl TokenUsage {
    /// This usage and `other` together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            tokens_in: self.tokens_in.saturating_add(other.tokens_in),
            tokens_out: self.tokens_out.saturating_add(other.tokens_out),
        }
    }
}

/// How much Tune may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Fresh runs one account gets per UTC day, across every feature: the free number, or the
    /// number the account's grant carries.
    pub daily_runs: u32,
    /// What every account's runs together may cost per UTC month, in millionths of a US dollar.
    pub monthly_micro_usd: i64,
    /// Whose number `daily_runs` is.
    pub runs_from: RunsFrom,
}

/// Where an account's daily runs come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RunsFrom {
    /// The free number, which falls when a day's spending runs ahead ([`pace`](crate::domain::tune::pace)).
    Free,
    /// A grant, whose account keeps its number whatever the day costs.
    Grant,
    /// Nowhere yet: the account has no grant and hasn't verified its email, so it gets no runs.
    UnverifiedEmail,
}

impl Limits {
    /// Limits of `daily_runs` free runs a day and `monthly_usd` whole US dollars a month.
    #[must_use]
    pub fn new(daily_runs: u32, monthly_usd: u32) -> Self {
        Self {
            daily_runs,
            monthly_micro_usd: i64::from(monthly_usd).saturating_mul(1_000_000),
            runs_from: RunsFrom::Free,
        }
    }

    /// These limits with `daily_runs` a day, as an account's grant sets it.
    #[must_use]
    pub fn with_daily_runs(self, daily_runs: u32) -> Self {
        Self { daily_runs, ..self }.for_grant()
    }

    /// These limits for an account with a grant, which keeps its daily runs.
    #[must_use]
    pub fn for_grant(self) -> Self {
        Self {
            runs_from: RunsFrom::Grant,
            ..self
        }
    }

    /// These limits for an account with no grant that hasn't verified its email: no runs.
    #[must_use]
    pub fn for_unverified(self) -> Self {
        Self {
            runs_from: RunsFrom::UnverifiedEmail,
            ..self
        }
    }

    /// Whether the account has to verify its email before it gets runs.
    #[must_use]
    pub fn needs_verified_email(&self) -> bool {
        self.runs_from == RunsFrom::UnverifiedEmail
    }
}

/// Who Tune is open to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Audience {
    /// Accounts with a live Tune grant only.
    #[default]
    Granted,
    /// Every account. One with no grant gets the free daily runs.
    Everyone,
}

impl Audience {
    /// Every audience.
    pub const ALL: [Self; 2] = [Self::Granted, Self::Everyone];

    /// The audience's name in a setting.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Everyone => "everyone",
        }
    }
}

/// What a Tune service runs under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The model that proposes cuts, which a stored run is keyed by.
    pub model: String,
    /// Whether a model checks each cut, and which.
    pub checking: Checking,
    /// The free daily runs and the monthly cap. A grant's own daily number replaces the free
    /// one for its account.
    pub limits: Limits,
    /// How hard the model works on a run's calls.
    pub efforts: Efforts,
    /// Who Tune is open to.
    pub audience: Audience,
    /// How long Tune stays down after the model's service refuses a call for the account's own
    /// standing.
    pub down_for: Duration,
}

/// What has been used so far, against [`Limits`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsedSoFar {
    /// The account's runs this UTC day that count: finished ones, and ones still running.
    pub runs_today: u32,
    /// What every account's runs cost, this UTC day and month.
    pub spend: Spend,
}

impl UsedSoFar {
    /// Runs the account gets today under `limits`: fewer than the free number while the day's
    /// spending runs ahead, a grant's number always, and none until an email that must be
    /// verified is.
    #[must_use]
    pub fn runs_a_day(&self, limits: Limits) -> u32 {
        match limits.runs_from {
            RunsFrom::Free => self
                .spend
                .pace(limits.monthly_micro_usd)
                .runs(limits.daily_runs),
            RunsFrom::Grant => limits.daily_runs,
            RunsFrom::UnverifiedEmail => 0,
        }
    }

    /// Runs the account has left today under `limits`.
    #[must_use]
    pub fn runs_left(&self, limits: Limits) -> u32 {
        self.runs_a_day(limits).saturating_sub(self.runs_today)
    }

    /// Runs the account has used today under `limits`, never more than it gets a day.
    #[must_use]
    pub fn runs_used(&self, limits: Limits) -> u32 {
        self.runs_today.min(self.runs_a_day(limits))
    }

    /// Whether the month's spend has reached the cap in `limits`.
    #[must_use]
    pub fn paused(&self, limits: Limits) -> bool {
        self.spend.month_micro_usd >= limits.monthly_micro_usd
    }
}

/// What makes one run's answer reusable: the same deck, in the same state, asked the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunKey {
    /// The account asking.
    pub user_id: Uuid,
    /// The deck asked about.
    pub deck_id: Uuid,
    /// The feature asked for.
    pub feature: Feature,
    /// The deck's state, from its brief.
    pub fingerprint: String,
    /// The prompt's version.
    pub prompt_version: &'static str,
    /// The model asked.
    pub model: String,
}

/// Whether a new run could start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reservation {
    /// The run is stored as pending and counts against today.
    Reserved,
    /// Nothing was stored: this run is already at work under the same key.
    AlreadyRunning(Uuid),
    /// The account has used today's runs.
    NoRunsLeft,
    /// The month's spend has reached its cap.
    Paused,
}

/// One cut that held up against the deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckedCut {
    /// The printing the deck holds, which is how a client knows the card.
    pub scryfall_data_id: Uuid,
    /// The card's name as the deck has it.
    pub name: String,
    /// Why the deck would not miss it.
    pub reason: String,
    /// The charts whose numbers back the reason, strongest first.
    pub charts: Vec<TuneChart>,
}

/// Why a run failed, when a reader is told the reason apart from any other failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// The model's service refused the call for the account's own standing.
    ProviderDown,
}

impl Failure {
    /// The name a run stores its failure under.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProviderDown => "provider_down",
        }
    }
}

/// A model's answer after the checks, as a run stores it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CheckedAnswer {
    /// The deck's plan as the model read it.
    #[serde(default)]
    pub plan: String,
    /// The cuts that held up, weakest card first.
    #[serde(default)]
    pub cuts: Vec<CheckedCut>,
    /// The adds that held up, in the order they are shown. Left out of the stored answer when
    /// there are none, so an answer with only cuts stores the same bytes with or without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adds: Vec<CheckedCut>,
    /// What the checks dropped or flagged, and why.
    #[serde(default)]
    pub notes: Vec<String>,
    /// How the deck was put to the model, for whoever reads the run later: `shortlist` or
    /// `full`. Unset on a run stored before its first pass began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
    /// Why the run failed, when it failed for a reason a reader is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

/// Where a run is in its work. The order is the order a run moves through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Before the proposal is sent.
    Reading,
    /// The proposal is under way: the model is naming cuts, and each complete one is already
    /// being checked.
    Picking,
    /// The proposal has ended with cuts to check: the checks still out are landing, and a
    /// refill may follow. A run with nothing to check stays picking through its refill.
    Checking,
}

impl Stage {
    /// The name a run stores its stage under.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reading => "reading",
            Self::Picking => "picking",
            Self::Checking => "checking",
        }
    }

    /// The stage stored as `name`. An unknown name reads as the first stage.
    #[must_use]
    pub fn from_stored(name: &str) -> Self {
        match name {
            "picking" => Self::Picking,
            "checking" => Self::Checking,
            _ => Self::Reading,
        }
    }
}

/// How far a run has come, from what the server has seen of the model's answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Where the run is.
    pub stage: Stage,
    /// Candidate cuts the model has written so far, the refill's that the code kept included.
    pub candidates: u32,
    /// Checks that have landed so far, with a verdict or without.
    pub checked: u32,
    /// Checks started so far, one for each candidate the code's own checks kept.
    pub to_check: u32,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            stage: Stage::Reading,
            candidates: 0,
            checked: 0,
            to_check: 0,
        }
    }
}

/// How a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    /// Its task is still at work.
    Running,
    /// It finished, and its cuts are all it will show.
    Done,
    /// It failed, or was lost with its task. The cuts it had shown stay.
    Failed,
}

/// A run with the same key as a new request, which is served in place of a new run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyedRun {
    /// A finished run and its checked answer.
    Finished {
        /// The run's id.
        id: Uuid,
        /// Its checked answer.
        answer: CheckedAnswer,
    },
    /// A run still at work.
    Running {
        /// The run's id.
        id: Uuid,
    },
}

/// A run of today on the same deck, whatever the deck held when it started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunToday {
    /// The run's id.
    pub id: Uuid,
    /// The deck's state when the run started, from its brief.
    pub fingerprint: String,
    /// How the run stands: running or done, never failed.
    pub state: RunState,
    /// The cuts it has shown so far.
    pub cuts: Vec<CheckedCut>,
    /// The adds it has to show. Empty for a run of cuts.
    pub adds: Vec<CheckedCut>,
}

/// One run as a reader sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunView {
    /// How the run stands.
    pub state: RunState,
    /// How far it has come.
    pub progress: Progress,
    /// When it started.
    pub started_at: DateTime<Utc>,
    /// The cuts that have passed so far, in the order they passed.
    pub cuts: Vec<CheckedCut>,
    /// The adds it has to show, in the order they are shown. Empty for a run of cuts.
    pub adds: Vec<CheckedCut>,
    /// Why it failed, when it failed for a reason a reader is told.
    pub failure: Option<Failure>,
}

/// A cut's card that its run's account has rated, and which way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RatedCut {
    /// The cut's card.
    pub scryfall_data_id: Uuid,
    /// Good or bad. `None` when the stored rating names neither.
    pub verdict: Option<TuneVerdict>,
}

/// A run with what its account has left, which a reader is shown together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    /// The run.
    pub run: RunView,
    /// The cards of the run's cuts the account has rated, each with its verdict.
    pub rated: Vec<RatedCut>,
    /// Fresh runs the account has left today.
    pub runs_left: u32,
}

/// How Tune stands for one account.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is its own fact about the account or the app, and any of them can hold beside the others"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuneStatus {
    /// Whether this server runs Tune at all.
    pub enabled: bool,
    /// Fresh runs the account has left today.
    pub runs_left: u32,
    /// Whether the month's spend has reached its cap.
    pub paused: bool,
    /// Whether the model's service is refusing Tune's calls right now.
    pub down: bool,
    /// Fresh runs the account has used today, never more than it gets a day.
    pub runs_used: u32,
    /// Whether the account has asked for more runs today.
    pub wanted_more: bool,
    /// Whether the account has to verify its email before it gets runs.
    pub needs_verified_email: bool,
}

/// How a request for cuts ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CutsOutcome {
    /// The deck's cuts, from a saved answer. No run was used.
    Cuts {
        /// The run the cuts come from.
        run_id: Uuid,
        /// The cuts, weakest card first. Empty when nothing is worth cutting.
        cuts: Vec<CheckedCut>,
        /// The cards of those cuts the account has rated, each with its verdict.
        rated: Vec<RatedCut>,
        /// Fresh runs the account has left today.
        runs_left: u32,
    },
    /// The deck holds fewer than [`MIN_CARDS_FOR_CUTS`] cards besides its commanders: nothing to
    /// cut, no run made and no model asked.
    TooSmall {
        /// Fresh runs the account has left today.
        runs_left: u32,
    },
    /// A run is at work on the deck: one this request started, or one already under way.
    Running {
        /// The run to read for progress and cuts.
        run_id: Uuid,
        /// Fresh runs the account has left today, this run taken off.
        runs_left: u32,
    },
    /// The account has used today's runs.
    NoRunsLeft,
    /// The month's spend has reached its cap.
    Paused,
    /// The model's service is refusing Tune's calls right now. No run was made.
    Down,
    /// This server doesn't run Tune.
    Off,
}

/// Why a Tune request failed.
#[derive(Debug, thiserror::Error)]
pub enum TuneError {
    /// The deck is missing, isn't the caller's, or failed to load.
    #[error(transparent)]
    Deck(#[from] GetDeckError),
    /// A query failed.
    #[error(transparent)]
    Database(#[from] anyhow::Error),
    /// The model gave no usable answer.
    #[error(transparent)]
    Advisor(#[from] AdvisorError),
    /// The run isn't the caller's or hasn't shown a cut of the card.
    #[error("no such cut")]
    UnknownCut,
    /// The run doesn't exist or isn't the caller's.
    #[error("no such run")]
    UnknownRun,
    /// Tune isn't open to the account.
    #[error("tune isn't open to the account")]
    Closed,
    /// A rating's note is too long.
    #[error(transparent)]
    Note(#[from] NoteTooLongError),
}

/// A rating's note ran past [`NOTE_MAX_CHARS`] characters once cleaned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a note holds at most {NOTE_MAX_CHARS} characters, and this one has {chars}")]
pub struct NoteTooLongError {
    /// How many characters the cleaned note has.
    pub chars: usize,
}

/// Whether `c` draws nothing and can change how the text around it prints: the marks that set
/// or override reading direction, and the zero-width spaces and joiners. None of them is a
/// control character to [`char::is_control`]. A right-to-left override left in a note would
/// print the rest of its line backwards wherever the note is read.
const fn is_invisible_mark(c: char) -> bool {
    matches!(
        c,
        '\u{61c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

/// A player's own words about a cut: plain text with no control characters and no invisible
/// marks, trimmed, not empty and [`NOTE_MAX_CHARS`] characters at most. It is stored for people
/// to read and goes into no prompt.
#[derive(Clone, PartialEq, Eq)]
pub struct Note(String);

impl Note {
    /// The note in `raw`, or `None` when nothing is left of it. A line break or a tab becomes a
    /// space, so the words on either side stay apart; every other control character is taken
    /// out, and so is every mark that sets reading direction or has no width; then the ends
    /// are trimmed.
    ///
    /// # Errors
    ///
    /// [`NoteTooLongError`] when what is left runs past [`NOTE_MAX_CHARS`] characters. A long
    /// note is refused whole, never shortened.
    pub fn try_new(raw: &str) -> Result<Option<Self>, NoteTooLongError> {
        let cleaned: String = raw
            .chars()
            .map(|c| {
                if matches!(c, '\n' | '\r' | '\t') {
                    ' '
                } else {
                    c
                }
            })
            .filter(|c| !c.is_control() && !is_invisible_mark(*c))
            .collect();
        let text = cleaned.trim();
        let chars = text.chars().count();
        if chars > NOTE_MAX_CHARS {
            return Err(NoteTooLongError { chars });
        }
        Ok((!text.is_empty()).then(|| Self(text.to_owned())))
    }

    /// The note's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Note {
    /// A note's words stay out of logs: only its length is shown.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Note({} chars)", self.0.chars().count())
    }
}

/// What a player thought of one cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rating {
    /// The cut's card.
    pub scryfall_data_id: Uuid,
    /// Good or bad.
    pub verdict: TuneVerdict,
    /// Why, when the player said.
    pub reason: Option<TuneRatingReason>,
    /// The player's own words, when there are any.
    pub note: Option<Note>,
}

impl TryFrom<HttpTuneRating> for Rating {
    type Error = NoteTooLongError;

    fn try_from(value: HttpTuneRating) -> Result<Self, Self::Error> {
        Ok(Self {
            scryfall_data_id: value.scryfall_data_id,
            verdict: value.verdict,
            reason: value.reason,
            note: match value.note.as_deref() {
                Some(raw) => Note::try_new(raw)?,
                None => None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_loses_its_direction_and_zero_width_marks_before_it_is_counted() {
        let marks = [
            '\u{61c}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{200e}', '\u{200f}', '\u{202a}',
            '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2060}', '\u{2066}', '\u{2067}',
            '\u{2068}', '\u{2069}', '\u{feff}',
        ];
        for mark in marks {
            let raw = format!("{mark}Boots{mark} stay{mark}");
            let note = Note::try_new(&raw).unwrap().unwrap();
            assert_eq!(note.as_str(), "Boots stay", "U+{:04X}", u32::from(mark));
        }

        let full = "x".repeat(NOTE_MAX_CHARS);
        let padded = format!("\u{202e}{full}\u{200b}");
        assert_eq!(
            Note::try_new(&padded).unwrap().unwrap().as_str(),
            full,
            "marks don't count toward the limit"
        );
        assert_eq!(
            Note::try_new("\u{202e}\u{200b} \u{feff}").unwrap(),
            None,
            "a note of marks alone is no note"
        );
    }

    fn card(name: &str) -> CheckedCut {
        CheckedCut {
            scryfall_data_id: Uuid::from_u128(7),
            name: name.to_owned(),
            reason: "It does little here.".to_owned(),
            charts: vec![TuneChart::ManaCurve],
        }
    }

    #[test]
    fn an_answer_with_no_adds_stores_the_bytes_it_stored_before_adds_existed() {
        let answer = CheckedAnswer {
            plan: "Go wide.".to_owned(),
            cuts: vec![card("Boots")],
            adds: Vec::new(),
            notes: vec!["dropped one".to_owned()],
            read: Some("shortlist".to_owned()),
            failure: None,
        };
        let stored = serde_json::to_string(&answer).unwrap();
        assert_eq!(
            stored,
            concat!(
                r#"{"plan":"Go wide.","cuts":[{"scryfall_data_id":"#,
                r#""00000000-0000-0000-0000-000000000007","name":"Boots","#,
                r#""reason":"It does little here.","charts":["mana_curve"]}],"#,
                r#""notes":["dropped one"],"read":"shortlist"}"#
            )
        );
        assert_eq!(
            serde_json::from_str::<CheckedAnswer>(&stored).unwrap(),
            answer,
            "an answer stored without the field reads back with no adds"
        );
    }

    #[test]
    fn an_answer_with_adds_stores_them_and_reads_them_back() {
        let answer = CheckedAnswer {
            adds: vec![card("Sol Ring")],
            ..CheckedAnswer::default()
        };
        let stored = serde_json::to_value(&answer).unwrap();
        assert_eq!(stored["adds"][0]["name"], "Sol Ring", "{stored}");
        assert_eq!(
            serde_json::from_value::<CheckedAnswer>(stored).unwrap(),
            answer
        );
    }

    #[test]
    fn a_note_keeps_letters_of_every_script_and_plain_emoji() {
        let raw = "caf\u{e9} \u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{1f600}";
        assert_eq!(Note::try_new(raw).unwrap().unwrap().as_str(), raw);
    }
}
