//! What a player thinks of one cut: the question under its reason in the modal, the thumbs, and
//! the reasons and note a thumbs down asks for.
//!
//! [`Feedback`] is the block for one cut while its modal is open. A thumbs up is sent at once. A
//! thumbs down opens the questions, and a second press closes them; Send needs a reason picked.
//! Either way the block ends on its thanks, and only once the server has the rating: a rating
//! on its way leaves the block as it stood, and one that failed can be sent again: the
//! questions say so under Send until the next press. A cut rated before opens on "Thanks" beside
//! the thumbs, and rating it again replaces the old rating.
//!
//! [`Drafts`] keeps each cut's block while the screen is open, so what was picked and written
//! is still there when the modal is closed and opened again, until it is sent.

use zwipe_core::http::contracts::tune::{NOTE_MAX_CHARS, TuneRatingReason, TuneVerdict};

use crate::screens::tune_run::List;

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

/// The line over the reasons a thumbs down asks for.
pub const WHAT_WAS_WRONG: &str = "What was wrong?";

/// The note field's label.
pub const NOTE: &str = "Note";

/// The button that sends the questions.
pub const SEND: &str = "Send";

/// What the questions say under Send when the server didn't take them.
pub const NOT_SENT: &str = "Couldn't send that";

/// The button a reason is picked with.
#[must_use]
pub fn reason_label(reason: TuneRatingReason) -> &'static str {
    match reason {
        TuneRatingReason::WrongAboutCard => "Wrong about the card",
        TuneRatingReason::GoodInDeck => "Good in this deck",
        TuneRatingReason::BadInDeck => "Bad in this deck",
        TuneRatingReason::ReasonUnclear => "Reason unclear",
    }
}

/// The reasons a thumbs down on a card of `list` offers, in the order they are shown. A cut
/// may be good in the deck and an add bad in it, and neither is offered the other's.
#[must_use]
pub fn reasons(list: List) -> [TuneRatingReason; 3] {
    let about_deck = match list {
        List::Cuts => TuneRatingReason::GoodInDeck,
        List::Adds => TuneRatingReason::BadInDeck,
    };
    [
        TuneRatingReason::WrongAboutCard,
        about_deck,
        TuneRatingReason::ReasonUnclear,
    ]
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

/// How a rating on its way to the server stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// The server hasn't answered yet.
    Sending,
    /// The server stored it.
    Accepted,
    /// It didn't reach the server, or the server refused it.
    Failed,
}

