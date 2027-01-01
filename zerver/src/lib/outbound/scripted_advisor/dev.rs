//! A [`DeckAdvisor`] for local work: it reads the deck out of the prompt and answers with a
//! few of that deck's own cards, at about the pace a model would, so a local server shows
//! believable cuts and progress with no key and no spend.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time;

use crate::config::ScriptedState;
use crate::domain::tune::meter::Meter;
use crate::domain::tune::ports::{
    Advice, AdviseFuture, AdvisorError, AdvisorRequest, CallEvent, CallEvents, DeckAdvisor,
    NoAnswer,
};
use crate::outbound::scripted_advisor::{self, ScriptedAdvisor};

/// How long a proposal waits before it is sent, which a client sees as reading the deck.
const READING: Duration = Duration::from_secs(1);

/// How long a proposal thinks before its first candidate.
const BEFORE_CANDIDATES: Duration = Duration::from_millis(1500);

/// The pause before each candidate of a proposal: long enough that the first candidates'
/// checks land while later ones are still being written.
const PER_CANDIDATE: Duration = Duration::from_secs(2);

/// The shortest a check takes.
const SHORTEST_CHECK: Duration = Duration::from_millis(1500);

/// How much longer a check takes for each step of its card's own pace, so checks started
/// together land one at a time.
const CHECK_STEP: Duration = Duration::from_millis(400);

/// How many paces a check can have.
const CHECK_PACES: usize = 5;

/// Fewest cuts an answer holds, when the deck has that many nonland cards.
const MIN_CUTS: usize = 3;

/// How many answer sizes there are: three, four or five cuts.
const CUT_COUNTS: usize = 3;

/// The reasons an answer cycles through, each with the charts it names. The first runs long
/// and the last names two charts, so a client can be seen clipping one and drawing both.
const REASONS: [(&str, &[&str]); 5] = [
    (
        "Your commander gives this nothing to work with. It costs a lot for what it adds here, and the deck plays the same without it. Most turns you would cast something cheaper first, so it waits in your hand while the game moves on. When it does land it needs a full turn before it matters, and by then the board is usually decided. The cards beside it at the same cost each do more on the turn they arrive.",
        &["mana_curve"],
    ),
    (
        "This sits at the top of your curve, where the deck is already heavy. You will often hold it while cheaper cards do the work.",
        &["mana_curve", "average_mana_value"],
    ),
    (
        "The deck already has plenty of cards doing this job. This is the slowest of them, so it is the easiest to let go.",
        &["card_roles"],
    ),
    (
        "This pulls toward a plan the rest of the deck does not share. Without more cards like it, it rarely does much.",
        &[],
    ),
    (
        "You have more of this kind of card than your own target asks for. Cutting the most expensive one costs you the least.",
        &["types", "card_targets"],
    ),
];

/// An advisor that answers every call of a Cuts run from the prompt alone, at a model's pace.
///
/// A proposal waits about a second before it is sent, then cuts the deck's most expensive
/// nonland cards, three to five of them, one candidate every two seconds, with reasons and
/// charts that differ from deck to deck. A check passes its cut one and a half to three
/// seconds after it is asked, each card at its own pace, so the first cuts are shown while later candidates still arrive. A
/// refill finds nothing more. A [`ScriptedState`] can make every proposal find nothing, have
/// the service refuse every proposal as an account out of credit is refused, or
/// break the first proposal after its first cut and fail the refill that follows, which fails
/// the run with one cut shown. A run that checks no cut asks for no refill, so it ends on that
/// one cut.
#[derive(Debug, Clone, Copy)]
pub struct DevAdvisor {
    state: ScriptedState,
}

/// Which of a run's proposals a request is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    /// The first proposal.
    Propose,
    /// The proposal that refills a thin list.
    Refill,
}

impl DevAdvisor {
    /// The advisor showing `state`.
    #[must_use]
    pub fn new(state: ScriptedState) -> Self {
        Self { state }
    }

