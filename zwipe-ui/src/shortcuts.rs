//! Keyboard shortcuts every client shares: the keys that
//! mean the same on every screen, the keys every page answers, undo, Printings' cover flow, and
//! the rows the shortcuts sheet lists for the deck cards page. A deck page that cannot be edited
//! (a shared deck) answers only the keys that read ([`Editable::No`]).

use orangui_core::page_keys;

use crate::hint::KeyIcon;
use crate::stack::browse;

/// Whether the deck page on show can be edited: the owner's own deck, or a shared deck read by
/// anyone. A read-only page answers no key that changes the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Editable {
    /// The owner's deck: every key.
    Yes,
    /// A shared deck: only the keys that read.
    No,
}

/// A key that means the same on every screen: `f` opens the screen's filter where it has one and
/// `/` opens it at its Name section with the name field focused, `v` flips the card on show or, a
/// card with one face, shows its meld, and `d` opens or closes the card's details.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardKey {
    /// Opens the screen's filter.
    Filter,
    /// Opens the screen's filter at its Name section, the name field focused.
    FilterByName,
    /// Flips the card on show, or toggles its meld.
    Flip,
    /// Opens or closes the card's details.
    Details,
}

/// The [`CardKey`] `key` (a `KeyboardEvent.key`) stands for. Every screen's own key map defers to
/// this one for `f`, `/`, `v` and `d`.
#[must_use]
pub fn card_key(key: &str) -> Option<CardKey> {
    match key {
        "f" | "F" => Some(CardKey::Filter),
        FILTER_NAME_KEY => Some(CardKey::FilterByName),
        "v" | "V" => Some(CardKey::Flip),
        "d" | "D" => Some(CardKey::Details),
        _ => None,
    }
}

/// A key every card answers, wherever it shows, for the card the pointer hovers or the keys have
/// moved to: the same five on every screen ([`card_read_key`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardReadKey {
    /// `p`: the card's Printings.
    Printings,
    /// Shift+P: Send to, for the card; signed out, Create account and back.
    SendTo,
    /// `i`: the card's image, up close.
    Image,
    /// `v`: the card's other face, or a meld half's Meld.
    Flip,
    /// `d`: open or close the card's details.
    Details,
}

/// Every key [`card_read_key`] answers, as `KeyboardEvent.key`, for a browser listener.
pub const CARD_READ_KEYS: [&str; 8] = ["p", SEND_TO_KEY, "i", "I", "v", "V", "d", "D"];

/// The [`CardReadKey`] `key` (a `KeyboardEvent.key`) stands for: `p` Printings, Shift+P Send to,
/// `i` the image, and `v` and `d` as [`card_key`] reads them.
#[must_use]
pub fn card_read_key(key: &str) -> Option<CardReadKey> {
    match card_key(key) {
        Some(CardKey::Flip) => return Some(CardReadKey::Flip),
        Some(CardKey::Details) => return Some(CardReadKey::Details),
        Some(CardKey::Filter | CardKey::FilterByName) | None => {}
    }
    match key {
        PRINTINGS_KEY => Some(CardReadKey::Printings),
        SEND_TO_KEY => Some(CardReadKey::SendTo),
        "i" | "I" => Some(CardReadKey::Image),
        _ => None,
    }
}

/// How the sheets write Ctrl+Z (Cmd+Z on a Mac), which undoes wherever `u` does except while
/// typing in a field, where the field keeps its own undo.
pub const UNDO_COMBO: &str = "Ctrl+Z";

/// Whether `key` is `u`, the deck cards page's Undo, the same as its dock's Undo button.
#[must_use]
pub fn undo_letter(key: &str) -> bool {
    matches!(key, "u" | "U")
}

/// What a key does in Printings' cover flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlowKey {
    /// To the printing before.
    Back,
    /// To the printing after.
    Forward,
    /// Picks the printing in the center.
    Select,
    /// Flips or melds every printing together, as `v` does a card ([`CardKey::Flip`]).
    Flip,
    /// Lifts the printing in the center up close without picking it, as `i` does a card.
    Image,
}

/// The cover-flow action `key` stands for.
#[must_use]
pub fn flow_key(key: &str) -> Option<FlowKey> {
    match key {
        "ArrowLeft" | "h" | "H" => Some(FlowKey::Back),
        "ArrowRight" | "l" | "L" => Some(FlowKey::Forward),
        "Enter" => Some(FlowKey::Select),
        "v" | "V" => Some(FlowKey::Flip),
        "i" | "I" => Some(FlowKey::Image),
        _ => None,
    }
}

/// Where a key moves the keyboard through Home's hand: to the card before or after the one it is
/// on, or to a card in the row above or below, which in a hand of one row is the card before or
/// after. The ends stop it: nothing wraps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandKey {
    /// To the card before, `←` and `h`.
    Previous,
    /// To the card after, `→` and `l`.
    Next,
    /// To the row above, `↑` and `k`.
    Up,
    /// To the row below, `↓` and `j`.
    Down,
}

/// Every key Home's hand answers ([`hand_key`]), for the browser's listener.
pub const HAND_KEYS: [&str; 8] = [
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "ArrowDown",
    "h",
    "l",
    "k",
    "j",
];

/// The hand move `key` stands for. A capital letter is no move, so Shift+H still opens the
/// shortcuts sheet.
#[must_use]
pub fn hand_key(key: &str) -> Option<HandKey> {
    match key {
        "ArrowLeft" | "h" => Some(HandKey::Previous),
        "ArrowRight" | "l" => Some(HandKey::Next),
        "ArrowUp" | "k" => Some(HandKey::Up),
        "ArrowDown" | "j" => Some(HandKey::Down),
        _ => None,
    }
}

/// What a key does while a card is lifted up close. The lift answers these keys itself, whatever
/// screen it opened from, and the screen behind it never hears them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LiftKey {
    /// Sets the card down, as Esc does: `i`, the key that lifted it.
    SetDown,
    /// Turns the lifted card over, or toggles its meld, as `v` does a card ([`CardKey::Flip`]).
    Flip,
}

/// Every key a lifted card answers ([`lift_key`]), for the browser's listener.
pub const LIFT_KEYS: [&str; 4] = ["i", "I", "v", "V"];

/// The lift action `key` stands for.
#[must_use]
pub fn lift_key(key: &str) -> Option<LiftKey> {
    match key {
        "i" | "I" => Some(LiftKey::SetDown),
        "v" | "V" => Some(LiftKey::Flip),
        _ => None,
    }
}

/// The heading over the Printings sheet's own keys.
pub const IN_PRINTINGS: &str = "In printings";

