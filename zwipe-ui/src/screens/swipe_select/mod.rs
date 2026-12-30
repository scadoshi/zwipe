//! Swipe select: the overlay that swipes through cards to fill a command zone slot, or through the user's suggested commanders.
//!
//! Left skips the card on top, right picks it, up saves it to the commander maybeboard and down undoes the last swipe. A [`Mode`] decides the always-on constraint on the search: legal commanders for a format, partners, backgrounds, or signature spells within an identity. [`Mode::Suggested`] deals the merged commander ranking a page at a time instead of searching ([`deal`]), and there a left swipe dismisses the commander for a week.
//!
//! The overlay stays mounted while it is closed, so a reopen with the same mode keeps the pile and its place. The client sends [`Action::Open`] each time the overlay opens, and [`Action::Filter`] when the card filter sheet applies. A right swipe hands the card to the host with [`Effect::Pick`], and Back goes to [`Destination::Previous`], which the host takes as the overlay closing. Gestures, the card's exit and entrance motion, the filter sheet's draft, the details and printings sheets and whether the overlay is up stay in the client.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::colors::Colors;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::deck::Format;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::suggestions::{
    HttpCommanderDeal, HttpCommanderDealPage, HttpCommanderSuggestion, HttpSuggestionReasons,
    RankedBy,
};

use crate::commander::deal::{self, Door, EndStep, PileNow, SuggestionsEnd};
use crate::commander::maybeboard;
use crate::deck::form;
use crate::generation::{Generation, Ticket};
use crate::hint::Span;
use crate::screens::add_cards::Source;
use crate::screens::commander_maybeboard::SCREEN_TITLE;
use crate::stack::{CardStack, Direction, NO_CARDS_LEFT, StackAction};
use crate::timing::{LOAD_MORE_AT, MAYBEBOARD_TOAST, PAGE_SIZE};
use crate::toast::{Line, Toast, ToastKind, keep_one};

/// The overlay's title in every mode but [`Mode::Suggested`].
pub const TITLE: &str = "Swipe select";

/// The suggestions' swipe on the Commanders screen, for its hint's title: the screen's own.
pub const SUGGESTED_TITLE: &str = SCREEN_TITLE;

/// The quiet chip's word once the server turns a save to the commander maybeboard down.
pub const NOT_SAVED: &str = "Not saved";

/// The error toast once the server turns a save of `card_name` to the commander maybeboard down.
#[must_use]
pub fn save_failed(card_name: &str) -> String {
    format!("Couldn't save {card_name}")
}

/// The error toast once a save to the commander maybeboard fails for a card no longer in the pile.
pub const SAVE_FAILED: &str = "Couldn't save to the commander maybeboard";

/// The overlay's title while it picks a card for a command zone slot, from the slot's noun
/// ([`Mode::noun`]); [`TITLE`] for a noun it doesn't know.
#[must_use]
pub fn pick_title(noun: &str) -> &'static str {
    match noun {
        "commander" => "Pick a commander",
        "oathbreaker" => "Pick an oathbreaker",
        "partner" => "Pick a partner",
        "background" => "Pick a background",
        "signature spell" => "Pick a signature spell",
        _ => TITLE,
    }
}

/// The overlay's title in [`Mode::Suggested`], short enough for a phone's header bar.
pub const SUGGESTED_HEADER: &str = "Commanders";

/// The button that closes the overlay.
pub const BACK: &str = "Back";

/// The button that opens the filter sheet.
pub const FILTER: &str = "Filter";

/// The button that searches again from the top.
pub const REFRESH: &str = "Refresh";

/// The toast for a left swipe.
pub const SKIPPED: &str = "Skipped";

/// The toast for an up swipe on a card with no oracle id.
pub const CANT_SAVE: &str = "This card can't be saved";

/// The toast once an up swipe's save lands.
pub const SAVED: &str = "Added to maybeboard";

/// The toast once an undone save's removal lands.
pub const UNSAVED: &str = "Removed from maybeboard";

/// The toast for an undo with no swipe to undo.
pub const NOTHING_TO_UNDO: &str = "Nothing to undo";

/// The line in place of the card, with a Retry, when the cards could not load.
pub const LOAD_FAILED: &str = "Couldn't load cards";

/// The chip once an undone save leaves a commander that was on the maybeboard before the pile saved it.
pub const STILL_SAVED: &str = "Still on maybeboard";

/// The toast for undoing a skip or a dismissal.
pub const UNDID_SKIP: &str = "Undid skip";

/// The toast for Refresh.
pub const STACK_REFRESHED: &str = "Stack refreshed";

/// The noun the toast and hint use before a mode is known.
pub const FALLBACK_NOUN: &str = "card";

/// Most pages one load more pulls while the host's exclusions or the pile's own cards empty every page it gets.
const PAGE_PULLS: usize = 4;

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Back to the host, closing the overlay.
    Previous,
}

/// Which command zone slot the overlay fills, which decides the always-on constraint on the search.
#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    /// Legal commanders for the deck's format.
    Commander(Format),
    /// Partners for the commander, when one is chosen: only the cards it can pair with are dealt. With none, every card with a partner ability.
    Partner(Option<Box<Card>>),
    /// "Choose a Background" backgrounds.
    Background,
    /// Signature spells within the oathbreaker's color identity.
    SignatureSpell(Colors),
    /// The user's suggested commanders, a fixed ranking rather than a search.
    Suggested,
}

