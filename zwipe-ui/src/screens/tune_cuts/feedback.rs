//! What a player thinks of one cut: the question under its reason in the modal, the thumbs, and
//! the reasons and note a thumbs down asks for.
//!
//! [`Feedback`] is the block for one cut while its modal is open. A thumbs up is sent at once. A
//! thumbs down opens the questions, and a second press closes them; Send needs a reason picked.
//! Either way the block ends on its thanks. Each opening of the modal starts a new block: a cut
//! rated before opens on "Thanks" beside the thumbs, and rating it again replaces the old
//! rating.

use zwipe_core::http::contracts::tune::{NOTE_MAX_CHARS, TuneRatingReason, TuneVerdict};

/// The line beside the thumbs.
pub const QUESTION: &str = "Was this a good suggestion?";

/// What the block says after a thumbs up, and beside the thumbs of a cut rated before.
pub const THANKS: &str = "Thanks";

/// What the block says after the questions are sent.
pub const THANKS_IT_HELPS: &str = "Thanks. That helps us fix it";

/// The thumbs up, named for a screen reader.
pub const GOOD: &str = "Good suggestion";

/// The thumbs down, named for a screen reader.
pub const BAD: &str = "Bad suggestion";

/// The note field's label.
pub const NOTE: &str = "Note";

/// The button that sends the questions.
pub const SEND: &str = "Send";

/// The button a reason is picked with.
#[must_use]
pub fn reason_label(reason: TuneRatingReason) -> &'static str {
    match reason {
        TuneRatingReason::WrongAboutCard => "Wrong about the card",
        TuneRatingReason::GoodInDeck => "Good in this deck",
        TuneRatingReason::ReasonUnclear => "Reason unclear",
    }
}

/// A rating ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// Good or bad.
    pub verdict: TuneVerdict,
    /// Why, for a bad one.
    pub reason: Option<TuneRatingReason>,
    /// The player's note, trimmed, when they wrote one.
    pub note: Option<String>,
}

/// Where the block stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The line and both thumbs.
    #[default]
    Asking,
    /// The thumbs down is lit and the questions are open.
    Questions,
    /// A rating went out just now.
    Thanked(TuneVerdict),
}

/// The feedback block for one cut.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Feedback {
    stage: Stage,
    reason: Option<TuneRatingReason>,
    note: String,
    /// Whether the cut had a rating before this visit to its modal.
    rated: bool,
}

impl Feedback {
    /// The block for a cut, `rated` when the player has rated it before.
    #[must_use]
    pub fn new(rated: bool) -> Self {
        Self {
            rated,
            ..Self::default()
        }
    }

    /// The thumbs up was pressed: the rating to send. Nothing while the questions are open,
    /// when the thumbs up is off, or once the block has said thanks.
    #[must_use = "the rating is sent by the caller"]
    pub fn up(&mut self) -> Option<Sent> {
        if self.stage != Stage::Asking {
            return None;
        }
        self.stage = Stage::Thanked(TuneVerdict::Up);
        Some(Sent {
            verdict: TuneVerdict::Up,
            reason: None,
            note: None,
        })
    }

    /// The thumbs down was pressed: opens the questions, or closes them when they are open.
    /// What was picked and written stays for the next opening.
    pub fn down(&mut self) {
        self.stage = match self.stage {
            Stage::Asking => Stage::Questions,
            Stage::Questions => Stage::Asking,
            Stage::Thanked(verdict) => Stage::Thanked(verdict),
        };
    }

    /// Picks `reason`, in place of any picked before.
    pub fn pick(&mut self, reason: TuneRatingReason) {
        self.reason = Some(reason);
    }

    /// Takes the note as typed, cut to the most characters a note holds.
    pub fn write(&mut self, note: &str) {
        self.note = note.chars().take(NOTE_MAX_CHARS).collect();
    }

    /// Send was pressed: the rating to send, once a reason is picked.
    #[must_use = "the rating is sent by the caller"]
    pub fn send(&mut self) -> Option<Sent> {
        if !self.can_send() {
            return None;
        }
        self.stage = Stage::Thanked(TuneVerdict::Down);
        let note = self.note.trim();
        Some(Sent {
            verdict: TuneVerdict::Down,
            reason: self.reason,
            note: (!note.is_empty()).then(|| note.to_owned()),
        })
    }

