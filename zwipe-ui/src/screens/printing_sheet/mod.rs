//! The printing sheet: every printing of a card, one shown at a time, to pick one for the host or only to look. Add cards, the deck cards view, Remove cards and the screens with card rows open it over themselves.
//!
//! The client keeps a [`State`] for as long as the sheet is mounted, so the printings fetched for one card come back without a refetch the next time it opens on that card. Which printing shows is the client's: the app's carousel and the web's arrows each keep their own index and hand it in (`at`) on the actions and views that need it. The model decides what loads, which printing the sheet opens on, whether Save may fire, and what each way out toasts.

#[cfg(test)]
mod tests;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};

use crate::card::finish::Finish;
use crate::generation::{Generation, Ticket};
use crate::toast::{Toast, ToastKind};

/// The sheet's name and its title bar's text. Where the sheet names itself to a screen reader, it says [`label`], which adds the card.
pub const TITLE: &str = "Printings";

/// What a screen reader calls the sheet open on the card named `card_name`.
#[must_use]
pub fn label(card_name: &str) -> String {
    format!("{TITLE} of {card_name}")
}

/// The toast after Save when the host names none of its own.
pub const SAVED: &str = "Printing saved";

/// The toast after Save where the pick only carries into a later save ([`PrintingsMode::Pick`]).
pub const PICKED: &str = "Printing picked";

/// The toast on leaving with another printing showing but not saved.
pub const UNCHANGED: &str = "Printing unchanged";

/// What confirming a printing does where a host opens the sheet, so the sheet never claims a save
/// that doesn't happen. Every host names one; the sheet's confirm, Enter and toasts follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrintingsMode {
    /// Nothing keeps a pick: no Save, Enter does nothing, and nothing toasts.
    View,
    /// The pick carries into a later save (a swipe pile, a commander pick, a card page's link):
    /// Save toasts [`PICKED`].
    Pick,
    /// The pick is written at once (a deck's own card): Save toasts [`SAVED`].
    Save,
}

impl PrintingsMode {
    /// Whether the sheet offers Save at all.
    #[must_use]
    pub const fn confirms(self) -> bool {
        match self {
            Self::View => false,
            Self::Pick | Self::Save => true,
        }
    }

    /// The toast after Save: `None` in [`PrintingsMode::View`], which has no Save.
    #[must_use]
    pub const fn confirmed(self) -> Option<&'static str> {
        match self {
            Self::View => None,
            Self::Pick => Some(PICKED),
            Self::Save => Some(SAVED),
        }
    }

    /// The toast the sheet itself raises the moment Save is pressed: only [`PrintingsMode::Pick`]'s,
    /// as nothing is written then. A [`PrintingsMode::Save`] host raises [`SAVED`] once its write
    /// lands, and only the error when it fails, so the sheet never claims a save that didn't stick.
    #[must_use]
    pub const fn toasts_on_press(self) -> Option<&'static str> {
        match self {
            Self::Pick => Some(PICKED),
            Self::View | Self::Save => None,
        }
    }
}

/// The button that closes the sheet.
pub const BACK: &str = "Back";

/// The button that hands the showing printing to the host.
pub const SAVE: &str = "Save";

/// The body when the fetch failed, beside its Retry.
pub const LOAD_FAILED: &str = "Couldn't load printings";

/// Whether the sheet can hand a printing back.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Save picks the showing printing for the host.
    #[default]
    Pick,
    /// Save picks a deck entry's copy: the showing printing in the finish shown. The entry's
    /// finish is the one given; [`Action::ChooseFinish`] changes it.
    PickCopy(CardFinish),
    /// Browse only: no Save, and leaving never toasts. Every host with nothing to keep a pick opens it this way: Remove cards, whose delete is keyed on the printing already on the deck, a staple, Activity and Examples.
    ReadOnly,
}

impl Mode {
    /// The entry's finish in [`Mode::PickCopy`], which the sheet shows until a chip changes it.
    const fn finish(self) -> Option<CardFinish> {
        match self {
            Self::PickCopy(finish) => Some(finish),
            Self::Pick | Self::ReadOnly => None,
        }
    }
}