impl Mode {
    /// The word for the card the mode picks, as the hint and the pick toast say it. The leader is an "oathbreaker" in formats with a signature spell and a "commander" everywhere else.
    #[must_use]
    pub fn noun(&self) -> &'static str {
        match self {
            Self::Commander(format) if format.has_signature_spell() => "oathbreaker",
            Self::Commander(_) | Self::Suggested => "commander",
            Self::Partner(_) => "partner",
            Self::Background => "background",
            Self::SignatureSpell(_) => "signature spell",
        }
    }

    /// Whether an up swipe saves to the commander maybeboard: only where the pile holds commanders.
    #[must_use]
    pub fn saves(&self) -> bool {
        matches!(
            self,
            Self::Commander(_) | Self::Partner(_) | Self::Suggested
        )
    }

    /// Adds this mode's constraint to `builder`. The suggested pile is dealt from the ranking, so it adds none.
    fn apply(&self, builder: &mut CardQueryBuilder) {
        match self {
            Self::Commander(format) => form::narrow_to_commanders(builder, *format),
            Self::Partner(commander) => form::narrow_to_partners(builder, commander.as_deref()),
            Self::Background => {
                builder.set_is_background(true);
            }
            Self::SignatureSpell(colors) => {
                builder.set_is_signature_spell(true);
                builder.set_color_identity_within(colors.clone());
            }
            Self::Suggested => {}
        }
    }
}

/// Where the overlay stands, for the client to pick what it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// No card shows and a search or a next page is out.
    Loading,
    /// No card shows and the search or the next page failed: [`LOAD_FAILED`] with a Retry.
    Failed,
    /// No card shows and nothing is out: the pile is spent or empty. [`State::message`] has the line to show, if any.
    Empty,
    /// Cards show: [`State::window`] and [`State::current`].
    Loaded,
}

/// What a user does on the overlay, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The overlay opened. A reopen with the same mode and a pile left keeps it. The hint is offered on the first open.
    Open {
        /// The slot to fill; `None` deals nothing.
        mode: Option<Mode>,
        /// The card filter the search starts from.
        filter: CardQueryBuilder,
        /// Decks the suggested reasons count against, for [`Mode::Suggested`]; 0 elsewhere.
        deck_count: u32,
        /// Oracle ids kept out of searched pages: the host's own saves.
        excluded: HashSet<Uuid>,
        /// Whether the overlay has the From chip (the Commander maybeboard's swipe), which
        /// switches between the search and the user's saved commanders, starting on the search
        /// at every open. Without it the overlay always searches.
        from: bool,
    },
    /// The page under the overlay is back with the pile it kept. The next page the pile was waiting for ended when the page was left, so it is asked for again.
    Returned,
    /// A From chip was tapped: the overlay switches to its [`Source`], parking this one's filter
    /// and taking back the picked one's, and deals again. The client shows [`State::filter`] in
    /// its filter sheet after. The source already shown does nothing.
    PickSource(Source),
    /// The user's commander maybeboard arrived for the load holding `ticket`.
    MaybeboardLoaded {
        /// The ticket from the [`Effect::LoadMaybeboard`] this answers.
        ticket: Ticket,
        /// Every saved commander, as the server served them.
        saved: Vec<Card>,
    },
    /// The filter sheet applied `filter`: the pile is dealt again from the top.
    Filter(CardQueryBuilder),
    /// Refresh: the pile is dealt again from the top with `filter`.
    Refresh(CardQueryBuilder),
    /// The bolt was tapped in [`Mode::Suggested`]: the same filter deals again from the top, by
    /// popularity while [`State::suggested_on`] is off and in the suggested order while it is on.
    ToggleSuggested,
    /// A page of the merged ranking arrived for the deal holding `ticket`, or failed (`Err`,
    /// already logged).
    Dealt {
        /// The ticket from the [`Effect::DealCommanders`] this answers.
        ticket: Ticket,
        /// The page, or `Err(())` when the request failed.
        reply: Result<HttpCommanderDealPage, ()>,
    },
    /// A page arrived for the search holding `ticket`.
    Found {
        /// The ticket from the [`Effect::SearchCommanders`] or [`Effect::LoadMore`] this answers.
        ticket: Ticket,
        /// The page as the server served it.
        cards: Vec<Card>,
    },
    /// The request holding `ticket` failed. The client has already logged or reported it, and raised its error toast where the request has one.
    Failed {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// Tries the failed load again, from the Retry in place of the card: the first page when it never came, else the next page. Does nothing while nothing has failed.
    Retry,
    /// The maybeboard request holding `ticket` went through.
    Landed {
        /// The ticket from the [`Effect::AddMaybeboardCard`] or [`Effect::RemoveMaybeboardCard`] this answers.
        ticket: Ticket,
    },
    /// Skips the card on top, as its left exit commits. In [`Mode::Suggested`] it is dismissed for a week.
    Skip,
    /// Picks the card on top, as its right exit commits.
    Choose,
    /// Saves the card on top to the commander maybeboard, as its up exit commits. The pile moves on as for a skip.
    Save,
    /// Undoes the newest swipe.
    Undo,
    /// A printing was picked for the card on top.
    PickPrinting(Box<Card>),
    /// Closes the overlay.
    Back,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Searches the first page of a fresh pile and answers with [`Action::Found`] or [`Action::Failed`]. A failure is logged only.
    SearchCommanders {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The search.
        query: Box<CardQuery>,
    },
    /// Asks the merged ranking for a page of [`Mode::Suggested`]'s pile, the first of a fresh pile
    /// or the next, and answers with [`Action::Dealt`].
    DealCommanders {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The request.
        request: Box<HttpCommanderDeal>,
    },
    /// Searches the next page of the pile and answers with [`Action::Found`] or [`Action::Failed`]. A failure is logged only.
    LoadMore {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The search.
        query: Box<CardQuery>,
    },
    /// Loads the user's commander maybeboard and answers with [`Action::MaybeboardLoaded`] or
    /// [`Action::Failed`]. A failure is logged only; the pile says so in place of the card.
    LoadMaybeboard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
    },
    /// Dismisses this oracle id's commander for a week. Nothing comes back; a failure is logged only.
    DismissCommander(Uuid),
    /// Lifts a dismissal. Nothing comes back; a failure is reported without a toast.
    UndismissCommander(Uuid),
    /// Saves this oracle id to the commander maybeboard and answers with [`Action::Landed`] or [`Action::Failed`].
    AddMaybeboardCard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The commander's oracle id.
        oracle_id: Uuid,
    },
    /// Removes this oracle id from the commander maybeboard and answers with [`Action::Landed`] or [`Action::Failed`].
    RemoveMaybeboardCard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The commander's oracle id.
        oracle_id: Uuid,
    },
    /// Plays the top card's entrance from this side: an undo brought it back.
    Enter(Direction),
    /// Hands the picked card to the host.
    Pick(Box<Card>),
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
    /// Confirms what a swipe or its undo just did: this toast's words in the screen's chip.
    Confirm(Toast),
    /// Puts this toast's words in the screen's chip, for a confirmation another toast already
    /// explains.
    Quiet(Toast),
}

