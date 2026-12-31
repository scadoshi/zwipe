//! The deck view: one deck's profile, its sections and stats, the warnings with their fixes, and the deck's action buttons with their dialogs and requests.
//!
//! The client keeps a [`State`] while the screen is up and sends [`Action::Load`] with the deck's id when it opens or the id changes. Which sections show, the Budget figures, the share link and the clone prefill come from [`crate::deck::view`], the fixes from [`crate::deck::warning`] and the buy links from [`crate::buy`]. Which sections are open, the dialogs' visibility and the clone name being typed stay in the client.

#[cfg(test)]
mod tests;

use std::mem;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::{Deck, DeckEntry, DeckProfile, DeckWarning};
use zwipe_core::domain::user::hints::OneTimeHint;

use crate::buy;
use crate::deck::targets;
use crate::deck::view::{self, Done};
use crate::deck::warning::{self, Fix};
use crate::generation::{Generation, Ticket};
use crate::screens::deck_form;
use crate::stores::undo::UndoAction;
use crate::toast::{Line, Toast, keep_one};
use crate::write_id::WriteId;

/// The screen's title.
pub const TITLE: &str = "Deck";

/// The line in place of the deck when its profile failed to load.
pub const LOAD_FAILED: &str = "Couldn't load deck";

/// The button that opens Edit deck.
pub const EDIT: &str = "Edit";

/// The button that opens the deck's cards.
pub const CARDS: &str = "Cards";

/// The button that closes the Share dialog.
pub const CLOSE: &str = "Close";

/// The button that closes the Clone, Clear skips and Delete dialogs without acting.
pub const CANCEL: &str = "Cancel";

/// The Clone dialog's name field label.
pub const CLONE_NAME_LABEL: &str = "New deck name";

/// The Clone dialog's button that clones.
pub const CLONE_SAVE: &str = "Clone";

/// The Clone dialog's button while the clone is on its way.
pub const CLONE_BUSY: &str = "Cloning…";

/// The Share dialog's line while the deck has a link.
pub const SHARE_SHARED: &str =
    "Anyone with the link can view it. Stopping ends this link for good.";

/// The Share dialog's line while the deck has no link.
pub const SHARE_UNSHARED: &str = "Anyone with the link can view it.";

/// The Share dialog's button that copies the live link.
pub const COPY_LINK: &str = "Copy link";

/// The Share dialog's button that disables the link.
pub const STOP_SHARE: &str = "Stop sharing";

/// The Share dialog's button that creates a link.
pub const CREATE_LINK: &str = "Create link";

/// The Clear skips dialog's line.
pub const CLEAR_SKIPS_BODY: &str =
    "Brings back every skipped and removed card now. This can't be undone.";

/// The Clear skips dialog's button that clears.
pub const CLEAR_SKIPS: &str = "Clear skips";

/// The Delete dialog's line, naming the deck: "Delete Krenko? This can't be undone." Before the profile loads it reads "this deck".
#[must_use]
pub fn delete_body(name: Option<&str>) -> String {
    let deck = name.unwrap_or("this deck");
    format!("Delete {deck}? This can't be undone.")
}

/// The Delete dialog's button that deletes.
pub const DELETE: &str = "Delete";

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// The screen that opened the deck, from Back. The client knows it; the
    /// deck list when it doesn't.
    Back,
    /// The deck list, in place of a deleted or gone deck.
    DeckList,
    /// Edit deck for this deck.
    EditDeck(Uuid),
    /// The cards of this deck.
    DeckCards(Uuid),
    /// Add cards for this deck, from the below-minimum warning.
    AddCards(Uuid),
    /// The deck view for this deck, after a clone.
    Deck(Uuid),
}

/// The prefix the deck screen keeps its open role and tag chips under for Back (`components::KeptChips`).
pub const KEPT_CHIPS: &str = "deck";

/// One section under the profile, in the order [`State::sections`] lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    /// The card targets, a bar each.
    Targets,
    /// The price target and running prices, with the currency chips.
    Budget,
    /// Deck, oracle and other tags.
    Tags,
    /// The types, the roles with their draw odds, and the Oracle tags.
    Cards,
    /// Average mana value, curve and colors.
    Mana,
    /// The deck's warnings with their fixes.
    Warnings,
}

impl Section {
    /// Every section, top to bottom.
    pub const ALL: [Self; 6] = [
        Self::Targets,
        Self::Budget,
        Self::Tags,
        Self::Cards,
        Self::Mana,
        Self::Warnings,
    ];

    /// The section's title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Targets => "Targets",
            Self::Budget => "Budget",
            Self::Tags => "Tags",
            Self::Cards => "Cards",
            Self::Mana => "Mana",
            Self::Warnings => "Warnings",
        }
    }
}

/// One of the deck's actions in the head's more options menu. Buy sits there too, between
/// Share and Clone, opening the client's store dialog rather than a model dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoreItem {
    /// Opens Import.
    ImportCards,
    /// Opens Export, once the deck has a card.
    ExportCards,
    /// Opens the Clone dialog.
    CloneDeck,
    /// Opens the Share dialog.
    ShareDeck,
    /// Opens the Clear skips dialog.
    ClearSkips,
    /// Opens the Delete dialog.
    DeleteDeck,
}

impl MoreItem {
    /// Every item, top to bottom.
    pub const ALL: [Self; 6] = [
        Self::ShareDeck,
        Self::CloneDeck,
        Self::ImportCards,
        Self::ExportCards,
        Self::ClearSkips,
        Self::DeleteDeck,
    ];