/// The Printings sheet's own rows ([`flow_key`]), listed under [`IN_PRINTINGS`] on every screen
/// with keys that act on a card.
pub const PRINTINGS_SHEET_ROWS: [SheetRow; 4] = [
    (&["←", "→"], "Previous or next printing"),
    (&["h", "l"], "Previous or next printing"),
    (&["v"], FLIP_ROW),
    (&["i"], IMAGE_ROW),
];

/// The Printings sheet's Enter row, where the sheet saves ([`PRINTINGS_SHEET_ROWS`] beside it).
pub const PRINTINGS_ENTER_ROW: SheetRow = (&["Enter"], "Pick the printing shown");

/// The groups the shortcuts sheet lists while the Printings sheet is the top layer: its own rows,
/// Enter where it saves (`confirms`), then Esc closing it.
#[must_use]
pub fn printings_groups(confirms: bool) -> Vec<SheetGroup> {
    let enter: &[SheetRow] = if confirms {
        &[PRINTINGS_ENTER_ROW]
    } else {
        &[]
    };
    let rows = PRINTINGS_SHEET_ROWS
        .iter()
        .chain(enter)
        .copied()
        .chain([page_keys::CLOSE_ROW]);
    vec![SheetGroup::new(IN_PRINTINGS, rows)]
}

/// The groups the shortcuts sheet lists while the theme sheet is the top layer: its own rows,
/// then Esc closing it.
#[must_use]
pub fn themes_groups() -> Vec<SheetGroup> {
    let rows = THEME_SHEET_ROWS.into_iter().chain([page_keys::CLOSE_ROW]);
    vec![SheetGroup::new(page_keys::IN_THEMES, rows)]
}

/// What a key does on any page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlobalKey {
    /// Opens the page's own hint, as its `?` button does.
    Hint,
    /// Opens the shortcuts sheet.
    Shortcuts,
    /// Opens the theme sheet, as the menu's palette button does.
    Themes,
}

/// The key that opens a hint: the topmost open modal's, else the page's.
pub const HINT_KEY: &str = "?";

/// The key that opens the shortcuts sheet: Shift+H.
pub const SHORTCUTS_KEY: &str = "H";

/// The keys that work everywhere ([`global_key`]).
pub const GLOBAL_KEYS: [&str; 3] = [HINT_KEY, SHORTCUTS_KEY, "t"];

/// The global action `key` stands for: `?` the page's hint, Shift+H (`H`) the shortcuts sheet,
/// `t` the theme sheet (lowercase only, as Shift+T is no key).
#[must_use]
pub fn global_key(key: &str) -> Option<GlobalKey> {
    match key {
        "?" => Some(GlobalKey::Hint),
        "H" => Some(GlobalKey::Shortcuts),
        "t" => Some(GlobalKey::Themes),
        _ => None,
    }
}

/// One row of the shortcuts sheet: its keys as the sheet writes them, and what they do.
pub type SheetRow = (&'static [&'static str], &'static str);

/// A group of the shortcuts sheet: a small heading over its rows.
pub type SheetGroup = page_keys::KeyGroup;

/// The hint key's row, on a screen with a hint.
pub const HINT_ROW: SheetRow = (&["?"], "This page's hint");

/// The theme sheet's own rows, under [`page_keys::IN_THEMES`].
pub const THEME_SHEET_ROWS: [SheetRow; 4] = page_keys::THEME_SHEET_ROWS;

/// The step rows, on a screen whose own keys leave `j` and `k` to scroll the page.
pub const STEP_ROWS: [SheetRow; 2] = page_keys::STEP_ROWS;

/// One screen's keys by group, before the keys every page has join them ([`sheet_groups`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenKeys {
    /// The screen's moves, first under Navigation.
    pub moves: Vec<SheetRow>,
    /// The move that opens what the cursor is on, last under Navigation.
    pub open: Option<SheetRow>,
    /// The keys that act on a card.
    pub card: Vec<SheetRow>,
    /// A swipe screen's four directions.
    pub swipe: Vec<SheetRow>,
    /// The screen's own tools, first under Page.
    pub page: Vec<SheetRow>,
    /// Whether `j` and `k` scroll the page here (the screen's own keys don't take them).
    pub steps: bool,
    /// Whether Esc goes back here once nothing is open (a deck's Add, Remove and Edit), which
    /// its row then says.
    pub goes_back: bool,
}

/// The sheet's groups for a screen's `keys`, with the keys every page has: Swipe (a swipe screen's
/// directions lead), Navigation (its moves, the ends, the steps where on, then its open), Card, Page (its tools, then Themes, the
/// hint, these shortcuts and Esc), In printings where the screen has keys that act on a card, and
/// In themes. A group with no rows is left out.
#[must_use]
pub fn sheet_groups(keys: ScreenKeys) -> Vec<SheetGroup> {
    let steps: &[SheetRow] = if keys.steps { &STEP_ROWS } else { &[] };
    let navigation = keys
        .moves
        .into_iter()
        .chain([page_keys::TOP_ROW, page_keys::BOTTOM_ROW])
        .chain(steps.iter().copied())
        .chain(keys.open);
    let printings: &[SheetRow] = if keys.card.is_empty() {
        &[]
    } else {
        &PRINTINGS_SHEET_ROWS
    };
    let page = keys.page.into_iter().chain([
        page_keys::THEMES_ROW,
        HINT_ROW,
        page_keys::SHORTCUTS_ROW,
        if keys.goes_back {
            ESC_BACK_ROW
        } else {
            page_keys::CLOSE_ROW
        },
    ]);
    [
        SheetGroup::new(page_keys::SWIPE, keys.swipe),
        SheetGroup::new(page_keys::NAVIGATION, navigation),
        SheetGroup::new(page_keys::CARD, keys.card),
        SheetGroup::new(page_keys::PAGE, page),
        SheetGroup::new(IN_PRINTINGS, printings.iter().copied()),
        SheetGroup::new(page_keys::IN_THEMES, THEME_SHEET_ROWS),
    ]
    .into_iter()
    .filter(|group| !group.rows.is_empty())
    .collect()
}

/// Esc's row on a screen where it goes back: it closes the open sheet, and with nothing open it
/// does what the screen's Back button does.
pub const ESC_BACK_ROW: SheetRow = (&["Esc"], "Close the open sheet, or go back");

/// Enter's row on a page with one form: with no field or button focused, it submits the form,
/// as Enter in one of its fields does.
pub const SUBMIT_ROW: SheetRow = (&["Enter"], "Submit the form");

/// The groups of a screen with no keys of its own where Esc goes back once nothing is open (Edit
/// deck): `/` for the card search, its form's Enter ([`SUBMIT_ROW`]), the steps, and
/// [`ESC_BACK_ROW`].
#[must_use]
pub fn going_back_groups() -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        page: vec![CARD_SEARCH_ROW, SUBMIT_ROW],
        steps: true,
        goes_back: true,
        ..ScreenKeys::default()
    })
}