/// Which of an action's effects raise a toast, for [`keep_one`].
fn toast_line(effect: &Effect) -> Option<Line<'_>> {
    match effect {
        Effect::Toast(toast) => Some(Line::Toast(toast)),
        Effect::Confirm(toast) => Some(Line::Confirm(toast)),
        Effect::OfferHint(_)
        | Effect::SearchCommanders { .. }
        | Effect::LoadMore { .. }
        | Effect::LoadMaybeboard { .. }
        | Effect::DealCommanders { .. }
        | Effect::DismissCommander(_)
        | Effect::UndismissCommander(_)
        | Effect::AddMaybeboardCard { .. }
        | Effect::RemoveMaybeboardCard { .. }
        | Effect::Enter(_)
        | Effect::Pick(_)
        | Effect::Navigate(_)
        | Effect::Quiet(_) => None,
    }
}

/// The line in place of the card on the signature spell pile before an oathbreaker is picked, since
/// its colors bound the spells.
pub const NO_OATHBREAKER: &str = "Pick an oathbreaker first";

/// The line in place of the card when a search dealt no card, as in "No partners to show", or "No partners match your filters" while the user's filter is `filtered`. `noun` is the mode's, [`Mode::noun`].
#[must_use]
pub fn empty_pile_line(noun: &str, filtered: bool) -> String {
    if filtered {
        format!("No {noun}s match your filters")
    } else {
        format!("No {noun}s to show")
    }
}

/// Whether the Filter button's dot lights for the client's `filter`: any user filter or explicit sort, since popularity order with no sort is the default.
#[must_use]
pub fn filter_lit(filter: &CardQueryBuilder) -> bool {
    !filter.is_empty() || filter.sort().is_some()
}

/// One swipe that moved the pile on, so undo can reverse it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Swipe {
    /// Left.
    Skip,
    /// Up, saving nothing: the card had no oracle id.
    UnsavedUp,
    /// Up: saved this oracle id to the commander maybeboard.
    Save(Uuid),
    /// Left in [`Mode::Suggested`]: dismissed this oracle id for a week.
    Dismiss(Uuid),
}

impl StackAction for Swipe {
    fn exited(&self) -> Direction {
        match self {
            Self::Skip | Self::Dismiss(_) => Direction::Left,
            Self::Save(_) | Self::UnsavedUp => Direction::Up,
        }
    }
}

/// A request out, waiting for its reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// The first page of the pile.
    Search,
    /// A next page, the `pulls`th of this load more.
    More { pulls: usize },
    /// An up swipe's save of this oracle id.
    Save(Uuid),
    /// An undone save's removal.
    Unsave,
}

/// Whether the overlay has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// The order [`Mode::Suggested`] deals in under a filter with no picked sort.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum DealOrder {
    /// The user's own ranking.
    #[default]
    Suggested,
    /// Most popular first.
    Popularity,
}