/// One try at sending a rating. A second try at the same cut has the next `number`, so a try
/// that failed twice running still reads as news.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    /// Which try this is on the visit, from one.
    pub number: u32,
    /// How it stands.
    pub delivery: Delivery,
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
    /// The rating on its way to the server, which [`Feedback::settle`] ends.
    waiting: Option<TuneVerdict>,
    /// Whether the questions were sent and not taken, with no press since.
    refused: bool,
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

    /// The thumbs up was pressed: the rating to send, with the block left as it stands until
    /// [`Feedback::settle`] hears how it went. Nothing wherever [`Feedback::up`] gives nothing,
    /// or while a rating is on its way.
    #[must_use = "the rating is sent by the caller"]
    pub fn offer_up(&mut self) -> Option<Sent> {
        if self.stage != Stage::Asking || self.waiting.is_some() {
            return None;
        }
        self.refused = false;
        self.waiting = Some(TuneVerdict::Up);
        Some(Sent {
            verdict: TuneVerdict::Up,
            reason: None,
            note: None,
        })
    }

    /// Send was pressed: the rating to send, with the questions left open as they stand until
    /// [`Feedback::settle`] hears how it went. Nothing while Send is off.
    #[must_use = "the rating is sent by the caller"]
    pub fn offer_send(&mut self) -> Option<Sent> {
        if !self.can_send() {
            return None;
        }
        self.refused = false;
        self.waiting = Some(TuneVerdict::Down);
        Some(self.answers())
    }

    /// The rating on its way came to `delivery`. Accepted, the block says its thanks, as
    /// [`Feedback::up`] or [`Feedback::send`] leaves it. Failed, the block is as it was before
    /// the press, so the same answers can be sent again, and questions that failed say so
    /// ([`Feedback::error`]). With no rating on its way, and while one is still sending, nothing
    /// changes.
    pub fn settle(&mut self, delivery: Delivery) {
        let landed = match delivery {
            Delivery::Sending => return,
            Delivery::Accepted => true,
            Delivery::Failed => false,
        };
        let Some(verdict) = self.waiting.take() else {
            return;
        };
        if landed {
            let _sent = match verdict {
                TuneVerdict::Up => self.up(),
                TuneVerdict::Down => self.send(),
            };
        } else {
            self.refused = verdict == TuneVerdict::Down;
        }
    }

    /// What the questions say under Send while they are open: that the server didn't take them,
    /// from the failure until a reason is picked, Send or a thumbs up is pressed,
    /// [`Feedback::down`] is, or [`Feedback::edit`] changes the note. [`Feedback::flip`] keeps it.
    #[must_use]
    pub fn error(&self) -> Option<&'static str> {
        (self.refused && self.stage == Stage::Questions).then_some(NOT_SENT)
    }

    /// Whether a rating is on its way: the thumbs and Send take no press until it settles.
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// The thumbs down was pressed: opens the questions, or closes them when they are open.
    /// What was picked and written stays for the next opening. Nothing while a rating is on
    /// its way.
    pub fn down(&mut self) {
        if self.waiting.is_some() {
            return;
        }
        self.refused = false;
        self.flip();
    }

    /// Opens the questions, or shuts them when they are open, with all they hold left as it
    /// stands: the reason, the note and a refusal, which [`Feedback::error`] says again each time
    /// they open. Nothing while a rating is on its way.
    pub fn flip(&mut self) {
        if self.waiting.is_some() {
            return;
        }
        self.stage = match self.stage {
            Stage::Asking => Stage::Questions,
            Stage::Questions => Stage::Asking,
            Stage::Thanked(verdict) => Stage::Thanked(verdict),
        };
    }

    /// Takes the note as typed, as [`Feedback::write`] does. A note that changed is a changed
    /// answer, so a refusal of the old one is no longer said.
    pub fn edit(&mut self, note: &str) {
        let before = self.note.clone();
        self.write(note);
        if self.note != before {
            self.refused = false;
        }
    }

    /// Picks `reason`, in place of any picked before.
    pub fn pick(&mut self, reason: TuneRatingReason) {
        self.refused = false;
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
        Some(self.answers())
    }

    /// The thumbs down as it stands: the reason picked and the note, trimmed.
    fn answers(&self) -> Sent {
        let note = self.note.trim();
        Sent {
            verdict: TuneVerdict::Down,
            reason: self.reason,
            note: (!note.is_empty()).then(|| note.to_owned()),
        }
    }

    /// The line beside the thumbs.
    #[must_use]
    pub fn line(&self) -> &'static str {
        if self.rated { THANKS } else { QUESTION }
    }

    /// Whether the cut had a rating when the block was made.
    #[must_use]
    pub fn is_rated(&self) -> bool {
        self.rated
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

    /// Whether Send is on: the questions are open, a reason is picked and no rating is on its
    /// way.
    #[must_use]
    pub fn can_send(&self) -> bool {
        self.stage == Stage::Questions && self.reason.is_some() && self.waiting.is_none()
    }
}

/// Each cut's block as the modal last left it, by the cut's card, for as long as the screen is
/// open.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Drafts {
    kept: Vec<(String, Feedback)>,
}

impl Drafts {
    /// Keeps `block` as the one for the cut of `card`, in place of any kept before.
    pub fn keep(&mut self, card: &str, block: &Feedback) {
        match self.kept.iter_mut().find(|(id, _)| id == card) {
            Some((_, kept)) => *kept = block.clone(),
            None => self.kept.push((card.to_owned(), block.clone())),
        }
    }