/// The groups of a screen with no keys of its own: the keys every page has, the steps on, `/`
/// for the card search and Enter for a page's one form ([`SUBMIT_ROW`]).
#[must_use]
pub fn everywhere_groups() -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        page: vec![CARD_SEARCH_ROW, SUBMIT_ROW],
        steps: true,
        ..ScreenKeys::default()
    })
}

/// The groups of a card page showing one card: `p` opens its Printings and Shift+P its Send to,
/// beside the keys every page has ([`everywhere_groups`]), and the keys Printings answers once
/// open.
#[must_use]
pub fn card_page_groups() -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        card: vec![PRINTINGS_ROW, SEND_TO_ROW],
        page: vec![CARD_SEARCH_ROW],
        steps: true,
        ..ScreenKeys::default()
    })
}

/// `f` on the Sets page: it opens the Year popout, as it opens the filter on the card screens.
pub const SETS_YEARS_ROW: SheetRow = (&["f"], "Pick years");

/// The Sets page's groups: the cursor's moves over the sets and Enter under Navigation, `f` for
/// the Year popout and `/` for the card search under Page. The cursor keeps `j` and `k`.
#[must_use]
pub fn sets_groups() -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        page: vec![SETS_YEARS_ROW, CARD_SEARCH_ROW],
        ..row_list_keys(["Move between sets", "First or last set", "Open the set"])
    })
}

/// The deck list's groups: the cursor's moves over the decks and Enter under Navigation, `/` for
/// the card search under Page. The cursor keeps `j` and `k`.
#[must_use]
pub fn deck_list_groups() -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        page: vec![CARD_SEARCH_ROW],
        ..row_list_keys(["Move between decks", "First or last deck", "Open the deck"])
    })
}

/// Home's groups: the hand's moves, Esc putting the held card back and Enter lifting it under
/// Navigation, the card keys every card answers under Card, and `/` for the card search under
/// Page. The hand keeps `j` and `k`.
#[must_use]
pub fn home_groups() -> Vec<SheetGroup> {
    const ACROSS: &str = "Previous or next card";
    const ROWS: &str = "Row above or below; in one row, previous or next";
    sheet_groups(ScreenKeys {
        moves: vec![
            (&["←", "→"], ACROSS),
            (&["h", "l"], ACROSS),
            (&["↑", "↓"], ROWS),
            (&["k", "j"], ROWS),
            (&["Esc"], "Put the card back"),
        ],
        open: Some((&["Enter"], "Lift the card")),
        card: card_read_rows_with_send_to(),
        page: vec![CARD_SEARCH_ROW],
        ..ScreenKeys::default()
    })
}

/// A guide's keys: with a `gallery` of more than one screenshot, the arrows and `h` and `l` step
/// it, `j` and `k` scroll the page either way, and `/` puts the cursor in the card search.
#[must_use]
pub fn guide_groups(gallery: bool) -> Vec<SheetGroup> {
    const STEP: &str = "Previous or next screenshot";
    let moves: Vec<SheetRow> = if gallery {
        vec![(&["←", "→"], STEP), (&["h", "l"], STEP)]
    } else {
        Vec::new()
    };
    sheet_groups(ScreenKeys {
        moves,
        page: vec![CARD_SEARCH_ROW],
        steps: true,
        ..ScreenKeys::default()
    })
}

/// The keys of a list of rows the cursor walks as laid out across its groups, two to a line on a
/// wide window (the Sets page's sets, the deck list's decks), `labels` naming its moves, its ends
/// and Enter.
fn row_list_keys([moves, ends, open]: [&'static str; 3]) -> ScreenKeys {
    ScreenKeys {
        moves: vec![
            (&["↑", "↓", "←", "→"], moves),
            (&["h", "j", "k", "l"], moves),
            (&["Home", "End"], ends),
        ],
        open: Some((&["Enter"], open)),
        ..ScreenKeys::default()
    }
}

/// A browse pile's swipe mode (a set's, the card search results'): its two swipes under Swipe, as its dock names them (Next on the left
/// arrow and `h`, Back one on the down arrow, `j` and `u`), the keys that read the card on
/// top under Card, and `/` for the card search under Page, as on the card page. Up and right are
/// no swipe here, as no drag goes up or right.
#[must_use]
pub fn browse_swipe_groups() -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        swipe: vec![
            (&["←", "h"], browse::NEXT),
            (&["↓", "j", "u"], browse::BACK_ONE),
        ],
        card: card_read_rows_with_send_to(),
        page: vec![CARD_SEARCH_ROW],
        ..ScreenKeys::default()
    })
}

/// The card search's results: the cursor's moves over the grid with Enter under Navigation, the
/// keys that read a card (Printings, Send to, Image, Flip and details) under Card, and `/` for
/// the card search under Page.
#[must_use]
pub fn search_results_groups() -> Vec<SheetGroup> {
    card_grid_groups(vec![CARD_SEARCH_ROW])
}

/// A set's cards grid: the card search results' keys, with the filter's under Page.
#[must_use]
pub fn set_cards_groups() -> Vec<SheetGroup> {
    card_grid_groups(vec![(&["f"], "Filter"), FILTER_NAME_ROW])
}

/// A grid of cards the cursor walks: its four ways, both ways of writing them, the ends and Enter
/// opening the cursor's card, the keys that read a card, and `page`, the page's own tools.
fn card_grid_groups(page: Vec<SheetRow>) -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        moves: vec![
            (&["↑", "↓", "←", "→"], "Move between cards"),
            (&["h", "j", "k", "l"], "Move between cards"),
            (&["Home", "End"], "First or last card"),
        ],
        open: Some((&["Enter"], "Open the card")),
        card: card_read_rows_with_send_to(),
        page,
        ..ScreenKeys::default()
    })
}

/// The key that opens the Printings sheet for the card the keys act on.
pub const PRINTINGS_KEY: &str = "p";

/// The sheet's row for [`PRINTINGS_KEY`].
pub const PRINTINGS_ROW: SheetRow = (&[PRINTINGS_KEY], "Printings");

/// `groups` with the hint key's row ([`HINT_ROW`]) taken out, for a page with no hint, where `?`
/// does nothing. A group left with no rows goes too.
#[must_use]
pub fn without_hint(groups: Vec<SheetGroup>) -> Vec<SheetGroup> {
    without_row(groups, HINT_ROW)
}

/// `groups` with the card search's row ([`CARD_SEARCH_ROW`]) taken out, for a page where no card
/// search box shows for `/` to focus. A group left with no rows goes too.
#[must_use]
pub fn without_card_search(groups: Vec<SheetGroup>) -> Vec<SheetGroup> {
    without_row(groups, CARD_SEARCH_ROW)
}

