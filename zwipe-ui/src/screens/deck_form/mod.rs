//! Create deck and Edit deck: one form in two modes, with every field, the name check, the knock-on clears, the four command-zone searches, the format, deck tag, oracle tag and card target pickers, and the save.
//!
//! The client keeps a [`State`] while the screen is up and sends [`Action::Load`] once with [`Open::Create`] (and the commander the maybeboard seeded, if any) or [`Open::Edit`] with the deck's id. The values, the request and the knock-on clears come from [`crate::deck::form`], the picker drafts, caps and toasts from [`crate::deck::pickers`]. Text inputs, the picker grids and search boxes, the swipe overlays and which one is up stay in the client.

#[cfg(test)]
mod price_tests;
mod targets;
#[cfg(test)]
mod tests;

use std::time::Duration;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::commander_eligibility::{self, PartnerKind};
use zwipe_core::domain::deck::{
    self, DeckName, DeckOtherTag, DeckProfile, DeckTagView, Format, InvalidDeckname, PowerLevel,
};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck::{HttpCreateDeckProfile, HttpUpdateDeckProfile};
use zwipe_core::http::helpers::Patch;

pub use self::targets::TargetsUpdate;
pub use crate::deck::form::CardTarget;
use crate::deck::form::{
    self, Cascade, FormValues, LeftZones, Slot, Step, TargetCounts, TargetPicks,
};
use crate::deck::pickers::{self, Draft, PartnerAutofill, Picker, TagPicker, Tapped};
use crate::deck::targets::TargetBar;
use crate::generation::{Generation, Ticket};
use crate::hint::HintTopic;
use crate::timing;
use crate::toast::{Line, Toast, ToastKind, keep_one};
use crate::write_id::WriteId;

/// Create's title.
pub const CREATE_TITLE: &str = "Create deck";

/// Edit's title.
pub const EDIT_TITLE: &str = "Edit deck";

/// Edit's words for a deck that failed to load. The form shows [`crate::screens::deck_cards::LOAD_FAILED`], as every deck screen does.
pub const LOAD_FAILED: &str = "Couldn't load deck";

/// The toast for Save on Edit deck with nothing changed.
pub const NO_CHANGES: &str = "No changes to save";

/// The line under a deck name the server turned down as one of the user's own deck names, on Create, Edit and Clone.
pub const NAME_TAKEN: &str = "You already have a deck with that name";

/// The Back button.
pub const BACK: &str = "Back";

/// The save button, Create's and Edit's; Edit shows it only while something changed.
pub const SAVE: &str = "Save";

/// The save button while the save is out.
pub const SAVING: &str = "Saving…";

/// The title of the dialog that asks before leaving the form with unsaved changes.
pub const LEAVE_TITLE: &str = "Leave without saving?";

/// The leave dialog's body on Edit deck.
pub const LEAVE_BODY: &str = "Your changes will be lost.";

/// The leave dialog's body on Create deck, where there is no deck yet.
pub const LEAVE_BODY_CREATE: &str = "This deck won't be created.";

/// The leave dialog's body for the form in `mode`.
#[must_use]
pub fn leave_body(mode: Mode) -> &'static str {
    match mode {
        Mode::Create => LEAVE_BODY_CREATE,
        Mode::Edit(_) => LEAVE_BODY,
    }
}

/// The leave dialog's button that keeps the user on the form.
pub const STAY: &str = "Stay";

/// The leave dialog's button that goes on and drops the changes.
pub const LEAVE: &str = "Leave";

/// The first section's title: name, format, command zone and power level.
pub const PROFILE: &str = "Profile";

/// The second section's title: card and price targets.
pub const TARGETS: &str = "Targets";

/// The third section's title: deck, oracle and other tags.
pub const TAGS: &str = "Tags";

/// The name field's label.
pub const DECK_NAME: &str = "Deck name";

/// The format field's label.
pub const FORMAT: &str = "Format";

/// The power level field's label.
pub const POWER_LEVEL: &str = "Power level";

/// The card targets field's label.
pub const CARD_TARGETS: &str = "Card targets";

/// The price target field's label.
pub const PRICE_TARGET: &str = "Price target";

/// The deck tag field's label.
pub const DECK_TAGS: &str = "Deck tags";

/// The oracle tag field's label.
pub const ORACLE_TAGS: &str = "Oracle tags";

/// The other tag field's label.
pub const OTHER_TAGS: &str = "Other tags";

/// What an empty field shows, and every input's placeholder.
pub const NOT_SET: &str = "Not set";

/// What the Card targets field shows with every target off.
pub const ALL_OFF: &str = "All off";

/// One card target as the drawer's stepper row and the form's field show it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardTargetRow {
    /// The target, for [`Action::StepTarget`] and [`Action::ClearTarget`].
    pub target: CardTarget,
    /// The target's name.
    pub name: &'static str,
    /// The stepper's value: the user's own number, else the format's usual count, else [`NOT_SET`].
    pub value: String,
    /// Whether [`value`](Self::value) is [`NOT_SET`], which reads muted since it holds no count.
    pub is_placeholder: bool,
    /// Whether the target is on and the user set its number, which shows the × that clears it.
    pub is_set: bool,
    /// Whether the user turned the target off, whose row has no stepper. [`value`](Self::value) is then the number that comes back with it.
    pub is_off: bool,
    /// The name and count for the form's field, such as `Ramp 10`, or `None` with no count or when off.
    pub summary: Option<String>,
}

impl CardTargetRow {
    /// `target`'s row in a deck of `format`, where the user's own number is `own` and the target is on.
    fn new(target: CardTarget, own: Option<i32>, format: Option<Format>) -> Self {
        let name = target.name();
        let count = own.or_else(|| target.default_count(format));
        Self {
            target,
            name,
            value: count.map_or_else(|| NOT_SET.to_owned(), |count| count.to_string()),
            is_placeholder: count.is_none(),
            is_set: own.is_some(),
            is_off: false,
            summary: count.map(|count| format!("{name} {count}")),
        }
    }

    /// The row with the target off: no number to clear, and nothing for the form's field.
    fn turned_off(self) -> Self {
        Self {
            is_set: false,
            is_off: true,
            summary: None,
            ..self
        }
    }
}

/// A command-zone field's chip that narrows its search to cards that fit the slot.
pub const FILTER: &str = "Filter";

/// A command-zone field's chip that opens the swipe picker.
pub const SWIPE: &str = "Swipe";

/// A command-zone search's one chip while it waits or runs.
pub const SEARCHING: &str = "Searching…";

/// A command-zone search's one chip when it found nothing.
pub const NO_RESULTS: &str = "No results";

/// The search for the partner a "Partner with" `commander` names, or `None` for any other commander.
fn find_partner(commander: &Card) -> Option<Effect> {
    let Some(PartnerKind::Named(mate)) = commander_eligibility::partner_kind(commander) else {
        return None;
    };
    let mut builder = CardQueryBuilder::with_name_contains(&mate);
    builder.set_limit(PARTNER_RESULT_LIMIT);
    let query = builder.build().ok()?;
    Some(Effect::FindPartner {
        picked: commander.scryfall_data.id,
        mate,
        query: Box::new(query),
    })
}

/// The toast after closing the deck tag picker adds oracle tags the deck tags seed.
pub const ORACLE_TAGS_SEEDED: &str = "Oracle tags derived from your deck tags";

/// Cards the named partner search asks for.
const PARTNER_RESULT_LIMIT: u32 = 5;

/// How the screen opens, for [`Action::Load`].
#[derive(Debug, Clone, PartialEq)]
pub enum Open {
    /// A new deck, starting from the commander the commander maybeboard seeded, if any.
    Create {
        /// The seeded commander. It comes in with the format set to Commander and no knock-on clear; a "Partner with" commander still has its partner filled in.
        seed: Option<Box<Card>>,
    },
    /// The saved deck with this id.
    Edit(Uuid),
}

/// Which form this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// A new deck: nothing to load, Save always shows.
    Create,
    /// The saved deck with this id: Save shows only while something changed.
    Edit(Uuid),
}

