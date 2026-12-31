//! Adds: swipe through the cards a Tune run suggests for the deck, each with its reason.
//!
//! Right adds the card, left passes it and down undoes, as on Add. The deck, the pile and every
//! write belong to an [`add_cards::State`] this model holds, dealt only the run's adds in the
//! order they arrived, so an add is Add's own add and its undo is Add's own undo. This model adds
//! the run: asking for it, reading its progress until it ends, fetching each suggested card, and
//! telling the server what the player did with each one. Nothing is asked of Tune until the deck
//! is in, so a deck that can't load uses no run.
//!
//! An add names a card the deck doesn't hold, so each is fetched before it is dealt. A card
//! still on its way holds back the ones after it, a card already dealt never moves, and one
//! whose fetch fails is left out.
//!
//! A visit left hands out its run with [`State::left`], and [`Action::Open`] with that run reads
//! it again in place of asking, since asking for a deck that changed starts a new run. The
//! cards the deck holds by then are left out, and the swipes made before the leave are not
//! offered for Undo.
//!
//! A visit that asks can be answered with a run it has seen before, so however the run was
//! reached, the end counts and lists the cards of it the deck held when their turn came ahead
//! of the visit's own adds. It tells of every card of the run the deck holds.

#[cfg(test)]
mod tests;

use std::mem;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::http::contracts::tune::{
    HttpTuneCut, HttpTuneCuts, HttpTuneRating, HttpTuneRun, TuneAction, TuneFailure,
};

use crate::deck::drawer::{DeckDrawer, Verb};
use crate::generation::Ticket;
use crate::hint::{Block, HintContent, Role, Span};
use crate::screens::add_cards;
use crate::screens::tune_cuts::CutRow;
use crate::screens::tune_cuts::feedback::{Attempt, Sent};
pub use crate::screens::tune_cuts::{BACK, DONE, RETRY, RUN_NOT_USED};
use crate::screens::tune_run::{self, List, Phase, Run};
pub use crate::screens::tune_run::{
    BACK_NEXT_MONTH, DOWN, NO_RUNS_LEFT, OFF, PAUSED, READING, RUNS_KEPT, Reset, Step, Stopped,
    checking, runs_left,
};
use crate::stack::Direction;

/// The screen's title.
pub const TITLE: &str = "Adds";

/// The status line while the first pass picks candidates.
pub const PICKING: &str = "Picking adds";

/// The heading when the run failed.
pub const DID_NOT_FINISH: &str = "Adds didn't finish";

/// The heading when the run found nothing to add.
pub const NO_ADDS: &str = "Nothing to add here";

/// The end screen's heading when no card was added.
pub const NOTHING_ADDED: &str = "Nothing added";

/// The right swipe's label.
pub const ADD: &str = "Add";

/// The left swipe's label.
pub const SKIP: &str = "Skip";

/// The `?` beside the Adds title: the swipes, and where the suggestions come from.
#[must_use]
pub fn adds_hint() -> HintContent {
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
                swipe("right", Role::Success),
                plain(" to add the card, "),
                swipe("left", Role::Plain),
                plain(" to skip it and "),
                swipe("down", Role::Plain),
                plain(" to undo."),
            ]),
            line("Press the reason to read all of it."),
            line(
                "The reasons are written by AI from the deck's cards, which are sent to an AI provider.",
            ),
        ],
    }
}

/// A line of plain text.
fn line(text: &str) -> Block {
    Block::Line(vec![Span::Text(text.to_owned())])
}

/// The end screen's heading: "1 card added", "3 cards added", or [`NOTHING_ADDED`].
#[must_use]
pub fn added_count(added: usize) -> String {
    match added {
        0 => NOTHING_ADDED.to_owned(),
        1 => "1 card added".to_owned(),
        _ => format!("{added} cards added"),
    }
}