/// `groups` with the form's Enter ([`SUBMIT_ROW`]) taken out, for a page with no one form for
/// Enter to submit. A group left with no rows goes too.
#[must_use]
pub fn without_submit(groups: Vec<SheetGroup>) -> Vec<SheetGroup> {
    without_row(groups, SUBMIT_ROW)
}

/// `groups` with every `gone` row taken out, and any group that leaves empty.
fn without_row(groups: Vec<SheetGroup>, gone: SheetRow) -> Vec<SheetGroup> {
    groups
        .into_iter()
        .map(|group| {
            let rows = group.rows.into_iter().filter(|row| *row != gone);
            SheetGroup::new(group.title, rows)
        })
        .filter(|group| !group.rows.is_empty())
        .collect()
}

/// Every row of `groups` in order, for checks that read the sheet as one list.
#[must_use]
pub fn rows_of(groups: &[SheetGroup]) -> Vec<SheetRow> {
    groups
        .iter()
        .flat_map(|group| group.rows.iter().copied())
        .collect()
}

/// The key that puts the cursor in a page's Quick add. Lowercase only, so Shift+Q stays free.
pub const QUICK_ADD_KEY: &str = "q";

/// The key that opens a screen's filter at its Name section with the name field focused
/// ([`CardKey::FilterByName`]).
pub const FILTER_NAME_KEY: &str = "/";

/// The key that puts the cursor in the wide nav's card search, on a screen that answers no
/// keys of its own.
pub const CARD_SEARCH_KEY: &str = "/";

/// The sheet's row for [`CARD_SEARCH_KEY`], on every page with no keys of its own.
pub const CARD_SEARCH_ROW: SheetRow = (&[CARD_SEARCH_KEY], "Search cards");

/// The sheet's row for [`FILTER_NAME_KEY`], on every screen with a filter.
pub const FILTER_NAME_ROW: SheetRow = (&[FILTER_NAME_KEY], "Filter by name");

/// A deck action the owner's deck page opens from the keyboard, as its dock button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeckAction {
    /// `a`: Add cards.
    AddCards,
    /// `r`: Remove cards.
    RemoveCards,
    /// `e`: Edit deck.
    EditDeck,
}

/// The deck action `key` (`KeyboardEvent.key`) opens on the owner's deck page: `a` Add cards,
/// `r` Remove cards, `e` Edit deck. Lowercase only, so Shift+A and the rest stay free.
#[must_use]
pub fn deck_action_key(key: &str) -> Option<DeckAction> {
    match key {
        "a" => Some(DeckAction::AddCards),
        "r" => Some(DeckAction::RemoveCards),
        "e" => Some(DeckAction::EditDeck),
        _ => None,
    }
}

/// The sheet's rows for [`deck_action_key`]'s keys, in its order.
const DECK_ACTION_ROWS: [SheetRow; 3] = [
    (&["a"], "Add cards"),
    (&["r"], "Remove cards"),
    (&["e"], "Edit deck"),
];

/// The deck cards page's own rows, the read-only page's being only the keys every card answers,
/// with no Quick add.
#[must_use]
pub fn deck_cards_rows(editable: Editable) -> Vec<SheetRow> {
    let reads: Vec<SheetRow> = card_read_rows_with_send_to();
    let moves: [SheetRow; 3] = [
        (&["↑", "↓", "←", "→"], "Move between cards"),
        (&["h", "j", "k", "l"], "Move between cards"),
        (&["Home", "End"], "First or last card"),
    ];
    let open: SheetRow = (&["Enter"], "Open the card");
    let edits: [SheetRow; 7] = [
        (&["m"], "Maybeboard"),
        (&["s"], "Sideboard"),
        (&["Shift+S"], STAR_ROW),
        (&["Shift+F"], FLAG_ROW),
        (&["-"], "One fewer"),
        (&["+"], "One more"),
        (&["u", UNDO_COMBO], "Undo"),
    ];
    let filter: [SheetRow; 2] = [(&["f"], "Filter"), FILTER_NAME_ROW];
    let quick_add: SheetRow = (&[QUICK_ADD_KEY], "Quick add");
    let (edits, quick_add, actions) = match editable {
        Editable::Yes => (&edits[..], Some(quick_add), &DECK_ACTION_ROWS[..]),
        Editable::No => (&[][..], None, &[][..]),
    };
    moves
        .into_iter()
        .chain([open])
        .chain(reads)
        .chain(edits.iter().copied())
        .chain(filter)
        .chain(quick_add)
        .chain(actions.iter().copied())
        .collect()
}

/// How a screen of card rows lays out its lists, which decides the cursor keys its sheet lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListLayout {
    /// One list (Activity's Most skipped, Playstyle's Staples): the cursor moves up and down.
    One,
    /// Two lists side by side (the Commanders screen's Maybeboard and Suggested): left and right
    /// cross between them, as the deck page's columns do.
    SideBySide,
}

/// The rows of a screen of card rows with no editing (the Commander maybeboard, Activity,
/// Playstyle): the cursor's keys, up and down for one list and the deck page's four ways for
/// lists side by side, then the keys that read a card.
#[must_use]
pub fn card_rows_rows(layout: ListLayout) -> Vec<SheetRow> {
    let moves: [SheetRow; 3] = match layout {
        ListLayout::One => [
            (&["↑", "↓"], "Move between cards"),
            (&["j", "k"], "Move between cards"),
            (&["Home", "End"], "First or last card"),
        ],
        ListLayout::SideBySide => [
            (&["↑", "↓", "←", "→"], "Move between cards"),
            (&["h", "j", "k", "l"], "Move between cards"),
            (&["Home", "End"], "First or last card"),
        ],
    };
    let open: SheetRow = (&["Enter"], "Open the card");
    moves
        .into_iter()
        .chain([open])
        .chain(card_read_rows_with_send_to())
        .collect()
}

/// The deck page's way up from a column's top card into the featured cards in its head, and back
/// down into the cards ([`deck_cards::cursor::step_with_head`](crate::deck_cards::cursor::step_with_head)).
pub const FEATURED_ROW: SheetRow = (&["↑", "k"], "Up into the featured cards");