    /// The item's button text. The menu is the deck's own, so an item names what it does and not
    /// what to.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::ImportCards => "Import",
            Self::ExportCards => "Export",
            Self::CloneDeck => "Clone",
            Self::ShareDeck => "Share",
            Self::ClearSkips => "Clear skips",
            Self::DeleteDeck => "Delete",
        }
    }

    /// The item's label in one word, as a button on the deck view itself.
    #[must_use]
    pub fn short_label(self) -> &'static str {
        match self {
            Self::ImportCards => "Import",
            Self::ExportCards => "Export",
            Self::CloneDeck => "Clone",
            Self::ShareDeck => "Share",
            Self::ClearSkips => "Clear",
            Self::DeleteDeck => "Delete",
        }
    }
}

/// A drawer over the deck view, for a task on the deck. The client keeps whether each is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Drawer {
    /// Import into the deck.
    Import,
    /// Export the deck as a decklist.
    Export,
}

/// A dialog over the deck view. The client keeps whether each is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialog {
    /// A name for the copy.
    Clone,
    /// Create, copy or stop the share link.
    Share,
    /// Confirms clearing the deck's skips.
    ClearSkips,
    /// Confirms deleting the deck.
    Delete,
}

impl Dialog {
    /// The dialog's title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Clone => "Clone deck",
            Self::Share => "Share deck",
            Self::ClearSkips => "Clear skips?",
            Self::Delete => "Delete deck?",
        }
    }
}

/// Where the profile fetch stands, for the client to pick what it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// The profile hasn't arrived: the profile and stats skeletons.
    Loading,
    /// The profile failed: [`LOAD_FAILED`].
    Failed,
    /// The profile is in: the profile card and the sections.
    Loaded,
}

/// What a user does on the deck view, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Fetches this deck's profile and cards, as the screen does when it opens or its deck id changes. What shows stays until the replies replace it, and replies to requests for the deck shown before are dropped.
    Load(Uuid),
    /// Tries a failed load again, from Retry or the connection coming back: the skeletons show while the fetches are out. Does nothing unless the profile or the deck failed.
    Retry,
    /// Reads the deck again, keeping the page's own requests.
    Refresh,
    /// The profile arrived for the fetch holding `ticket`.
    ProfileLoaded {
        /// The ticket from the [`Effect::FetchProfile`] this answers.
        ticket: Ticket,
        /// The deck's profile.
        profile: Box<DeckProfile>,
    },
    /// The full deck arrived for the fetch holding `ticket`.
    DeckLoaded {
        /// The ticket from the [`Effect::FetchDeck`] this answers.
        ticket: Ticket,
        /// The deck with its entries, warnings and command-zone cards.
        deck: Box<Deck>,
    },
    /// The deck as another screen edited it (its Cards over the Profile): it replaces the deck
    /// shown, with no fetch, when it is the same deck. A fetch of a loaded deck still out then
    /// is older than the edit, and its reply is dropped with [`Effect::DeckOvertaken`].
    DeckEdited(Box<Deck>),
    /// The deck and commander card this view last showed, kept by the client while another
    /// screen was up: sent as the view opens, before or after [`Action::Load`], it shows them at
    /// once, profile included, while the Load's fetches are out, and their replies replace it.
    /// Ignored for another deck than the one loading, or once anything of it has landed.
    Seeded {
        /// The deck as last shown, its profile with it.
        deck: Box<Deck>,
        /// The commander's card as last shown.
        commander: Option<Box<Card>>,
    },
    /// The commander's card arrived for the fetch holding `ticket`.
    CommanderLoaded {
        /// The ticket from the [`Effect::FetchCommander`] this answers.
        ticket: Ticket,
        /// The commander's card.
        card: Box<Card>,
    },
    /// The request holding `ticket` failed. The client has already reported it, and raised its error toast unless the page says it.
    Failed {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// The request holding `ticket` found no deck: the server no longer has it. The client has already reported it and raised its toast.
    Gone {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// Picks the currency the Budget section's running prices read in.
    PickCurrency(PriceCurrency),
    /// Goes back to the deck list.
    Back,
    /// Opens Edit deck.
    Edit,
    /// Opens the deck's cards.
    Cards,
    /// Presses one of the deck's action buttons.
    More(MoreItem),
    /// Opens Add cards, the below-minimum warning's first fix.
    AddCards,
    /// Sets a card's quantity, a copy-limit warning's fix.
    SetQuantity {
        /// The card's printing id.
        card: Uuid,
        /// The quantity to set.
        quantity: i32,
    },
    /// Clears the commander, an invalid-commander warning's fix.
    ClearCommander,
    /// Takes a card out of the deck, a warning's fix.
    RemoveCard {
        /// The card's printing id.
        card: Uuid,
    },
    /// The quantity set by the request holding `ticket` went through.
    QuantitySet {
        /// The ticket from the [`Effect::SetQuantity`] this answers.
        ticket: Ticket,
    },
    /// The commander cleared by the request holding `ticket` went through.
    CommanderCleared {
        /// The ticket from the [`Effect::ClearCommander`] this answers.
        ticket: Ticket,
    },
    /// The card removal holding `ticket` went through.
    CardRemoved {
        /// The ticket from the [`Effect::RemoveCard`] this answers.
        ticket: Ticket,
    },
    /// Clones the deck under `name`, from the Clone dialog's Save. A name that trims to nothing does nothing.
    Clone {
        /// The name as typed.
        name: String,
    },
    /// The clone holding `ticket` went through as the deck with this id.
    Cloned {
        /// The ticket from the [`Effect::CloneDeck`] this answers.
        ticket: Ticket,
        /// The new deck's id.
        deck_id: Uuid,
    },
    /// Creates a share link, from the Share dialog.
    Share,
    /// A link made or removed on an earlier visit to the deck landed.
    LinkLanded {
        /// The deck the link is to.
        deck_id: Uuid,
        /// The deck's link, or `None` once it is removed.
        token: Option<Uuid>,
    },
    /// The share holding `ticket` went through with this link token.
    Shared {
        /// The ticket from the [`Effect::ShareDeck`] this answers.
        ticket: Ticket,
        /// The new link's token.
        token: Uuid,
    },
    /// Copies the live share link, from the Share dialog.
    CopyLink,
    /// Disables the share link, from the Share dialog.
    StopShare,
    /// The unshare holding `ticket` went through.
    Unshared {
        /// The ticket from the [`Effect::UnshareDeck`] this answers.
        ticket: Ticket,
    },
    /// Clears the deck's skips, from the Clear skips dialog.
    ClearSkips,
    /// The clear holding `ticket` went through.
    SkipsCleared {
        /// The ticket from the [`Effect::ClearSkips`] this answers.
        ticket: Ticket,
    },
    /// Deletes the deck, from the Delete dialog.
    Delete,
    /// The delete holding `ticket` went through.
    Deleted {
        /// The ticket from the [`Effect::DeleteDeck`] this answers.
        ticket: Ticket,
    },
}

/// What an action asks the client to do, in the order it should do it.
///
/// Every request carries its own [`Ticket`] and answers with its success action or [`Action::Failed`] carrying it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Fetches the deck's profile; answers with [`Action::ProfileLoaded`].
    FetchProfile {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to fetch.
        deck_id: Uuid,
    },
    /// Fetches the full deck; answers with [`Action::DeckLoaded`].
    FetchDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to fetch.
        deck_id: Uuid,
    },
    /// The deck that arrived is older than an edit made here and was dropped: send
    /// [`Action::Refresh`] once every change is saved.
    DeckOvertaken,
    /// Fetches the commander's card; answers with [`Action::CommanderLoaded`].
    FetchCommander {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The commander's printing id.
        card: Uuid,
    },
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Pushes `action` onto deck `deck_id`'s undo log, which the deck cards view's Undo walks.
    RecordUndo {
        /// The deck the change was made to.
        deck_id: Uuid,
        /// What its undo needs.
        action: Box<UndoAction>,
    },
    /// Sets a card's quantity; answers with [`Action::QuantitySet`].
    SetQuantity {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck holding the card.
        deck_id: Uuid,
        /// The card's printing id.
        card: Uuid,
        /// The quantity to set.
        quantity: i32,
    },
    /// Clears the deck's commander with [`Slot::Commander`](crate::deck::command_zone::Slot::Commander)'s update request; answers with [`Action::CommanderCleared`].
    ClearCommander {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to update.
        deck_id: Uuid,
    },
    /// Takes a card out of the deck; answers with [`Action::CardRemoved`].
    RemoveCard {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck holding the card.
        deck_id: Uuid,
        /// The card's printing id.
        card: Uuid,
    },
    /// Clones the deck; answers with [`Action::Cloned`].
    CloneDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to clone.
        deck_id: Uuid,
        /// The copy's name, trimmed.
        name: String,
        /// The copy's deck id, the same for a Save of the same name after a failure.
        id: Uuid,
    },
    /// Creates a share link; answers with [`Action::Shared`].
    ShareDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to share.
        deck_id: Uuid,
    },
    /// Disables the share link; answers with [`Action::Unshared`].
    UnshareDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to stop sharing.
        deck_id: Uuid,
    },
    /// Clears the deck's skips; answers with [`Action::SkipsCleared`]. A client that buffers skips sends them first, so they clear too.
    ClearSkips {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to clear.
        deck_id: Uuid,
    },
    /// Deletes the deck; answers with [`Action::Deleted`].
    DeleteDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to delete.
        deck_id: Uuid,
    },
    /// Copies `text` to the clipboard, then raises `done`. A client whose copy fails raises its own toast instead.
    Copy {
        /// The text to copy.
        text: String,
        /// The toast once it is copied.
        done: Toast,
    },
    /// Opens this dialog.
    OpenDialog(Dialog),
    /// Opens this drawer.
    OpenDrawer(Drawer),
    /// Goes to this screen.
    Navigate(Destination),
    /// Goes to this screen in place of the current one, so Back skips a screen with nothing left to show.
    Replace(Destination),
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