    /// Answers `request` at a model's pace, reporting to `events`.
    async fn ask(
        self,
        request: AdvisorRequest,
        events: CallEvents,
    ) -> Result<Advice, AdvisorError> {
        let advice = |answer: Value| Advice {
            answer,
            model: ScriptedAdvisor::MODEL.to_owned(),
            usage: ScriptedAdvisor::USAGE,
        };
        let broke = || AdvisorError::NoAnswer {
            reason: NoAnswer::StreamBroke("WORKSHOP_SCRIPTED_STATE=failed".to_owned()),
            usage: ScriptedAdvisor::USAGE,
        };
        let call = match scripted_advisor::checked_card(&request.user) {
            Some(card) => {
                // A closed channel only means nobody follows the call any more.
                let _unfollowed = events.send(CallEvent::Sent);
                time::sleep(check_time(card)).await;
                return Ok(advice(scripted_advisor::verdict("pass")));
            }
            None if request.user.contains(scripted_advisor::REFILL) => Call::Refill,
            None => Call::Propose,
        };
        let fails = self.state == ScriptedState::Failed;
        let answer = match (call, self.state) {
            (Call::Refill, _) | (_, ScriptedState::ZeroCuts) => json!({
                "plan": "The deck does one thing and every card helps it.",
                "cuts": [],
            }),
            (
                Call::Propose,
                ScriptedState::Cuts
                | ScriptedState::Failed
                | ScriptedState::NoRunsLeft
                | ScriptedState::Paused
                | ScriptedState::Down,
            ) => proposal(&request.user),
        };
        time::sleep(READING).await;
        let _unfollowed = events.send(CallEvent::Sent);
        time::sleep(BEFORE_CANDIDATES).await;
        if self.state == ScriptedState::Down {
            return Err(AdvisorError::provider_refused(
                scripted_advisor::REFUSAL.to_owned(),
            ));
        }
        if fails && call == Call::Refill {
            return Err(broke());
        }
        for (at, piece) in scripted_advisor::pieces(&answer).into_iter().enumerate() {
            if at > 0 {
                time::sleep(PER_CANDIDATE).await;
            }
            if fails && at == BREAKS_AT {
                return Err(broke());
            }
            let _unfollowed = events.send(CallEvent::Text(piece));
        }
        Ok(advice(answer))
    }
}

/// The piece of the first proposal a failing run breaks before: its head and first cut have
/// gone out, so one cut is checked and shown.
const BREAKS_AT: usize = 2;

/// How long the check of the card named `card` takes: the same every time for one card, and
/// rarely the same for two.
fn check_time(card: &str) -> Duration {
    let pace = u32::try_from(card.len().checked_rem(CHECK_PACES).unwrap_or(0)).unwrap_or(0);
    SHORTEST_CHECK.saturating_add(CHECK_STEP.saturating_mul(pace))
}

impl DeckAdvisor for DevAdvisor {
    /// Nothing is reported to the meter: no call here costs anything.
    fn advise_metered(
        &self,
        request: AdvisorRequest,
        events: CallEvents,
        _meter: Arc<Meter>,
    ) -> AdviseFuture<'_> {
        Box::pin(self.ask(request, events))
    }
}

/// A card as a brief lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedCard<'prompt> {
    /// Its number in the list.
    pub number: u64,
    /// Its name.
    pub name: &'prompt str,
    /// Whether its type line is a land's.
    pub is_land: bool,
}

/// The card on `line`, when the line is a card's first: `#12 Name x2 | cost | type | ...`.
#[must_use]
pub fn listed_card(line: &str) -> Option<ListedCard<'_>> {
    let mut bits = line.strip_prefix('#')?.split(" | ");
    let (number, name) = bits.next()?.split_once(' ')?;
    let _cost = bits.next()?;
    let types = bits.next()?;
    let name = match name.rsplit_once(" x") {
        Some((name, copies)) if copies.parse::<u32>().is_ok() => name,
        Some(_) | None => name,
    };
    Some(ListedCard {
        number: number.parse().ok()?,
        name,
        is_land: types
            .split('—')
            .next()
            .is_some_and(|types| types.contains("Land")),
    })
}

