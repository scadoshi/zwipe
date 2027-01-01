//! Tune contracts: whether Tune can run, a deck's cuts, and what the player did with each.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::serde_helpers;

/// How Tune stands for the signed-in account.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is its own fact about the account or the app, and any of them can hold beside the others"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpTuneStatus {
    /// Whether the server runs Tune at all. When it doesn't, the client shows no way in.
    pub enabled: bool,
    /// Fresh runs the account has left today, across every Tune feature. Days are UTC days.
    pub runs_left: u32,
    /// Whether Tune is paused for everyone until next month.
    pub paused: bool,
    /// Whether the AI provider is turning Tune's calls away right now. No run starts while it
    /// is, and the account keeps its runs. Left out when it isn't.
    #[serde(default, skip_serializing_if = "is_false")]
    pub down: bool,
    /// Fresh runs the account has used today, so `runs_left` and this together are its runs a
    /// day. Left out when none are used.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub runs_used: u32,
    /// Whether the account has asked for more runs today. Left out when it hasn't.
    #[serde(default, skip_serializing_if = "is_false")]
    pub wanted_more: bool,
    /// Whether the account has to verify its email before it gets runs. It has none left until
    /// then. Left out when it doesn't.
    #[serde(default, skip_serializing_if = "is_false")]
    pub needs_verified_email: bool,
}

impl HttpTuneStatus {
    /// The fresh runs the account gets a day: the ones left and the ones used.
    #[must_use]
    pub fn runs_a_day(&self) -> u32 {
        self.runs_left.saturating_add(self.runs_used)
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if hands the field by reference"
)]
fn is_false(flag: &bool) -> bool {
    !*flag
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if hands the field by reference"
)]
fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// A chart from the deck's Profile that shows the reason behind a cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneChart {
    /// Nonland cards by mana value.
    ManaCurve,
    /// The average mana value.
    AverageManaValue,
    /// Cards by type.
    Types,
    /// Cards by card role.
    CardRoles,
    /// The deck's counts against its targets.
    CardTargets,
}

/// One card the deck would miss least.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpTuneCut {
    /// The printing in the deck: the `scryfall_data_id` of its deck card.
    pub scryfall_data_id: Uuid,
    /// Why the deck would not miss it, two or three short sentences. The first stands alone.
    pub reason: String,
    /// Up to two charts that show the reason, often none. Reading skips names this build
    /// doesn't know.
    #[serde(default, deserialize_with = "serde_helpers::lossy_vec")]
    pub charts: Vec<TuneChart>,
    /// Whether the account has rated this cut. Left out when it hasn't.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rated: bool,
    /// Which way the account rated this cut. Left out when it hasn't, and a server that doesn't
    /// tell leaves it out of a rated cut too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<TuneVerdict>,
}

/// The answer to a request for a deck's cuts. It comes at once: a run's work is read from
/// [`HttpTuneRun`] while it happens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum HttpTuneCuts {
    /// The deck's cuts, from a saved answer: the deck hasn't changed since a finished run.
    Cuts {
        /// The run the cuts come from, which events about them name.
        run_id: Uuid,
        /// The cuts, weakest card first, five at most. Empty when nothing is worth cutting.
        cuts: Vec<HttpTuneCut>,
        /// Fresh runs the account has left today.
        runs_left: u32,
        /// Always `false`: a saved answer costs no run.
        fresh: bool,
    },
    /// A run is at work on the deck: one this request started, which used a run, or one already
    /// under way. Read it with its id until its state is no longer running.
    Running {
        /// The run to read.
        run_id: Uuid,
        /// Fresh runs the account has left today, this run taken off.
        runs_left: u32,
    },
    /// The account has used today's runs. Nothing ran.
    NoRunsLeft,
    /// Tune is paused for everyone until next month. Nothing ran.
    Paused,
    /// The AI provider is turning Tune's calls away right now. Nothing ran and no run was used.
    Down,
    /// The server doesn't run Tune.
    Off,
}

/// How a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneRunState {
    /// Still at work. Read it again.
    Running,
    /// Finished. Its cuts are all it will show, and may be none.
    Done,
    /// It failed and gave the account its run back. The cuts it had shown stay.
    Failed,
}