    /// The line beside the thumbs.
    #[must_use]
    pub fn line(&self) -> &'static str {
        if self.rated { THANKS } else { QUESTION }
    }

    /// What the block says in place of the line and thumbs, once a rating has gone out.
    #[must_use]
    pub fn thanks(&self) -> Option<&'static str> {
        match self.stage {
            Stage::Asking | Stage::Questions => None,
            Stage::Thanked(TuneVerdict::Up) => Some(THANKS),
            Stage::Thanked(TuneVerdict::Down) => Some(THANKS_IT_HELPS),
        }
    }

    /// Whether the questions are open: the thumbs down is lit, the thumbs up is off, and the
    /// charts make room.
    #[must_use]
    pub fn asking_why(&self) -> bool {
        self.stage == Stage::Questions
    }

    /// The reason picked.
    #[must_use]
    pub fn reason(&self) -> Option<TuneRatingReason> {
        self.reason
    }

    /// The note as it stands.
    #[must_use]
    pub fn note(&self) -> &str {
        &self.note
    }

    /// The count under the note: its characters of the most it holds.
    #[must_use]
    pub fn note_count(&self) -> String {
        format!("{}/{NOTE_MAX_CHARS}", self.note.chars().count())
    }

    /// Whether Send is on: the questions are open and a reason is picked.
    #[must_use]
    pub fn can_send(&self) -> bool {
        self.stage == Stage::Questions && self.reason.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumbs_up_is_sent_at_once_and_the_block_says_thanks() {
        let mut block = Feedback::new(false);
        assert_eq!(block.line(), QUESTION);
        assert_eq!(block.thanks(), None);
        let sent = block.up();
        assert_eq!(
            sent,
            Some(Sent {
                verdict: TuneVerdict::Up,
                reason: None,
                note: None
            })
        );
        assert_eq!(block.thanks(), Some(THANKS));
        assert_eq!(block.up(), None, "thanked, a second press sends nothing");
        block.down();
        assert!(!block.asking_why(), "nor does a thumbs down open anything");
    }

    #[test]
    fn a_thumbs_down_opens_the_questions_and_a_second_press_closes_them() {
        let mut block = Feedback::new(false);
        block.down();
        assert!(block.asking_why());
        assert_eq!(block.up(), None, "the thumbs up is off while they are open");
        assert_eq!(block.thanks(), None);
        block.pick(TuneRatingReason::GoodInDeck);
        block.write("Boots is how Namor survives a wipe");
        block.down();
        assert!(!block.asking_why());
        assert!(!block.can_send());
        block.down();
        assert_eq!(block.reason(), Some(TuneRatingReason::GoodInDeck));
        assert_eq!(block.note_count(), "34/280");
    }

    #[test]
    fn send_waits_for_a_reason_and_one_reason_is_picked_at_a_time() {
        let mut block = Feedback::new(false);
        block.down();
        block.write("  Boots is how Namor survives a wipe \n");
        assert!(!block.can_send());
        assert_eq!(block.send(), None);
        block.pick(TuneRatingReason::WrongAboutCard);
        block.pick(TuneRatingReason::ReasonUnclear);
        assert_eq!(block.reason(), Some(TuneRatingReason::ReasonUnclear));
        assert!(block.can_send());
        assert_eq!(
            block.send(),
            Some(Sent {
                verdict: TuneVerdict::Down,
                reason: Some(TuneRatingReason::ReasonUnclear),
                note: Some("Boots is how Namor survives a wipe".to_owned()),
            })
        );
        assert_eq!(block.thanks(), Some(THANKS_IT_HELPS));
        assert!(!block.asking_why(), "the questions close as it is sent");
    }

    #[test]
    fn a_note_of_spaces_is_no_note_and_a_long_one_stops_at_the_limit() {
        let mut block = Feedback::new(false);
        block.down();
        block.pick(TuneRatingReason::GoodInDeck);
        block.write(&"\u{e9}".repeat(NOTE_MAX_CHARS + 20));
        assert_eq!(block.note().chars().count(), NOTE_MAX_CHARS);
        assert_eq!(block.note_count(), "280/280");
        block.write("   ");
        assert_eq!(block.note_count(), "3/280");
        assert_eq!(block.send().and_then(|sent| sent.note), None);
    }

    #[test]
    fn a_cut_rated_before_opens_on_thanks_beside_its_thumbs_and_can_be_rated_again() {
        let mut block = Feedback::new(true);
        assert_eq!(block.line(), THANKS);
        assert_eq!(block.thanks(), None, "the thumbs are there to press");
        block.down();
        block.pick(TuneRatingReason::WrongAboutCard);
        assert!(block.send().is_some());
    }

    #[test]
    fn every_label_is_sentence_case_with_no_trailing_period() {
        let reasons = TuneRatingReason::ALL.map(reason_label);
        let words = [QUESTION, THANKS, THANKS_IT_HELPS, GOOD, BAD, NOTE, SEND];
        for label in reasons.into_iter().chain(words) {
            assert!(!label.ends_with('.'), "{label}");
            for sentence in label.split(". ") {
                assert!(sentence.starts_with(char::is_uppercase), "{label}");
                let rest = sentence.split_once(' ').map_or("", |(_, rest)| rest);
                assert!(!rest.contains(char::is_uppercase), "{label}");
            }
        }
    }
}