/// A first-pass answer for the deck in `prompt`: the most expensive nonland cards it lists in
/// full, the whole deck or a shortlist's candidates, dearest first. How many, and which reason comes first, follow from the prompt's length, so two decks
/// rarely look alike and one deck always looks the same.
fn proposal(prompt: &str) -> Value {
    let cards = prompt
        .split_once("<cards>\n")
        .or_else(|| prompt.split_once("<candidates>\n"))
        .map_or("", |(_, cards)| cards);
    let cards = cards
        .split_once("</candidates>")
        .map_or(cards, |(cards, _)| cards);
    let nonlands: Vec<ListedCard<'_>> = cards
        .lines()
        .filter_map(listed_card)
        .filter(|card| !card.is_land)
        .collect();
    let seed = prompt.len();
    let count = MIN_CUTS.saturating_add(seed % CUT_COUNTS);
    let cuts: Vec<Value> = nonlands
        .iter()
        .rev()
        .take(count)
        .zip(
            REASONS
                .iter()
                .cycle()
                .skip(seed.checked_rem(REASONS.len()).unwrap_or(0)),
        )
        .map(|(card, (reason, metrics))| {
            json!({
                "card": card.number,
                "name": card.name,
                "reason": reason,
                "metrics": metrics,
                "rests_on_default_target": false,
            })
        })
        .collect();
    json!({
        "plan": "Build a board, then win through combat with the commander's help.",
        "cuts": cuts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tune::brief::Read;
    use crate::domain::tune::brief::tests::prototype_brief;
    use crate::domain::tune::models::CheckedCut;
    use crate::domain::tune::ports::{Effort, Thinking};
    use crate::domain::tune::stream::ArrayItems;
    use crate::domain::tune::{checks, prompt};

    fn request(user: String) -> AdvisorRequest {
        AdvisorRequest {
            model: ScriptedAdvisor::MODEL.to_owned(),
            system: String::new(),
            user,
            schema: json!({}),
            effort: Effort::Low,
            thinking: Thinking::Unset,
            max_tokens: 1,
        }
    }

    /// The outcome of asking `advisor` for `user`, and the events it reported.
    async fn ask(
        advisor: DevAdvisor,
        user: String,
    ) -> (Result<Advice, AdvisorError>, Vec<CallEvent>) {
        let (events, mut reported) = tokio::sync::mpsc::unbounded_channel();
        let outcome = advisor.advise(request(user), events).await;
        let mut seen = Vec::new();
        while let Ok(event) = reported.try_recv() {
            seen.push(event);
        }
        (outcome, seen)
    }

    /// How many finished items the text in `events` holds.
    fn items(events: &[CallEvent]) -> usize {
        let mut scanner = ArrayItems::new();
        events
            .iter()
            .map(|event| match event {
                CallEvent::Sent => 0,
                CallEvent::Text(text) => scanner.feed(text).len(),
            })
            .sum()
    }

    fn check_of(cut: &CheckedCut) -> String {
        prompt::verify_user(&prototype_brief(), cut, Read::Full).unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn a_run_cuts_the_decks_dearest_nonlands_and_every_check_passes_at_its_own_pace() {
        let brief = prototype_brief();
        let advisor = DevAdvisor::new(ScriptedState::Cuts);
        let started = time::Instant::now();
        let (proposed, events) = ask(advisor, prompt::user(&brief)).await;
        let proposed = proposed.unwrap();
        let checked = checks::check(&brief, &proposed.answer);
        assert!(
            (3..=5).contains(&checked.cuts.len()),
            "{}",
            checked.cuts.len()
        );
        let dearest = brief
            .cards
            .iter()
            .rev()
            .find(|card| !card.type_line.contains("Land"))
            .unwrap();
        assert_eq!(checked.cuts[0].name, dearest.name);
        assert_eq!(events[0], CallEvent::Sent);
        assert_eq!(items(&events), checked.cuts.len(), "one candidate a piece");
        assert!(
            started.elapsed() >= Duration::from_secs(4),
            "reading, then picking, take a few seconds: {:?}",
            started.elapsed()
        );
        let mut paces = Vec::new();
        for cut in &checked.cuts {
            let asked = time::Instant::now();
            let (verdict, _) = ask(advisor, check_of(cut)).await;
            assert_eq!(checks::verdict(&verdict.unwrap().answer), Some(true));
            assert!(asked.elapsed() >= SHORTEST_CHECK, "{:?}", asked.elapsed());
            paces.push(asked.elapsed());
        }
        paces.dedup();
        assert!(paces.len() > 1, "checks land apart: {paces:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn the_other_states_find_nothing_or_break_after_the_first_cut_and_fail_the_refill() {
        let brief = prototype_brief();
        let user = prompt::user(&brief);
        let refill = prompt::refill_user(&brief, &["Sol Ring".to_owned()], 7);
        let (none, _) = ask(DevAdvisor::new(ScriptedState::ZeroCuts), user.clone()).await;
        assert_eq!(none.unwrap().answer["cuts"], json!([]));
        let (more, _) = ask(DevAdvisor::new(ScriptedState::Cuts), refill.clone()).await;
        assert_eq!(
            more.unwrap().answer["cuts"],
            json!([]),
            "a refill finds nothing more"
        );
        let failing = DevAdvisor::new(ScriptedState::Failed);
        let (broken, events) = ask(failing, user).await;
        assert!(
            matches!(
                broken,
                Err(AdvisorError::NoAnswer {
                    reason: NoAnswer::StreamBroke(_),
                    ..
                })
            ),
            "{broken:?}"
        );
        assert_eq!(items(&events), 1, "one cut arrived before the break");
        let (refilled, _) = ask(failing, refill).await;
        assert!(refilled.is_err(), "the refill fails, which fails the run");
    }

    #[test]
    fn a_card_line_gives_its_number_name_and_whether_it_is_a_land() {
        let card = listed_card("#12 Sol Ring x2 | {1} | Artifact | roles: ramp").unwrap();
        assert_eq!(
            (card.number, card.name, card.is_land),
            (12, "Sol Ring", false)
        );
        let land = listed_card("#80 Command Tower | no cost | Land").unwrap();
        assert_eq!((land.name, land.is_land), ("Command Tower", true));
        assert!(listed_card("(1) Flying").is_none());
        assert!(listed_card("#1 is the loneliest number").is_none());
    }
}