/// The line for a deck at its format's size: "Your deck is at 100 of 100. Each card you add
/// needs a cut."
#[must_use]
pub fn full_deck(count: i64, limit: i64) -> String {
    format!("Your deck is at {count} of {limit}. Each card you add needs a cut.")
}

/// What the screen draws under its header.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    /// No card to show yet: the ghost bubble and ghost card, the swipe buttons off.
    Waiting,
    /// An add to decide: its card on top of [`State::window`] and its reason in the bubble.
    Card {
        /// The add, rated as the server and this visit have it.
        add: Box<HttpTuneCut>,
        /// [`full_deck`] when the deck is at its format's size.
        full: Option<String>,
    },
    /// The deck failed to load: [`crate::screens::deck_cards::LOAD_FAILED`] with a Retry that
    /// sends [`Action::Retry`].
    DeckFailed,
    /// The run failed, or asking for it did, with no add left to decide: [`DID_NOT_FINISH`] and
    /// a Retry that sends [`Action::Retry`].
    Failed,
    /// The AI provider turned the run away, with no add left to decide: [`DOWN`],
    /// [`RUN_NOT_USED`] and [`DONE`], which leaves the screen. Asking again would fail the same
    /// way, so there is no Retry.
    Down,
    /// No run was made: [`Stopped::line`], [`Stopped::note`] under it and [`BACK`].
    Stopped(Stopped),
    /// The run finished with no card to offer: [`NO_ADDS`] and [`DONE`], which leaves the
    /// screen. Asking again would be answered the same, so there is no Retry.
    NoAdds,
    /// Every add is decided: [`added_count`] of this many and [`DONE`]. Undo still works.
    End {
        /// How many of the run's cards the deck holds: the ones it held when their turn came,
        /// and the ones added on this visit.
        added: usize,
        /// [`full_deck`] when the deck is at its format's size, which is when the screen
        /// offers Cuts.
        full: Option<String>,
    },
}

impl View {
    /// Whether the end screen offers Cuts: the deck is at its format's size.
    #[must_use]
    pub fn offers_cuts(&self) -> bool {
        matches!(self, Self::End { full: Some(_), .. })
    }
}

/// What a user does on Adds, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens the screen for `deck_id`. With `run_id`, the run this deck's Adds was left with
    /// ([`State::left`]), that run is read again and no new one is asked for.
    Open {
        /// The deck.
        deck_id: Uuid,
        /// The run this deck's Adds was left with.
        run_id: Option<Uuid>,
    },
    /// The server answered the [`Effect::AskAdds`] holding `ticket`.
    Asked {
        /// The ticket from the request this answers.
        ticket: Ticket,
        /// The answer.
        reply: Box<HttpTuneCuts>,
    },
    /// The [`Effect::AskAdds`] holding `ticket` failed.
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
    /// Adds the card on top to the deck, as its right exit commits.
    Add,
    /// Passes the card on top, as its left exit commits. Nothing is written to the deck.
    Skip,
    /// Undoes the newest decision of this visit.
    Undo,
    /// The full reason was opened for the card on top.
    More,
    /// The player rated the add of the card on top.
    Rate(Sent),
    /// The [`Effect::Rate`] for the add of `card_id` was answered.
    Rated {
        /// The add's card.
        card_id: Uuid,
        /// Whether the server stored the rating.
        accepted: bool,
    },
    /// Asks for a run again after one failed, or fetches the deck again after its load failed.
    Retry,
    /// A card asked for by [`Effect::FetchCard`] arrived.
    Fetched(Box<Card>),
    /// The [`Effect::FetchCard`] for `card_id` failed. The add is left out.
    FetchFailed {
        /// The printing.
        card_id: Uuid,
    },
    /// A reply or event for the pile, answering an [`Effect::Pile`]: a deck that loaded, a write
    /// that landed or failed, an undo log entry taken, the connection coming back, Back. Swipes
    /// and Undo go through [`Action::Add`], [`Action::Skip`] and [`Action::Undo`], never here.
    Pile(Box<add_cards::Action>),
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Asks the server for the deck's adds and answers with [`Action::Asked`] or
    /// [`Action::AskFailed`].
    AskAdds {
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
    /// Tells the server what the player did with an add. A failure is ignored.
    Record {
        /// The run the add belongs to.
        run_id: Uuid,
        /// The add's card.
        card_id: Uuid,
        /// What the player did.
        action: TuneAction,
    },
    /// Tells the server what the player thought of an add and answers with [`Action::Rated`],
    /// also once the screen has gone.
    Rate {
        /// The run the add belongs to.
        run_id: Uuid,
        /// The rating, which names the add's card.
        rating: HttpTuneRating,
    },
    /// Fetches the card `card_id` and answers with [`Action::Fetched`] or
    /// [`Action::FetchFailed`].
    FetchCard {
        /// The printing.
        card_id: Uuid,
    },
    /// One of the pile's own effects, performed as Add performs it and answered with
    /// [`Action::Pile`].
    Pile(Box<add_cards::Effect>),
}