/// The labels and actions of a warning's fix buttons, in order. Empty for a warning with nothing to tap.
#[must_use]
pub fn fix_buttons(warning: &DeckWarning) -> Vec<(String, Action)> {
    let Some(fix) = warning::fix(warning) else {
        return Vec::new();
    };
    let actions = match fix {
        Fix::BelowMinimum => vec![Action::AddCards, Action::More(MoreItem::ImportCards)],
        Fix::Quantity { card, quantity } => vec![Action::SetQuantity { card, quantity }],
        Fix::ClearCommander => vec![Action::ClearCommander],
        Fix::Remove { card } => vec![Action::RemoveCard { card }],
    };
    warning::labels(fix).into_iter().zip(actions).collect()
}

/// The line under the Clone dialog's name: the same check as Create and Edit ([`deck_form::name_error`]), then [`deck_form::NAME_TAKEN`] while the name is the one `taken` holds, the last name the server turned down as already the user's. `None` when the name can be sent.
#[must_use]
pub fn clone_name_error(name: &str, taken: Option<&str>) -> Option<String> {
    deck_form::name_error(name)
        .or_else(|| (taken == Some(name.trim())).then(|| deck_form::NAME_TAKEN.to_owned()))
}

/// Whether the Clone dialog's Save is on: the name passes [`clone_name_error`].
#[must_use]
pub fn can_clone(name: &str, taken: Option<&str>) -> bool {
    clone_name_error(name, taken).is_none()
}

/// One fetch's last result, and the ticket of the request still out for it.
#[derive(Debug, Clone, PartialEq)]
struct Fetch<T> {
    value: Fetched<T>,
    /// The last reply was a failure, which a loaded value outlives, so Retry fetches again.
    failed: bool,
    waiting: Option<Ticket>,
}