/// What the sheet draws in its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// The fetch is out: the skeleton.
    Loading,
    /// Nothing to show: not opened yet, or the card has no oracle id.
    Empty,
    /// The fetch failed or timed out: [`LOAD_FAILED`] with a Retry, which
    /// sends [`Action::Retry`].
    Failed,
    /// One printing: its image and info, no carousel.
    Single,
    /// Several printings: the carousel, its dots and the showing printing's info.
    Several,
}

/// What a user does on the sheet, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The sheet opens over a card. Reuses the printings already fetched for its oracle id, else fetches them; a card with no oracle id changes nothing.
    Open {
        /// The printing the card is in now, which the sheet opens on.
        printing_id: Uuid,
        /// The card's oracle id, whose printings the sheet lists.
        oracle_id: Option<Uuid>,
        /// How the sheet picks this time; in [`Mode::PickCopy`], the copy's finish now, which a
        /// save made since the sheet last opened may have changed.
        mode: Mode,
    },
    /// The printings arrived for the fetch holding `ticket`.
    Loaded {
        /// The ticket from the [`Effect::FetchPrintings`] this answers.
        ticket: Ticket,
        /// Every printing of the card.
        printings: Vec<Card>,
    },
    /// The fetch holding `ticket` failed. The client has already reported it and raised its error toast.
    Failed {
        /// The ticket from the [`Effect::FetchPrintings`] this answers.
        ticket: Ticket,
    },
    /// Retry, under a failed fetch: sends it again.
    Retry,
    /// The Back button, with printing `at` showing.
    Back {
        /// The index of the showing printing.
        at: usize,
    },
    /// The backdrop or the system back gesture, with printing `at` showing.
    Dismiss {
        /// The index of the showing printing.
        at: usize,
    },
    /// Save, with printing `at` showing. Does nothing unless [`State::can_save`] holds.
    Save {
        /// The index of the showing printing.
        at: usize,
    },
    /// A finish chip, in [`Mode::PickCopy`]: each printing shows this finish where it is sold in
    /// it.
    ChooseFinish(CardFinish),
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Fetches every printing of `oracle_id` and answers with [`Action::Loaded`] or [`Action::Failed`] carrying `ticket`.
    FetchPrintings {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The card whose printings to fetch.
        oracle_id: Uuid,
    },
    /// A new list arrived: lay it out showing the printing at this index.
    Show(usize),
    /// The list is the one already laid out: go back to the printing at this index without animating.
    Rewind(usize),
    /// Hands this printing to the host, which saves or swaps it.
    Pick(Box<Card>),
    /// Hands this copy, a printing in a finish it is sold in, to the host, in [`Mode::PickCopy`].
    PickCopy(Box<Card>, CardFinish),
    /// Raises this toast.
    Toast(Toast),
    /// Closes the sheet.
    Close,
}

/// The printings and where the sheet opened, for as long as the sheet is mounted.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    mode: Mode,
    saved_message: &'static str,
    /// Every printing the fetch returned, in the server's order.
    fetched: Vec<Card>,
    /// The printings listed: [`shown_printings`] of `fetched` for the printing the sheet opened on,
    /// or none while a fetch is out or after it failed.
    printings: Vec<Card>,
    /// The oracle id `fetched` belongs to, once a fetch for it landed.
    cached_for: Option<Uuid>,
    /// The oracle id and printing the newest fetch went out for.
    pending: Option<(Uuid, Uuid)>,
    /// The oracle id and printing of a fetch that failed, which Retry sends
    /// again.
    failed: Option<(Uuid, Uuid)>,
    loading: bool,
    initial: usize,
    /// The finish a chip chose since the sheet opened, in [`Mode::PickCopy`]; until one does, the
    /// entry's carries ([`carried_finish`]).
    chosen: Option<CardFinish>,
    generation: Generation,
}

