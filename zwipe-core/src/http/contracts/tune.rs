//! Tune contracts: whether Tune can run, a deck's cuts, and what the player did with each.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::serde_helpers;

/// How Tune stands for the signed-in account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpTuneStatus {
    /// Whether the server runs Tune at all. When it doesn't, the client shows no way in.
    pub enabled: bool,
    /// Fresh runs the account has left today, across every Tune feature. Days are UTC days.
    pub runs_left: u32,
    /// Whether Tune is paused for everyone until next month.
    pub paused: bool,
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
    /// Fresh runs the account has left today.
    pub runs_left: u32,
}

/// What a player did with one cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuneAction {
    /// Took the card out of the deck.
    Cut,
    /// Kept the card.
    Keep,
    /// Took back a cut or a keep.
    Undo,
    /// Opened the full reason.
    More,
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_cuts_answer_is_tagged_by_its_outcome() {
        let cuts = HttpTuneCuts::Cuts {
            run_id: Uuid::nil(),
            cuts: vec![HttpTuneCut {
                scryfall_data_id: Uuid::nil(),
                reason: "Your attacks give this nothing.".to_owned(),
                charts: vec![TuneChart::ManaCurve],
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
    fn a_run_names_its_state_and_stage_in_snake_case() {
        let run = HttpTuneRun {
            state: TuneRunState::Running,
            stage: TuneStage::Checking,
            candidates: 7,
            checked: 2,
            to_check: 6,
            started_at: "2026-12-28T10:00:00Z".parse().unwrap(),
            cuts: Vec::new(),
            runs_left: 2,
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
}