impl<T> Default for Fetch<T> {
    fn default() -> Self {
        Self {
            value: Fetched::Loading,
            failed: false,
            waiting: None,
        }
    }
}

impl<T> Fetch<T> {
    /// Sends a request holding `ticket`. The last result stays until its reply lands.
    fn start(&mut self, ticket: Ticket) {
        self.waiting = Some(ticket);
    }

    /// Lands `value` when `ticket` is the request still out. Returns whether it landed. A failure
    /// leaves a loaded value in place, so what is on screen stays there.
    fn settle(&mut self, ticket: Ticket, value: Fetched<T>) -> bool {
        if self.waiting != Some(ticket) {
            return false;
        }
        self.waiting = None;
        self.failed = matches!(value, Fetched::Failed);
        if !(self.failed && matches!(self.value, Fetched::Loaded(_))) {
            self.value = value;
        }
        true
    }

    /// Makes ready to fetch again after a failure: a value that failed to load goes back to its
    /// skeleton, and a loaded one stays. Returns whether the last reply was a failure.
    fn retry(&mut self) -> bool {
        if !self.failed {
            return false;
        }
        self.failed = false;
        if matches!(self.value, Fetched::Failed) {
            self.value = Fetched::Loading;
        }
        true
    }

    fn loaded(&self) -> Option<&T> {
        match &self.value {
            Fetched::Loaded(value) => Some(value),
            Fetched::Loading | Fetched::Failed => None,
        }
    }
}

/// A fetch's result. Loading only until the first reply.
#[derive(Debug, Clone, PartialEq)]
enum Fetched<T> {
    Loading,
    Failed,
    Loaded(T),
}

/// The full deck with the metrics worked out from it once.
#[derive(Debug, Clone, PartialEq)]
struct Loaded {
    deck: Deck,
    /// Present when the deck has a mainboard or command-zone card.
    metrics: Option<DeckMetrics>,
}

/// A request that changes the deck, waiting for its reply.
#[derive(Debug, Clone, PartialEq)]
enum Mutation {
    SetQuantity { card: Uuid, quantity: i32 },
    ClearCommander,
    RemoveCard { card: Uuid },
    Clone { name: String, id: Uuid },
    Share,
    Unshare,
    ClearSkips,
    Delete,
}

impl Mutation {
    /// The request to send for this change to `deck_id`, holding `ticket`.
    fn effect(&self, ticket: Ticket, deck_id: Uuid) -> Effect {
        match self {
            Self::SetQuantity { card, quantity } => Effect::SetQuantity {
                ticket,
                deck_id,
                card: *card,
                quantity: *quantity,
            },
            Self::ClearCommander => Effect::ClearCommander { ticket, deck_id },
            Self::RemoveCard { card } => Effect::RemoveCard {
                ticket,
                deck_id,
                card: *card,
            },
            Self::Clone { name, id } => Effect::CloneDeck {
                ticket,
                deck_id,
                name: name.clone(),
                id: *id,
            },
            Self::Share => Effect::ShareDeck { ticket, deck_id },
            Self::Unshare => Effect::UnshareDeck { ticket, deck_id },
            Self::ClearSkips => Effect::ClearSkips { ticket, deck_id },
            Self::Delete => Effect::DeleteDeck { ticket, deck_id },
        }
    }
}

/// A reply that a [`Mutation`] went through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landed {
    QuantitySet,
    CommanderCleared,
    CardRemoved,
    Cloned(Uuid),
    Shared(Uuid),
    Unshared,
    SkipsCleared,
    Deleted,
}

/// Whether the visit has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// Which holds the deck's share link as it stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum LinkSource {
    /// The full deck: this visit has neither read the profile nor changed the link.
    #[default]
    Deck,
    /// The state's own token, from a profile read or a link made or removed.
    Visit,
    /// A link made or removed since the last profile fetch went out, so the reply is older than it.
    Changed,
}

/// The Warnings panel's line once a fix has cleared the last warning.
pub const NO_WARNINGS_LEFT: &str = "No warnings left";

/// The deck view for one visit. Starts loading with no deck; send [`Action::Load`] to start the fetches.
///
/// Every request takes a fresh [`Ticket`] from one [`Generation`], so a ticket names exactly one request. A fetch's reply lands only while its ticket is the one still out for that fetch; a request that changes the deck lands only while no [`Action::Load`] has come since, except that making the share link outlasts a reload of its own deck.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    /// The signed-in user's username, the first segment of the deck's share link.
    owner: String,
    deck_id: Option<Uuid>,
    profile: Fetch<DeckProfile>,
    deck: Fetch<Loaded>,
    commander: Option<Card>,
    commander_waiting: Option<Ticket>,
    currency: PriceCurrency,
    currency_seeded: bool,
    share_token: Option<Uuid>,
    link_source: LinkSource,
    mutations: Vec<(Ticket, Mutation)>,
    hint: HintOffer,
    tickets: Generation,
    /// The copy's id Clone sends, kept while the same name is saved again after a failure.
    clone_id: WriteId<(Option<Uuid>, String)>,
    /// Whether this deck has shown warnings this visit; Warnings stays up after a fix clears the last one, so the page doesn't move under the next tap.
    warned: bool,
    /// The deck was edited here while its fetch was out, so the reply is older than the edit.
    overtaken: bool,
}

impl State {
    /// The screen as it first draws: loading, no deck, dollars.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A state for decks `owner`, the signed-in user's username, shares: their share links start with it.
    #[must_use]
    pub fn for_owner(owner: String) -> Self {
        Self {
            owner,
            ..Self::default()
        }
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// The currency follows the first profile's price target currency, once per visit, and the user's pick after that. The share link follows every profile that lands, and Share and Stop sharing after that. The hint is offered once per visit, on the first [`Action::Load`].
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let mut effects = self.dispatch(action);
        keep_one(&mut effects, toast_line);
        effects
    }