impl Default for State {
    fn default() -> Self {
        Self::new(Mode::Pick, SAVED)
    }
}

impl State {
    /// A sheet that has not opened yet: nothing loading, nothing listed. `saved_message` is the toast after Save; Add cards says "Printing swapped" because it only reskins the card in its stack.
    #[must_use]
    pub fn new(mode: Mode, saved_message: &'static str) -> Self {
        Self {
            mode,
            saved_message,
            fetched: Vec::new(),
            printings: Vec::new(),
            cached_for: None,
            pending: None,
            failed: None,
            loading: false,
            initial: 0,
            chosen: None,
            generation: Generation::default(),
        }
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// A reply whose ticket a newer fetch has replaced changes nothing.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Open {
                printing_id,
                oracle_id,
                mode,
            } => {
                self.mode = mode;
                self.chosen = None;
                self.open(printing_id, oracle_id)
            }
            Action::Loaded { ticket, printings } => self.loaded(ticket, printings),
            Action::Failed { ticket } => {
                if self.generation.is_current(ticket) {
                    self.loading = false;
                    self.failed = self.pending.take();
                }
                Vec::new()
            }
            Action::Retry => match self.failed.take() {
                Some((oracle_id, printing_id)) => self.fetch(oracle_id, printing_id),
                None => Vec::new(),
            },
            Action::Back { at } => self.leave(at, ToastKind::Info),
            Action::Dismiss { at } => self.leave(at, ToastKind::Warning),
            Action::Save { at } => {
                if !self.can_save(at) {
                    return Vec::new();
                }
                let Some(card) = self.printings.get(at) else {
                    return Vec::new();
                };
                let pick = match (self.mode, self.shown_finish(at)) {
                    (Mode::PickCopy(_), Some(finish)) => {
                        Effect::PickCopy(Box::new(card.clone()), finish)
                    }
                    (Mode::Pick | Mode::PickCopy(_) | Mode::ReadOnly, _) => {
                        Effect::Pick(Box::new(card.clone()))
                    }
                };
                vec![
                    pick,
                    Effect::Toast(Toast::quick(ToastKind::Info, self.saved_message)),
                    Effect::Close,
                ]
            }
            Action::ChooseFinish(finish) => {
                if self.picks_copy() {
                    self.chosen = Some(finish);
                }
                Vec::new()
            }
        }
    }

    fn open(&mut self, printing_id: Uuid, oracle_id: Option<Uuid>) -> Vec<Effect> {
        let Some(oracle_id) = oracle_id else {
            return Vec::new();
        };
        if self.cached_for == Some(oracle_id) {
            // Ends a fetch still out for another card, whose reply would replace these.
            self.generation.next_ticket();
            self.loading = false;
            self.pending = None;
            self.failed = None;
            self.printings = shown_printings(&self.fetched, printing_id);
            self.initial = position(&self.printings, printing_id);
            return vec![Effect::Rewind(self.initial)];
        }
        self.fetch(oracle_id, printing_id)
    }

    /// Sends the fetch for `oracle_id`, to open on `printing_id`. Lists nothing until it lands, so
    /// Save can't pick another card's printing; `fetched` stays for the card it belongs to.
    fn fetch(&mut self, oracle_id: Uuid, printing_id: Uuid) -> Vec<Effect> {
        self.loading = true;
        self.failed = None;
        self.pending = Some((oracle_id, printing_id));
        self.printings.clear();
        self.initial = 0;
        vec![Effect::FetchPrintings {
            ticket: self.generation.next_ticket(),
            oracle_id,
        }]
    }

    fn loaded(&mut self, ticket: Ticket, printings: Vec<Card>) -> Vec<Effect> {
        if !self.generation.is_current(ticket) {
            return Vec::new();
        }
        let Some((oracle_id, printing_id)) = self.pending.take() else {
            return Vec::new();
        };
        self.printings = shown_printings(&printings, printing_id);
        self.initial = position(&self.printings, printing_id);
        self.fetched = printings;
        self.cached_for = Some(oracle_id);
        self.loading = false;
        vec![Effect::Show(self.initial)]
    }

    /// Closes the sheet, toasting [`UNCHANGED`] as `kind` when a different printing shows and Save could have kept it.
    fn leave(&self, at: usize, kind: ToastKind) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.shows_save() && self.has_changed(at) {
            effects.push(Effect::Toast(Toast::quick(kind, UNCHANGED)));
        }
        effects.push(Effect::Close);
        effects
    }

    /// What the body draws.
    #[must_use]
    pub fn status(&self) -> Status {
        if self.loading {
            return Status::Loading;
        }
        if self.failed.is_some() {
            return Status::Failed;
        }
        match self.printings.len() {
            0 => Status::Empty,
            1 => Status::Single,
            _ => Status::Several,
        }
    }

    /// The printings listed, in the server's order: [`shown_printings`] of the fetch.
    #[must_use]
    pub fn printings(&self) -> &[Card] {
        &self.printings
    }

    /// The index the sheet opened on: the card's own printing, or the first when the list lacks it.
    #[must_use]
    pub fn initial(&self) -> usize {
        self.initial
    }

    /// The printing at `at`, if the list reaches it.
    #[must_use]
    pub fn visible(&self, at: usize) -> Option<&Card> {
        self.printings.get(at)
    }

    /// Whether printing `at` is not the one the sheet opened on, or in [`Mode::PickCopy`] shows in
    /// another finish than the entry's.
    #[must_use]
    pub fn has_changed(&self, at: usize) -> bool {
        let refinished = match (self.mode, self.printings.get(self.initial)) {
            (Mode::PickCopy(finish), Some(opened)) => self.copy_view(at).is_some_and(|c| {
                c.finish != CardFinish::or_default_for(Some(finish), &opened.scryfall_data)
            }),
            (Mode::Pick | Mode::PickCopy(_) | Mode::ReadOnly, _) => false,
        };
        !self.printings.is_empty() && (at != self.initial || refinished)
    }

    /// Printing `at` as the copy it shows, in [`Mode::PickCopy`]; `None` in the other modes and
    /// past the list.
    #[must_use]
    pub fn copy_view(&self, at: usize) -> Option<CopyView> {
        let card = self.visible(at).filter(|_| self.picks_copy())?;
        Some(CopyView::of(&card.scryfall_data, self.carried()))
    }

    /// The finish every printing in the cover flow shines in where it is sold in it, as the copy
    /// it would be ([`CopyView::of`]): the one chosen last in [`Mode::PickCopy`]; `None` in the
    /// other modes, where each shines as its default copy.
    #[must_use]
    pub fn flow_finish(&self) -> Option<CardFinish> {
        self.carried().filter(|_| self.picks_copy())
    }

    /// The finish each printing shows where it is sold in it: a chip's, else the entry's where
    /// the printing it opened on offered a choice ([`carried_finish`]).
    fn carried(&self) -> Option<CardFinish> {
        self.chosen.or_else(|| {
            let opened = self.printings.get(self.initial)?;
            carried_finish(self.mode.finish(), &opened.scryfall_data)
        })
    }

    /// Whether the sheet has a Save button at all.
    #[must_use]
    pub fn shows_save(&self) -> bool {
        matches!(self.mode, Mode::Pick | Mode::PickCopy(_))
    }

    /// Whether the sheet picks a copy, offering the finishes.
    #[must_use]
    pub fn picks_copy(&self) -> bool {
        matches!(self.mode, Mode::PickCopy(_))
    }

    /// The finish printing `at` shows: the one chosen where the printing is sold in it, else its
    /// default ([`CardFinish::or_default_for`]). `None` past the list.
    #[must_use]
    pub fn shown_finish(&self, at: usize) -> Option<CardFinish> {
        self.visible(at)
            .map(|c| CopyView::of(&c.scryfall_data, self.carried()).finish)
    }

    /// Whether Save fires with printing `at` showing: in [`Mode::Pick`], on a printing other than the one the sheet opened on.
    #[must_use]
    pub fn can_save(&self, at: usize) -> bool {
        self.shows_save() && self.has_changed(at) && self.visible(at).is_some()
    }
}