impl Mode {
    /// The screen's title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Create => CREATE_TITLE,
            Self::Edit(_) => EDIT_TITLE,
        }
    }

    /// The one-time hint the screen offers on arrival, which its `?` reopens.
    #[must_use]
    pub fn hint(self) -> OneTimeHint {
        match self {
            Self::Create => OneTimeHint::CreateDeck,
            Self::Edit(_) => OneTimeHint::EditDeck,
        }
    }
}

/// Where Edit's deck fetch stands, for the client to pick what it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// The deck, or a command-zone card it names, is on its way: the form ghosts.
    Loading,
    /// The deck failed to load: [`crate::screens::deck_cards::LOAD_FAILED`] with a Retry in place of the form, which sends [`Action::Retry`].
    Failed,
    /// The form draws. Create is always here.
    Ready,
}

/// What floats over a command-zone field while its search shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Results {
    /// The search waits out its debounce or is out: ghost result chips, [`SEARCHING`] read to screen readers.
    Searching,
    /// The search found nothing: one [`NO_RESULTS`] chip.
    Empty,
    /// The cards found, in the server's order, each a chip.
    Found(Vec<Card>),
}

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Wherever the user came from, Create's Back.
    Previous,
    /// The deck view for the deck with this id: Edit's Back and save, and
    /// the new deck in place of Create.
    Deck(Uuid),
    /// The deck list, in place of a screen whose deck is gone.
    DeckList,
}

/// What a user does on the form, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens the form, once, as the screen mounts.
    Load(Open),
    /// Fetches Edit's deck again after its load failed.
    Retry,
    /// Edit's deck arrived for the fetch holding `ticket`.
    Loaded {
        /// The ticket from the [`Effect::FetchDeck`] this answers.
        ticket: Ticket,
        /// The deck's profile.
        profile: Box<DeckProfile>,
    },
    /// Edit's deck counted, sent beside its [`Loaded`](Self::Loaded) for the card targets that are off.
    CountCards(Vec<TargetBar>),
    /// One of Edit's command-zone cards arrived for the fetch holding `ticket`.
    CardLoaded {
        /// The ticket from the [`Effect::FetchCard`] this answers.
        ticket: Ticket,
        /// The card.
        card: Box<Card>,
    },
    /// The request holding `ticket` failed. The client has already reported it, and raised its error toast unless it was a search.
    Failed {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// The save holding `ticket` was turned down because the user already has a deck with that name. The client has reported it and raised no toast: the name field's line says it until the name changes.
    NameTaken {
        /// The ticket from the save this answers.
        ticket: Ticket,
    },
    /// The request holding `ticket` found no deck: the server no longer has it. The client has already reported it and raised its toast.
    Gone {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The server's deck tag catalog, whenever the client's copy changes. Closing the deck tag picker seeds oracle tags from it; an empty catalog seeds nothing.
    Catalog(Vec<DeckTagView>),
    /// The name field reads this.
    SetName(String),
    /// Clears the format from the form's format field, with its knock-on clears.
    ClearFormat,
    /// A command-zone input reads `text`, from typing. A card picked in it goes.
    Type {
        /// The slot.
        slot: Slot,
        /// The input's text.
        text: String,
    },
    /// Taps a command-zone input: its card, its text and its search go.
    TapInput(Slot),
    /// The × beside a command-zone input: its text and its search go, the card stays.
    ClearSearch(Slot),
    /// The × on a command-zone label row: the card, its text and its search go.
    ClearSlot(Slot),
    /// Turns a command-zone field's Filter on or off. It narrows the next search; a search already shown stays.
    ToggleFilter(Slot),
    /// Picks a card from a command-zone field's results.
    PickResult {
        /// The slot.
        slot: Slot,
        /// The card.
        card: Box<Card>,
    },
    /// Picks a card from a command-zone field's swipe picker. The results stay as they were.
    PickSwiped {
        /// The slot.
        slot: Slot,
        /// The card.
        card: Box<Card>,
    },
    /// The debounce for the search holding `ticket` is over.
    Debounced {
        /// The ticket from the [`Effect::Debounce`] this answers.
        ticket: Ticket,
    },
    /// The search holding `ticket` found these cards.
    Searched {
        /// The ticket from the [`Effect::SearchCards`] this answers.
        ticket: Ticket,
        /// The cards found.
        cards: Vec<Card>,
    },
    /// The named partner search started for the commander `picked` found these cards. A failed search sends nothing.
    PartnerSearched {
        /// The printing id of the commander the search started for.
        picked: Uuid,
        /// The partner the commander names.
        mate: String,
        /// The cards found.
        cards: Vec<Card>,
    },
    /// Picks or unpicks a power level.
    TogglePowerLevel(PowerLevel),
    /// The power level's ×.
    ClearPowerLevel,
    /// Opens the card targets drawer, as [`Action::OpenPicker`] with [`Picker::CardTargets`] does.
    OpenCardTargets,
    /// A card target's stepper button.
    StepTarget(CardTarget, Step),
    /// A card target's ×: back to the format's usual count, or Not set where it has none.
    ClearTarget(CardTarget),
    /// Turns a card target off, or on again with the number it had.
    ToggleTarget(CardTarget),
    /// The price box reads `text`; anything but digits and dots is dropped.
    TypePrice(String),
    /// The price box lost focus, which marks it while its text is not a number.
    LeavePrice,
    /// The price target's ×.
    ClearPrice,
    /// Picks the price target's currency.
    PickCurrency(PriceCurrency),
    /// Picks or unpicks an other tag.
    ToggleOtherTag(DeckOtherTag),
    /// The other tags' ×.
    ClearOtherTags,
    /// Opens a picker on the form's current value.
    OpenPicker(Picker),
    /// Taps a format chip in the format picker: picks it, or clears it when it is the format picked. Either way the knock-on clears run.
    TapFormat(Format),
    /// Taps a tag chip in a tag picker: adds or removes it, or warns at the cap.
    ToggleTag {
        /// The picker.
        picker: TagPicker,
        /// The tag's slug.
        slug: String,
    },
    /// Removes one tag, from its chip's × on the form.
    RemoveTag {
        /// The field.
        picker: TagPicker,
        /// The tag's slug.
        slug: String,
    },
    /// Empties a tag list, from the × on its form field or its picker.
    ClearTags(TagPicker),
    /// The oracle tag dictionary's Use hands this slug back.
    AdoptOracleTag(String),
    /// The open picker's Save: keeps the pick. Closing the deck tag picker reseeds the oracle tags.
    SavePicker,
    /// The open picker's Back, or the OS back gesture over it: puts back what it opened on and closes it. When that would throw a change away it asks first instead ([`State::is_asking_discard`]), and [`Action::KeepPicker`] or [`Action::DiscardPicker`] answers.
    BackPicker,
    /// The discard dialog's Keep, a tap on its dim, or the OS back gesture over it: the picker stays open with its picks.
    KeepPicker,
    /// The discard dialog's Discard: puts back what the picker opened on and closes it.
    DiscardPicker,
    /// The Save button.
    Save,
    /// The save holding `ticket` made the deck with this id.
    Created {
        /// The ticket from the [`Effect::CreateDeck`] this answers.
        ticket: Ticket,
        /// The new deck's id.
        deck_id: Uuid,
    },
    /// The save holding `ticket` went through.
    Updated {
        /// The ticket from the [`Effect::UpdateDeck`] this answers.
        ticket: Ticket,
    },
    /// Back.
    Back,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Fetches Edit's deck; answers with [`Action::Loaded`] or [`Action::Failed`].
    FetchDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck's id.
        deck_id: Uuid,
    },
    /// Fetches one of Edit's saved command-zone cards; answers with [`Action::CardLoaded`] or [`Action::Failed`].
    FetchCard {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The slot the card fills, for the client's error report.
        slot: Slot,
        /// The card's printing id.
        card_id: Uuid,
    },
    /// Waits `wait`, then answers with [`Action::Debounced`] carrying `ticket`.
    Debounce {
        /// The ticket to hand back.
        ticket: Ticket,
        /// How long to wait: [`timing::COMMAND_ZONE_SEARCH_DEBOUNCE`].
        wait: Duration,
    },
    /// Searches cards, quietly; answers with [`Action::Searched`] or [`Action::Failed`].
    SearchCards {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The search, from [`form::search_query`].
        query: Box<CardQuery>,
    },
    /// Searches the partner a "Partner with" commander names, quietly; answers with [`Action::PartnerSearched`], or nothing on failure.
    FindPartner {
        /// The printing id of the commander picked.
        picked: Uuid,
        /// The partner's name.
        mate: String,
        /// The search.
        query: Box<CardQuery>,
    },
    /// Creates the deck; answers with [`Action::Created`] or [`Action::Failed`].
    CreateDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The request, from [`FormValues::create_request`].
        request: Box<HttpCreateDeckProfile>,
    },
    /// Saves Edit's changes; answers with [`Action::Updated`] or [`Action::Failed`].
    UpdateDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck's id.
        deck_id: Uuid,
        /// The request, from [`FormValues::update_request`].
        request: Box<HttpUpdateDeckProfile>,
    },
    /// Goes to this screen.
    Navigate(Destination),
    /// Goes to this screen in place of the current one, so Back skips a screen with nothing left to show.
    Replace(Destination),
    /// Brings the price box and the line under it into view, after a Save that line held.
    ShowPriceError,
    /// Raises this toast.
    Toast(Toast),
}