/// Swipe select for as long as its overlay stays mounted. Starts with no mode and no card; send [`Action::Open`] when it opens.
///
/// Every request takes a fresh [`Ticket`] from one [`Generation`] and waits in a list keyed by it. A fresh deal drops the pile's searches from the list, so a page for an older pile changes nothing; maybeboard requests stay, so their toasts still land.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    mode: Option<Mode>,
    /// The mode the pile was dealt for.
    dealt: Option<Mode>,
    filter: CardQueryBuilder,
    excluded: HashSet<Uuid>,
    /// Decks the suggested reasons count against.
    deck_count: u32,
    /// The reasons behind every suggested card dealt, kept for the cards behind the top one.
    suggestions: Vec<HttpCommanderSuggestion>,
    /// The order [`Mode::Suggested`] deals in, which the bolt switches.
    order: DealOrder,
    /// What the suggested pile's last page was ranked by.
    ranked_by: Option<RankedBy>,
    /// Watches the suggested pile for its last suggestion.
    suggestions_end: SuggestionsEnd,
    stack: CardStack<Swipe>,
    offset: u32,
    exhausted: bool,
    failed: bool,
    waiting: Vec<(Ticket, Pending)>,
    generation: Generation,
    hint: HintOffer,
    /// Whether the overlay has the From chip.
    from: bool,
    /// The pile the From chip names; always [`Source::Search`] without the chip.
    source: Source,
    /// Each source's filter, parked while the other is picked.
    parked: HashMap<Source, CardQueryBuilder>,
    /// The saved commanders' pile's line in place of a card, once it loaded or failed.
    maybe_note: Option<&'static str>,
}