    /// The block the modal opens on for the cut of `card`. `rated` is whether the server has a
    /// rating for the cut, and `rating` how the newest rating sent for it on this visit stands.
    ///
    /// A cut with nothing kept, and one whose kept block ended on its thanks, starts a new
    /// block: the answers went with the rating. Any other opens as it was left, with the
    /// questions open if they were and the reason and the note as they stood. A rating that was
    /// on its way when the modal closed is settled by `rating`; one that `rating` no longer
    /// tells of counts as not sent, so the block can be pressed again.
    #[must_use]
    pub fn reopen(&self, card: &str, rated: bool, rating: Option<Delivery>) -> Feedback {
        let stored = rated && rating != Some(Delivery::Sending);
        let Some((_, kept)) = self.kept.iter().find(|(id, _)| id == card) else {
            return Feedback::new(stored);
        };
        let mut block = kept.clone();
        match rating {
            Some(delivery) => block.settle(delivery),
            None => block.waiting = None,
        }
        if block.thanks().is_some() {
            return Feedback::new(true);
        }
        block.rated = stored;
        block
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
    fn a_block_knows_whether_its_cut_was_rated_before() {
        assert!(!Feedback::new(false).is_rated());
        assert!(Feedback::new(true).is_rated());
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
    fn a_thumbs_up_on_its_way_says_no_thanks_until_the_server_has_it() {
        let mut block = Feedback::new(false);
        let sent = block.offer_up();
        assert_eq!(sent.map(|sent| sent.verdict), Some(TuneVerdict::Up));
        assert!(block.is_waiting());
        assert_eq!(block.thanks(), None, "nothing is stored yet");
        assert_eq!(block.line(), QUESTION);
        assert_eq!(block.offer_up(), None, "one rating at a time");
        block.down();
        assert!(!block.asking_why(), "the thumbs wait with it");

        block.settle(Delivery::Sending);
        assert_eq!(block.thanks(), None);
        block.settle(Delivery::Accepted);
        assert_eq!(block.thanks(), Some(THANKS));
        assert!(!block.is_waiting());
    }

    #[test]
    fn a_rating_that_failed_leaves_the_questions_as_they_were_to_send_again() {
        let mut block = Feedback::new(false);
        block.down();
        block.pick(TuneRatingReason::GoodInDeck);
        block.write("Boots is how Namor survives a wipe");
        let first = block.offer_send();
        assert!(first.is_some());
        assert!(block.asking_why(), "the questions stay open while it sends");
        assert!(!block.can_send(), "Send is off while it sends");
        assert_eq!(block.offer_send(), None);

        block.settle(Delivery::Failed);
        assert_eq!(
            block.thanks(),
            None,
            "a rating that isn't stored gets no thanks"
        );
        assert!(block.asking_why());
        assert_eq!(block.reason(), Some(TuneRatingReason::GoodInDeck));
        assert_eq!(block.note(), "Boots is how Namor survives a wipe");
        assert!(block.can_send(), "Send is on again");

        assert_eq!(block.error(), Some(NOT_SENT), "and the questions say so");

        assert_eq!(block.offer_send(), first, "the same answers go out again");
        assert_eq!(block.error(), None, "the press clears the line");
        block.settle(Delivery::Accepted);
        assert_eq!(block.thanks(), Some(THANKS_IT_HELPS));
        assert!(!block.asking_why());
    }

    #[test]
    fn a_thumbs_up_that_failed_can_be_pressed_again() {
        let mut block = Feedback::new(false);
        assert!(block.offer_up().is_some());
        block.settle(Delivery::Failed);
        assert_eq!(block.thanks(), None);
        assert_eq!(block.line(), QUESTION);
        assert!(block.offer_up().is_some());
    }

    #[test]
    fn news_of_an_older_rating_changes_nothing_in_a_new_block() {
        for delivery in [Delivery::Accepted, Delivery::Failed, Delivery::Sending] {
            let mut block = Feedback::new(true);
            block.settle(delivery);
            assert_eq!(block.thanks(), None, "{delivery:?}");
            assert_eq!(block.line(), THANKS, "{delivery:?}");
            assert!(
                block.offer_up().is_some(),
                "{delivery:?}: it can be rated again"
            );
        }
    }

    /// A block with the questions open, `reason` picked and a note written.
    fn answered(reason: TuneRatingReason) -> Feedback {
        let mut block = Feedback::new(false);
        block.down();
        block.pick(reason);
        block.write("Boots is how Namor survives a wipe");
        block
    }

    #[test]
    fn refused_questions_say_so_until_any_press() {
        type Press = fn(&mut Feedback);
        let presses: [(&str, Press); 3] = [
            ("a reason", |block| {
                block.pick(TuneRatingReason::ReasonUnclear);
            }),
            ("the thumbs down", Feedback::down),
            ("Send", |block| {
                let _sent = block.offer_send();
            }),
        ];
        for (name, press) in presses {
            let mut block = answered(TuneRatingReason::GoodInDeck);
            assert_eq!(block.error(), None, "{name}: nothing was refused yet");
            let _sent = block.offer_send();
            assert_eq!(block.error(), None, "{name}: nothing while it sends");
            block.settle(Delivery::Failed);
            assert_eq!(block.error(), Some(NOT_SENT), "{name}");
            block.write("Boots is how Namor survives a wipe, twice");
            assert_eq!(block.error(), Some(NOT_SENT), "{name}: typing is no press");
            press(&mut block);
            assert_eq!(block.error(), None, "{name} clears it");
        }
    }

    #[test]
    fn a_refused_thumbs_up_puts_no_line_under_send() {
        let mut block = Feedback::new(false);
        let _sent = block.offer_up();
        block.settle(Delivery::Failed);
        assert_eq!(block.error(), None);
        block.down();
        assert_eq!(block.error(), None, "nor once the questions open");
    }

    #[test]
    fn a_cut_with_nothing_kept_opens_on_a_new_block() {
        let drafts = Drafts::default();
        assert_eq!(drafts.reopen("a", false, None), Feedback::new(false));
        assert_eq!(drafts.reopen("a", true, None), Feedback::new(true));
        assert_eq!(
            drafts.reopen("a", true, Some(Delivery::Sending)),
            Feedback::new(false),
            "a rating on its way isn't stored yet"
        );
    }

    #[test]
    fn a_reason_and_a_note_are_still_there_when_the_modal_opens_again() {
        let mut drafts = Drafts::default();
        let block = answered(TuneRatingReason::GoodInDeck);
        drafts.keep("a", &block);
        drafts.keep("b", &answered(TuneRatingReason::ReasonUnclear));

        let again = drafts.reopen("a", false, None);
        assert_eq!(again, block);
        assert!(
            again.asking_why(),
            "the questions are open as they were left"
        );
        assert_eq!(again.reason(), Some(TuneRatingReason::GoodInDeck));
        assert_eq!(again.note(), "Boots is how Namor survives a wipe");
        assert!(again.can_send());
        assert_eq!(
            drafts.reopen("b", false, None).reason(),
            Some(TuneRatingReason::ReasonUnclear),
            "each cut keeps its own"
        );

        let mut shut = block.clone();
        shut.down();
        drafts.keep("a", &shut);
        let mut again = drafts.reopen("a", false, None);
        assert!(!again.asking_why(), "closed questions open closed");
        again.down();
        assert_eq!(again.reason(), Some(TuneRatingReason::GoodInDeck));
        assert_eq!(again.note(), "Boots is how Namor survives a wipe");
    }

    #[test]
    fn a_sent_rating_opens_as_rated_with_its_answers_gone() {
        let mut drafts = Drafts::default();
        let mut block = answered(TuneRatingReason::GoodInDeck);
        let _sent = block.offer_send();
        block.settle(Delivery::Accepted);
        drafts.keep("a", &block);
        let again = drafts.reopen("a", true, Some(Delivery::Accepted));
        assert_eq!(again, Feedback::new(true));
        assert_eq!(again.line(), THANKS);
        assert_eq!(again.note(), "");
    }

    #[test]
    fn a_rating_that_settled_while_the_modal_was_closed_is_read_as_it_opens() {
        let mut drafts = Drafts::default();
        let mut block = answered(TuneRatingReason::GoodInDeck);
        let _sent = block.offer_send();
        drafts.keep("a", &block);

        let sending = drafts.reopen("a", true, Some(Delivery::Sending));
        assert!(sending.is_waiting(), "still on its way");
        assert_eq!(sending.line(), QUESTION);

        let accepted = drafts.reopen("a", true, Some(Delivery::Accepted));
        assert_eq!(accepted, Feedback::new(true));

        let failed = drafts.reopen("a", false, Some(Delivery::Failed));
        assert!(!failed.is_waiting());
        assert_eq!(failed.error(), Some(NOT_SENT));
        assert_eq!(failed.note(), "Boots is how Namor survives a wipe");
        assert!(failed.can_send());

        let unknown = drafts.reopen("a", false, None);
        assert!(
            !unknown.is_waiting(),
            "nothing tells of it: it can go again"
        );
        assert_eq!(unknown.error(), None);
        assert!(unknown.can_send());
    }

    #[test]
    fn a_refusal_is_still_said_when_the_modal_opens_again() {
        let mut drafts = Drafts::default();
        let mut block = answered(TuneRatingReason::GoodInDeck);
        let _sent = block.offer_send();
        block.settle(Delivery::Failed);
        drafts.keep("a", &block);
        let again = drafts.reopen("a", false, Some(Delivery::Failed));
        assert_eq!(again.error(), Some(NOT_SENT));
        assert_eq!(again, block);
    }

    /// Answers the server refused, with the line saying so under Send.
    fn refused() -> Feedback {
        let mut block = answered(TuneRatingReason::GoodInDeck);
        let _sent = block.offer_send();
        block.settle(Delivery::Failed);
        assert_eq!(block.error(), Some(NOT_SENT));
        block
    }

    #[test]
    fn a_refusal_is_said_again_each_time_the_questions_are_flipped_open() {
        let mut block = refused();
        block.flip();
        assert!(!block.asking_why());
        assert_eq!(block.error(), None, "shut, the questions say nothing");
        block.flip();
        assert!(block.asking_why());
        assert_eq!(
            block.error(),
            Some(NOT_SENT),
            "open again, they say it again"
        );
        assert_eq!(block.reason(), Some(TuneRatingReason::GoodInDeck));
        assert_eq!(block.note(), "Boots is how Namor survives a wipe");
        assert!(block.can_send());
    }

    #[test]
    fn a_refusal_outlives_leaving_the_cut_with_its_questions_shut() {
        let mut block = refused();
        block.flip();
        let mut drafts = Drafts::default();
        drafts.keep("a", &block);
        for rating in [Some(Delivery::Failed), None] {
            let mut again = drafts.reopen("a", false, rating);
            assert!(!again.asking_why(), "{rating:?}");
            again.flip();
            assert_eq!(again.error(), Some(NOT_SENT), "{rating:?}");
            assert_eq!(again.note(), "Boots is how Namor survives a wipe");
        }
    }

    #[test]
    fn a_refusal_is_said_until_an_answer_changes_or_a_send_goes_out() {
        type Change = fn(&mut Feedback);
        let changes: [(&str, Change); 4] = [
            ("another reason", |block| {
                block.pick(TuneRatingReason::ReasonUnclear);
            }),
            ("an edited note", |block| {
                block.edit("Boots is how Namor survives a wipe, twice");
            }),
            ("Send", |block| {
                let _sent = block.offer_send();
            }),
            ("a thumbs up, with the questions shut", |block| {
                block.flip();
                let _sent = block.offer_up();
                block.settle(Delivery::Failed);
                block.flip();
            }),
        ];
        for (name, change) in changes {
            let mut block = refused();
            block.edit("Boots is how Namor survives a wipe");
            assert_eq!(
                block.error(),
                Some(NOT_SENT),
                "{name}: a note typed back as it was is no change"
            );
            change(&mut block);
            assert_eq!(block.error(), None, "{name}");
            block.flip();
            block.flip();
            assert_eq!(block.error(), None, "{name}: nor once they open again");
        }
    }

    #[test]
    fn a_flip_does_nothing_while_a_rating_is_on_its_way() {
        let mut block = answered(TuneRatingReason::GoodInDeck);
        let _sent = block.offer_send();
        block.flip();
        assert!(block.asking_why(), "the questions stay open while it sends");
    }

    #[test]
    fn every_label_is_sentence_case_with_no_trailing_period() {
        let reasons = TuneRatingReason::ALL.map(reason_label);
        let words = [
            QUESTION,
            THANKS,
            THANKS_IT_HELPS,
            GOOD,
            BAD,
            NOTE,
            SEND,
            NOT_SENT,
        ];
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
