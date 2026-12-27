//! The Card targets drawer over a saved deck, away from the form: the same picker, whose Save writes the deck.

use zwipe_core::domain::deck::DeckProfile;
use zwipe_core::http::contracts::deck::HttpUpdateDeckProfile;

use super::{Action, Mode, Request, State, Status};
use crate::deck::form::FormValues;
use crate::deck::pickers::Picker;
use crate::generation::Ticket;

/// A save of the card targets for the client to send. It answers through [`State::update_targets`] with [`Action::Updated`] or [`Action::Failed`].
#[derive(Debug, Clone)]
pub struct TargetsUpdate {
    /// The ticket to hand back.
    pub ticket: Ticket,
    /// The request, holding only the targets that changed.
    pub request: Box<HttpUpdateDeckProfile>,
}

impl State {
    /// The Card targets drawer open on `profile`, with nothing to fetch. [`State::update_targets`] drives it.
    #[must_use]
    pub fn on_targets(profile: &DeckProfile) -> Self {
        let values = FormValues::saved(profile);
        let mut state = Self {
            mode: Mode::Edit(profile.id),
            status: Status::Ready,
            saved: values.clone(),
            values,
            ..Self::new()
        };
        state.open_picker(Picker::CardTargets);
        state
    }

    /// Applies one of the drawer's actions, or the reply to its save. Save sends the changed targets and holds the drawer open until the reply: it closes once they are saved, and a failure leaves it up with its picks. Nothing else moves while a save is out.
    #[must_use = "the client sends the update"]
    pub fn update_targets(&mut self, action: Action) -> Option<TargetsUpdate> {
        let reply = matches!(action, Action::Updated { .. } | Action::Failed { .. });
        if self.saving && !reply {
            return None;
        }
        if action == Action::SavePicker
            && let Some(request) = self.values.update_request(&self.saved)
        {
            self.saving = true;
            return Some(TargetsUpdate {
                ticket: self.request(Request::Save),
                request: Box::new(request),
            });
        }
        let saved = matches!(action, Action::Updated { .. });
        let was_saving = self.saving;
        // The drawer's own actions ask nothing of the client, and a landed save's move to the deck is where the user already is.
        let _ = self.update(action);
        if saved && was_saving && !self.saving {
            let _ = self.update(Action::SavePicker);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::deck::{Format, TargetRole};

    use super::*;
    use crate::deck::form::{CardTarget, Step};
    use crate::test_support::deck_profile;

    const RAMP: CardTarget = CardTarget::Role(TargetRole::Ramp);

    fn open() -> State {
        let mut profile = deck_profile("D");
        profile.format = Some(Format::Commander);
        State::on_targets(&profile)
    }

    #[test]
    fn save_sends_the_changed_targets_alone_and_closes_once_they_land() {
        let mut state = open();
        assert_eq!(state.picker(), Some(Picker::CardTargets));
        assert!(
            state
                .update_targets(Action::StepTarget(RAMP, Step::Up))
                .is_none()
        );
        let update = state.update_targets(Action::SavePicker).unwrap();
        assert_eq!(
            serde_json::to_value(&update.request).unwrap(),
            serde_json::json!({"ramp_target": 11})
        );
        assert_eq!(state.picker(), Some(Picker::CardTargets), "still open");
        assert!(state.update_targets(Action::SavePicker).is_none(), "once");
        let ticket = update.ticket;
        assert!(state.update_targets(Action::Updated { ticket }).is_none());
        assert_eq!(state.picker(), None);
    }

    #[test]
    fn a_failed_save_keeps_the_drawer_and_its_picks_for_another_try() {
        let mut state = open();
        let _ = state.update_targets(Action::StepTarget(RAMP, Step::Up));
        let ticket = state.update_targets(Action::SavePicker).unwrap().ticket;
        assert!(state.update_targets(Action::Failed { ticket }).is_none());
        assert_eq!(state.picker(), Some(Picker::CardTargets));
        assert!(!state.picker_unchanged());
        assert!(state.update_targets(Action::SavePicker).is_some());
    }

    #[test]
    fn closing_sends_nothing_and_a_change_asks_first() {
        let mut state = open();
        assert!(state.update_targets(Action::BackPicker).is_none());
        assert_eq!(state.picker(), None);

        let mut state = open();
        let _ = state.update_targets(Action::StepTarget(RAMP, Step::Up));
        assert!(state.update_targets(Action::BackPicker).is_none());
        assert!(state.is_asking_discard());
        assert!(state.update_targets(Action::DiscardPicker).is_none());
        assert_eq!(state.picker(), None);
        assert!(!state.has_changes());
    }
}