/// The deck cards page's groups: the cursor's moves, the way up into the featured cards, and Enter under Navigation; the keys that
/// read a card, then (owner's page) the ones that change it, under Card; Undo, the filter, then
/// (owner's page) Quick add and Add cards, Remove cards and Edit deck under Page. The cursor keeps
/// `j` and `k`.
#[must_use]
pub fn deck_cards_groups(editable: Editable) -> Vec<SheetGroup> {
    let rows = deck_cards_rows(editable);
    let find = |key: &str| rows.iter().copied().find(|row| row.0.contains(&key));
    let pick =
        |keys: &[&str]| -> Vec<SheetRow> { keys.iter().filter_map(|key| find(key)).collect() };
    sheet_groups(ScreenKeys {
        moves: pick(&["↑", "h", "Home"])
            .into_iter()
            .chain([FEATURED_ROW])
            .collect(),
        open: find("Enter"),
        card: pick(&[
            "p", "Shift+P", "i", "v", "d", "m", "s", "Shift+S", "Shift+F", "-", "+",
        ]),
        page: pick(&["u", "f", FILTER_NAME_KEY, QUICK_ADD_KEY, "a", "r", "e"]),
        ..ScreenKeys::default()
    })
}

/// The Oracle tag examples' groups: its two swipes, then the keys that read a card, `i` lifting
/// the top card as on every swipe screen.
#[must_use]
pub fn examples_groups() -> Vec<SheetGroup> {
    let [next, back, details, flip] = examples_rows();
    sheet_groups(ScreenKeys {
        swipe: vec![next, back],
        card: vec![
            PRINTINGS_ROW,
            SEND_TO_ROW,
            (&["i"], IMAGE_ROW),
            flip,
            details,
        ],
        ..ScreenKeys::default()
    })
}

/// A screen of card rows with no editing (the Commander maybeboard, Activity, Playstyle), its
/// lists laid out as `layout`: the cursor's moves and Enter under Navigation, the keys that read
/// a card under Card, and `/` for the card search under Page. The cursor keeps `j` and `k`.
#[must_use]
pub fn card_rows_groups(layout: ListLayout) -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        page: vec![CARD_SEARCH_ROW],
        ..card_rows_keys(layout)
    })
}

/// The web's Commanders screen's groups: two lists of card rows side by side
/// ([`card_rows_groups`]), with the one filter over both lists, that filter at its name and
/// Quick add under Page.
#[must_use]
pub fn commander_maybeboard_groups() -> Vec<SheetGroup> {
    sheet_groups(ScreenKeys {
        page: vec![
            (&["f"], "Filter both lists"),
            (&[FILTER_NAME_KEY], "Filter both lists by name"),
            (&[QUICK_ADD_KEY], "Quick add"),
        ],
        ..card_rows_keys(ListLayout::SideBySide)
    })
}

/// The keys of a screen of card rows laid out as `layout`: its cursor's moves, Enter and the keys
/// that read a card.
fn card_rows_keys(layout: ListLayout) -> ScreenKeys {
    let rows = card_rows_rows(layout);
    let find = |key: &str| rows.iter().copied().find(|row| row.0.contains(&key));
    ScreenKeys {
        moves: ["↑", "j", "Home"]
            .iter()
            .filter_map(|key| find(key))
            .collect(),
        open: find("Enter"),
        card: card_read_rows_with_send_to(),
        ..ScreenKeys::default()
    }
}

/// The keys that read a card under the cursor or open: Printings, Image, Flip and details. A deck
/// page lists them after its cursor's keys, as a screen of card rows does
/// ([`card_rows_rows`]).
#[must_use]
pub fn card_read_rows() -> [SheetRow; 4] {
    [
        (&["p"], "Printings"),
        (&["i"], IMAGE_ROW),
        (&["v"], FLIP_ROW),
        (&["d"], "Card details"),
    ]
}

/// The key that opens Send to for the card the keys act on, where its details offer Send to.
/// Shift+P, so `p` stays Printings.
pub const SEND_TO_KEY: &str = "P";

/// The sheet's row for [`SEND_TO_KEY`].
pub const SEND_TO_ROW: SheetRow = (&["Shift+P"], "[[send]] Send to");

/// [`card_read_rows`] with [`SEND_TO_ROW`] beside Printings, for a screen whose card details
/// offer Send to.
#[must_use]
pub fn card_read_rows_with_send_to() -> Vec<SheetRow> {
    let [printings, rest @ ..] = card_read_rows();
    [printings, SEND_TO_ROW].into_iter().chain(rest).collect()
}

/// What the `i` row does: the Image button's icon with its name, so the sheet teaches the icon.
pub const IMAGE_ROW: &str = "[[image]] Image";

/// What the `v` row does: the Flip button's icon and name, and Meld's, since `v` toggles a meld
/// half's Meld where a card has one face.
pub const FLIP_ROW: &str = "[[flip]] Flip or [[meld]] meld";

/// What the Shift+S row does: the Star toggle's icon with its name.
const STAR_ROW: &str = "[[star]] Star";

/// What the Shift+F row does: the Flag toggle's icon with its name.
const FLAG_ROW: &str = "[[flag]] Flag";

/// One run of a sheet row's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowPart<'a> {
    /// Words, drawn as they are.
    Text(&'a str),
    /// A `[[name]]` token naming an icon button, drawn as its icon in a key chip.
    Icon(KeyIcon),
}

/// A sheet row's text in runs: each `[[name]]` an icon button's icon, the rest words. A name no
/// icon has, or an unclosed `[[`, stays words.
#[must_use]
pub fn row_parts(does: &str) -> Vec<RowPart<'_>> {
    let mut parts = Vec::new();
    let mut rest = does;
    while let Some((before, after)) = rest.split_once("[[") {
        let Some((name, tail)) = after.split_once("]]") else {
            break;
        };
        if !before.is_empty() {
            parts.push(RowPart::Text(before));
        }
        let token_len = name.len().saturating_add(4);
        let token = rest
            .get(before.len()..before.len().saturating_add(token_len))
            .unwrap_or(name);
        parts.push(KeyIcon::from_name(name).map_or(RowPart::Text(token), RowPart::Icon));
        rest = tail;
    }
    if !rest.is_empty() || parts.is_empty() {
        parts.push(RowPart::Text(rest));
    }
    parts
}