/// Why a run failed, when the reason changes what the player is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneFailure {
    /// The AI provider turned the run's call away. Asking again would fail the same way.
    ProviderDown,
}

/// Reads a failure, taking a kind this build doesn't know as no kind at all.
fn lossy_failure<'de, D>(deserializer: D) -> Result<Option<TuneFailure>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let kind = Option::<String>::deserialize(deserializer)?;
    Ok(kind.and_then(|kind| match kind.as_str() {
        "provider_down" => Some(TuneFailure::ProviderDown),
        _ => None,
    }))
}

/// Where a run is in its work. A run only moves forward through these, and keeps the last one
/// it reached once it is done or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneStage {
    /// Reading the deck, before the model is asked.
    Reading,
    /// The model is picking candidate cuts.
    Picking,
    /// The model is checking each candidate's reason.
    Checking,
}

/// One run as it stands: how far it has come and the cuts that have passed so far. Cheap to
/// read once a second while the run is running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpTuneRun {
    /// How the run stands.
    pub state: TuneRunState,
    /// Where it is in its work.
    pub stage: TuneStage,
    /// Candidate cuts the model has written so far while picking. Never goes down.
    pub candidates: u32,
    /// Candidates whose reason has a verdict so far. Never goes down, and never passes
    /// `to_check` by more than a stray verdict.
    pub checked: u32,
    /// Candidates sent to be checked. Zero until the run is checking.
    pub to_check: u32,
    /// When the run started.
    pub started_at: DateTime<Utc>,
    /// The cuts that have passed so far, in the order they passed, five at most. A cut never
    /// leaves the list or moves in it.
    pub cuts: Vec<HttpTuneCut>,
    /// The cards a run of adds says the deck is missing, in the order shown, five at most,
    /// each read as a cut is: the card, why, and how the account rated it. A card never leaves
    /// the list or moves in it. Left out when there are none, as in every run of cuts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adds: Vec<HttpTuneCut>,
    /// Fresh runs the account has left today.
    pub runs_left: u32,
    /// Why the run failed, when it failed for a reason the player is told apart from any
    /// other. Left out otherwise, and a kind this build doesn't know reads as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lossy_failure"
    )]
    pub failure: Option<TuneFailure>,
}

/// What a player did with one suggestion: a cut of a Cuts run, or a card an Adds run says the
/// deck is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneAction {
    /// Took the card out of the deck.
    Cut,
    /// Kept the card.
    Keep,
    /// Took back what they did with the suggestion.
    Undo,
    /// Opened the full reason.
    More,
    /// Put the suggested card into the deck.
    Add,
    /// Passed on the suggested card.
    Skip,
}

impl TuneAction {
    /// The wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Keep => "keep",
            Self::Undo => "undo",
            Self::More => "more",
            Self::Add => "add",
            Self::Skip => "skip",
        }
    }
}

/// One thing a player did with one cut of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpTuneEvent {
    /// The cut's card, as [`HttpTuneCut::scryfall_data_id`] gave it.
    pub scryfall_data_id: Uuid,
    /// What the player did.
    pub action: TuneAction,
}

/// The most characters a rating's note holds, counted after the server has cleaned it.
pub const NOTE_MAX_CHARS: usize = 280;

/// What a player thought of one cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneVerdict {
    /// A good suggestion.
    Up,
    /// A bad one.
    Down,
}

impl TuneVerdict {
    /// The wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}

/// Why a player marked a cut down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneRatingReason {
    /// The reason says something untrue of the card.
    WrongAboutCard,
    /// The card earns its place in this deck. Said of a cut.
    GoodInDeck,
    /// The card has no place in this deck. Said of an add.
    BadInDeck,
    /// The reason is hard to follow.
    ReasonUnclear,
}

impl TuneRatingReason {
    /// Every reason the server takes. A cut and an add are each offered their own three.
    pub const ALL: [Self; 4] = [
        Self::WrongAboutCard,
        Self::GoodInDeck,
        Self::BadInDeck,
        Self::ReasonUnclear,
    ];

    /// The wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WrongAboutCard => "wrong_about_card",
            Self::GoodInDeck => "good_in_deck",
            Self::BadInDeck => "bad_in_deck",
            Self::ReasonUnclear => "reason_unclear",
        }
    }
}