impl Effect {
    /// Whether the client must still perform this once the screen has gone: a landed write's
    /// bookkeeping, as [`add_cards::Effect::outlives_screen`] has it, and what the server is
    /// told of the run.
    #[must_use]
    pub fn outlives_screen(&self) -> bool {
        match self {
            Self::Pile(effect) => effect.outlives_screen(),
            Self::Record { .. } | Self::Rate { .. } => true,
            Self::AskAdds { .. } | Self::ReadRun { .. } | Self::FetchCard { .. } => false,
        }
    }
}

impl From<tune_run::Effect> for Effect {
    fn from(effect: tune_run::Effect) -> Self {
        match effect {
            tune_run::Effect::Ask { ticket, deck_id } => Self::AskAdds { ticket, deck_id },
            tune_run::Effect::Read {
                ticket,
                run_id,
                wait,
            } => Self::ReadRun {
                ticket,
                run_id,
                wait,
            },
            tune_run::Effect::Record {
                run_id,
                card_id,
                action,
            } => Self::Record {
                run_id,
                card_id,
                action,
            },
            tune_run::Effect::Rate { run_id, rating } => Self::Rate { run_id, rating },
        }
    }
}

/// What the visit still has to ask of Tune once the deck is in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// Nothing.
    #[default]
    Nothing,
    /// The deck's adds.
    Adds,
    /// The run the visit opened with.
    Reading,
}