/// A printing in view in a sheet that picks a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyView {
    /// The finish it shows: the one chosen last where the printing is sold in it, else its default.
    pub finish: CardFinish,
    /// How the copy shines: a foil printing shown nonfoil stays matte.
    pub shine: Finish,
}

impl CopyView {
    /// The printing `card` in a sheet whose finish chosen last is `chosen`.
    #[must_use]
    pub fn of(card: &ScryfallData, chosen: Option<CardFinish>) -> Self {
        let finish = CardFinish::or_default_for(chosen, card);
        let shine = Finish::from(finish);
        Self { finish, shine }
    }
}

/// The finish toggles a sheet that picks a copy shows for a printing `sold` in those finishes:
/// Foil and Etched, each where the printing is sold in it and in at least one other finish. A
/// printing sold in one finish shows none, as there is nothing to switch to.
#[must_use]
pub fn finish_toggles(sold: &[CardFinish]) -> Vec<CardFinish> {
    if sold.len() < 2 {
        return Vec::new();
    }
    sold.iter()
        .copied()
        .filter(|f| *f != CardFinish::Nonfoil)
        .collect()
}

/// The finish a copy in `finish` of the printing `opened` carries to the other printings as the
/// sheet steps: its own where `opened` is sold in more than one finish, a finish someone chose.
/// A printing sold in one finish chose nothing, so its copy carries none and each printing shows
/// its own default copy.
#[must_use]
pub fn carried_finish(finish: Option<CardFinish>, opened: &ScryfallData) -> Option<CardFinish> {
    finish.filter(|_| CardFinish::sold(opened).len() > 1)
}