impl State {
    /// The overlay as it first mounts: no mode, no card.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order. When the pile turns empty it says so with a toast, unless [`State::message`] already has a line for it, the overlay has no mode or the action leaves the overlay.
    ///
    /// A reply whose request is no longer waiting changes nothing.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let leaves = matches!(action, Action::Choose | Action::Back);
        let before = self.status();
        let moves_on = matches!(action, Action::Dealt { .. } | Action::Skip | Action::Save);
        let mut effects = self.apply(action);
        if moves_on {
            effects.extend(self.watch_suggestions());
        }
        if !leaves
            && before != Status::Empty
            && self.status() == Status::Empty
            && self.message().is_none()
            && self.mode.is_some()
        {
            effects.push(Effect::Toast(Toast::quick(ToastKind::Info, NO_CARDS_LEFT)));
        }
        keep_one(&mut effects, toast_line);
        effects
    }

    fn apply(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Open {
                mode,
                filter,
                deck_count,
                excluded,
                from,
            } => {
                self.deck_count = deck_count;
                self.from = from;
                if !from {
                    self.source = Source::Search;
                }
                // Every fresh open starts on Search: a pile left on Maybe parks there with the
                // filter the host still shows, and Search deals afresh under its own.
                if self.source == Source::Maybeboard {
                    self.parked.insert(Source::Maybeboard, filter);
                    self.source = Source::Search;
                    self.dealt = None;
                    let search = self.parked.remove(&Source::Search).unwrap_or_default();
                    return self.open(mode, search, excluded);
                }
                self.open(mode, filter, excluded)
            }
            Action::Returned => self.returned(),
            Action::PickSource(to) => self.pick_source(to),
            Action::MaybeboardLoaded { ticket, saved } => {
                if self.take(ticket) == Some(Pending::Search) {
                    let count = saved.len();
                    let matched = deal::maybeboard_matching(saved, &self.filter, self.maybe_door());
                    self.maybe_note = maybeboard::pile_note(Some((count, matched.len())));
                    self.stack.replace(matched);
                }
                Vec::new()
            }
            Action::Filter(filter) => {
                self.filter = filter;
                self.deal()
            }
            Action::ToggleSuggested => {
                if !self.is_suggested() {
                    return Vec::new();
                }
                self.order = match self.order {
                    DealOrder::Suggested => DealOrder::Popularity,
                    DealOrder::Popularity => DealOrder::Suggested,
                };
                self.deal()
            }
            Action::Refresh(filter) => {
                self.filter = filter;
                self.suggestions_end = SuggestionsEnd::default();
                let mut effects = vec![Effect::Toast(Toast::quick(
                    ToastKind::Info,
                    STACK_REFRESHED,
                ))];
                effects.extend(self.deal());
                effects
            }
            Action::Dealt { ticket, reply } => self.dealt_page(ticket, reply),
            Action::Found { ticket, cards } => self.found(ticket, cards),
            Action::Failed { ticket } => {
                match self.take(ticket) {
                    Some(Pending::Search) if self.on_maybe() => {
                        self.maybe_note = maybeboard::pile_note(None);
                    }
                    Some(Pending::Search | Pending::More { .. }) => self.failed = true,
                    Some(Pending::Save(oracle_id)) => return self.save_failed(oracle_id),
                    Some(Pending::Unsave) | None => {}
                }
                Vec::new()
            }
            Action::Retry => self.retry(),
            Action::Landed { ticket } => match self.take(ticket) {
                Some(Pending::Save(_)) => vec![Effect::Confirm(Toast::new(
                    ToastKind::Success,
                    SAVED,
                    MAYBEBOARD_TOAST,
                ))],
                Some(Pending::Unsave) => {
                    vec![Effect::Confirm(Toast::quick(ToastKind::Info, UNSAVED))]
                }
                _ => Vec::new(),
            },
            Action::Skip => self.skip(),
            Action::Choose => self.choose(),
            Action::Save => self.save(),
            Action::Undo => self.undo(),
            Action::PickPrinting(card) => {
                self.stack.replace_current(*card);
                Vec::new()
            }
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
        }
    }

    /// Opens the overlay, keeping a pile dealt for the same mode. With no mode there is no pile.
    fn open(
        &mut self,
        mode: Option<Mode>,
        filter: CardQueryBuilder,
        excluded: HashSet<Uuid>,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.hint == HintOffer::Waiting {
            self.hint = HintOffer::Offered;
            effects.push(Effect::OfferHint(OneTimeHint::SwipeSelect));
        }
        self.mode = mode;
        self.excluded = excluded;
        let Some(mode) = &self.mode else {
            self.clear_pile();
            self.dealt = None;
            return effects;
        };
        let keep = self.dealt.as_ref() == Some(mode) && !self.stack.is_empty();
        if keep {
            effects.extend(self.drop_excluded_ahead());
        } else {
            self.filter = filter;
            self.suggestions_end = SuggestionsEnd::default();
            effects.extend(self.deal());
        }
        effects
    }

    /// Says once that the suggested pile's suggestions ran out, asking for the next page early
    /// when that decides it.
    fn watch_suggestions(&mut self) -> Vec<Effect> {
        let suggested = self.is_suggested()
            && deal::is_suggested_order(
                self.suggested_on(),
                &self.filter,
                self.deck_count,
                self.ranked_by,
            );
        if !suggested {
            return Vec::new();
        }
        let mut effects = Vec::new();
        let mut step = self.check_suggestions();
        if step == EndStep::Ask {
            effects.extend(self.load_more());
            // With nothing left to ask for, the pile has ended here.
            if self.exhausted {
                step = self.check_suggestions();
            }
        }
        if step == EndStep::Say {
            effects.push(Effect::Toast(Toast::normal(
                ToastKind::Info,
                deal::SUGGESTIONS_SPENT,
            )));
        }
        effects
    }

    /// The suggested pile's next step toward saying its suggestions ran out.
    fn check_suggestions(&mut self) -> EndStep {
        self.suggestions_end.check(
            self.stack.cards().iter().skip(self.stack.index()),
            PileNow {
                suggestions: &self.suggestions,
                dealt: self.stack.len(),
                ended: self.exhausted,
            },
        )
    }

    /// Drops the host's excluded cards from the kept pile ahead of the cursor, so a commander saved since it was dealt is not dealt again; asks for the next page when that leaves none ahead.
    fn drop_excluded_ahead(&mut self) -> Vec<Effect> {
        let excluded = &self.excluded;
        self.stack.retain_ahead(|c| {
            !c.scryfall_data
                .oracle_id
                .is_some_and(|o| excluded.contains(&o))
        });
        let ahead = self.stack.len().saturating_sub(self.stack.index());
        if ahead == 0 {
            return self.load_more();
        }
        Vec::new()
    }

    /// Empties the pile and stops waiting for its pages. Saves still out keep their place.
    fn clear_pile(&mut self) {
        self.waiting
            .retain(|(_, p)| matches!(p, Pending::Save(_) | Pending::Unsave));
        self.stack.reset();
        self.offset = 0;
        self.exhausted = false;
        self.failed = false;
        self.maybe_note = None;
        self.suggestions_end.redealt();
    }

    /// Deals the pile afresh for the current mode: the ranking's first page, or a search's. Searches still out stop counting.
    fn deal(&mut self) -> Vec<Effect> {
        let Some(mode) = self.mode.clone() else {
            return Vec::new();
        };
        self.clear_pile();
        self.dealt = Some(mode.clone());
        if self.on_maybe() {
            self.exhausted = true;
            let ticket = self.wait(Pending::Search);
            return vec![Effect::LoadMaybeboard { ticket }];
        }
        if mode == Mode::Suggested {
            self.suggestions.clear();
            return self.deal_page(Pending::Search);
        }
        let Some(query) = self.query(&mode, 0) else {
            return Vec::new();
        };
        let ticket = self.wait(Pending::Search);
        vec![Effect::SearchCommanders {
            ticket,
            query: Box::new(query),
        }]
    }

    /// Asks the merged ranking for a page of the suggested pile under the filter, leaving out the
    /// host's exclusions and the cards already dealt; the ranking has no next page once it read as
    /// many as it can leave out.
    fn deal_page(&mut self, pending: Pending) -> Vec<Effect> {
        let mut dealt: Vec<Uuid> = self.excluded.iter().copied().collect();
        dealt.sort_unstable();
        dealt.extend(
            self.stack
                .cards()
                .iter()
                .filter_map(|c| c.scryfall_data.oracle_id),
        );
        let filter = match self.order {
            DealOrder::Suggested => self.filter.clone(),
            DealOrder::Popularity => deal::by_popularity(&self.filter),
        };
        let Some(request) = deal::next_page(Door::Suggested, &filter, &dealt, PAGE_SIZE) else {
            self.exhausted = true;
            return Vec::new();
        };
        let ticket = self.wait(pending);
        vec![Effect::DealCommanders {
            ticket,
            request: Box::new(request),
        }]
    }

    /// Lands a page of the ranking, which clears an earlier failure: the first one replaces the
    /// pile, a next one joins it, keeping each card's reasons. A short page ends the pile; a failed
    /// page, first or next, fails it, so a pile that runs out on one says so with Retry.
    fn dealt_page(
        &mut self,
        ticket: Ticket,
        reply: Result<HttpCommanderDealPage, ()>,
    ) -> Vec<Effect> {
        let pending = self.take(ticket);
        let Ok(page) = reply else {
            if matches!(pending, Some(Pending::Search | Pending::More { .. })) {
                self.failed = true;
            }
            return Vec::new();
        };
        let cards: Vec<Card> = page.suggestions.iter().map(|s| s.card.clone()).collect();
        if matches!(pending, Some(Pending::Search | Pending::More { .. })) {
            self.failed = false;
            self.ranked_by = Some(page.ranked_by);
        }
        match pending {
            Some(Pending::Search) => {
                self.exhausted = deal::is_last_page(cards.len(), PAGE_SIZE);
                self.suggestions = page.suggestions;
                self.stack.replace(cards);
            }
            Some(Pending::More { .. }) => {
                self.exhausted = deal::is_last_page(cards.len(), PAGE_SIZE);
                self.suggestions.extend(page.suggestions);
                self.stack.append(cards);
            }
            Some(Pending::Save(_) | Pending::Unsave) | None => {}
        }
        Vec::new()
    }

    /// Lands a page, which clears an earlier failure: the first one replaces the pile, a next one joins it. A page the host's exclusions or the pile's own cards empty pulls the next, up to [`PAGE_PULLS`] per load more.
    fn found(&mut self, ticket: Ticket, cards: Vec<Card>) -> Vec<Effect> {
        let raw_empty = cards.is_empty();
        match self.take(ticket) {
            Some(Pending::Search) => {
                self.failed = false;
                let page = self.without_excluded(cards);
                if raw_empty {
                    self.exhausted = true;
                }
                self.offset = PAGE_SIZE;
                let need_more = !raw_empty && page.is_empty();
                self.stack.replace(page);
                if need_more {
                    return self.load_more();
                }
                Vec::new()
            }
            Some(Pending::More { pulls }) => {
                self.failed = false;
                if raw_empty {
                    self.exhausted = true;
                    return Vec::new();
                }
                let seen: HashSet<Uuid> = self
                    .stack
                    .cards()
                    .iter()
                    .map(|c| c.scryfall_data.id)
                    .collect();
                let page: Vec<Card> = self
                    .without_excluded(cards)
                    .into_iter()
                    .filter(|c| !seen.contains(&c.scryfall_data.id))
                    .collect();
                let Some(next) = self.offset.checked_add(PAGE_SIZE) else {
                    self.exhausted = true;
                    self.stack.append(page);
                    return Vec::new();
                };
                self.offset = next;
                if !page.is_empty() {
                    self.stack.append(page);
                    return Vec::new();
                }
                if pulls >= PAGE_PULLS {
                    return Vec::new();
                }
                self.pull(pulls.saturating_add(1))
            }
            _ => Vec::new(),
        }
    }

    /// Sends the load that failed again: the saved commanders, the first page when none came, else the next one.
    fn retry(&mut self) -> Vec<Effect> {
        if self.maybe_failed() {
            return self.deal();
        }
        if !self.failed || self.status() == Status::Loading {
            return Vec::new();
        }
        // A search pile has dealt a page once its offset moved; the suggested pile never moves its
        // offset, since each page leaves out what was dealt, so it has once it holds cards.
        let dealt = if self.mode == Some(Mode::Suggested) {
            !self.stack.is_empty()
        } else {
            self.offset != 0
        };
        if !dealt {
            return self.deal();
        }
        self.failed = false;
        self.pull(1)
    }

    /// Asks for the next page unless one is out, the pile is spent or the mode never searches.
    fn load_more(&mut self) -> Vec<Effect> {
        let loading = self
            .waiting
            .iter()
            .any(|(_, p)| matches!(p, Pending::More { .. }));
        if loading || self.exhausted {
            return Vec::new();
        }
        self.pull(1)
    }

    /// Asks again for the next page that was out when the overlay's page was left.
    fn returned(&mut self) -> Vec<Effect> {
        let out = self.waiting.len();
        self.waiting
            .retain(|(_, p)| !matches!(p, Pending::More { .. }));
        if self.waiting.len() == out {
            return Vec::new();
        }
        self.load_more()
    }

    /// Sends the `pulls`th page request of a load more.
    fn pull(&mut self, pulls: usize) -> Vec<Effect> {
        let Some(mode) = self.mode.clone() else {
            return Vec::new();
        };
        if self.on_maybe() {
            return Vec::new();
        }
        if mode == Mode::Suggested {
            return self.deal_page(Pending::More { pulls });
        }
        let Some(query) = self.query(&mode, self.offset) else {
            return Vec::new();
        };
        let ticket = self.wait(Pending::More { pulls });
        vec![Effect::LoadMore {
            ticket,
            query: Box::new(query),
        }]
    }

    /// Moves past the card on top and asks for the next page when few are left ahead.
    fn advance(&mut self) -> Vec<Effect> {
        let total = self.stack.len();
        self.stack.advance();
        if !self.exhausted && total.saturating_sub(self.stack.index()) <= LOAD_MORE_AT {
            return self.load_more();
        }
        Vec::new()
    }

    /// Skips the card on top; in [`Mode::Suggested`] it is dismissed for a week.
    fn skip(&mut self) -> Vec<Effect> {
        let Some(oracle_id) = self.stack.current().map(|c| c.scryfall_data.oracle_id) else {
            return Vec::new();
        };
        let mut effects = self.advance();
        match oracle_id {
            Some(oracle_id) if self.is_suggested() => {
                self.stack.record(Swipe::Dismiss(oracle_id));
                effects.push(Effect::DismissCommander(oracle_id));
            }
            _ => self.stack.record(Swipe::Skip),
        }
        effects.push(Effect::Confirm(Toast::quick(ToastKind::Info, SKIPPED)));
        effects
    }

    /// Picks the card on top and hands it to the host.
    fn choose(&self) -> Vec<Effect> {
        let Some(card) = self.stack.current() else {
            return Vec::new();
        };
        vec![
            Effect::Confirm(Toast::quick(ToastKind::Success, self.selected())),
            Effect::Pick(Box::new(card.clone())),
        ]
    }

    /// Saves the card on top to the commander maybeboard and moves past it.
    fn save(&mut self) -> Vec<Effect> {
        if !self.can_save() {
            return Vec::new();
        }
        let Some(oracle_id) = self.stack.current().map(|c| c.scryfall_data.oracle_id) else {
            return Vec::new();
        };
        let mut effects = self.advance();
        let Some(oracle_id) = oracle_id else {
            self.stack.record(Swipe::UnsavedUp);
            effects.push(Effect::Toast(Toast::normal(ToastKind::Error, CANT_SAVE)));
            return effects;
        };
        self.stack.record(Swipe::Save(oracle_id));
        let ticket = self.wait(Pending::Save(oracle_id));
        effects.push(Effect::AddMaybeboardCard { ticket, oracle_id });
        effects
    }

    /// Brings the card whose save of `oracle_id` the server turned down back on top for another
    /// try, naming it in the error toast, with the chip saying it wasn't saved.
    fn save_failed(&mut self, oracle_id: Uuid) -> Vec<Effect> {
        let mut dropped: Option<Card> = None;
        self.stack.retain_swiped(|swiped, swipe| {
            let failed = dropped.is_none() && *swipe == Swipe::Save(oracle_id);
            if failed {
                dropped = Some(swiped.clone());
            }
            !failed
        });
        let Some(card) = dropped else {
            return vec![Effect::Toast(Toast::normal(ToastKind::Error, SAVE_FAILED))];
        };
        let toast = Toast::normal(ToastKind::Error, save_failed(&card.scryfall_data.name));
        self.stack.insert_current(card);
        vec![
            Effect::Toast(toast),
            Effect::Quiet(Toast::quick(ToastKind::Error, NOT_SAVED)),
        ]
    }

    /// The error toast's words if the save of `oracle_id` fails once the overlay has gone, naming
    /// its card while the pile holds it.
    #[must_use]
    pub fn save_failed_line(&self, oracle_id: Uuid) -> String {
        self.stack
            .cards()
            .iter()
            .find(|c| c.scryfall_data.oracle_id == Some(oracle_id))
            .map_or_else(
                || SAVE_FAILED.to_owned(),
                |c| save_failed(&c.scryfall_data.name),
            )
    }

    /// Brings the last swiped card back from the side it left by, and reverses its save or
    /// dismissal.
    fn undo(&mut self) -> Vec<Effect> {
        if self.stack.index() == 0 {
            return vec![Effect::Toast(Toast::normal(
                ToastKind::Info,
                NOTHING_TO_UNDO,
            ))];
        }
        let swipe = self.stack.pop_action().unwrap_or(Swipe::Skip);
        self.stack.step_back(&swipe);
        self.stack.cancel_entering();
        let mut effects = vec![Effect::Enter(swipe.exited())];
        match swipe {
            Swipe::Save(oracle_id) => {
                let ticket = self.wait(Pending::Unsave);
                effects.push(Effect::RemoveMaybeboardCard { ticket, oracle_id });
            }
            Swipe::Dismiss(oracle_id) => {
                effects.push(Effect::UndismissCommander(oracle_id));
                effects.push(Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_SKIP)));
            }
            Swipe::Skip | Swipe::UnsavedUp => {
                effects.push(Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_SKIP)));
            }
        }
        effects
    }

    /// Switches From to `to`: parks this source's filter, takes back `to`'s (none the first
    /// time), and deals again.
    fn pick_source(&mut self, to: Source) -> Vec<Effect> {
        if !self.from || to == self.source {
            return Vec::new();
        }
        let leaving = std::mem::replace(
            &mut self.filter,
            self.parked.remove(&to).unwrap_or_default(),
        );
        self.parked.insert(self.source, leaving);
        self.source = to;
        self.deal()
    }

    /// Whether the overlay deals the user's saved commanders.
    fn on_maybe(&self) -> bool {
        self.from && self.source == Source::Maybeboard
    }

    /// The door the saved commanders are matched under: deck creation in the mode's format.
    fn maybe_door(&self) -> Door {
        match self.mode {
            Some(Mode::Commander(format)) => Door::DeckCreation(format),
            _ => Door::DeckCreation(Format::Commander),
        }
    }

    /// The search for `mode` from `offset`: the filter with the mode's constraint, no tokens and one page. No sort is pinned, so a sortless filter gets the server's popularity order.
    fn query(&self, mode: &Mode, offset: u32) -> Option<CardQuery> {
        let mut builder = self.filter.clone();
        mode.apply(&mut builder);
        builder.set_is_token(false);
        builder.set_limit(PAGE_SIZE);
        builder.set_offset(offset);
        builder.build().ok()
    }

    /// `cards` without the host's excluded oracle ids and, on [`Mode::Commander`], without the ones banned in its format, or on [`Mode::Partner`] with a commander, without the cards it cannot pair with.
    fn without_excluded(&self, cards: Vec<Card>) -> Vec<Card> {
        let kept: Vec<Card> = cards
            .into_iter()
            .filter(|c| {
                !c.scryfall_data
                    .oracle_id
                    .is_some_and(|o| self.excluded.contains(&o))
            })
            .collect();
        match &self.mode {
            Some(Mode::Commander(format)) => form::legal_commanders(*format, kept),
            Some(Mode::Partner(Some(commander))) => form::legal_partners(commander, kept),
            _ => kept,
        }
    }

    /// The pick toast's words, "Commander selected".
    fn selected(&self) -> String {
        let mut label = self.noun().to_owned();
        if let Some(first) = label.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        format!("{label} selected")
    }

    /// Takes a fresh ticket for `pending` and puts it on the waiting list.
    fn wait(&mut self, pending: Pending) -> Ticket {
        let ticket = self.generation.next_ticket();
        self.waiting.push((ticket, pending));
        ticket
    }

    /// Takes the request holding `ticket` off the waiting list, if it is there.
    fn take(&mut self, ticket: Ticket) -> Option<Pending> {
        let at = self.waiting.iter().position(|(t, _)| *t == ticket)?;
        Some(self.waiting.remove(at).1)
    }

    /// Where the overlay stands.
    #[must_use]
    pub fn status(&self) -> Status {
        if !self.stack.window().is_empty() {
            Status::Loaded
        } else if self
            .waiting
            .iter()
            .any(|(_, p)| matches!(p, Pending::Search | Pending::More { .. }))
        {
            Status::Loading
        } else if self.failed {
            Status::Failed
        } else {
            Status::Empty
        }
    }

    /// Whether the saved commanders' last load failed.
    fn maybe_failed(&self) -> bool {
        self.maybe_note == Some(maybeboard::LOAD_FAILED)
    }

    /// The line to show with a Retry in place of the card when what the pile deals from didn't
    /// load: [`LOAD_FAILED`], or the maybeboard's own on the From chip's Maybe pile.
    #[must_use]
    pub fn load_failure(&self) -> Option<&'static str> {
        if self.maybe_failed() {
            Some(maybeboard::LOAD_FAILED)
        } else {
            (self.status() == Status::Failed).then_some(LOAD_FAILED)
        }
    }

    /// The line in place of the card when the pile holds nothing: the saved commanders' line on the
    /// From chip's Maybe pile, or a pile that dealt no card, [`empty_pile_line`].
    #[must_use]
    pub fn message(&self) -> Option<String> {
        if self.on_maybe() {
            let empty = self.stack.is_empty() && self.status() == Status::Empty;
            return self.maybe_note.filter(|_| empty).map(str::to_owned);
        }
        let dealt_nothing =
            self.mode.is_some() && self.stack.is_empty() && self.status() == Status::Empty;
        dealt_nothing.then(|| empty_pile_line(self.noun(), filter_lit(&self.filter)))
    }

    /// What the card says once every card in the pile is swiped, in deck Add's own words
    /// ([`Source::end_note`]); empty before that, and where the pile dealt no card.
    #[must_use]
    pub fn end_spans(&self) -> Vec<Span> {
        if self.status() == Status::Empty && !self.stack.is_empty() {
            self.source.end_note()
        } else {
            Vec::new()
        }
    }

    /// The mode the overlay last opened with.
    #[must_use]
    pub fn mode(&self) -> Option<&Mode> {
        self.mode.as_ref()
    }

    /// Whether the overlay deals the suggested ranking.
    #[must_use]
    pub fn is_suggested(&self) -> bool {
        self.mode == Some(Mode::Suggested)
    }

    /// Whether [`Mode::Suggested`] deals the suggested order, which lights the bolt; off, it deals
    /// by popularity.
    #[must_use]
    pub fn suggested_on(&self) -> bool {
        self.order == DealOrder::Suggested
    }

    /// The overlay's title: what it picks for a slot, [`SUGGESTED_HEADER`] over the suggested
    /// ranking, [`TITLE`] before a mode.
    #[must_use]
    pub fn title(&self) -> &'static str {
        match &self.mode {
            Some(Mode::Suggested) => SUGGESTED_HEADER,
            Some(mode) => pick_title(mode.noun()),
            None => TITLE,
        }
    }

    /// The word for the card the mode picks; [`FALLBACK_NOUN`] before a mode.
    #[must_use]
    pub fn noun(&self) -> &'static str {
        self.mode.as_ref().map_or(FALLBACK_NOUN, Mode::noun)
    }

    /// Whether an up swipe saves, so the client offers it.
    #[must_use]
    pub fn can_save(&self) -> bool {
        !self.on_maybe() && self.mode.as_ref().is_some_and(Mode::saves)
    }

    /// The pile the From chip names, where the overlay has the chip.
    #[must_use]
    pub fn source(&self) -> Option<Source> {
        self.from.then_some(self.source)
    }

    /// The filter the pile is dealt under, which the client's filter sheet shows.
    #[must_use]
    pub fn filter(&self) -> &CardQueryBuilder {
        &self.filter
    }

    /// The cards a swipe stack draws: up to [`crate::stack::STACK_DEPTH`] from the top one.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.stack.window()
    }

    /// The card on top, which the details and printings sheets describe.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.stack.current()
    }

    /// Why the card on top was suggested, in [`Mode::Suggested`].
    #[must_use]
    pub fn reasons(&self) -> Option<&HttpSuggestionReasons> {
        let card = self.stack.current()?;
        self.suggestions
            .iter()
            .find(|s| s.card.scryfall_data.id == card.scryfall_data.id)
            .map(|s| &s.reasons)
    }

    /// Whether a swipe from this visit is there to undo; the dock's down button is off without one.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.stack.index() > 0
    }

    /// Decks the suggested reasons count against.
    #[must_use]
    pub fn deck_count(&self) -> u32 {
        self.deck_count
    }
}