/// Adds for one visit. Starts waiting with no card; send [`Action::Open`] with the deck.
///
/// A reply whose ticket is older than the newest request changes nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    deck_id: Option<Uuid>,
    pile: add_cards::State,
    run: Run,
    /// The request held back until the deck is in.
    pending: Pending,
    /// The adds dealt to the pile, in the order they were dealt.
    dealt: Vec<Uuid>,
    /// The adds that are never dealt: the fetch failed, the deck held the card when its turn
    /// came, or the server refused the add because the deck holds it.
    left_out: Vec<Uuid>,
    /// The run's cards the deck held when their turn to be dealt came, in the run's order. A
    /// card this visit dealt is never one of them, so an add the server refused is not here.
    held: Vec<Uuid>,
    /// The fetched cards.
    cards: Vec<Card>,
    /// The cards asked for by [`Effect::FetchCard`].
    fetching: Vec<Uuid>,
    /// The visit's standing swipes, oldest first, as the pile holds them.
    decisions: Vec<(Uuid, TuneAction)>,
    /// How many of the pile's swipes were made on a run since retried, which Undo leaves alone.
    base: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            deck_id: None,
            pile: add_cards::State::default(),
            run: Run::of(List::Adds),
            pending: Pending::default(),
            dealt: Vec::new(),
            left_out: Vec::new(),
            held: Vec::new(),
            cards: Vec::new(),
            fetching: Vec::new(),
            decisions: Vec::new(),
            base: 0,
        }
    }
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
        effects.extend(self.start());
        self.settle();
        effects.extend(self.fetch_cards());
        effects.extend(self.deal());
        effects.retain(|effect| !is_add_chrome(effect));
        effects
    }

    fn apply(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Open { deck_id, run_id } => self.open(deck_id, run_id),
            Action::Asked { ticket, reply } if self.run.take(ticket) => self.asked(&reply),
            Action::AskFailed { ticket } if self.run.take(ticket) => {
                self.run.ask_failed();
                Vec::new()
            }
            Action::Read { ticket, run } if self.run.take(ticket) => from_run(self.run.read(*run)),
            Action::ReadFailed {
                ticket,
                gone,
                answered,
            } if self.run.take(ticket) => from_run(self.run.read_failed(gone, answered)),
            Action::Asked { .. }
            | Action::AskFailed { .. }
            | Action::Read { .. }
            | Action::ReadFailed { .. } => Vec::new(),
            Action::Add => self.decide(Direction::Right, TuneAction::Add),
            Action::Skip => self.decide(Direction::Left, TuneAction::Skip),
            Action::Undo => self.undo(),
            Action::More => {
                let card = self.current_add().map(|add| add.scryfall_data_id);
                self.record(card, TuneAction::More).into_iter().collect()
            }
            Action::Rate(sent) => self.rate(sent).into_iter().collect(),
            Action::Rated { card_id, accepted } => {
                self.run.rated(card_id, accepted);
                Vec::new()
            }
            Action::Retry => self.retry(),
            Action::Fetched(card) => {
                let id = card.scryfall_data.id;
                if !self.cards.iter().any(|held| held.scryfall_data.id == id) {
                    self.cards.push(*card);
                }
                Vec::new()
            }
            Action::FetchFailed { card_id } => {
                if !self.left_out.contains(&card_id) && !self.dealt.contains(&card_id) {
                    self.left_out.push(card_id);
                }
                Vec::new()
            }
            Action::Pile(action) => self.pile(*action),
        }
    }

    /// Starts the visit: the deck is fetched, and once it is in the adds are asked for, or the
    /// run the visit opened with is read.
    fn open(&mut self, deck_id: Uuid, run_id: Option<Uuid>) -> Vec<Effect> {
        *self = Self {
            deck_id: Some(deck_id),
            run: self.run.reopened(),
            ..Self::default()
        };
        if let Some(run_id) = run_id {
            self.run.resume(run_id);
            self.pending = Pending::Reading;
        } else {
            self.pending = Pending::Adds;
        }
        self.pile(add_cards::Action::Deal {
            deck_id,
            cards: Vec::new(),
        })
    }

    /// Asks Tune for what the visit is waiting on, once the deck is in.
    fn start(&mut self) -> Vec<Effect> {
        if !self.pile.is_deck_loaded() {
            return Vec::new();
        }
        match mem::take(&mut self.pending) {
            Pending::Nothing => Vec::new(),
            Pending::Adds => (self.deck_id.map(|deck_id| self.run.ask(deck_id).into()))
                .into_iter()
                .collect(),
            Pending::Reading => from_run(self.run.read_run(/* wait */ false)),
        }
    }

    fn asked(&mut self, reply: &HttpTuneCuts) -> Vec<Effect> {
        match reply {
            // The adds are only ever read from the run, so an answer that names a finished
            // one is read like one at work.
            HttpTuneCuts::Cuts { run_id, .. } | HttpTuneCuts::Running { run_id, .. } => {
                from_run(self.run.began(*run_id))
            }
            HttpTuneCuts::NoRunsLeft => self.stop(Stopped::NoRunsLeft),
            HttpTuneCuts::Paused => self.stop(Stopped::Paused),
            HttpTuneCuts::Down => self.stop(Stopped::Down),
            HttpTuneCuts::Off => self.stop(Stopped::Off),
        }
    }

    fn stop(&mut self, why: Stopped) -> Vec<Effect> {
        self.run.stop(why);
        Vec::new()
    }

    /// Brings the lists in line with the pile: a dealt card the pile no longer holds, as after
    /// an add the server refused because the deck holds the card, is left out, and only the
    /// swipes the pile still holds stand.
    fn settle(&mut self) {
        let pile = &self.pile;
        let left_out = &mut self.left_out;
        self.dealt.retain(|id| {
            let held = pile.card_dealt(*id).is_some();
            if !held {
                left_out.push(*id);
            }
            held
        });
        self.decisions
            .retain(|(id, _)| pile.card_dealt(*id).is_some());
        self.decisions.truncate(pile.swipes());
    }

    /// Asks for each of the run's cards not asked for yet.
    fn fetch_cards(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        for add in self.run.cuts() {
            let card_id = add.scryfall_data_id;
            if !self.fetching.contains(&card_id) && !self.left_out.contains(&card_id) {
                self.fetching.push(card_id);
                effects.push(Effect::FetchCard { card_id });
            }
        }
        effects
    }

    /// Deals the adds whose cards are in, in the run's order, after the ones already dealt. A
    /// card still on its way holds back the ones after it. One the deck holds, or one swiped on
    /// a run since retried, is left out, and the one the deck holds is kept for the end.
    fn deal(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        if !self.pile.is_deck_loaded() {
            return Vec::new();
        }
        let before = self.dealt.len();
        let ids: Vec<Uuid> = (self.run.cuts().iter())
            .map(|add| add.scryfall_data_id)
            .collect();
        for id in ids {
            if self.dealt.contains(&id) || self.left_out.contains(&id) {
                continue;
            }
            let Some(card) = self.card(id) else {
                break;
            };
            let swiped = self.decisions.iter().any(|(decided, _)| *decided == id);
            if swiped {
                self.left_out.push(id);
            } else if self.holds(card) {
                self.left_out.push(id);
                if !self.held.contains(&id) {
                    self.held.push(id);
                }
            } else {
                self.dealt.push(id);
            }
        }
        if self.dealt.len() == before {
            return Vec::new();
        }
        let dealt = self.dealt.iter();
        let cards: Vec<Card> = dealt.filter_map(|id| self.card(*id)).cloned().collect();
        self.pile(add_cards::Action::Deal { deck_id, cards })
    }

    /// The fetched card of printing `id`.
    fn card(&self, id: Uuid) -> Option<&Card> {
        self.cards.iter().find(|card| card.scryfall_data.id == id)
    }

    /// Whether the deck holds `card` on any board, in this printing or another.
    fn holds(&self, card: &Card) -> bool {
        let oracle_id = card.scryfall_data.oracle_id;
        self.pile.entries().any(|entry| {
            let held = &entry.card.scryfall_data;
            held.id == card.scryfall_data.id || (oracle_id.is_some() && held.oracle_id == oracle_id)
        })
    }

    /// Whether every add the run has named is dealt or left out.
    fn settled(&self) -> bool {
        let mut adds = self.run.cuts().iter().map(|add| add.scryfall_data_id);
        adds.all(|id| self.dealt.contains(&id) || self.left_out.contains(&id))
    }

    fn decide(&mut self, side: Direction, said: TuneAction) -> Vec<Effect> {
        let Some(card_id) = self.current_add().map(|add| add.scryfall_data_id) else {
            return Vec::new();
        };
        let before = self.pile.swipes();
        let mut effects = self.pile(add_cards::Action::Swipe(side));
        if self.pile.swipes() > before {
            self.decisions.push((card_id, said));
            effects.extend(self.record(Some(card_id), said));
        }
        effects
    }

    fn undo(&mut self) -> Vec<Effect> {
        if !self.can_undo() {
            return Vec::new();
        }
        let undone = (self.pile.last_swipe()).map(|(card, _)| card.scryfall_data.id);
        let mut effects = self.pile(add_cards::Action::Undo);
        effects.extend(self.record(undone, TuneAction::Undo));
        effects
    }

    fn retry(&mut self) -> Vec<Effect> {
        if self.pile.deck_failed() {
            return self.pile(add_cards::Action::Retry);
        }
        let (Phase::Failed, Some(deck_id)) = (self.run.phase(), self.deck_id) else {
            return Vec::new();
        };
        // A new run is a new list: the cards added so far stay added and counted, and the
        // swipes made on the failed run are no longer offered for Undo.
        self.run.start_over();
        self.dealt.clear();
        self.left_out.clear();
        self.fetching.clear();
        self.base = self.pile.swipes();
        self.pending = Pending::Adds;
        self.pile(add_cards::Action::Deal {
            deck_id,
            cards: Vec::new(),
        })
    }

    fn pile(&mut self, action: add_cards::Action) -> Vec<Effect> {
        let effects = self.pile.update(action);
        (effects.into_iter().map(Box::new).map(Effect::Pile)).collect()
    }

    fn record(&self, card_id: Option<Uuid>, action: TuneAction) -> Option<Effect> {
        self.run.record(card_id, action).map(Effect::from)
    }

    /// Marks the add on top rated and asks for the rating to be sent.
    fn rate(&mut self, sent: Sent) -> Option<Effect> {
        let card_id = self.current_add()?.scryfall_data_id;
        self.run.rate(card_id, sent).map(Effect::from)
    }

    /// How the newest rating of the add on top stands, when one was sent on this visit.
    #[must_use]
    pub fn rating(&self) -> Option<Attempt> {
        let on_top = self.current_add()?.scryfall_data_id;
        self.run.rating(on_top)
    }

    /// The add waiting to be decided: the one whose card is on top of the pile.
    fn current_add(&self) -> Option<&HttpTuneCut> {
        let on_top = self.pile.current()?.scryfall_data.id;
        if !self.dealt.contains(&on_top) {
            return None;
        }
        let mut adds = self.run.cuts().iter();
        adds.find(|add| add.scryfall_data_id == on_top)
    }

    /// What the screen draws under its header.
    #[must_use]
    pub fn view(&self) -> View {
        if self.pile.deck_failed() {
            return View::DeckFailed;
        }
        if let Phase::Stopped(why) = self.run.phase() {
            return View::Stopped(why);
        }
        if let Some(add) = self.current_add() {
            let rated = add.rated || self.run.rated_here(add.scryfall_data_id);
            // A rating taken on this visit is newer than any the run was read with.
            let here = self.run.given(add.scryfall_data_id);
            let verdict = here.or(add.verdict);
            return View::Card {
                add: Box::new(HttpTuneCut {
                    rated,
                    verdict,
                    ..add.clone()
                }),
                full: self.full(),
            };
        }
        let ready = self.pile.is_deck_loaded() && self.settled();
        match self.run.phase() {
            Phase::Failed => match self.run.failure() {
                Some(TuneFailure::ProviderDown) => View::Down,
                None => View::Failed,
            },
            Phase::Done if ready && self.dealt.is_empty() => View::NoAdds,
            Phase::Done if ready => View::End {
                added: self.added(),
                full: self.full(),
            },
            Phase::Asking | Phase::Running | Phase::Done | Phase::Stopped(_) => View::Waiting,
        }
    }

    /// The run's cards the deck holds, as the end tells of them: the ones the deck held when
    /// their turn came, in the run's order, then the visit's standing adds, oldest first.
    fn added_ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        let decisions = self.decisions.iter();
        let added = decisions.filter(|(_, said)| *said == TuneAction::Add);
        let held = self.held.iter().copied();
        held.chain(added.map(|(id, _)| *id))
    }

    /// How many of the run's cards the deck holds: the ones it held when their turn came, and
    /// the ones the visit's standing swipes added.
    fn added(&self) -> usize {
        self.added_ids().count()
    }

    /// The end screen's list, as many rows as [`View::End`] counts: the cards the deck held
    /// when their turn came, in the run's order, then the cards added on this visit, in the
    /// order they were added. An add undone is not in it, and neither is one the server
    /// refused. Each row is one copy.
    #[must_use]
    pub fn added_rows(&self) -> Vec<CutRow> {
        let cards = self.added_ids().filter_map(|id| self.card(id));
        cards
            .map(|card| CutRow::Card {
                card: Box::new(card.clone()),
                copies: 1,
            })
            .collect()
    }

    /// [`full_deck`] with the deck's own count and size, when the deck is at its format's size.
    /// `None` before the deck is in and for a format with no fixed size.
    #[must_use]
    pub fn full(&self) -> Option<String> {
        let fill = self.pile.fill()?;
        (fill.count >= fill.limit).then(|| full_deck(fill.count, fill.limit))
    }

    /// The count beside the title, the card on top's place and how many adds there are: `None`
    /// until the run is done and every card is in, since more may come.
    #[must_use]
    pub fn count(&self) -> Option<(usize, usize)> {
        if self.run.phase() != Phase::Done || self.dealt.is_empty() || !self.settled() {
            return None;
        }
        let decided = self.pile.swipes().saturating_sub(self.base);
        let at = decided.saturating_add(1).min(self.dealt.len());
        Some((at, self.dealt.len()))
    }

    /// What the run is doing, in words, until its first add lands.
    #[must_use]
    pub fn status_line(&self) -> Option<String> {
        self.run.status_line(PICKING)
    }

    /// Whether a run is being waited on, which shows the bar.
    #[must_use]
    pub fn running(&self) -> bool {
        self.run.running()
    }

    /// The progress bar's three steps (read, pick, check): `None` when no run was read while it
    /// worked, as with a run picked up by its ID. Once every step is done the bar fades.
    #[must_use]
    pub fn steps(&self) -> Option<[Step; 3]> {
        self.run.steps()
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
        self.current_add().and_then(|_| self.pile.current())
    }

    /// Whether a decision this visit can still be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.pile.can_undo() && self.pile.swipes() > self.base
    }

    /// The pile: the deck, its drawer and its entries, as Add reads them.
    #[must_use]
    pub fn pile_state(&self) -> &add_cards::State {
        &self.pile
    }

    /// What the Deck drawer shows: the pile's deck under Adds' own verb. `None` before the deck
    /// is in.
    #[must_use]
    pub fn drawer(&self) -> Option<DeckDrawer> {
        let drawer = self.pile.drawer()?;
        Some(DeckDrawer {
            verb: Verb::AddsTo,
            ..drawer
        })
    }

    /// The run being shown.
    #[must_use]
    pub fn run_id(&self) -> Option<Uuid> {
        self.run.run_id()
    }

    /// The run to open this deck's Adds with again once the screen is left: `None` when no run
    /// was made or the one made failed, so the next visit asks.
    #[must_use]
    pub fn left(&self) -> Option<Uuid> {
        match self.run.phase() {
            Phase::Running | Phase::Done => self.run.run_id(),
            Phase::Asking | Phase::Failed | Phase::Stopped(_) => None,
        }
    }
}

/// The run's effects as the screen's own.
fn from_run(effects: Vec<tune_run::Effect>) -> Vec<Effect> {
    effects.into_iter().map(Effect::from).collect()
}

/// Whether `effect` is something Add's own screen acts on and Adds doesn't: its one-time hint,
/// the word its Boards row says after a swipe, and the filter and search a dealt pile has none
/// of.
fn is_add_chrome(effect: &Effect) -> bool {
    let Effect::Pile(effect) = effect else {
        return false;
    };
    matches!(
        **effect,
        add_cards::Effect::OfferHint(_)
            | add_cards::Effect::Confirm(_)
            | add_cards::Effect::SetFilter(_)
            | add_cards::Effect::Rerun
    )
}