    fn dispatch(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load(deck_id) => self.load(deck_id),
            Action::Retry => self.retry(),
            Action::Refresh => self.fetch_deck().into_iter().collect(),
            Action::ProfileLoaded { ticket, profile } => self.profile_loaded(ticket, *profile),
            Action::DeckLoaded { ticket, deck } => self.deck_loaded(ticket, *deck),
            Action::DeckEdited(deck) => {
                self.deck_edited(*deck);
                Vec::new()
            }
            Action::Seeded { deck, commander } => {
                self.seeded(*deck, commander.map(|card| *card));
                Vec::new()
            }
            Action::CommanderLoaded { ticket, card } => {
                if self.commander_waiting == Some(ticket) {
                    self.commander_waiting = None;
                    self.commander = Some(*card);
                }
                Vec::new()
            }
            Action::Failed { ticket } => {
                self.failed(ticket);
                Vec::new()
            }
            Action::Gone { ticket } => {
                self.failed(ticket);
                vec![Effect::Replace(Destination::DeckList)]
            }
            Action::PickCurrency(currency) => {
                self.currency = currency;
                Vec::new()
            }
            Action::Back => vec![Effect::Navigate(Destination::Back)],
            Action::Edit => self.navigate(Destination::EditDeck),
            Action::Cards => self.navigate(Destination::DeckCards),
            Action::AddCards => self.navigate(Destination::AddCards),
            Action::More(item) => self.more(item),
            Action::CopyLink => self.share_url().map(copy_link).into_iter().collect(),
            Action::SetQuantity { card, quantity } => {
                self.mutate(Mutation::SetQuantity { card, quantity })
            }
            Action::ClearCommander => self.mutate(Mutation::ClearCommander),
            Action::RemoveCard { card } => self.mutate(Mutation::RemoveCard { card }),
            Action::Clone { name } => {
                let name = name.trim();
                if name.is_empty() {
                    return Vec::new();
                }
                let id = self
                    .clone_id
                    .id_for((self.deck_id, name.to_owned()), Uuid::new_v4);
                self.mutate(Mutation::Clone {
                    name: name.to_owned(),
                    id,
                })
            }
            // Creating a second link would end the first.
            Action::Share if self.share_token.is_some() => {
                self.share_url().map(copy_link).into_iter().collect()
            }
            Action::Share
                if self
                    .mutations
                    .iter()
                    .any(|(_, mutation)| matches!(mutation, Mutation::Share)) =>
            {
                Vec::new()
            }
            Action::Share => self.mutate(Mutation::Share),
            Action::StopShare => self.mutate(Mutation::Unshare),
            Action::ClearSkips => self.mutate(Mutation::ClearSkips),
            Action::Delete => self.mutate(Mutation::Delete),
            Action::QuantitySet { ticket } => self.land(ticket, Landed::QuantitySet),
            Action::CommanderCleared { ticket } => self.land(ticket, Landed::CommanderCleared),
            Action::CardRemoved { ticket } => self.land(ticket, Landed::CardRemoved),
            Action::Cloned { ticket, deck_id } => self.land(ticket, Landed::Cloned(deck_id)),
            Action::Shared { ticket, token } => self.land(ticket, Landed::Shared(token)),
            Action::Unshared { ticket } => self.land(ticket, Landed::Unshared),
            Action::LinkLanded { deck_id, token } => {
                if self.deck_id == Some(deck_id) {
                    self.set_link(token);
                }
                Vec::new()
            }
            Action::SkipsCleared { ticket } => self.land(ticket, Landed::SkipsCleared),
            Action::Deleted { ticket } => self.land(ticket, Landed::Deleted),
        }
    }

    fn deck_edited(&mut self, deck: Deck) {
        if self.deck_id != Some(deck.deck_profile.id) {
            return;
        }
        // The Cards' own first load also comes this way, and is no edit.
        if matches!(self.deck.value, Fetched::Loaded(_)) && self.deck.waiting.is_some() {
            self.overtaken = true;
        }
        let metrics =
            (!deck.entries.is_empty() || !deck.command_zone_cards.is_empty()).then(|| {
                DeckMetrics::from_entries_and_command_zone(&deck.entries, &deck.command_zone_cards)
            });
        self.warned |= !deck.warnings.is_empty();
        if let Fetched::Loaded(profile) = &mut self.profile.value {
            targets::take_targets(profile, &deck.deck_profile);
        }
        self.deck.value = Fetched::Loaded(Loaded { deck, metrics });
    }

    fn seeded(&mut self, deck: Deck, commander: Option<Card>) {
        let profile = deck.deck_profile.clone();
        if self.deck_id.is_some_and(|id| id != profile.id)
            || !matches!(self.profile.value, Fetched::Loading)
            || !matches!(self.deck.value, Fetched::Loading)
        {
            return;
        }
        if !self.currency_seeded {
            self.currency_seeded = true;
            if let Some(currency) = profile.price_target_currency {
                self.currency = currency;
            }
        }
        self.deck_id = Some(profile.id);
        self.share_token = profile.share_token;
        if profile.commander_id.is_some() && self.commander.is_none() {
            self.commander = commander;
        }
        self.profile.value = Fetched::Loaded(profile);
        let metrics =
            (!deck.entries.is_empty() || !deck.command_zone_cards.is_empty()).then(|| {
                DeckMetrics::from_entries_and_command_zone(&deck.entries, &deck.command_zone_cards)
            });
        self.warned |= !deck.warnings.is_empty();
        self.deck.value = Fetched::Loaded(Loaded { deck, metrics });
    }

    fn deck_loaded(&mut self, ticket: Ticket, deck: Deck) -> Vec<Effect> {
        if self.deck.waiting == Some(ticket) && mem::take(&mut self.overtaken) {
            self.deck.waiting = None;
            self.deck.failed = false;
            return vec![Effect::DeckOvertaken];
        }
        let metrics =
            (!deck.entries.is_empty() || !deck.command_zone_cards.is_empty()).then(|| {
                DeckMetrics::from_entries_and_command_zone(&deck.entries, &deck.command_zone_cards)
            });
        let warned = !deck.warnings.is_empty();
        if self
            .deck
            .settle(ticket, Fetched::Loaded(Loaded { deck, metrics }))
        {
            self.warned |= warned;
        }
        Vec::new()
    }

    /// Lands the reply to the request holding `ticket`, when it is still waiting and is the kind `landed` answers.
    fn land(&mut self, ticket: Ticket, landed: Landed) -> Vec<Effect> {
        let Some(mutation) = self.settle(ticket) else {
            return Vec::new();
        };
        match (mutation, landed) {
            (Mutation::SetQuantity { card, quantity }, Landed::QuantitySet) => {
                let mut effects = vec![Effect::Toast(Done::QuantitySet(quantity).toast())];
                // The deck as loaded still holds the copies before the fix.
                let before = self.deck().and_then(|deck| {
                    deck.entries
                        .iter()
                        .find(|e| e.deck_card.scryfall_data_id == card)
                });
                if let (Some(entry), Some(deck_id)) = (before, self.deck_id)
                    && *entry.deck_card.quantity != quantity
                {
                    let baseline = *entry.deck_card.quantity;
                    effects.push(Effect::RecordUndo {
                        deck_id,
                        action: Box::new(UndoAction::QuantityChanged {
                            card_id: card,
                            card_name: entry.card.scryfall_data.name.clone(),
                            net: quantity.saturating_sub(baseline),
                            baseline,
                        }),
                    });
                }
                effects.extend(self.fetch_deck());
                effects
            }
            (Mutation::ClearCommander, Landed::CommanderCleared) => {
                let format = self.profile().and_then(|p| p.format);
                self.commander = None;
                let mut effects = vec![Effect::Toast(Done::CommanderCleared(format).toast())];
                effects.extend(self.fetch_profile());
                effects.extend(self.fetch_deck());
                effects
            }
            (Mutation::RemoveCard { card }, Landed::CardRemoved) => {
                let mut effects = vec![Effect::Toast(Done::CardRemoved.toast())];
                // The deck as loaded still holds the row the fix took out.
                let undone = self
                    .deck()
                    .and_then(|deck| UndoAction::removal(&deck.entries, card));
                if let (Some(action), Some(deck_id)) = (undone, self.deck_id) {
                    effects.push(Effect::RecordUndo {
                        deck_id,
                        action: Box::new(action),
                    });
                }
                effects.extend(self.fetch_deck());
                effects
            }
            (Mutation::Clone { name, .. }, Landed::Cloned(deck_id)) => {
                self.clone_id.landed();
                vec![
                    Effect::Toast(Done::Cloned(name).toast()),
                    Effect::Replace(Destination::Deck(deck_id)),
                ]
            }
            (Mutation::Share, Landed::Shared(token)) => {
                self.set_link(Some(token));
                self.share_url().map(copy_link).into_iter().collect()
            }
            (Mutation::Unshare, Landed::Unshared) => {
                self.set_link(None);
                vec![Effect::Toast(Done::LinkDisabled.toast())]
            }
            (Mutation::ClearSkips, Landed::SkipsCleared) => {
                vec![Effect::Toast(Done::SkipsCleared.toast())]
            }
            (Mutation::Delete, Landed::Deleted) => vec![Effect::Replace(Destination::DeckList)],
            _ => Vec::new(),
        }
    }

    fn set_link(&mut self, token: Option<Uuid>) {
        self.share_token = token;
        self.link_source = LinkSource::Changed;
    }

    fn load(&mut self, deck_id: Uuid) -> Vec<Effect> {
        if self.deck_id == Some(deck_id) {
            // A second link would end the one on its way.
            self.mutations
                .retain(|(_, mutation)| matches!(mutation, Mutation::Share));
        } else {
            self.warned = false;
            self.link_source = LinkSource::Deck;
            self.mutations.clear();
        }
        self.deck_id = Some(deck_id);
        let mut effects: Vec<Effect> = self
            .fetch_profile()
            .into_iter()
            .chain(self.fetch_deck())
            .collect();
        if self.hint == HintOffer::Waiting {
            self.hint = HintOffer::Offered;
            effects.push(Effect::OfferHint(OneTimeHint::FirstDeck));
        }
        effects
    }

    /// Fetches again whatever failed, back on its skeleton, and leaves a load that landed alone.
    fn retry(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.profile.retry() {
            effects.extend(self.fetch_profile());
        }
        if self.deck.retry() {
            effects.extend(self.fetch_deck());
        }
        effects
    }

    fn profile_loaded(&mut self, ticket: Ticket, profile: DeckProfile) -> Vec<Effect> {
        let (commander, currency, share_token) = (
            profile.commander_id,
            profile.price_target_currency,
            profile.share_token,
        );
        if !self.profile.settle(ticket, Fetched::Loaded(profile)) {
            return Vec::new();
        }
        if !self.currency_seeded {
            self.currency_seeded = true;
            if let Some(currency) = currency {
                self.currency = currency;
            }
        }
        if self.link_source != LinkSource::Changed {
            self.share_token = share_token;
            self.link_source = LinkSource::Visit;
        }
        let Some(card) = commander else {
            self.commander = None;
            self.commander_waiting = None;
            return Vec::new();
        };
        let ticket = self.tickets.next_ticket();
        self.commander_waiting = Some(ticket);
        vec![Effect::FetchCommander { ticket, card }]
    }

    fn failed(&mut self, ticket: Ticket) {
        if self.commander_waiting == Some(ticket) {
            self.commander_waiting = None;
            return;
        }
        if self.profile.settle(ticket, Fetched::Failed) || self.deck.settle(ticket, Fetched::Failed)
        {
            return;
        }
        let _ = self.settle(ticket);
    }

    fn fetch_profile(&mut self) -> Option<Effect> {
        let deck_id = self.deck_id?;
        let ticket = self.tickets.next_ticket();
        if self.link_source == LinkSource::Changed {
            self.link_source = LinkSource::Visit;
        }
        self.profile.start(ticket);
        Some(Effect::FetchProfile { ticket, deck_id })
    }

    fn fetch_deck(&mut self) -> Option<Effect> {
        let deck_id = self.deck_id?;
        let ticket = self.tickets.next_ticket();
        self.overtaken = false;
        self.deck.start(ticket);
        Some(Effect::FetchDeck { ticket, deck_id })
    }

    fn navigate(&self, to: fn(Uuid) -> Destination) -> Vec<Effect> {
        self.deck_id
            .map(|id| Effect::Navigate(to(id)))
            .into_iter()
            .collect()
    }

    fn open_drawer(&self, drawer: Drawer) -> Vec<Effect> {
        self.deck_id
            .map(|_| Effect::OpenDrawer(drawer))
            .into_iter()
            .collect()
    }

    fn more(&self, item: MoreItem) -> Vec<Effect> {
        if !self.is_enabled(item) {
            return Vec::new();
        }
        match item {
            MoreItem::ImportCards => self.open_drawer(Drawer::Import),
            MoreItem::ExportCards => self.open_drawer(Drawer::Export),
            MoreItem::CloneDeck => vec![Effect::OpenDialog(Dialog::Clone)],
            MoreItem::ShareDeck => vec![Effect::OpenDialog(Dialog::Share)],
            MoreItem::ClearSkips => vec![Effect::OpenDialog(Dialog::ClearSkips)],
            MoreItem::DeleteDeck => vec![Effect::OpenDialog(Dialog::Delete)],
        }
    }

    /// Sends a request that changes the deck. Nothing before [`Action::Load`].
    fn mutate(&mut self, mutation: Mutation) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let ticket = self.tickets.next_ticket();
        let effect = mutation.effect(ticket, deck_id);
        self.mutations.push((ticket, mutation));
        vec![effect]
    }

    /// Takes the request holding `ticket` off the waiting list, if it is there.
    fn settle(&mut self, ticket: Ticket) -> Option<Mutation> {
        let at = self.mutations.iter().position(|(t, _)| *t == ticket)?;
        Some(self.mutations.remove(at).1)
    }

    /// Where the profile fetch stands.
    #[must_use]
    pub fn status(&self) -> Status {
        match self.profile.value {
            Fetched::Loading => Status::Loading,
            Fetched::Failed => Status::Failed,
            Fetched::Loaded(_) => Status::Loaded,
        }
    }

    /// The deck's id, once [`Action::Load`] has named it.
    #[must_use]
    pub fn deck_id(&self) -> Option<Uuid> {
        self.deck_id
    }

    /// The deck's profile, once it has loaded.
    #[must_use]
    pub fn profile(&self) -> Option<&DeckProfile> {
        self.profile.loaded()
    }

    /// The commander's card, once it has loaded.
    #[must_use]
    pub fn commander(&self) -> Option<&Card> {
        self.commander.as_ref()
    }

    /// The full deck, once it has loaded.
    #[must_use]
    pub fn deck(&self) -> Option<&Deck> {
        self.deck.loaded().map(|l| &l.deck)
    }

    /// The full deck as the next visit should open on it: with the share link this visit knows, which a deck read before the link was made or removed lacks.
    #[must_use]
    pub fn deck_to_keep(&self) -> Option<Deck> {
        let mut deck = self.deck()?.clone();
        if self.link_source != LinkSource::Deck {
            deck.deck_profile.share_token = self.share_token;
        }
        Some(deck)
    }

    /// Whether the full deck has yet to arrive for the first time. A reload keeps the deck it replaces, so this stays false through one.
    #[must_use]
    pub fn deck_loading(&self) -> bool {
        matches!(self.deck.value, Fetched::Loading)
    }

    /// Whether the full deck failed to load with none held, so what is drawn from its cards can't show until [`Action::Retry`] fetches it.
    #[must_use]
    pub fn deck_failed(&self) -> bool {
        matches!(self.deck.value, Fetched::Failed)
    }

    /// The deck's metrics, present once the deck has a mainboard or command-zone card.
    #[must_use]
    pub fn metrics(&self) -> Option<&DeckMetrics> {
        self.deck.loaded().and_then(|l| l.metrics.as_ref())
    }

    /// The metrics when the deck has a mainboard card to chart.
    #[must_use]
    pub fn charted(&self) -> Option<&DeckMetrics> {
        self.metrics()
            .filter(|m| m.land_count > 0 || m.nonland_count > 0)
    }

    /// Whether the deck has a card to export or buy.
    #[must_use]
    pub fn has_cards(&self) -> bool {
        self.metrics().is_some()
    }

    /// The deck's warnings, empty until the deck loads.
    #[must_use]
    pub fn warnings(&self) -> &[DeckWarning] {
        self.deck().map_or(&[], |d| &d.warnings)
    }

    /// The cards with no price in the picked currency, Warnings' Unpriced entry
    /// ([`warning::unpriced`]). Empty until the deck loads.
    #[must_use]
    pub fn unpriced_cards(&self) -> Vec<Card> {
        self.deck().map_or_else(Vec::new, |d| {
            crate::deck::warning::unpriced(&d.entries, &d.command_zone_cards, self.currency)
        })
    }

    /// The deck's card count: [`crate::deck::profile::card_count`], the command zone
    /// counted from the first frame.
    #[must_use]
    pub fn card_count(&self) -> usize {
        self.profile().map_or(0, |profile| {
            crate::deck::profile::card_count(profile, self.metrics())
        })
    }

    /// The sections with something to show, in order. Empty until the profile loads.
    ///
    /// Budget shows with a price target or metrics, Tags with any tag, Targets once the deck loads, Cards and Mana with a mainboard card, Warnings with any warning or unpriced card.
    #[must_use]
    pub fn sections(&self) -> Vec<Section> {
        let Some(profile) = self.profile() else {
            return Vec::new();
        };
        let charted = self.charted().is_some();
        Section::ALL
            .into_iter()
            .filter(|section| match section {
                Section::Budget => view::has_budget(profile, self.metrics().is_some()),
                Section::Tags => view::tag_count(profile) > 0,
                Section::Cards | Section::Mana => charted,
                Section::Targets => self.deck().is_some(),
                Section::Warnings => {
                    self.warned || !self.warnings().is_empty() || !self.unpriced_cards().is_empty()
                }
            })
            .collect()
    }

    /// How many entries Warnings holds: the warnings, and the Unpriced entry while a card has no
    /// price. The head's warnings chip shows the same count.
    #[must_use]
    pub fn warnings_count(&self) -> usize {
        let unpriced = usize::from(!self.unpriced_cards().is_empty());
        self.warnings().len().saturating_add(unpriced)
    }

    /// The count beside a section's title: the tag count on Tags, and on Warnings the warning
    /// count with the Unpriced entry as one more.
    #[must_use]
    pub fn badge(&self, section: Section) -> Option<String> {
        match section {
            Section::Tags => self.profile().map(|p| view::tag_count(p).to_string()),
            Section::Warnings => Some(self.warnings_count().to_string()),
            Section::Targets | Section::Budget | Section::Cards | Section::Mana => None,
        }
    }

    /// Whether a skeleton stands in for the stats: the deck is on its first fetch and the deck could have stats.
    #[must_use]
    pub fn stats_loading(&self) -> bool {
        self.deck_loading() && self.profile().is_some_and(view::metrics_possible)
    }

    /// The currency the Budget section's running prices read in.
    #[must_use]
    pub fn currency(&self) -> PriceCurrency {
        self.currency
    }

    /// Whether an action button can be pressed: Export waits for a card.
    #[must_use]
    pub fn is_enabled(&self, item: MoreItem) -> bool {
        match item {
            MoreItem::ExportCards => self.has_cards(),
            MoreItem::ImportCards
            | MoreItem::CloneDeck
            | MoreItem::ShareDeck
            | MoreItem::ClearSkips
            | MoreItem::DeleteDeck => true,
        }
    }

    /// The `TCGplayer` and `Card Kingdom` links: the profile's command zone, then the main and side boards. `None` until the deck loads with a card.
    #[must_use]
    pub fn buy_links(&self) -> Option<(String, String)> {
        let deck = self.deck().filter(|_| self.has_cards())?;
        let zone = self
            .profile()
            .map_or_default(|p| buy::command_zone(p, &deck.command_zone_cards));
        let entries: Vec<&DeckEntry> = deck
            .entries
            .iter()
            .filter(|e| e.deck_card.board.is_active() || e.deck_card.board.is_sideboard())
            .collect();
        Some((
            buy::tcgplayer_url(&entries, &zone),
            buy::cardkingdom_url(&entries, &zone),
        ))
    }

    /// The store dialog's links for the deck, `TCGplayer` then `Card Kingdom`, once it has a
    /// card: what the more options menu's Buy offers.
    #[must_use]
    pub fn store_links(&self) -> Option<Vec<crate::buy::BuyLink>> {
        self.buy_links()
            .map(|(tcgplayer, cardkingdom)| crate::buy::store_links(tcgplayer, cardkingdom))
    }

    /// The live share link's token: `Some` while the deck has a public link.
    #[must_use]
    pub fn share_token(&self) -> Option<Uuid> {
        self.share_token
    }

    /// The live share link, which the Share dialog shows under its line: `Some` while the deck has
    /// a public link.
    #[must_use]
    pub fn share_url(&self) -> Option<String> {
        let name = self.profile().map_or_default(|p| p.name.to_string());
        self.share_token
            .map(|token| view::share_link(&self.owner, &name, token))
    }

    /// Whether the change holding `ticket` still waits for its answer: a load forgets every change
    /// asked for before it, but for a share link still being made for the same deck.
    #[must_use]
    pub fn awaits(&self, ticket: Ticket) -> bool {
        self.mutations.iter().any(|(waiting, _)| *waiting == ticket)
    }

    /// The copy of a new share link to this deck, for a link that lands after the page has gone.
    pub fn copy_of_link(&self) -> impl FnOnce(Uuid) -> Effect + use<> {
        let owner = self.owner.clone();
        let name = self.profile().map_or_default(|p| p.name.to_string());
        move |token| copy_link(view::share_link(&owner, &name, token))
    }

    /// The Share dialog's line: [`SHARE_SHARED`] while the deck has a link, else [`SHARE_UNSHARED`].
    #[must_use]
    pub fn share_body(&self) -> &'static str {
        if self.share_token.is_some() {
            SHARE_SHARED
        } else {
            SHARE_UNSHARED
        }
    }

    /// The Delete dialog's line for the deck, from [`delete_body`].
    #[must_use]
    pub fn delete_body(&self) -> String {
        delete_body(self.profile().map(|p| &*p.name))
    }

    /// The Clone dialog's prefill, `{name} (clone)`, empty until the profile loads.
    #[must_use]
    pub fn clone_name(&self) -> String {
        self.profile().map_or_default(|p| view::clone_name(&p.name))
    }
}

/// Copies the share link `url` and says so.
fn copy_link(url: String) -> Effect {
    Effect::Copy {
        text: url,
        done: Done::LinkCopied.toast(),
    }
}