/// The finish toggles a sheet stepping through `printings` keeps in its dock on every step: each
/// one any of them shows ([`finish_toggles`]), Foil before Etched. A printing without one shows
/// it disabled, so the dock's buttons hold their places as the sheet steps.
#[must_use]
pub fn sheet_toggles(printings: &[Card]) -> Vec<CardFinish> {
    let shown: Vec<CardFinish> = printings
        .iter()
        .flat_map(|p| finish_toggles(&CardFinish::sold(&p.scryfall_data)))
        .collect();
    [CardFinish::Foil, CardFinish::Etched]
        .into_iter()
        .filter(|f| shown.contains(f))
        .collect()
}

/// The finish a press on the `pressed` toggle leaves, from `current`, on a printing `sold` in
/// those finishes. An off toggle turns on, turning the other off. The on toggle turns off to the
/// nonfoil, or, on a printing with no nonfoil, to the other toggle, so one of the pair stays on.
#[must_use]
pub fn toggle_finish(current: CardFinish, pressed: CardFinish, sold: &[CardFinish]) -> CardFinish {
    if current != pressed {
        return pressed;
    }
    if sold.contains(&CardFinish::Nonfoil) {
        return CardFinish::Nonfoil;
    }
    sold.iter()
        .copied()
        .find(|f| *f != pressed)
        .unwrap_or(current)
}

/// The printings of `all` a sheet lists, in their order: those with an image URL, plus `keep`
/// (the printing a deck has, which shows as its stock card when it has none). A card with no
/// image on any printing keeps them all.
#[must_use]
pub fn shown_printings(all: &[Card], keep: Uuid) -> Vec<Card> {
    let has_image = |p: &Card| {
        p.scryfall_data
            .primary_image_url(ImageSize::Large)
            .is_some()
    };
    if !all.iter().any(has_image) {
        return all.to_vec();
    }
    all.iter()
        .filter(|p| has_image(p) || p.scryfall_data.id == keep)
        .cloned()
        .collect()
}

/// Where `printing_id` sits in `printings`, or the first slot when it is missing.
fn position(printings: &[Card], printing_id: Uuid) -> usize {
    printings
        .iter()
        .position(|p| p.scryfall_data.id == printing_id)
        .unwrap_or(0)
}