/// The Oracle tag examples' own rows: every arrow and swipe letter moves through the pile, left
/// and up (`h`, `k`) to the next card, down and right (`j`, `l`, `u`) back one, then the card keys
/// that read.
#[must_use]
pub fn examples_rows() -> [SheetRow; 4] {
    [
        (&["←", "↑", "h", "k"], "Next"),
        (&["↓", "→", "j", "l", "u"], "Back one"),
        (&["d"], "Card details"),
        (&["v"], FLIP_ROW),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_send_to_row_shows_the_button_s_paper_plane() {
        assert_eq!(
            row_parts(SEND_TO_ROW.1),
            [RowPart::Icon(KeyIcon::Send), RowPart::Text(" Send to")]
        );
    }

    #[test]
    fn a_row_reads_its_icons_as_icons_and_its_words_as_words() {
        assert_eq!(
            row_parts("[[flip]] Flip or [[meld]] meld"),
            [
                RowPart::Icon(KeyIcon::Flip),
                RowPart::Text(" Flip or "),
                RowPart::Icon(KeyIcon::Meld),
                RowPart::Text(" meld"),
            ]
        );
        assert_eq!(row_parts("Printings"), [RowPart::Text("Printings")]);
        assert_eq!(
            row_parts("[[nope]] stays"),
            [RowPart::Text("[[nope]]"), RowPart::Text(" stays")],
            "a name no icon has stays words"
        );
        assert_eq!(
            row_parts("open [[ never closes"),
            [RowPart::Text("open [[ never closes")]
        );
    }

    #[test]
    fn an_icon_row_names_its_button_beside_the_icon() {
        let rows = card_read_rows();
        let does = |key: &str| {
            rows.iter()
                .find(|(keys, _)| keys == &[key])
                .map(|(_, does)| *does)
        };
        assert_eq!(does("i"), Some("[[image]] Image"));
        assert_eq!(does("v"), Some("[[flip]] Flip or [[meld]] meld"));
        let star = deck_cards_rows(Editable::Yes)
            .into_iter()
            .find(|(keys, _)| keys == &["Shift+S"])
            .map(|(_, does)| does);
        assert_eq!(star, Some("[[star]] Star"));
    }

    /// Each group's title and its rows' first keys.
    fn outline(groups: &[SheetGroup]) -> Vec<(&'static str, Vec<&'static str>)> {
        groups
            .iter()
            .map(|group| {
                let firsts = group
                    .rows
                    .iter()
                    .filter_map(|(keys, _)| keys.first().copied());
                (group.title, firsts.collect())
            })
            .collect()
    }

    #[test]
    fn the_owner_s_deck_page_groups_its_keys_as_approved() {
        assert_eq!(
            outline(&deck_cards_groups(Editable::Yes)),
            vec![
                (
                    "Navigation",
                    vec!["↑", "h", "Home", "↑", "gg", "Shift+G", "Enter"]
                ),
                (
                    "Card",
                    vec![
                        "p", "Shift+P", "i", "v", "d", "m", "s", "Shift+S", "Shift+F", "-", "+"
                    ]
                ),
                (
                    "Page",
                    vec![
                        "u", "f", "/", "q", "a", "r", "e", "t", "?", "Shift+H", "Esc"
                    ]
                ),
                ("In printings", vec!["←", "h", "v", "i"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
    }

    #[test]
    fn the_owner_s_deck_page_opens_add_remove_and_edit_with_a_r_and_e() {
        assert_eq!(deck_action_key("a"), Some(DeckAction::AddCards));
        assert_eq!(deck_action_key("r"), Some(DeckAction::RemoveCards));
        assert_eq!(deck_action_key("e"), Some(DeckAction::EditDeck));
        for key in ["A", "R", "E", "b", "c", "x", "/", "Enter"] {
            assert_eq!(deck_action_key(key), None, "{key}");
        }
        let rows = rows_of(&deck_cards_groups(Editable::Yes));
        for (key, does) in [
            ("a", "Add cards"),
            ("r", "Remove cards"),
            ("e", "Edit deck"),
        ] {
            assert!(rows.contains(&(&[key][..], does)), "{key}: {does}");
        }
    }

    #[test]
    fn a_shared_deck_groups_only_the_keys_every_card_answers() {
        assert_eq!(
            outline(&deck_cards_groups(Editable::No)),
            vec![
                (
                    "Navigation",
                    vec!["↑", "h", "Home", "↑", "gg", "Shift+G", "Enter"]
                ),
                ("Card", vec!["p", "Shift+P", "i", "v", "d"]),
                ("Page", vec!["f", "/", "t", "?", "Shift+H", "Esc"]),
                ("In printings", vec!["←", "h", "v", "i"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
    }

    #[test]
    fn a_screen_with_no_keys_lists_the_steps_and_the_keys_every_page_has() {
        assert_eq!(
            outline(&everywhere_groups()),
            vec![
                ("Navigation", vec!["gg", "Shift+G", "j", "k"]),
                ("Page", vec!["/", "Enter", "t", "?", "Shift+H", "Esc"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
        assert!(
            !rows_of(&without_submit(everywhere_groups())).contains(&SUBMIT_ROW),
            "a page with no one form drops Enter"
        );
        assert!(
            rows_of(&everywhere_groups()).contains(&CARD_SEARCH_ROW),
            "/ says it searches cards"
        );
    }

    #[test]
    fn a_card_page_lists_p_for_printings_and_shift_p_for_send_to_beside_the_keys_every_page_has() {
        assert_eq!(
            outline(&card_page_groups()),
            vec![
                ("Navigation", vec!["gg", "Shift+G", "j", "k"]),
                ("Card", vec!["p", "Shift+P"]),
                ("Page", vec!["/", "t", "?", "Shift+H", "Esc"]),
                ("In printings", vec!["←", "h", "v", "i"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
    }

    #[test]
    fn every_card_answers_the_same_five_keys_and_lists_each_for_the_drawer() {
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            let read = card_read_key(&key);
            assert_eq!(
                read.is_some(),
                CARD_READ_KEYS.contains(&key.as_str()),
                "{key}"
            );
            assert_eq!(
                read == Some(CardReadKey::Flip),
                card_key(&key) == Some(CardKey::Flip),
                "{key}"
            );
            assert_eq!(
                read == Some(CardReadKey::Details),
                card_key(&key) == Some(CardKey::Details),
                "{key}"
            );
        }
        assert_eq!(card_read_key("p"), Some(CardReadKey::Printings));
        assert_eq!(card_read_key(SEND_TO_KEY), Some(CardReadKey::SendTo));
        assert_eq!(card_read_key("I"), Some(CardReadKey::Image));
    }

    #[test]
    fn home_lists_the_hand_s_moves_its_esc_its_enter_and_the_card_keys() {
        assert_eq!(
            outline(&home_groups()),
            vec![
                (
                    "Navigation",
                    vec!["←", "h", "↑", "k", "Esc", "gg", "Shift+G", "Enter"]
                ),
                ("Card", vec!["p", "Shift+P", "i", "v", "d"]),
                ("Page", vec!["/", "t", "?", "Shift+H", "Esc"]),
                ("In printings", vec!["←", "h", "v", "i"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
    }

    #[test]
    fn the_hand_answers_its_arrows_and_lowercase_vim_letters() {
        for key in HAND_KEYS {
            assert!(hand_key(key).is_some(), "{key}");
        }
        assert_eq!(hand_key("h"), hand_key("ArrowLeft"));
        assert_eq!(hand_key("j"), Some(HandKey::Down));
        for key in ["H", "L", "J", "K", "Enter", "Escape"] {
            assert_eq!(hand_key(key), None, "{key}");
        }
    }

    #[test]
    fn the_sets_page_lists_its_cursor_and_f_for_its_years() {
        assert_eq!(
            outline(&sets_groups()),
            vec![
                (
                    "Navigation",
                    vec!["↑", "h", "Home", "gg", "Shift+G", "Enter"]
                ),
                ("Page", vec!["f", "/", "t", "?", "Shift+H", "Esc"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
        assert_eq!(card_key(SETS_YEARS_ROW.0[0]), Some(CardKey::Filter));
    }

    #[test]
    fn the_deck_list_lists_its_cursor_and_enter() {
        let groups = deck_list_groups();
        assert_eq!(
            outline(&groups),
            vec![
                (
                    "Navigation",
                    vec!["↑", "h", "Home", "gg", "Shift+G", "Enter"]
                ),
                ("Page", vec!["/", "t", "?", "Shift+H", "Esc"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
        assert!(
            rows_of(&groups).contains(&(&["Enter"], "Open the deck")),
            "Enter opens the deck"
        );
    }

    #[test]
    fn the_search_results_list_the_cursor_and_the_card_keys() {
        assert_eq!(
            outline(&search_results_groups()),
            vec![
                (
                    "Navigation",
                    vec!["↑", "h", "Home", "gg", "Shift+G", "Enter"]
                ),
                ("Card", vec!["p", "Shift+P", "i", "v", "d"]),
                ("Page", vec!["/", "t", "?", "Shift+H", "Esc"]),
                ("In printings", vec!["←", "h", "v", "i"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
    }

    #[test]
    fn a_page_with_no_card_search_showing_loses_only_the_slash_row() {
        let groups = without_card_search(everywhere_groups());
        assert!(!rows_of(&groups).contains(&CARD_SEARCH_ROW), "{groups:?}");
        assert_eq!(
            outline(&groups),
            vec![
                ("Navigation", vec!["gg", "Shift+G", "j", "k"]),
                ("Page", vec!["Enter", "t", "?", "Shift+H", "Esc"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
        assert!(
            rows_of(&without_card_search(deck_cards_groups(Editable::Yes)))
                .contains(&FILTER_NAME_ROW),
            "a screen's own / stays"
        );
    }

    #[test]
    fn a_page_with_no_hint_loses_only_the_hint_key() {
        assert_eq!(
            outline(&without_hint(everywhere_groups())),
            vec![
                ("Navigation", vec!["gg", "Shift+G", "j", "k"]),
                ("Page", vec!["/", "Enter", "t", "Shift+H", "Esc"]),
                ("In themes", vec!["↑", "h", "gg", "Enter"]),
            ]
        );
        let only_hint = vec![SheetGroup::new("Page", [HINT_ROW])];
        assert!(without_hint(only_hint).is_empty(), "an emptied group goes");
    }

    #[test]
    fn the_examples_list_every_arrow_and_swipe_letter_their_pile_moves_on() {
        let [next, back, ..] = examples_rows();
        for key in ["←", "↑", "h", "k"] {
            assert!(next.0.contains(&key), "{key} goes to the next card");
        }
        for key in ["↓", "→", "j", "l", "u"] {
            assert!(back.0.contains(&key), "{key} goes back one");
        }
    }

    #[test]
    fn the_examples_and_card_rows_group_their_keys() {
        assert_eq!(
            outline(&examples_groups()).get(..3).map(<[_]>::to_vec),
            Some(vec![
                ("Swipe", vec!["←", "↓"]),
                ("Navigation", vec!["gg", "Shift+G"]),
                ("Card", vec!["p", "Shift+P", "i", "v", "d"]),
            ])
        );
        assert_eq!(
            outline(&card_rows_groups(ListLayout::One))
                .get(..2)
                .map(<[_]>::to_vec),
            Some(vec![
                (
                    "Navigation",
                    vec!["↑", "j", "Home", "gg", "Shift+G", "Enter"]
                ),
                ("Card", vec!["p", "Shift+P", "i", "v", "d"]),
            ])
        );
    }

    #[test]
    fn the_commanders_screen_lists_its_two_lists_moves_and_its_one_filter() {
        assert_eq!(
            outline(&commander_maybeboard_groups())
                .get(..3)
                .map(<[_]>::to_vec),
            Some(vec![
                (
                    "Navigation",
                    vec!["↑", "h", "Home", "gg", "Shift+G", "Enter"]
                ),
                ("Card", vec!["p", "Shift+P", "i", "v", "d"]),
                ("Page", vec!["f", "/", "q", "t", "?", "Shift+H", "Esc"]),
            ]),
            "two lists side by side: h and l cross between them"
        );
        let rows = rows_of(&commander_maybeboard_groups());
        for row in [
            (&["f"][..], "Filter both lists"),
            (&["/"][..], "Filter both lists by name"),
            (&["q"][..], "Quick add"),
        ] {
            assert!(rows.contains(&row), "{row:?}");
        }
    }

    #[test]
    fn lists_side_by_side_list_left_and_right_as_the_deck_page_does() {
        let moves =
            |layout| -> Vec<SheetRow> { card_rows_rows(layout).into_iter().take(3).collect() };
        assert_eq!(
            moves(ListLayout::SideBySide),
            deck_cards_rows(Editable::No)
                .into_iter()
                .take(3)
                .collect::<Vec<_>>(),
            "the Commanders screen's two lists move as the deck page's columns do"
        );
        assert_eq!(
            moves(ListLayout::One).first().map(|row| row.0),
            Some(&["↑", "↓"][..]),
            "one list moves only up and down"
        );
        assert_eq!(
            outline(&card_rows_groups(ListLayout::SideBySide))
                .first()
                .cloned(),
            Some((
                "Navigation",
                vec!["↑", "h", "Home", "gg", "Shift+G", "Enter"]
            ))
        );
    }

    #[test]
    fn every_key_the_deck_page_answers_is_listed() {
        let listed = |editable| -> Vec<&str> {
            deck_cards_rows(editable)
                .into_iter()
                .flat_map(|(keys, _)| keys.iter().copied())
                .collect()
        };
        let owner = listed(Editable::Yes);
        let shared = listed(Editable::No);
        // The cursor's moves, Home and End among them.
        for key in ["Home", "End"] {
            assert!(owner.contains(&key), "{key} on the owner's deck");
            assert!(shared.contains(&key), "{key} on a shared deck");
        }
        // `q` focuses Quick add, which only the owner's page has; `/` filters on both.
        assert!(owner.contains(&"q"), "q on the owner's deck: {owner:?}");
        assert!(!shared.contains(&"q"), "a shared deck has no Quick add");
        assert!(owner.contains(&"/"), "/ on the owner's deck: {owner:?}");
        assert!(shared.contains(&"/"), "/ on a shared deck: {shared:?}");
    }

    #[test]
    fn a_read_only_deck_lists_only_the_keys_every_card_answers() {
        let read_only: Vec<&str> = deck_cards_rows(Editable::No)
            .into_iter()
            .flat_map(|(keys, _)| keys.iter().copied())
            .collect();
        assert_eq!(
            read_only,
            [
                "↑", "↓", "←", "→", "h", "j", "k", "l", "Home", "End", "Enter", "p", "Shift+P",
                "i", "v", "d", "f", "/"
            ]
        );
        let editable = deck_cards_rows(Editable::Yes);
        for key in ["m", "s", "Shift+S", "-", "+", "u", UNDO_COMBO] {
            assert!(
                editable.iter().any(|(keys, _)| keys.contains(&key)),
                "{key} on the owner's deck"
            );
            assert!(!read_only.contains(&key), "{key} on a shared deck");
        }
    }

    #[test]
    fn the_global_keys_are_exactly_the_ones_global_key_acts_on() {
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            assert_eq!(
                global_key(&key).is_some(),
                GLOBAL_KEYS.contains(&key.as_str()),
                "{key}"
            );
        }
    }

    #[test]
    fn every_screen_with_card_keys_lists_the_printings_sheet_s_keys_and_v_among_them() {
        let screens = [
            deck_cards_groups(Editable::Yes),
            deck_cards_groups(Editable::No),
            card_rows_groups(ListLayout::One),
            card_rows_groups(ListLayout::SideBySide),
            examples_groups(),
        ];
        for groups in screens {
            let printings = groups
                .iter()
                .find(|group| group.title == IN_PRINTINGS)
                .map(|group| group.rows.clone());
            assert_eq!(printings, Some(PRINTINGS_SHEET_ROWS.to_vec()), "{groups:?}");
        }
        assert!(
            PRINTINGS_SHEET_ROWS.contains(&(&["v"][..], FLIP_ROW)),
            "v flips or melds the printings"
        );
        assert!(
            !everywhere_groups().iter().any(|g| g.title == IN_PRINTINGS),
            "a screen with no cards has no Printings sheet"
        );
    }

    #[test]
    fn i_lifts_the_printing_in_view_as_it_does_a_card() {
        for key in ["i", "I"] {
            assert_eq!(flow_key(key), Some(FlowKey::Image), "{key}");
        }
        assert!(PRINTINGS_SHEET_ROWS.contains(&(&["i"][..], IMAGE_ROW)));
    }

    /// With a card lifted, `v` turns the lift, as it turns a card anywhere else, and `i` sets it
    /// down; the lift takes both, so the swipe card under it never turns.
    #[test]
    fn a_lifted_card_takes_v_and_i_from_the_screen_behind() {
        for key in LIFT_KEYS {
            assert!(lift_key(key).is_some(), "{key} is a lift key");
        }
        for key in ["v", "V"] {
            assert_eq!(lift_key(key), Some(LiftKey::Flip), "{key}");
            assert_eq!(card_key(key), Some(CardKey::Flip), "{key}");
        }
        for key in ["i", "I"] {
            assert_eq!(lift_key(key), Some(LiftKey::SetDown), "{key}");
            assert_eq!(flow_key(key), Some(FlowKey::Image), "{key}");
        }
        for key in ["h", "l", "ArrowLeft", "d", "f", "p", "Escape"] {
            assert_eq!(lift_key(key), None, "{key} is left to the screen");
        }
    }

    #[test]
    fn v_flips_or_melds_the_printings_as_it_does_a_card() {
        for key in ["v", "V"] {
            assert_eq!(flow_key(key), Some(FlowKey::Flip), "{key}");
            assert_eq!(card_key(key), Some(CardKey::Flip), "{key}");
        }
        assert_eq!(flow_key("ArrowLeft"), Some(FlowKey::Back));
        assert_eq!(flow_key("Enter"), Some(FlowKey::Select));
    }

    #[test]
    fn the_deck_page_lists_the_way_up_into_its_featured_cards() {
        for editable in [Editable::Yes, Editable::No] {
            let groups = deck_cards_groups(editable);
            let navigation = groups
                .iter()
                .find(|group| group.title == page_keys::NAVIGATION)
                .map_or_else(Vec::new, |group| group.rows.clone());
            assert!(navigation.contains(&FEATURED_ROW), "{navigation:?}");
        }
        assert!(
            !rows_of(&card_rows_groups(ListLayout::SideBySide)).contains(&FEATURED_ROW),
            "screens of card rows have no featured cards"
        );
    }

    #[test]
    fn esc_goes_back_only_where_the_screen_says_so() {
        let back = rows_of(&going_back_groups());
        assert!(back.contains(&ESC_BACK_ROW), "{back:?}");
        assert!(
            !back.contains(&page_keys::CLOSE_ROW),
            "one Esc row: {back:?}"
        );
        for groups in [everywhere_groups(), deck_cards_groups(Editable::Yes)] {
            let rows = rows_of(&groups);
            assert!(rows.contains(&page_keys::CLOSE_ROW), "{rows:?}");
            assert!(!rows.contains(&ESC_BACK_ROW), "{rows:?}");
        }
        assert_eq!(
            ESC_BACK_ROW,
            (&["Esc"][..], "Close the open sheet, or go back")
        );
    }

    #[test]
    fn f_v_and_d_mean_the_same_everywhere() {
        assert_eq!(card_key("f"), Some(CardKey::Filter));
        assert_eq!(card_key("V"), Some(CardKey::Flip));
        assert_eq!(card_key("d"), Some(CardKey::Details));
        assert_eq!(card_key("x"), None);
    }

    #[test]
    fn slash_opens_the_filter_at_its_name_and_q_opens_quick_add() {
        assert_eq!(card_key("/"), Some(CardKey::FilterByName));
        for key in ["q", "Q"] {
            assert_eq!(
                card_key(key),
                None,
                "{key} is Quick add's, not the filter's"
            );
        }
        let owner = rows_of(&deck_cards_groups(Editable::Yes));
        assert!(owner.contains(&(&["q"][..], "Quick add")), "{owner:?}");
        assert!(owner.contains(&(&["/"][..], "Filter by name")), "{owner:?}");
        let shared = rows_of(&deck_cards_groups(Editable::No));
        assert!(
            shared.contains(&(&["/"][..], "Filter by name")),
            "{shared:?}"
        );
        assert!(
            !shared.iter().any(|(_, does)| *does == "Quick add"),
            "a shared deck has no Quick add: {shared:?}"
        );
    }
}