/// Which of an action's effects raise a toast, for [`keep_one`].
fn toast_line(effect: &Effect) -> Option<Line<'_>> {
    if let Effect::Toast(toast) = effect {
        Some(Line::Toast(toast))
    } else {
        None
    }
}

/// One command-zone field's input and search.
#[derive(Debug, Clone, PartialEq)]
struct Search {
    /// What the input shows: the card's name, or the text typed.
    display: String,
    /// The text typed, which the search runs on.
    query: String,
    filter_on: bool,
    /// Whether the results float under the input.
    open: bool,
    /// The search waits out its debounce or is out.
    searching: bool,
    results: Vec<Card>,
    /// The debounce or search that may still land.
    waiting: Option<Ticket>,
}

impl Search {
    /// What the input shows and the text typed, as a pair [`Search::set_field`] puts back.
    fn field(&self) -> (String, String) {
        (self.display.clone(), self.query.clone())
    }

    fn set_field(&mut self, (display, query): (String, String)) {
        self.display = display;
        self.query = query;
    }
}

impl Default for Search {
    fn default() -> Self {
        Self {
            display: String::new(),
            query: String::new(),
            filter_on: true,
            open: false,
            searching: false,
            results: Vec::new(),
            waiting: None,
        }
    }
}

/// The four command-zone fields' searches.
#[derive(Debug, Default, Clone, PartialEq)]
struct Searches {
    commander: Search,
    partner: Search,
    background: Search,
    signature_spell: Search,
}

impl Searches {
    fn get(&self, slot: Slot) -> &Search {
        match slot {
            Slot::Commander => &self.commander,
            Slot::Partner => &self.partner,
            Slot::Background => &self.background,
            Slot::SignatureSpell => &self.signature_spell,
        }
    }

    fn get_mut(&mut self, slot: Slot) -> &mut Search {
        match slot {
            Slot::Commander => &mut self.commander,
            Slot::Partner => &mut self.partner,
            Slot::Background => &mut self.background,
            Slot::SignatureSpell => &mut self.signature_spell,
        }
    }

    /// The slot whose debounce or search holds `ticket`.
    fn holding(&self, ticket: Ticket) -> Option<Slot> {
        Slot::ALL
            .into_iter()
            .find(|&slot| self.get(slot).waiting == Some(ticket))
    }
}

/// The card targets and the command zone as the format picker opened on them, which its Discard puts back: a format pick clears the commander and, with it, the partner and the background.
#[derive(Debug, Clone, PartialEq)]
struct ZoneSnapshot {
    targets: TargetCounts,
    commander: Option<Card>,
    commander_display: String,
    partner: Option<Card>,
    partner_field: (String, String),
    background: Option<Card>,
    background_field: (String, String),
    signature_spell: Option<Card>,
    signature_spell_display: String,
}

/// The picker that is open and what it opened on.
#[derive(Debug, Clone, PartialEq)]
enum OpenPicker {
    Format {
        draft: Draft<Option<Format>>,
        zone: Box<ZoneSnapshot>,
    },
    Tags {
        picker: TagPicker,
        draft: Draft<Vec<String>>,
        /// The oracle tags and the seed they last took from the deck tags, as the picker opened on them.
        oracle_tags: Vec<String>,
        applied_seed: Vec<String>,
    },
    CardTargets {
        draft: Draft<TargetPicks>,
    },
}

/// A request that may still land, besides the searches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Deck,
    /// The card in a command-zone slot, by its id.
    Card(Slot, Uuid),
    Save,
}

/// A command-zone card Edit's deck holds that failed to load, so its field opened empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UnreadCard {
    slot: Slot,
    id: Uuid,
    /// Whether another card has been in the slot since, in the deck's saved format.
    picked_over: bool,
}

/// The reply to a search for the partner a commander names.
#[derive(Debug, Clone, PartialEq)]
struct FoundPartner {
    /// The commander's printing the search was for.
    picked: Uuid,
    mate: String,
    cards: Vec<Card>,
}