/// A player's rating of one cut of a run. A new rating of the same cut replaces the last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpTuneRating {
    /// The cut's card, as [`HttpTuneCut::scryfall_data_id`] gave it.
    pub scryfall_data_id: Uuid,
    /// What the player thought.
    pub verdict: TuneVerdict,
    /// Why, when the player said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<TuneRatingReason>,
    /// The player's own words, [`NOTE_MAX_CHARS`] characters at most once the server has taken
    /// out control characters and trimmed it. A longer one is refused, not shortened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn the_cuts_answer_is_tagged_by_its_outcome() {
        let cuts = HttpTuneCuts::Cuts {
            run_id: Uuid::nil(),
            cuts: vec![HttpTuneCut {
                scryfall_data_id: Uuid::nil(),
                reason: "Your attacks give this nothing.".to_owned(),
                charts: vec![TuneChart::ManaCurve],
                rated: false,
                verdict: None,
            }],
            runs_left: 2,
            fresh: false,
        };
        assert_eq!(
            serde_json::to_value(&cuts).unwrap(),
            json!({
                "outcome": "cuts",
                "run_id": Uuid::nil(),
                "cuts": [{
                    "scryfall_data_id": Uuid::nil(),
                    "reason": "Your attacks give this nothing.",
                    "charts": ["mana_curve"],
                }],
                "runs_left": 2,
                "fresh": false,
            })
        );
        assert_eq!(
            serde_json::to_value(HttpTuneCuts::Running {
                run_id: Uuid::nil(),
                runs_left: 2,
            })
            .unwrap(),
            json!({"outcome": "running", "run_id": Uuid::nil(), "runs_left": 2})
        );
        for (outcome, name) in [
            (HttpTuneCuts::NoRunsLeft, "no_runs_left"),
            (HttpTuneCuts::Paused, "paused"),
            (HttpTuneCuts::Off, "off"),
        ] {
            assert_eq!(
                serde_json::to_value(&outcome).unwrap(),
                json!({"outcome": name})
            );
            assert_eq!(
                serde_json::from_value::<HttpTuneCuts>(json!({"outcome": name})).unwrap(),
                outcome
            );
        }
    }

    #[test]
    fn a_run_with_no_adds_is_the_bytes_it_was_before_adds_and_reads_them_when_sent() {
        let cut = HttpTuneCut {
            scryfall_data_id: Uuid::nil(),
            reason: "It does little here.".to_owned(),
            charts: Vec::new(),
            rated: false,
            verdict: None,
        };
        let run = HttpTuneRun {
            state: TuneRunState::Done,
            stage: TuneStage::Checking,
            candidates: 7,
            checked: 6,
            to_check: 6,
            started_at: "2026-12-28T10:00:00Z".parse().unwrap(),
            cuts: vec![cut.clone()],
            adds: Vec::new(),
            runs_left: 2,
            failure: None,
        };
        let before = concat!(
            r#"{"state":"done","stage":"checking","candidates":7,"checked":6,"to_check":6,"#,
            r#""started_at":"2026-12-28T10:00:00Z","cuts":[{"scryfall_data_id":"#,
            r#""00000000-0000-0000-0000-000000000000","reason":"It does little here.","#,
            r#""charts":[]}],"runs_left":2}"#,
        );
        assert_eq!(serde_json::to_string(&run).unwrap(), before);
        assert_eq!(serde_json::from_str::<HttpTuneRun>(before).unwrap(), run);

        let with_adds = HttpTuneRun {
            cuts: Vec::new(),
            adds: vec![HttpTuneCut {
                rated: true,
                verdict: Some(TuneVerdict::Up),
                ..cut
            }],
            ..run
        };
        let wire = serde_json::to_value(&with_adds).unwrap();
        assert_eq!(
            wire["adds"],
            json!([{
                "scryfall_data_id": "00000000-0000-0000-0000-000000000000",
                "reason": "It does little here.",
                "charts": [],
                "rated": true,
                "verdict": "up",
            }])
        );
        assert_eq!(
            serde_json::from_value::<HttpTuneRun>(wire).unwrap(),
            with_adds
        );
    }

    #[test]
    fn a_run_names_its_state_and_stage_in_snake_case() {
        let run = HttpTuneRun {
            state: TuneRunState::Running,
            stage: TuneStage::Checking,
            candidates: 7,
            checked: 2,
            to_check: 6,
            started_at: "2026-12-28T10:00:00Z".parse().unwrap(),
            cuts: Vec::new(),
            adds: Vec::new(),
            runs_left: 2,
            failure: None,
        };
        let wire = json!({
            "state": "running",
            "stage": "checking",
            "candidates": 7,
            "checked": 2,
            "to_check": 6,
            "started_at": "2026-12-28T10:00:00Z",
            "cuts": [],
            "runs_left": 2,
        });
        assert_eq!(serde_json::to_value(&run).unwrap(), wire);
        assert_eq!(serde_json::from_value::<HttpTuneRun>(wire).unwrap(), run);
        for (state, name) in [
            (TuneRunState::Done, "done"),
            (TuneRunState::Failed, "failed"),
        ] {
            assert_eq!(serde_json::to_value(state).unwrap(), json!(name));
        }
        for (stage, name) in [
            (TuneStage::Reading, "reading"),
            (TuneStage::Picking, "picking"),
        ] {
            assert_eq!(serde_json::to_value(stage).unwrap(), json!(name));
        }
    }

    #[test]
    fn a_cut_reads_without_charts_and_skips_charts_it_does_not_know() {
        let cut: HttpTuneCut = serde_json::from_value(json!({
            "scryfall_data_id": Uuid::nil(),
            "reason": "r",
            "charts": ["card_targets", "color_pie"],
        }))
        .unwrap();
        assert_eq!(cut.charts, [TuneChart::CardTargets]);
        let bare: HttpTuneCut =
            serde_json::from_value(json!({"scryfall_data_id": Uuid::nil(), "reason": "r"}))
                .unwrap();
        assert_eq!(bare.charts.len(), 0);
    }

    #[test]
    fn an_event_names_its_action_in_snake_case() {
        let event = HttpTuneEvent {
            scryfall_data_id: Uuid::nil(),
            action: TuneAction::More,
        };
        assert_eq!(
            serde_json::to_value(event).unwrap(),
            json!({"scryfall_data_id": Uuid::nil(), "action": "more"})
        );
        assert_eq!(TuneAction::Undo.as_str(), "undo");
    }

    #[test]
    fn a_status_leaves_out_what_is_not_so_and_reads_without_it() {
        let plain = HttpTuneStatus {
            enabled: true,
            runs_left: 3,
            paused: false,
            down: false,
            runs_used: 0,
            wanted_more: false,
            needs_verified_email: false,
        };
        let wire = json!({"enabled": true, "runs_left": 3, "paused": false});
        assert_eq!(serde_json::to_value(plain).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<HttpTuneStatus>(wire).unwrap(),
            plain
        );
        let spent = HttpTuneStatus {
            runs_left: 0,
            down: true,
            runs_used: 3,
            wanted_more: true,
            ..plain
        };
        let wire = json!({
            "enabled": true,
            "runs_left": 0,
            "paused": false,
            "down": true,
            "runs_used": 3,
            "wanted_more": true,
        });
        assert_eq!(serde_json::to_value(spent).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<HttpTuneStatus>(wire).unwrap(),
            spent
        );
        assert_eq!(spent.runs_a_day(), 3);
    }

    #[test]
    fn a_status_says_when_an_email_must_be_verified_and_an_old_reply_reads_as_not() {
        let old = json!({"enabled": true, "runs_left": 0, "paused": false});
        let read = serde_json::from_value::<HttpTuneStatus>(old.clone()).unwrap();
        assert!(!read.needs_verified_email);
        assert_eq!(serde_json::to_value(read).unwrap(), old, "left out");

        let unverified = HttpTuneStatus {
            needs_verified_email: true,
            ..read
        };
        let wire = json!({
            "enabled": true,
            "runs_left": 0,
            "paused": false,
            "needs_verified_email": true,
        });
        assert_eq!(serde_json::to_value(unverified).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<HttpTuneStatus>(wire).unwrap(),
            unverified
        );
    }

    #[test]
    fn a_failed_run_names_a_provider_refusal_and_an_unknown_kind_reads_as_none() {
        let run = |failure: Value| {
            serde_json::from_value::<HttpTuneRun>(json!({
                "state": "failed",
                "stage": "picking",
                "candidates": 0,
                "checked": 0,
                "to_check": 0,
                "started_at": "2026-12-28T10:00:00Z",
                "cuts": [],
                "runs_left": 3,
                "failure": failure,
            }))
            .unwrap()
        };
        let down = run(json!("provider_down"));
        assert_eq!(down.failure, Some(TuneFailure::ProviderDown));
        assert_eq!(
            serde_json::to_value(&down).unwrap()["failure"],
            json!("provider_down")
        );
        assert_eq!(run(json!("something_new")).failure, None);
        assert_eq!(run(Value::Null).failure, None);
        assert_eq!(
            serde_json::to_value(HttpTuneCuts::Down).unwrap(),
            json!({"outcome": "down"})
        );
    }

    #[test]
    fn a_rated_cut_says_so_and_an_unrated_one_says_nothing() {
        let cut = HttpTuneCut {
            scryfall_data_id: Uuid::nil(),
            reason: "Your attacks give this nothing.".to_owned(),
            charts: Vec::new(),
            rated: false,
            verdict: None,
        };
        let wire = json!({
            "scryfall_data_id": Uuid::nil(),
            "reason": "Your attacks give this nothing.",
            "charts": [],
        });
        assert_eq!(serde_json::to_value(&cut).unwrap(), wire);
        assert_eq!(serde_json::from_value::<HttpTuneCut>(wire).unwrap(), cut);
        let rated = HttpTuneCut { rated: true, ..cut };
        assert_eq!(serde_json::to_value(&rated).unwrap()["rated"], json!(true));
    }

    #[test]
    fn a_rating_names_its_verdict_and_reason_in_snake_case_and_leaves_out_what_it_lacks() {
        let up = HttpTuneRating {
            scryfall_data_id: Uuid::nil(),
            verdict: TuneVerdict::Up,
            reason: None,
            note: None,
        };
        let wire = json!({"scryfall_data_id": Uuid::nil(), "verdict": "up"});
        assert_eq!(serde_json::to_value(&up).unwrap(), wire);
        assert_eq!(serde_json::from_value::<HttpTuneRating>(wire).unwrap(), up);
        for reason in TuneRatingReason::ALL {
            let down = HttpTuneRating {
                verdict: TuneVerdict::Down,
                reason: Some(reason),
                note: Some("Boots is how Namor survives a wipe".to_owned()),
                ..up.clone()
            };
            let wire = serde_json::to_value(&down).unwrap();
            assert_eq!(wire["verdict"], json!(TuneVerdict::Down.as_str()));
            assert_eq!(wire["reason"], json!(reason.as_str()));
            assert_eq!(
                serde_json::from_value::<HttpTuneRating>(wire).unwrap(),
                down
            );
        }
    }

    #[test]
    fn a_cut_tells_which_way_it_was_rated_only_when_the_server_says() {
        let silent: HttpTuneCut = serde_json::from_value(json!({
            "scryfall_data_id": Uuid::nil(),
            "reason": "r",
            "rated": true,
        }))
        .unwrap();
        assert!(silent.rated);
        assert_eq!(silent.verdict, None, "a server that doesn't tell");

        for (verdict, name) in [(TuneVerdict::Up, "up"), (TuneVerdict::Down, "down")] {
            let wire = json!({
                "scryfall_data_id": Uuid::nil(),
                "reason": "r",
                "charts": [],
                "rated": true,
                "verdict": name,
            });
            let cut = HttpTuneCut {
                verdict: Some(verdict),
                ..silent.clone()
            };
            assert_eq!(serde_json::to_value(&cut).unwrap(), wire);
            assert_eq!(serde_json::from_value::<HttpTuneCut>(wire).unwrap(), cut);
        }
    }

    #[test]
    fn what_a_player_did_with_an_add_goes_out_by_its_wire_name() {
        for (action, name) in [(TuneAction::Add, "add"), (TuneAction::Skip, "skip")] {
            assert_eq!(action.as_str(), name);
            let event = HttpTuneEvent {
                scryfall_data_id: Uuid::nil(),
                action,
            };
            let sent = serde_json::to_value(event).unwrap();
            assert_eq!(sent.get("action"), Some(&json!(name)), "{action:?}");
            assert_eq!(
                serde_json::from_value::<HttpTuneEvent>(sent).unwrap(),
                event
            );
        }
    }
}
