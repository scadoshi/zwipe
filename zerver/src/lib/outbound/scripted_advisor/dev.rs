//! A [`DeckAdvisor`] for local work: it reads the deck out of the prompt and answers with a
//! few of that deck's own cards, so a local server shows believable cuts with no key and no
//! spend.

use serde_json::{Value, json};

use crate::config::ScriptedState;
use crate::domain::tune::ports::{
    Advice, AdviseFuture, AdvisorError, AdvisorRequest, DeckAdvisor, NoAnswer,
};
use crate::outbound::scripted_advisor::ScriptedAdvisor;

/// Fewest cuts an answer holds, when the deck has that many nonland cards.
const MIN_CUTS: usize = 3;

/// How many answer sizes there are: three, four or five cuts.
const CUT_COUNTS: usize = 3;

/// What marks the second pass's prompt, and opens its list of cuts.
const CUTS_TO_CHECK: &str = "<cuts_to_check>";

/// The reasons an answer cycles through, each with the charts it names.
const REASONS: [(&str, &[&str]); 5] = [
    (
        "Your commander gives this nothing to work with. It costs a lot for what it adds here, and the deck plays the same without it.",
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
        &["card_targets"],
    ),
];

/// An advisor that answers both passes of a Cuts run from the prompt alone.
///
/// The first pass cuts the deck's most expensive nonland cards, three to five of them, with
/// reasons and charts that differ from deck to deck. The second pass passes every cut it is
/// shown. A [`ScriptedState`] can make every first pass find nothing or fail instead.
#[derive(Debug, Clone, Copy)]
pub struct DevAdvisor {
    state: ScriptedState,
}

impl DevAdvisor {
    /// The advisor showing `state`.
    #[must_use]
    pub fn new(state: ScriptedState) -> Self {
        Self { state }
    }

    /// The answer to `request`, whichever pass it is.
    fn answer(self, request: &AdvisorRequest) -> Result<Value, NoAnswer> {
        if let Some((_, cuts)) = request.user.split_once(CUTS_TO_CHECK) {
            let verdicts: Vec<Value> = cuts
                .split("<cut>\n")
                .skip(1)
                .filter_map(|cut| listed_card(cut.lines().next()?))
                .map(|card| json!({"name": card.name, "checked": "holds", "verdict": "pass"}))
                .collect();
            return Ok(json!({"cuts": verdicts}));
        }
        match self.state {
            ScriptedState::Failed => Err(NoAnswer::Refused),
            ScriptedState::ZeroCuts => Ok(json!({
                "plan": "The deck does one thing and every card helps it.",
                "cuts": [],
            })),
            ScriptedState::Cuts | ScriptedState::NoRunsLeft | ScriptedState::Paused => {
                Ok(proposal(&request.user))
            }
        }
    }
}

impl DeckAdvisor for DevAdvisor {
    fn advise(&self, request: AdvisorRequest) -> AdviseFuture<'_> {
        Box::pin(async move {
            match self.answer(&request) {
                Ok(answer) => Ok(Advice {
                    answer,
                    model: ScriptedAdvisor::MODEL.to_owned(),
                    usage: ScriptedAdvisor::USAGE,
                }),
                Err(reason) => Err(AdvisorError::NoAnswer {
                    reason,
                    usage: ScriptedAdvisor::USAGE,
                }),
            }
        })
    }
}

/// A card as a brief lists it.
struct ListedCard<'prompt> {
    number: u64,
    name: &'prompt str,
    is_land: bool,
}

/// The card on `line`, when the line is a card's first: `#12 Name x2 | cost | type | ...`.
fn listed_card(line: &str) -> Option<ListedCard<'_>> {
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

/// A first-pass answer for the deck in `prompt`: its most expensive nonland cards, dearest
/// first. How many, and which reason comes first, follow from the prompt's length, so two decks
/// rarely look alike and one deck always looks the same.
fn proposal(prompt: &str) -> Value {
    let cards = prompt
        .split_once("<cards>\n")
        .map_or("", |(_, cards)| cards);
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
    use crate::domain::tune::brief::tests::prototype_brief;
    use crate::domain::tune::{checks, prompt};

    fn request(user: String) -> AdvisorRequest {
        AdvisorRequest {
            system: String::new(),
            user,
            schema: json!({}),
        }
    }

    #[tokio::test]
    async fn a_run_cuts_the_decks_dearest_nonlands_and_every_cut_survives_both_checks() {
        let brief = prototype_brief();
        let advisor = DevAdvisor::new(ScriptedState::Cuts);
        let proposed = advisor.advise(request(prompt::user(&brief))).await.unwrap();
        let checked = checks::check(&brief, &proposed.answer);
        assert_eq!(checked.notes.len(), 0, "{:?}", checked.notes);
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

        let verdicts = advisor
            .advise(request(prompt::verify_user(&brief, &checked.cuts)))
            .await
            .unwrap();
        let verified = checks::verify(checked.clone(), &verdicts.answer).unwrap();
        assert_eq!(verified.cuts, checked.cuts);
        assert_eq!(verified.notes.len(), 0);
    }

    #[tokio::test]
    async fn the_other_states_find_nothing_or_fail() {
        let user = prompt::user(&prototype_brief());
        let none = DevAdvisor::new(ScriptedState::ZeroCuts)
            .advise(request(user.clone()))
            .await
            .unwrap();
        assert_eq!(none.answer["cuts"], json!([]));
        let failed = DevAdvisor::new(ScriptedState::Failed)
            .advise(request(user))
            .await;
        assert!(
            matches!(
                failed,
                Err(AdvisorError::NoAnswer {
                    reason: NoAnswer::Refused,
                    ..
                })
            ),
            "{failed:?}"
        );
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