/// The deck form for one visit. Starts as an empty Create form; send [`Action::Load`] to open it.
///
/// Every request takes a fresh [`Ticket`] from one [`Generation`], so a ticket names exactly one request, and a reply lands only while its request is still waiting. A command-zone field's new text drops its older search.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    mode: Mode,
    status: Status,
    values: FormValues,
    /// Edit's values as saved, each command-zone card filling in as it arrives; Create's as the form opened. A save that went through moves it to the values saved.
    saved: FormValues,
    /// The deck's cards missing from both `values` and `saved`, which comparing the two can't clear.
    unread: Vec<UnreadCard>,
    searches: Searches,
    name_touched: bool,
    name_error: Option<String>,
    /// What is wrong with the price box, once it was left or Save pressed over text that is not a
    /// number. `None` again once the text is a number or empty.
    price_error: Option<&'static str>,
    picker: Option<OpenPicker>,
    /// Whether the open picker's Back is asking before it throws a change away.
    asking_discard: bool,
    /// The oracle tags the deck tags seeded last, which the next reseed swaps out.
    applied_seed: Vec<String>,
    /// Each format's command zone as this form last left that format, which picking it again
    /// brings back. Only for as long as the form is open.
    left_zones: LeftZones<ZoneSnapshot>,
    catalog: Vec<DeckTagView>,
    /// The counts of Edit's deck. Empty for a new one.
    target_bars: Vec<TargetBar>,
    saving: bool,
    /// A partner that arrived while a save was out. It lands once the save is answered, since
    /// filling it sooner would show a card the save didn't send. After a save that went through it
    /// goes out in a save of its own.
    held_partner: Option<FoundPartner>,
    /// The deck Create made while its partner still had to be saved. From then on Save changes
    /// that deck instead of making another.
    made: Option<Uuid>,
    /// The deck id Create sends, kept while the same form is saved again after a failure.
    create_id: WriteId<HttpCreateDeckProfile>,
    waiting: Vec<(Ticket, Request)>,
    tickets: Generation,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// An empty Create form.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mode: Mode::Create,
            status: Status::Ready,
            values: FormValues::default(),
            saved: FormValues::default(),
            unread: Vec::new(),
            searches: Searches::default(),
            name_touched: false,
            name_error: None,
            price_error: None,
            picker: None,
            asking_discard: false,
            applied_seed: Vec::new(),
            left_zones: LeftZones::default(),
            catalog: Vec::new(),
            target_bars: Vec::new(),
            saving: false,
            held_partner: None,
            made: None,
            create_id: WriteId::new(),
            waiting: Vec::new(),
            tickets: Generation::default(),
        }
    }

    /// Applies `action` and returns what the client must do, in order.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let mut effects = self.dispatch(action);
        keep_one(&mut effects, toast_line);
        effects
    }

    fn dispatch(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load(open) => self.load(open),
            Action::Retry => self.retry(),
            Action::Loaded { ticket, profile } => self.loaded(ticket, &profile),
            Action::CountCards(bars) => {
                self.target_bars = bars;
                Vec::new()
            }
            Action::CardLoaded { ticket, card } => self.card_loaded(ticket, *card),
            Action::Failed { ticket } => {
                self.failed(ticket);
                self.land_held_partner()
            }
            Action::NameTaken { ticket } => {
                self.name_taken(ticket);
                self.land_held_partner()
            }
            Action::Gone { ticket } => self.gone(ticket),
            Action::Catalog(catalog) => {
                self.catalog = catalog;
                Vec::new()
            }
            Action::SetName(name) => self.set_name(name),
            Action::ClearFormat => {
                self.set_format(None);
                Vec::new()
            }
            Action::Debounced { ticket } => self.debounced(ticket),
            Action::Searched { ticket, cards } => {
                self.searched(ticket, cards);
                Vec::new()
            }
            Action::PartnerSearched {
                picked,
                mate,
                cards,
            } => self.partner_searched(FoundPartner {
                picked,
                mate,
                cards,
            }),
            Action::OpenPicker(picker) => {
                self.open_picker(picker);
                Vec::new()
            }
            Action::TapFormat(format) => {
                let picked = (self.values.format != Some(format)).then_some(format);
                self.set_format(picked);
                Vec::new()
            }
            tag @ (Action::ToggleTag { .. }
            | Action::RemoveTag { .. }
            | Action::ClearTags(_)
            | Action::AdoptOracleTag(_)) => self.tag(tag),
            Action::SavePicker => self.save_picker(),
            Action::BackPicker => self.back_picker(),
            Action::KeepPicker => self.keep_picker(),
            Action::DiscardPicker => self.revert_picker(),
            Action::Save => self.save(),
            Action::Created { ticket, deck_id } => self.created(ticket, deck_id),
            Action::Updated { ticket } => self.updated(ticket),
            Action::Back => {
                if self.saving {
                    return Vec::new();
                }
                match self.mode {
                    Mode::Create => self
                        .open_made()
                        .unwrap_or_else(|| vec![Effect::Navigate(Destination::Previous)]),
                    Mode::Edit(deck_id) => vec![Effect::Navigate(Destination::Deck(deck_id))],
                }
            }
            command_zone @ (Action::Type { .. }
            | Action::TapInput(_)
            | Action::ClearSearch(_)
            | Action::ClearSlot(_)
            | Action::ToggleFilter(_)
            | Action::PickResult { .. }
            | Action::PickSwiped { .. }) => self.command_zone(command_zone),
            field @ (Action::TogglePowerLevel(_)
            | Action::ClearPowerLevel
            | Action::OpenCardTargets
            | Action::StepTarget(..)
            | Action::ClearTarget(_)
            | Action::ToggleTarget(_)
            | Action::TypePrice(_)
            | Action::LeavePrice
            | Action::ClearPrice
            | Action::PickCurrency(_)
            | Action::ToggleOtherTag(_)
            | Action::ClearOtherTags) => {
                self.field(field);
                Vec::new()
            }
        }
    }

    /// Which form this is.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Where Edit's deck fetch stands. Create is always [`Status::Ready`].
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }

    /// Every field's value as the form shows it.
    #[must_use]
    pub fn values(&self) -> &FormValues {
        &self.values
    }

    /// The line under the name field: the name check's error once the field has held text, or after a save it refused.
    #[must_use]
    pub fn name_error(&self) -> Option<&str> {
        self.name_error.as_deref()
    }

    /// The line under the price box, or `None` while there is nothing to say: its text is a number
    /// or empty, or is still being typed.
    #[must_use]
    pub fn price_error(&self) -> Option<&'static str> {
        self.price_error
    }

    /// Whether `slot`'s field shows, from the format and the commander.
    #[must_use]
    pub fn shows(&self, slot: Slot) -> bool {
        self.values.shows(slot)
    }

    /// `slot`'s label, which names the commander Oathbreaker where the format has a signature spell.
    #[must_use]
    pub fn label(&self, slot: Slot) -> &'static str {
        slot.label(self.values.format)
    }

    /// The `?` topic beside `slot`'s label.
    #[must_use]
    pub fn hint(&self, slot: Slot) -> HintTopic {
        slot.hint(self.values.format)
    }

    /// What `slot`'s input shows: the card's name, or the text typed.
    #[must_use]
    pub fn display(&self, slot: Slot) -> &str {
        &self.searches.get(slot).display
    }

    /// Whether `slot`'s input holds typed text, which shows the × beside it.
    #[must_use]
    pub fn has_query(&self, slot: Slot) -> bool {
        !self.searches.get(slot).query.is_empty()
    }

    /// What the × in `slot`'s box does. A picked card's name is what the box shows, so the card
    /// goes even when the search that found it is still held; with none picked, the typed text
    /// goes.
    #[must_use]
    pub fn clearing(&self, slot: Slot) -> Action {
        if self.values.slot(slot).is_some() {
            Action::ClearSlot(slot)
        } else {
            Action::ClearSearch(slot)
        }
    }

    /// Whether `slot`'s Filter is on.
    #[must_use]
    pub fn filter_on(&self, slot: Slot) -> bool {
        self.searches.get(slot).filter_on
    }

    /// What floats under `slot`'s input, if anything.
    #[must_use]
    pub fn results(&self, slot: Slot) -> Option<Results> {
        let search = self.searches.get(slot);
        if !search.open {
            None
        } else if search.searching {
            Some(Results::Searching)
        } else if search.results.is_empty() {
            Some(Results::Empty)
        } else {
            Some(Results::Found(search.results.clone()))
        }
    }

    /// The open picker, if any.
    #[must_use]
    pub fn picker(&self) -> Option<Picker> {
        match &self.picker {
            Some(OpenPicker::Format { .. }) => Some(Picker::Format),
            Some(OpenPicker::Tags { picker, .. }) => Some((*picker).into()),
            Some(OpenPicker::CardTargets { .. }) => Some(Picker::CardTargets),
            None => None,
        }
    }

    /// Whether the open picker still holds what it opened on, which keeps its Save off. True with no picker open.
    #[must_use]
    pub fn picker_unchanged(&self) -> bool {
        match &self.picker {
            Some(OpenPicker::Format { draft, .. }) => draft.is_unchanged(&self.values.format),
            Some(OpenPicker::Tags { picker, draft, .. }) => {
                draft.is_unchanged(self.tag_list(*picker))
            }
            Some(OpenPicker::CardTargets { draft }) => {
                draft.is_unchanged(&self.values.target_picks())
            }
            None => true,
        }
    }

    /// Whether the open picker's Back is asking before it throws a change away: the client shows [`Picker::discard_title`] with [`pickers::KEEP`] and [`pickers::DISCARD`].
    #[must_use]
    pub fn is_asking_discard(&self) -> bool {
        self.asking_discard && self.picker.is_some()
    }

    /// A row per card target, in the order they show.
    #[must_use]
    pub fn card_targets(&self) -> Vec<CardTargetRow> {
        CardTarget::ALL
            .into_iter()
            .map(|target| {
                let row =
                    CardTargetRow::new(target, self.values.target(target), self.values.format);
                if self.values.targets_off.contains(target.kind()) {
                    row.turned_off()
                } else {
                    row
                }
            })
            .collect()
    }

    /// The counts of Edit's deck for its card targets. Empty for a new deck, which has no cards.
    #[must_use]
    pub fn target_bars(&self) -> &[TargetBar] {
        &self.target_bars
    }

    /// The tags in `picker`'s field.
    #[must_use]
    pub fn tags(&self, picker: TagPicker) -> &[String] {
        self.tag_list(picker)
    }

    /// Whether the fields a deck needs hold text, which Save waits for. Only the name is
    /// required; every other field may stay empty. Whitespace alone doesn't count, since
    /// the name is trimmed before it is judged.
    #[must_use]
    pub fn is_filled(&self) -> bool {
        !self.values.name.trim().is_empty()
    }

    /// Whether the name's error line is showing, which turns Save off. A bad price leaves it on:
    /// pressing it brings the price's line into view ([`Effect::ShowPriceError`]).
    #[must_use]
    pub fn submit_held(&self) -> bool {
        self.name_error.is_some()
    }

    /// Whether a save is out, which turns Back and Save off.
    #[must_use]
    pub fn is_saving(&self) -> bool {
        self.saving
    }

    /// Whether Edit's form differs from the deck as saved. Create counts as changed.
    #[must_use]
    pub fn has_changes(&self) -> bool {
        match self.mode {
            Mode::Create => true,
            Mode::Edit(_) => self.edit_request().is_some(),
        }
    }

    /// Whether leaving now would lose something: the form differs from the deck as saved (Create: from the form as it opened), or the open picker holds a pick not yet kept. False while Edit's deck loads or failed to load, and once a save went through.
    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        if self.status != Status::Ready {
            return false;
        }
        let changed = match self.mode {
            Mode::Create => self.values != self.saved,
            Mode::Edit(_) => self.edit_request().is_some(),
        };
        changed || !self.picker_unchanged()
    }

    /// The save button's text, or `None` when it hides: Edit with nothing changed.
    #[must_use]
    pub fn save_label(&self) -> Option<&'static str> {
        if !self.has_changes() {
            None
        } else if self.saving {
            Some(SAVING)
        } else {
            Some(SAVE)
        }
    }

    fn load(&mut self, open: Open) -> Vec<Effect> {
        match open {
            Open::Create { seed } => {
                self.mode = Mode::Create;
                self.status = Status::Ready;
                let mut effects = vec![Effect::OfferHint(self.mode.hint())];
                if let Some(card) = seed {
                    self.values.format = Some(Format::Commander);
                    self.searches
                        .commander
                        .display
                        .clone_from(&card.scryfall_data.name);
                    effects.extend(find_partner(&card));
                    self.values.commander = Some(*card);
                }
                self.saved = self.values.clone();
                effects
            }
            Open::Edit(deck_id) => {
                self.mode = Mode::Edit(deck_id);
                self.status = Status::Loading;
                let ticket = self.request(Request::Deck);
                vec![
                    Effect::OfferHint(self.mode.hint()),
                    Effect::FetchDeck { ticket, deck_id },
                ]
            }
        }
    }

    /// Fetches Edit's deck again if its load failed. Does nothing otherwise.
    fn retry(&mut self) -> Vec<Effect> {
        let (Mode::Edit(deck_id), Status::Failed) = (self.mode, self.status) else {
            return Vec::new();
        };
        self.status = Status::Loading;
        let ticket = self.request(Request::Deck);
        vec![Effect::FetchDeck { ticket, deck_id }]
    }

    fn loaded(&mut self, ticket: Ticket, profile: &DeckProfile) -> Vec<Effect> {
        if self.take(ticket) != Some(Request::Deck) {
            return Vec::new();
        }
        let loaded = FormValues::saved(profile);
        self.values = FormValues {
            commander: self.values.commander.take(),
            partner: self.values.partner.take(),
            background: self.values.background.take(),
            signature_spell: self.values.signature_spell.take(),
            ..loaded.clone()
        };
        self.saved = FormValues {
            commander: self.saved.commander.take(),
            partner: self.saved.partner.take(),
            background: self.saved.background.take(),
            signature_spell: self.saved.signature_spell.take(),
            ..loaded
        };
        self.unread.clear();
        self.applied_seed = deck::seed_oracle_tags(&profile.tags);
        self.check_name();
        self.filters_on();
        let ids = [
            (Slot::Commander, profile.commander_id),
            (Slot::Partner, profile.partner_commander_id),
            (Slot::Background, profile.background_id),
            (Slot::SignatureSpell, profile.signature_spell_id),
        ];
        let fetches = ids
            .into_iter()
            .filter_map(|(slot, id)| id.map(|card_id| (slot, card_id)))
            .map(|(slot, card_id)| Effect::FetchCard {
                ticket: self.request(Request::Card(slot, card_id)),
                slot,
                card_id,
            })
            .collect();
        self.ready_once_cards_are_in();
        fetches
    }

    /// Draws the form once no command-zone card is still on its way, so a
    /// saved commander never shows as empty first.
    fn ready_once_cards_are_in(&mut self) {
        let card_out = self
            .waiting
            .iter()
            .any(|(_, request)| matches!(request, Request::Card(..)));
        if !card_out {
            self.status = Status::Ready;
        }
    }

    fn card_loaded(&mut self, ticket: Ticket, card: Card) -> Vec<Effect> {
        let Some(Request::Card(slot, _)) = self.take(ticket) else {
            return Vec::new();
        };
        *self.saved.slot_mut(slot) = Some(card.clone());
        self.searches
            .get_mut(slot)
            .display
            .clone_from(&card.scryfall_data.name);
        if slot == Slot::Commander {
            let cascade = self.values.set_commander(Some(card));
            self.apply(&cascade);
        } else {
            *self.values.slot_mut(slot) = Some(card);
        }
        self.ready_once_cards_are_in();
        Vec::new()
    }

    /// Settles a request that found no deck: the deck list takes the form's place.
    fn gone(&mut self, ticket: Ticket) -> Vec<Effect> {
        self.failed(ticket);
        vec![Effect::Replace(Destination::DeckList)]
    }

    fn failed(&mut self, ticket: Ticket) {
        if let Some(slot) = self.searches.holding(ticket) {
            let search = self.searches.get_mut(slot);
            search.waiting = None;
            search.searching = false;
            search.open = false;
            return;
        }
        match self.take(ticket) {
            Some(Request::Deck) => self.status = Status::Failed,
            Some(Request::Save) => self.saving = false,
            Some(Request::Card(slot, id)) => {
                self.unread.push(UnreadCard {
                    slot,
                    id,
                    picked_over: false,
                });
                self.ready_once_cards_are_in();
            }
            None => {}
        }
    }

    /// Takes the name as typed and checks it.
    fn set_name(&mut self, name: String) -> Vec<Effect> {
        self.values.name = name;
        self.check_name();
        Vec::new()
    }

    /// The save holding `ticket` was turned down as a name the user already has: the name field's line says so, and the save settles as a failure.
    fn name_taken(&mut self, ticket: Ticket) {
        if self.waiting.contains(&(ticket, Request::Save)) {
            self.name_touched = true;
            self.name_error = Some(NAME_TAKEN.to_owned());
        }
        self.failed(ticket);
    }

    /// The form fields with no request or toast behind them.
    fn field(&mut self, action: Action) {
        match action {
            Action::TogglePowerLevel(level) => {
                self.values.power_level = (self.values.power_level != Some(level)).then_some(level);
            }
            Action::ClearPowerLevel => self.values.power_level = None,
            Action::OpenCardTargets => self.open_picker(Picker::CardTargets),
            Action::StepTarget(target, step) => {
                let stepped = target.step(self.values.target(target), self.values.format, step);
                *self.values.target_mut(target) = Some(stepped);
            }
            Action::ClearTarget(target) => *self.values.target_mut(target) = None,
            Action::ToggleTarget(target) => self.values.targets_off.toggle(target.kind()),
            Action::TypePrice(text) => {
                self.values.price_text = text.chars().filter(|&c| form::price_char(c)).collect();
                self.price_error = self
                    .price_error
                    .and_then(|_| form::price_error(&self.values.price_text));
            }
            Action::LeavePrice => self.mark_price(),
            Action::ClearPrice => {
                self.values.price_text.clear();
                self.price_error = None;
            }
            Action::PickCurrency(currency) => self.values.currency = currency,
            Action::ToggleOtherTag(tag) => {
                let tags = &mut self.values.other_tags;
                if let Some(at) = tags.iter().position(|t| *t == tag) {
                    tags.remove(at);
                } else {
                    tags.push(tag);
                }
            }
            Action::ClearOtherTags => self.values.other_tags.clear(),
            Action::Load(_)
            | Action::Retry
            | Action::Loaded { .. }
            | Action::CountCards(_)
            | Action::CardLoaded { .. }
            | Action::Failed { .. }
            | Action::NameTaken { .. }
            | Action::Gone { .. }
            | Action::Catalog(_)
            | Action::SetName(_)
            | Action::ClearFormat
            | Action::Type { .. }
            | Action::TapInput(_)
            | Action::ClearSearch(_)
            | Action::ClearSlot(_)
            | Action::ToggleFilter(_)
            | Action::PickResult { .. }
            | Action::PickSwiped { .. }
            | Action::Debounced { .. }
            | Action::Searched { .. }
            | Action::PartnerSearched { .. }
            | Action::OpenPicker(_)
            | Action::TapFormat(_)
            | Action::ToggleTag { .. }
            | Action::RemoveTag { .. }
            | Action::ClearTags(_)
            | Action::AdoptOracleTag(_)
            | Action::SavePicker
            | Action::BackPicker
            | Action::KeepPicker
            | Action::DiscardPicker
            | Action::Save
            | Action::Created { .. }
            | Action::Updated { .. }
            | Action::Back => {}
        }
    }

    /// The tag fields and the tag pickers' chips.
    fn tag(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::ToggleTag { picker, slug } => {
                match picker.toggle(self.tags_mut(picker), &slug) {
                    Tapped::AtCap => vec![Effect::Toast(picker.cap_toast())],
                    Tapped::Added | Tapped::Removed => Vec::new(),
                }
            }
            Action::RemoveTag { picker, slug } => {
                self.tags_mut(picker).retain(|s| *s != slug);
                Vec::new()
            }
            Action::ClearTags(picker) => {
                self.tags_mut(picker).clear();
                Vec::new()
            }
            Action::AdoptOracleTag(slug) => {
                let adopted = pickers::adopt_oracle_tag(&mut self.values.oracle_tags, slug);
                vec![Effect::Toast(adopted.toast())]
            }
            Action::Load(_)
            | Action::Retry
            | Action::Loaded { .. }
            | Action::CountCards(_)
            | Action::CardLoaded { .. }
            | Action::Failed { .. }
            | Action::NameTaken { .. }
            | Action::Gone { .. }
            | Action::Catalog(_)
            | Action::SetName(_)
            | Action::ClearFormat
            | Action::Type { .. }
            | Action::TapInput(_)
            | Action::ClearSearch(_)
            | Action::ClearSlot(_)
            | Action::ToggleFilter(_)
            | Action::PickResult { .. }
            | Action::PickSwiped { .. }
            | Action::Debounced { .. }
            | Action::Searched { .. }
            | Action::PartnerSearched { .. }
            | Action::TogglePowerLevel(_)
            | Action::ClearPowerLevel
            | Action::OpenCardTargets
            | Action::StepTarget(..)
            | Action::ClearTarget(_)
            | Action::ToggleTarget(_)
            | Action::TypePrice(_)
            | Action::LeavePrice
            | Action::ClearPrice
            | Action::PickCurrency(_)
            | Action::ToggleOtherTag(_)
            | Action::ClearOtherTags
            | Action::OpenPicker(_)
            | Action::TapFormat(_)
            | Action::SavePicker
            | Action::BackPicker
            | Action::KeepPicker
            | Action::DiscardPicker
            | Action::Save
            | Action::Created { .. }
            | Action::Updated { .. }
            | Action::Back => Vec::new(),
        }
    }

    /// The command-zone inputs, chips and picks.
    fn command_zone(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Type { slot, text } => {
                // Typing over a picked card lets it go, so Save never sends a card the box no
                // longer shows.
                if self.values.slot(slot).is_some() {
                    self.empty_slot(slot);
                }
                let search = self.searches.get_mut(slot);
                search.display.clone_from(&text);
                search.query = text;
                self.query_changed(slot)
            }
            Action::TapInput(slot) => {
                let search = self.searches.get_mut(slot);
                search.query.clear();
                search.display.clear();
                self.empty_slot(slot);
                self.query_changed(slot)
            }
            Action::ClearSearch(slot) => {
                let search = self.searches.get_mut(slot);
                search.query.clear();
                search.display.clear();
                search.open = false;
                self.query_changed(slot)
            }
            Action::ClearSlot(slot) => {
                self.empty_slot(slot);
                let search = self.searches.get_mut(slot);
                search.display.clear();
                search.query.clear();
                search.open = false;
                self.query_changed(slot)
            }
            Action::ToggleFilter(slot) => {
                let search = self.searches.get_mut(slot);
                search.filter_on = !search.filter_on;
                Vec::new()
            }
            Action::PickResult { slot, card } => {
                self.searches.get_mut(slot).open = false;
                self.pick(slot, *card)
            }
            Action::PickSwiped { slot, card } => self.pick(slot, *card),
            Action::Load(_)
            | Action::Retry
            | Action::Loaded { .. }
            | Action::CountCards(_)
            | Action::CardLoaded { .. }
            | Action::Failed { .. }
            | Action::NameTaken { .. }
            | Action::Gone { .. }
            | Action::Catalog(_)
            | Action::SetName(_)
            | Action::ClearFormat
            | Action::Debounced { .. }
            | Action::Searched { .. }
            | Action::PartnerSearched { .. }
            | Action::TogglePowerLevel(_)
            | Action::ClearPowerLevel
            | Action::OpenCardTargets
            | Action::StepTarget(..)
            | Action::ClearTarget(_)
            | Action::ToggleTarget(_)
            | Action::TypePrice(_)
            | Action::LeavePrice
            | Action::ClearPrice
            | Action::PickCurrency(_)
            | Action::ToggleOtherTag(_)
            | Action::ClearOtherTags
            | Action::OpenPicker(_)
            | Action::TapFormat(_)
            | Action::ToggleTag { .. }
            | Action::RemoveTag { .. }
            | Action::ClearTags(_)
            | Action::AdoptOracleTag(_)
            | Action::SavePicker
            | Action::BackPicker
            | Action::KeepPicker
            | Action::DiscardPicker
            | Action::Save
            | Action::Created { .. }
            | Action::Updated { .. }
            | Action::Back => Vec::new(),
        }
    }

    /// Fills `slot` with `card`. A "Partner with" commander starts the search for its partner.
    fn pick(&mut self, slot: Slot, card: Card) -> Vec<Effect> {
        self.searches
            .get_mut(slot)
            .display
            .clone_from(&card.scryfall_data.name);
        if slot != Slot::Commander {
            *self.values.slot_mut(slot) = Some(card);
            self.picked_over(slot);
            return Vec::new();
        }
        let find = find_partner(&card);
        self.unread_commander_goes(Some(card.scryfall_data.id));
        self.picked_over(slot);
        let cascade = self.values.set_commander(Some(card));
        self.apply(&cascade);
        find.into_iter().collect()
    }

    /// The card in `slot` that failed to load, if one did.
    fn unread(&self, slot: Slot) -> Option<UnreadCard> {
        self.unread.iter().find(|card| card.slot == slot).copied()
    }

    /// Marks `slot`'s unread card as replaced by a pick. A pick made in another format doesn't
    /// count: going back to the saved format puts that format's own command zone back.
    fn picked_over(&mut self, slot: Slot) {
        if self.values.format != self.saved.format {
            return;
        }
        for card in &mut self.unread {
            card.picked_over |= card.slot == slot;
        }
    }

    /// Clears the partner and background of a commander that failed to load, unless `next` is that
    /// commander. [`FormValues::set_commander`] can't: to it, the empty slot had no commander.
    fn unread_commander_goes(&mut self, next: Option<Uuid>) {
        let goes = self.values.commander.is_none()
            && self
                .unread(Slot::Commander)
                .is_some_and(|commander| next != Some(commander.id));
        if !goes {
            return;
        }
        self.values.partner = None;
        self.values.background = None;
        self.apply(&Cascade {
            cleared: Vec::new(),
            reset: vec![Slot::Partner, Slot::Background],
            filters_on: false,
        });
    }

    /// Whether the form's commander is another than the deck's, or none where the deck's was
    /// taken off.
    fn commander_changed(&self) -> bool {
        let id = |card: &Card| card.scryfall_data.id;
        let now = self.values.commander.as_ref().map(id);
        match self.unread(Slot::Commander) {
            Some(unread) => now.map_or(unread.picked_over, |now| now != unread.id),
            None => now != self.saved.commander.as_ref().map(id),
        }
    }

    /// Whether a save takes `card` off the deck: its field is empty because of a change made here,
    /// not only because the card failed to load.
    fn unread_goes(&self, card: UnreadCard) -> bool {
        let is_mate = matches!(card.slot, Slot::Partner | Slot::Background);
        self.values.slot(card.slot).is_none()
            && (card.picked_over
                || self.values.format != self.saved.format
                || (is_mate && self.commander_changed()))
    }

    /// Edit's request: what differs from the deck as saved, with the unread cards that go. `None`
    /// when nothing does.
    fn edit_request(&self) -> Option<HttpUpdateDeckProfile> {
        let mut request = self.values.update_request(&self.saved);
        for card in &self.unread {
            if !self.unread_goes(*card) {
                continue;
            }
            let request = request.get_or_insert_with(|| HttpUpdateDeckProfile::builder().build());
            let field = match card.slot {
                Slot::Commander => &mut request.commander_id,
                Slot::Partner => &mut request.partner_commander_id,
                Slot::Background => &mut request.background_id,
                Slot::SignatureSpell => &mut request.signature_spell_id,
            };
            *field = Patch::Set(None);
        }
        request
    }

    /// Lands the typeahead results for the search holding `ticket`. With its Filter on, Commander lists no card banned in the format, and Partner only the cards the commander can pair with.
    fn searched(&mut self, ticket: Ticket, cards: Vec<Card>) {
        let Some(slot) = self.searches.holding(ticket) else {
            return;
        };
        let cards = match (slot, &self.values.commander, self.values.format) {
            _ if !self.searches.get(slot).filter_on => cards,
            (Slot::Commander, _, Some(format)) => form::legal_commanders(format, cards),
            (Slot::Partner, Some(commander), _) => form::legal_partners(commander, cards),
            _ => cards,
        };
        let search = self.searches.get_mut(slot);
        search.waiting = None;
        search.searching = false;
        search.open = true;
        search.results = cards;
    }

    /// Fills the partner a search found, or holds it while a save is out.
    fn partner_searched(&mut self, reply: FoundPartner) -> Vec<Effect> {
        if self.saving {
            self.held_partner = Some(reply);
            return Vec::new();
        }
        let found = match pickers::partner_autofill(
            &reply.cards,
            &reply.mate,
            reply.picked,
            self.values.commander.as_ref(),
            self.values.partner.as_ref(),
        ) {
            PartnerAutofill::Fill(found) => found.clone(),
            PartnerAutofill::NoMatch | PartnerAutofill::Stale => return Vec::new(),
        };
        let name = found.scryfall_data.name.clone();
        self.searches.partner.display.clone_from(&name);
        self.values.partner = Some(found);
        self.picked_over(Slot::Partner);
        vec![Effect::Toast(pickers::partner_found_toast(&name))]
    }

    /// Fills the partner held back during a save, once no save is out.
    fn land_held_partner(&mut self) -> Vec<Effect> {
        if self.saving {
            return Vec::new();
        }
        self.held_partner
            .take()
            .map_or_else(Vec::new, |reply| self.partner_searched(reply))
    }

    /// Empties `slot`'s card; the commander goes with its knock-on clears.
    fn empty_slot(&mut self, slot: Slot) {
        if slot == Slot::Commander {
            let cascade = self.values.set_commander(None);
            self.apply(&cascade);
        } else {
            *self.values.slot_mut(slot) = None;
        }
    }

    /// Starts or drops `slot`'s search after its text changed. Text shorter than the slot's minimum closes the results; longer text shows ghost result chips while the debounce runs.
    fn query_changed(&mut self, slot: Slot) -> Vec<Effect> {
        let ticket = self.tickets.next_ticket();
        let search = self.searches.get_mut(slot);
        if search.query.chars().count() < slot.min_chars() {
            search.waiting = None;
            search.open = false;
            search.searching = false;
            return Vec::new();
        }
        search.waiting = Some(ticket);
        search.searching = true;
        search.open = true;
        vec![Effect::Debounce {
            ticket,
            wait: timing::COMMAND_ZONE_SEARCH_DEBOUNCE,
        }]
    }

    /// Sends the search for the debounce holding `ticket`, with the Filter, format and commander as they are now.
    fn debounced(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(slot) = self.searches.holding(ticket) else {
            return Vec::new();
        };
        let search = self.searches.get(slot);
        let Ok(query) = form::search_query(
            slot,
            &search.query,
            search.filter_on,
            self.values.format,
            self.values.commander.as_ref(),
        ) else {
            return Vec::new();
        };
        vec![Effect::SearchCards {
            ticket,
            query: Box::new(query),
        }]
    }

    /// Picks or clears the format, emptying each slot the change clears. The command zone the
    /// old format had is kept for it, and a format this form left before gets its own back.
    fn set_format(&mut self, format: Option<Format>) {
        let zone = self.zone_snapshot();
        self.left_zones.leave(self.values.format, format, || zone);
        let cascade = match format {
            Some(format) => self.values.pick_format(format),
            None => self.values.clear_format(),
        };
        self.apply(&cascade);
        self.unread_commander_goes(None);
        if let Some(zone) = self.left_zones.back(format) {
            self.restore_zone(zone);
        }
    }

    /// The command zone and what its fields show, with the card targets.
    fn zone_snapshot(&self) -> ZoneSnapshot {
        ZoneSnapshot {
            targets: self.values.target_counts(),
            commander: self.values.commander.clone(),
            commander_display: self.searches.commander.display.clone(),
            partner: self.values.partner.clone(),
            partner_field: self.searches.partner.field(),
            background: self.values.background.clone(),
            background_field: self.searches.background.field(),
            signature_spell: self.values.signature_spell.clone(),
            signature_spell_display: self.searches.signature_spell.display.clone(),
        }
    }

    /// Puts the command zone in `zone` back, with what its fields showed. The card targets stay as
    /// the format change left it.
    fn restore_zone(&mut self, zone: ZoneSnapshot) {
        let ZoneSnapshot {
            targets: _,
            commander,
            commander_display,
            partner,
            partner_field,
            background,
            background_field,
            signature_spell,
            signature_spell_display,
        } = zone;
        self.values.commander = commander;
        self.searches.commander.display = commander_display;
        self.values.partner = partner;
        self.searches.partner.set_field(partner_field);
        self.values.background = background;
        self.searches.background.set_field(background_field);
        self.values.signature_spell = signature_spell;
        self.searches.signature_spell.display = signature_spell_display;
    }

    /// Resets what the fields show for the slots a knock-on clear emptied.
    fn apply(&mut self, cascade: &Cascade) {
        for &slot in &cascade.cleared {
            self.searches.get_mut(slot).display.clear();
        }
        for &slot in &cascade.reset {
            let search = self.searches.get_mut(slot);
            search.display.clear();
            search.query.clear();
            search.open = false;
            let _short_query_starts_nothing = self.query_changed(slot);
        }
        if cascade.filters_on {
            self.filters_on();
        }
    }

    /// Turns every Filter back on, as any format change does.
    fn filters_on(&mut self) {
        for slot in Slot::ALL {
            self.searches.get_mut(slot).filter_on = true;
        }
    }

    /// Marks the price box if its text is not a number.
    fn mark_price(&mut self) {
        self.price_error = form::price_error(&self.values.price_text);
    }

    fn check_name(&mut self) {
        if !self.values.name.is_empty() {
            self.name_touched = true;
        }
        if self.name_touched {
            self.name_error = name_error(&self.values.name);
        }
    }

    fn tag_list(&self, picker: TagPicker) -> &Vec<String> {
        match picker {
            TagPicker::DeckTags => &self.values.tags,
            TagPicker::OracleTags => &self.values.oracle_tags,
        }
    }

    fn tags_mut(&mut self, picker: TagPicker) -> &mut Vec<String> {
        match picker {
            TagPicker::DeckTags => &mut self.values.tags,
            TagPicker::OracleTags => &mut self.values.oracle_tags,
        }
    }

    fn open_picker(&mut self, picker: Picker) {
        self.asking_discard = false;
        self.picker = Some(match picker {
            Picker::Format => OpenPicker::Format {
                draft: Draft::format(self.values.format),
                zone: Box::new(self.zone_snapshot()),
            },
            Picker::DeckTags => self.tag_draft(TagPicker::DeckTags),
            Picker::OracleTags => self.tag_draft(TagPicker::OracleTags),
            Picker::CardTargets => OpenPicker::CardTargets {
                draft: Draft::card_targets(self.values.target_picks()),
            },
        });
    }

    fn tag_draft(&self, picker: TagPicker) -> OpenPicker {
        OpenPicker::Tags {
            picker,
            draft: Draft::tags(picker, self.tags(picker).to_vec()),
            oracle_tags: self.values.oracle_tags.clone(),
            applied_seed: self.applied_seed.clone(),
        }
    }

    fn save_picker(&mut self) -> Vec<Effect> {
        self.asking_discard = false;
        match self.picker.take() {
            Some(OpenPicker::Tags {
                picker: TagPicker::DeckTags,
                ..
            }) => self.reseed(),
            Some(_) | None => Vec::new(),
        }
    }

    /// Asks before Back throws a change away; with none, puts back what the picker opened on.
    fn back_picker(&mut self) -> Vec<Effect> {
        if self.picker.is_some() && !self.picker_unchanged() {
            self.asking_discard = true;
            return Vec::new();
        }
        self.revert_picker()
    }

    /// Stops asking; the picker stays open with its picks.
    fn keep_picker(&mut self) -> Vec<Effect> {
        self.asking_discard = false;
        Vec::new()
    }

    /// Puts back what the open picker opened on and closes it, so the form compares equal to how it stood before. The format picker also puts back the card targets its picks moved and the command zone its picks cleared, which a pick and a pick back can leave changed under the same format; a tag picker puts back the oracle tags and their seed as well.
    fn revert_picker(&mut self) -> Vec<Effect> {
        self.asking_discard = false;
        match self.picker.take() {
            Some(OpenPicker::Format { draft, zone }) => {
                let ZoneSnapshot {
                    targets,
                    commander,
                    commander_display,
                    partner,
                    partner_field,
                    background,
                    background_field,
                    signature_spell,
                    signature_spell_display,
                } = *zone;
                self.values.format = draft.into_snapshot();
                self.values.set_target_counts(targets);
                self.values.commander = commander;
                self.searches.commander.display = commander_display;
                self.values.partner = partner;
                self.searches.partner.set_field(partner_field);
                self.values.background = background;
                self.searches.background.set_field(background_field);
                self.values.signature_spell = signature_spell;
                self.searches.signature_spell.display = signature_spell_display;
                self.filters_on();
                Vec::new()
            }
            Some(OpenPicker::Tags {
                picker,
                draft,
                oracle_tags,
                applied_seed,
            }) => {
                *self.tags_mut(picker) = draft.into_snapshot();
                self.values.oracle_tags = oracle_tags;
                self.applied_seed = applied_seed;
                Vec::new()
            }
            Some(OpenPicker::CardTargets { draft }) => {
                self.values.set_target_picks(draft.into_snapshot());
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    /// Swaps the oracle tags the deck tags seeded last for the ones they seed now, keeping manual picks, and says so when any were added.
    fn reseed(&mut self) -> Vec<Effect> {
        let seed = deck::seed_oracle_tags_from_catalog(&self.values.tags, &self.catalog);
        let (tags, added) =
            form::reseed_oracle_tags(&self.values.oracle_tags, &self.applied_seed, &seed);
        self.values.oracle_tags = tags;
        self.applied_seed = seed;
        if added {
            vec![Effect::Toast(Toast::normal(
                ToastKind::Info,
                ORACLE_TAGS_SEEDED,
            ))]
        } else {
            Vec::new()
        }
    }

    /// The edit holding `ticket` went through: the form counts as saved, and its deck opens unless
    /// a partner found meanwhile still has to be saved.
    fn updated(&mut self, ticket: Ticket) -> Vec<Effect> {
        if self.take(ticket) != Some(Request::Save) {
            return Vec::new();
        }
        self.saving = false;
        self.saved = self.values.clone();
        self.unread.clear();
        if let Some(effects) = self.save_held_partner() {
            return effects;
        }
        match self.mode {
            Mode::Edit(deck_id) => vec![Effect::Navigate(Destination::Deck(deck_id))],
            Mode::Create => self.open_made().unwrap_or_default(),
        }
    }

    /// Fills the partner found during the save that just went through and saves it. `None` when
    /// there is none to fill.
    fn save_held_partner(&mut self) -> Option<Vec<Effect>> {
        let mut effects = self.land_held_partner();
        if effects.is_empty() {
            return None;
        }
        effects.extend(self.save());
        Some(effects)
    }

    /// Puts the deck Create already made in the form's place. `None` before there is one.
    fn open_made(&self) -> Option<Vec<Effect>> {
        let deck_id = self.made?;
        Some(vec![Effect::Replace(Destination::Deck(deck_id))])
    }

    /// The create holding `ticket` went through as the deck `deck_id`: the new deck takes the
    /// form's place, once a partner found meanwhile is saved to it.
    fn created(&mut self, ticket: Ticket, deck_id: Uuid) -> Vec<Effect> {
        if self.take(ticket) != Some(Request::Save) {
            return Vec::new();
        }
        self.saved = self.values.clone();
        self.create_id.landed();
        if self.held_partner.is_some() {
            self.saving = false;
            self.made = Some(deck_id);
            if let Some(effects) = self.save_held_partner() {
                return effects;
            }
            self.saving = true;
        }
        vec![Effect::Replace(Destination::Deck(deck_id))]
    }

    /// Sends the form, unless its name or price is bad: those are marked and nothing goes out.
    fn save(&mut self) -> Vec<Effect> {
        if self.saving || self.status != Status::Ready {
            return Vec::new();
        }
        self.mark_price();
        let held = if self.price_error.is_some() {
            vec![Effect::ShowPriceError]
        } else {
            Vec::new()
        };
        if !self.is_filled() {
            return held;
        }
        if let Some(error) = name_error(&self.values.name) {
            self.name_error = Some(error);
            return held;
        }
        if self.price_error.is_some() {
            return held;
        }
        self.saving = true;
        let saved_deck = match self.mode {
            Mode::Create => self.made,
            Mode::Edit(deck_id) => Some(deck_id),
        };
        match saved_deck {
            None => {
                let mut request = Box::new(self.values.create_request());
                request.id = Some(self.create_id.id_for((*request).clone(), Uuid::new_v4));
                let ticket = self.request(Request::Save);
                vec![Effect::CreateDeck { ticket, request }]
            }
            Some(deck_id) => {
                let Some(request) = self.edit_request() else {
                    self.saving = false;
                    if let Some(effects) = self.open_made() {
                        return effects;
                    }
                    return vec![Effect::Toast(Toast::normal(ToastKind::Error, NO_CHANGES))];
                };
                let ticket = self.request(Request::Save);
                vec![Effect::UpdateDeck {
                    ticket,
                    deck_id,
                    request: Box::new(request),
                }]
            }
        }
    }

    /// Takes a ticket for `request` and puts it on the waiting list.
    fn request(&mut self, request: Request) -> Ticket {
        let ticket = self.tickets.next_ticket();
        self.waiting.push((ticket, request));
        ticket
    }

    /// Takes the request holding `ticket` off the waiting list, if it is there.
    fn take(&mut self, ticket: Ticket) -> Option<Request> {
        let at = self.waiting.iter().position(|(t, _)| *t == ticket)?;
        Some(self.waiting.remove(at).1)
    }
}

/// The line under a deck name the validator turns down, in the app's words
/// rather than the validator's.
#[must_use]
pub fn name_message(error: &InvalidDeckname) -> String {
    match error {
        InvalidDeckname::TooShort => "Deck name is required".to_owned(),
        InvalidDeckname::TooLong => format!(
            "Deck names are 1 to {} characters",
            deck::deck_name::MAX_LENGTH
        ),
        InvalidDeckname::BadWord => "Pick a different name".to_owned(),
    }
}

/// [`DeckName::new`]'s verdict on `raw` as the line under a deck name field
/// ([`name_message`]), or `None` when it is a deck name. Create, Edit and
/// Clone all judge a name with it.
#[must_use]
pub fn name_error(raw: &str) -> Option<String> {
    DeckName::new(raw).err().map(|e| name_message(&e))
}
