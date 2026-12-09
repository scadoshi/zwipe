//! The web's keyboard shortcuts: which key does what on
//! the swipe screens, in Printings and everywhere, and the rows the shortcuts sheet lists on each
//! screen that offers it. When a key reaches a screen at all is `components::keys`' guard,
//! re-exported here for `swipe_stack` and the deck screens.

pub use components::keys::{
    KEYED_MODAL, MODAL_HINT_BUTTON, MODAL_SELECTORS, OVERLAY_SELECTORS, STACK_DETAILS_CLASS,
    TYPING_TAGS, guard_js, guard_js_through, guard_js_with_modifiers, hint_guard_js, modal_hint_js,
    press_first_js,
};
pub use components::swipe_stack::SWIPE_LETTERS;
use components::swipe_stack::{Swipe, swipe_key};
use zwipe_ui::shortcuts::{
    self, Editable, FILTER_NAME_ROW, FLIP_ROW, IMAGE_ROW, ListLayout, ScreenKeys, SheetGroup,
    SheetRow, card_page_groups, card_rows_groups, commander_maybeboard_groups, deck_cards_groups,
    examples_groups, rows_of, search_results_groups,
};
pub use zwipe_ui::shortcuts::{
    CardKey, DeckAction, FlowKey, GLOBAL_KEYS, GlobalKey, HINT_KEY, QUICK_ADD_KEY, SEND_TO_KEY,
    UNDO_COMBO, card_key, deck_action_key, flow_key, global_key, undo_letter,
};

/// What a key does on a swipe screen (Add, Remove, Commander swipe): the same action as its
/// swipe or dock button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// A swipe in this direction: right adds, left skips, up maybeboards, down undoes.
    Swipe(Swipe),
    /// Opens Printings for the card on top.
    Printings,
    /// Opens Send to for the card on top.
    SendTo,
    /// Shows or hides the card details.
    Details,
    /// Lifts the card on top, as the dock's Image button does.
    Image,
    /// Flips the card on top to its other face, for a card with two.
    Flip,
    /// Opens the filter.
    Filter,
    /// Opens the filter at its Name section, the name field focused.
    FilterByName,
    /// Deals the pile again.
    Refresh,
    /// Turns Synergy on or off.
    Synergy,
}

/// The shortcut `key` (a `KeyboardEvent.key`) stands for on a swipe screen. Letters answer in
/// either case, so Caps Lock doesn't turn them off, except `H`, which opens the shortcuts sheet.
#[must_use]
pub fn swipe_screen_shortcut(key: &str) -> Option<Shortcut> {
    match card_key(key) {
        Some(CardKey::Filter) => return Some(Shortcut::Filter),
        Some(CardKey::FilterByName) => return Some(Shortcut::FilterByName),
        Some(CardKey::Flip) => return Some(Shortcut::Flip),
        Some(CardKey::Details) => return Some(Shortcut::Details),
        None => {}
    }
    if let Some(swipe) = swipe_key(key) {
        return Some(Shortcut::Swipe(swipe));
    }
    let shortcut = match key {
        "p" => Shortcut::Printings,
        "i" | "I" => Shortcut::Image,
        shortcuts::SEND_TO_KEY => Shortcut::SendTo,
        "r" | "R" => Shortcut::Refresh,
        "s" | "S" => Shortcut::Synergy,
        _ => return None,
    };
    Some(shortcut)
}

/// What one swipe screen calls its four swipes, as its dock buttons say them, and whether it has
/// Synergy. `up` is `None` on a screen with no up swipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeLabels {
    /// The right swipe.
    pub right: &'static str,
    /// The left swipe.
    pub left: &'static str,
    /// The up swipe, if the screen has one.
    pub up: Option<&'static str>,
    /// The down swipe.
    pub down: &'static str,
    /// Whether the screen has Synergy, which `s` turns on or off.
    pub synergy: bool,
    /// Whether `p` opens Printings for the card on top.
    pub printings: bool,
    /// Whether Esc goes back from the screen once nothing is open: a deck's Add and Remove.
    pub goes_back: bool,
}

impl SwipeLabels {
    /// The labels without the up swipe, for a screen that offers none.
    #[must_use]
    pub const fn without_up(self) -> Self {
        Self { up: None, ..self }
    }

    /// The screen's swipe dock: left, up, down, right, each with its label.
    #[must_use]
    pub fn buttons(self) -> Vec<(Swipe, &'static str)> {
        [
            Some((Swipe::Left, self.left)),
            self.up.map(|up| (Swipe::Up, up)),
            Some((Swipe::Down, self.down)),
            Some((Swipe::Right, self.right)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// Add's swipes.
pub const ADD_LABELS: SwipeLabels = SwipeLabels {
    right: "Add",
    left: "Skip",
    up: Some("Maybeboard"),
    down: "Undo",
    synergy: true,
    printings: true,
    goes_back: true,
};

/// Remove's swipes.
pub const REMOVE_LABELS: SwipeLabels = SwipeLabels {
    right: "Remove",
    left: "Keep",
    up: Some("Move"),
    down: "Undo",
    synergy: false,
    printings: true,
    goes_back: true,
};

/// Commander swipe's swipes; a mode that saves nothing for later has no up swipe.
pub const SELECT_LABELS: SwipeLabels = SwipeLabels {
    right: "Pick",
    left: "Skip",
    up: Some("Save"),
    down: "Undo",
    synergy: false,
    printings: true,
    goes_back: false,
};

/// A screen that offers the shortcuts sheet, which decides the keys the sheet lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutsScreen {
    /// A swipe screen, its swipes named as its dock names them.
    Swipe(SwipeLabels),
    /// The deck cards screen, whose keys act on the card under the cursor, else the open one.
    DeckCards,
    /// An Oracle tag's example cards, swiped through in their modal.
    Examples,
    /// A screen of card rows with no editing (Playstyle, Activity), whose keys act on the card
    /// under the cursor, else the open one, its lists laid out as the layout says.
    CardRows(ListLayout),
    /// The Commanders screen: its Maybeboard and Suggested lists of card rows side by side, with
    /// its filter and Quick add.
    CommanderMaybeboard,
    /// A deck's Edit: the keys every page has, and Esc going back to the deck once nothing is open.
    EditDeck,
    /// A card page showing one card: `p` for its Printings, Shift+P for its Send to and `/` for
    /// the card search.
    CardPage,
    /// The card search's results: the cursor over the grid, the keys that read the cursor's card
    /// and `/` for the card search.
    SearchResults,
    /// The Sets page: the cursor over the sets, `f` for the Year popout and `/` for the card
    /// search.
    Sets,
    /// The deck list: the cursor over the decks.
    DeckList,
    /// A set's cards grid: the card search results' keys, with `f` and `/` for the filter.
    SetCards,
    /// A browse pile's swipe mode, a set's or the card search results': Next and Back one, and
    /// the keys that read the card on top.
    BrowseSwipe,
}

/// What a card key does on a grid of cards (the card search's results, a set's cards), to the
/// cursor's card, else the hovered one, else the one whose details are open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardGridKey {
    /// Opens the card's Printings sheet.
    Printings,
    /// Opens the card's Send to, or the login page for a visitor.
    SendTo,
    /// Opens or closes the card's details drawer.
    Details,
    /// Lifts the card up close.
    Image,
    /// Flips the card to its other face, or toggles a meld half's Meld.
    Flip,
}

/// The card grid key `key` (a `KeyboardEvent.key`) stands for: `p` Printings and Shift+P Send to
/// as on the card page, `i` the image as on the deck page, `d` and `v` as every screen reads them
/// ([`card_key`]).
#[must_use]
pub fn card_grid_key(key: &str) -> Option<CardGridKey> {
    match card_key(key) {
        Some(CardKey::Details) => return Some(CardGridKey::Details),
        Some(CardKey::Flip) => return Some(CardGridKey::Flip),
        Some(CardKey::Filter | CardKey::FilterByName) | None => {}
    }
    if matches!(key, "i" | "I") {
        return Some(CardGridKey::Image);
    }
    match card_page_key(key)? {
        CardPageKey::Printings => Some(CardGridKey::Printings),
        CardPageKey::SendTo => Some(CardGridKey::SendTo),
        CardPageKey::Search => None,
    }
}

/// What a key does on a card page showing one card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardPageKey {
    /// Opens the card's Printings sheet.
    Printings,
    /// Opens the card's Send to, or the login page for a visitor.
    SendTo,
    /// Puts the cursor in the card search box that shows.
    Search,
}

/// The card page key `key` (a `KeyboardEvent.key`) stands for: `p` Printings, Shift+P (`P`) Send
/// to, as a deck's card details answer them.
#[must_use]
pub fn card_page_key(key: &str) -> Option<CardPageKey> {
    match key {
        shortcuts::PRINTINGS_KEY => Some(CardPageKey::Printings),
        shortcuts::SEND_TO_KEY => Some(CardPageKey::SendTo),
        shortcuts::CARD_SEARCH_KEY => Some(CardPageKey::Search),
        _ => None,
    }
}

/// The groups the shortcuts sheet lists on `screen` ([`shortcuts::sheet_groups`]): each key, with
/// its vim letter if it has one, and what it does, the screen's own under their headings and the
/// keys every screen answers among them.
#[must_use]
pub fn sheet_groups(screen: &ShortcutsScreen) -> Vec<SheetGroup> {
    match screen {
        ShortcutsScreen::Swipe(labels) => {
            let swipe = [
                Some((&["→", "l"][..], labels.right)),
                Some((&["←", "h"][..], labels.left)),
                labels.up.map(|up| (&["↑", "k"][..], up)),
                Some((&["↓", "j", "u", UNDO_COMBO][..], labels.down)),
            ];
            let printings = labels.printings.then_some(shortcuts::PRINTINGS_ROW);
            let card = printings.into_iter().chain([
                shortcuts::SEND_TO_ROW,
                (&["d"], "Card details"),
                (&["i"], IMAGE_ROW),
                (&["v"], FLIP_ROW),
            ]);
            let tools: [SheetRow; 3] = [(&["f"], "Filter"), FILTER_NAME_ROW, (&["r"], "Refresh")];
            let synergy = labels.synergy.then_some((&["s"][..], "Synergy on or off"));
            shortcuts::sheet_groups(ScreenKeys {
                swipe: swipe.into_iter().flatten().collect(),
                card: card.collect(),
                page: tools.into_iter().chain(synergy).collect(),
                goes_back: labels.goes_back,
                ..ScreenKeys::default()
            })
        }
        ShortcutsScreen::DeckCards => deck_cards_groups(Editable::Yes),
        ShortcutsScreen::Examples => examples_groups(),
        ShortcutsScreen::EditDeck => shortcuts::going_back_groups(),
        ShortcutsScreen::CardPage => card_page_groups(),
        ShortcutsScreen::CardRows(layout) => card_rows_groups(*layout),
        ShortcutsScreen::CommanderMaybeboard => commander_maybeboard_groups(),
        ShortcutsScreen::SearchResults => search_results_groups(),
        ShortcutsScreen::Sets => shortcuts::sets_groups(),
        ShortcutsScreen::DeckList => shortcuts::deck_list_groups(),
        ShortcutsScreen::SetCards => shortcuts::set_cards_groups(),
        ShortcutsScreen::BrowseSwipe => shortcuts::browse_swipe_groups(),
    }
}

/// [`sheet_groups`] at the window's width: on wide, the swipe screens show a card's details beside
/// it at all times, so their `d` row goes.
#[must_use]
pub fn sheet_groups_at(screen: &ShortcutsScreen, wide: bool) -> Vec<SheetGroup> {
    let mut groups = sheet_groups(screen);
    let beside = matches!(
        screen,
        ShortcutsScreen::Swipe(_) | ShortcutsScreen::Examples | ShortcutsScreen::BrowseSwipe
    );
    if wide && beside {
        for group in &mut groups {
            group.rows.retain(|row| row.0 != ["d"]);
        }
    }
    groups
}

/// Every row [`sheet_groups`] lists on `screen`, in order.
#[must_use]
pub fn sheet_rows(screen: &ShortcutsScreen) -> Vec<SheetRow> {
    rows_of(&sheet_groups(screen))
}

/// Whether `screen`'s own keys use `j` and `k` (the swipes, the deck page's and the card rows'
/// cursor, the examples' down swipe), so they don't scroll the page there.
#[must_use]
pub fn claims_steps(screen: &ShortcutsScreen) -> bool {
    match screen {
        ShortcutsScreen::Swipe(_)
        | ShortcutsScreen::DeckCards
        | ShortcutsScreen::Examples
        | ShortcutsScreen::CardRows(_)
        | ShortcutsScreen::CommanderMaybeboard
        | ShortcutsScreen::SearchResults
        | ShortcutsScreen::SetCards
        | ShortcutsScreen::BrowseSwipe
        | ShortcutsScreen::Sets
        | ShortcutsScreen::DeckList => true,
        ShortcutsScreen::EditDeck | ShortcutsScreen::CardPage => false,
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::deck_cards::{cursor, keys as hover_keys};
    use zwipe_ui::shortcuts::{PRINTINGS_SHEET_ROWS, THEME_SHEET_ROWS};

    use super::*;

    /// The keys of every row the sheet lists on `screen` at `wide`.
    fn keys_at(screen: &ShortcutsScreen, wide: bool) -> Vec<&'static [&'static str]> {
        rows_of(&sheet_groups_at(screen, wide))
            .into_iter()
            .map(|row| row.0)
            .collect()
    }

    /// On wide the details sit beside the card, so the swipe screens list no `d`; phones and the
    /// deck page keep it.
    #[test]
    fn wide_swipe_screens_drop_the_details_key() {
        let d: &[&str] = &["d"];
        for screen in [
            ShortcutsScreen::Swipe(ADD_LABELS),
            ShortcutsScreen::Examples,
            ShortcutsScreen::BrowseSwipe,
        ] {
            assert!(!keys_at(&screen, true).contains(&d), "{screen:?}");
            assert!(keys_at(&screen, false).contains(&d), "{screen:?}");
        }
        assert!(keys_at(&ShortcutsScreen::DeckCards, true).contains(&d));
    }

    #[test]
    fn the_card_grids_answer_the_card_keys_their_sheets_list() {
        for (key, does) in [
            ("p", CardGridKey::Printings),
            ("P", CardGridKey::SendTo),
            ("d", CardGridKey::Details),
            ("D", CardGridKey::Details),
            ("v", CardGridKey::Flip),
            ("V", CardGridKey::Flip),
            ("i", CardGridKey::Image),
            ("I", CardGridKey::Image),
        ] {
            assert_eq!(card_grid_key(key), Some(does), "{key}");
        }
        for key in ["/", "f", "m", "s", "u", "H", "Enter"] {
            assert_eq!(card_grid_key(key), None, "{key}");
        }
        for (screen, page) in [
            (ShortcutsScreen::SearchResults, &["/"][..]),
            (ShortcutsScreen::SetCards, &["f", "/"][..]),
        ] {
            let listed: Vec<&str> = sheet_rows(&screen)
                .into_iter()
                .flat_map(|(keys, _)| keys.iter().copied())
                .collect();
            for key in [
                "p", "Shift+P", "i", "d", "v", "Enter", "Home", "h", "Shift+H",
            ]
            .iter()
            .chain(page)
            {
                assert!(listed.contains(key), "{screen:?}: {key}");
            }
            assert!(
                claims_steps(&screen),
                "{screen:?}: the cursor keeps j and k"
            );
        }
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            assert_eq!(
                card_grid_key(&key).is_some(),
                crate::inbound::cards::row_keys::ROW_KEYS.contains(&key.as_str()),
                "{key}: every card key reaches the page through the drawer"
            );
        }
    }

    #[test]
    fn arrows_and_vim_letters_swipe() {
        for (keys, swipe) in [
            (&["ArrowRight", "l", "L"][..], Swipe::Right),
            (&["ArrowLeft", "h"][..], Swipe::Left),
            (&["ArrowUp", "k", "K"][..], Swipe::Up),
            (&["ArrowDown", "j", "J"][..], Swipe::Down),
        ] {
            for key in keys {
                assert_eq!(
                    swipe_screen_shortcut(key),
                    Some(Shortcut::Swipe(swipe)),
                    "{key}"
                );
            }
        }
    }

    #[test]
    fn add_s_maybeboard_pile_lists_no_printings_or_synergy() {
        let listed = |labels: SwipeLabels| -> Vec<&str> {
            sheet_rows(&ShortcutsScreen::Swipe(labels))
                .into_iter()
                .flat_map(|(keys, _)| keys.iter().copied())
                .collect()
        };
        let search = listed(ADD_LABELS);
        assert!(search.contains(&"p") && search.contains(&"s"), "{search:?}");
        let pile = listed(SwipeLabels {
            synergy: false,
            printings: false,
            ..ADD_LABELS
        });
        assert!(!pile.contains(&"p") && !pile.contains(&"s"), "{pile:?}");
        assert!(pile.contains(&"Shift+P"), "Send to stays: {pile:?}");
        let saved = sheet_rows(&ShortcutsScreen::Swipe(SELECT_LABELS.without_up()));
        assert!(
            !saved.iter().any(|(_, does)| *does == "Save"),
            "no up swipe, no Save row: {saved:?}"
        );
    }

    #[test]
    fn add_and_remove_say_esc_goes_back_and_commander_swipe_does_not() {
        for labels in [ADD_LABELS, REMOVE_LABELS] {
            let rows = sheet_rows(&ShortcutsScreen::Swipe(labels));
            assert!(rows.contains(&shortcuts::ESC_BACK_ROW), "{rows:?}");
        }
        let select = sheet_rows(&ShortcutsScreen::Swipe(SELECT_LABELS));
        assert!(!select.contains(&shortcuts::ESC_BACK_ROW), "{select:?}");
    }

    #[test]
    fn letters_open_the_dock_actions() {
        for (key, shortcut) in [
            ("p", Shortcut::Printings),
            ("d", Shortcut::Details),
            ("i", Shortcut::Image),
            ("I", Shortcut::Image),
            ("v", Shortcut::Flip),
            ("V", Shortcut::Flip),
            ("f", Shortcut::Filter),
            ("/", Shortcut::FilterByName),
            ("r", Shortcut::Refresh),
            ("s", Shortcut::Synergy),
            ("P", Shortcut::SendTo),
            ("S", Shortcut::Synergy),
        ] {
            assert_eq!(swipe_screen_shortcut(key), Some(shortcut), "{key}");
        }
    }

    #[test]
    fn other_keys_do_nothing_on_a_swipe_screen() {
        for key in ["a", "x", "Enter", " ", "Escape", "?", "q", "Tab", "1"] {
            assert_eq!(swipe_screen_shortcut(key), None, "{key}");
        }
    }

    #[test]
    fn the_cover_flow_moves_and_selects() {
        assert_eq!(flow_key("ArrowLeft"), Some(FlowKey::Back));
        assert_eq!(flow_key("h"), Some(FlowKey::Back));
        assert_eq!(flow_key("ArrowRight"), Some(FlowKey::Forward));
        assert_eq!(flow_key("l"), Some(FlowKey::Forward));
        assert_eq!(flow_key("Enter"), Some(FlowKey::Select));
        assert_eq!(flow_key("j"), None);
        assert_eq!(
            flow_key("Escape"),
            None,
            "Esc closes through the sheet itself"
        );
    }

    #[test]
    fn shift_h_opens_the_sheet_and_question_mark_the_hint() {
        assert_eq!(global_key("?"), Some(GlobalKey::Hint));
        assert_eq!(global_key("H"), Some(GlobalKey::Shortcuts));
        assert_eq!(global_key("t"), Some(GlobalKey::Themes));
        assert_eq!(global_key("T"), None, "lowercase t only");
        assert_eq!(global_key("h"), None, "lowercase h stays Skip");
        assert_eq!(
            swipe_screen_shortcut("H"),
            None,
            "Shift+H is the sheet's, not Skip"
        );
        assert_eq!(
            swipe_screen_shortcut("h"),
            Some(Shortcut::Swipe(Swipe::Left))
        );
        for key in ["a", "Escape", "/", "p"] {
            assert_eq!(global_key(key), None, "{key}");
        }
    }

    #[test]
    fn the_sheet_names_each_swipe_as_its_screen_s_dock_does() {
        let names = |labels: &SwipeLabels| -> Vec<&'static str> {
            sheet_rows(&ShortcutsScreen::Swipe(*labels))
                .iter()
                .take_while(|(keys, _)| keys.first().is_some_and(|k| "→←↑↓".contains(k)))
                .map(|(_, does)| *does)
                .collect()
        };
        assert_eq!(names(&ADD_LABELS), ["Add", "Skip", "Maybeboard", "Undo"]);
        assert_eq!(names(&REMOVE_LABELS), ["Remove", "Keep", "Move", "Undo"]);
        assert_eq!(names(&SELECT_LABELS), ["Pick", "Skip", "Save", "Undo"]);
        assert_eq!(
            names(&SELECT_LABELS.without_up()),
            ["Pick", "Skip", "Undo"],
            "a screen with no up swipe lists no up key"
        );
    }

    #[test]
    fn a_screen_s_dock_buttons_come_from_its_labels() {
        assert_eq!(
            REMOVE_LABELS.buttons(),
            [
                (Swipe::Left, "Keep"),
                (Swipe::Up, "Move"),
                (Swipe::Down, "Undo"),
                (Swipe::Right, "Remove"),
            ]
        );
        assert_eq!(
            SELECT_LABELS.without_up().buttons(),
            [
                (Swipe::Left, "Skip"),
                (Swipe::Down, "Undo"),
                (Swipe::Right, "Pick"),
            ]
        );
    }

    #[test]
    fn only_a_screen_with_synergy_lists_s() {
        let lists_synergy = |labels: SwipeLabels| {
            sheet_rows(&ShortcutsScreen::Swipe(labels))
                .iter()
                .any(|(keys, _)| *keys == ["s"])
        };
        assert!(lists_synergy(ADD_LABELS));
        assert!(!lists_synergy(REMOVE_LABELS), "Remove has no Synergy");
        assert!(
            !lists_synergy(SELECT_LABELS),
            "Commander swipe has no Synergy"
        );
        assert!(!lists_synergy(SELECT_LABELS.without_up()));
    }

    #[test]
    fn u_undoes_on_every_screen_that_has_undo() {
        for key in ["u", "U"] {
            assert_eq!(
                swipe_screen_shortcut(key),
                Some(Shortcut::Swipe(Swipe::Down)),
                "{key} on a swipe screen is the down swipe, Undo"
            );
            assert!(undo_letter(key), "{key} on the deck cards screen");
        }
        for key in ["j", "z", "Z", "y"] {
            assert!(!undo_letter(key), "{key}");
        }
    }

    #[test]
    fn the_deck_cards_sheet_lists_only_that_screen_s_keys() {
        let rows = sheet_rows(&ShortcutsScreen::DeckCards);
        // Every listed key really does what its row says on the deck cards screen.
        for (keys, does) in &rows {
            for label in *keys {
                let key = match *label {
                    "Shift+H" => "H",
                    "Shift+S" => "S",
                    "Shift+F" => "F",
                    "Shift+P" => "P",
                    "↑" => "ArrowUp",
                    "↓" => "ArrowDown",
                    "←" => "ArrowLeft",
                    "→" => "ArrowRight",
                    other => other,
                };
                let known = cursor::move_for(key).is_some()
                    || page_key_label(label)
                    || key == "Enter"
                    || hover_keys::hover_key(key, Editable::Yes).is_some()
                    || card_key(key).is_some()
                    || undo_letter(key)
                    || global_key(key).is_some()
                    || key == "Esc"
                    || key == UNDO_COMBO
                    || key == QUICK_ADD_KEY
                    || deck_action_key(key).is_some();
                assert!(known, "{label} for {does}");
            }
        }
    }

    #[test]
    fn the_sheet_lists_every_key() {
        let rows = sheet_rows(&ShortcutsScreen::Swipe(ADD_LABELS));
        let actions: Vec<&str> = rows.iter().map(|(_, does)| *does).collect();
        assert_eq!(
            actions,
            [
                "Add",
                "Skip",
                "Maybeboard",
                "Undo",
                "To the top",
                "To the bottom",
                "Printings",
                zwipe_ui::shortcuts::SEND_TO_ROW.1,
                "Card details",
                IMAGE_ROW,
                FLIP_ROW,
                "Filter",
                "Filter by name",
                "Refresh",
                "Synergy on or off",
                "Themes",
                "This page's hint",
                "These shortcuts",
                "Close the open sheet, or go back",
                "Previous or next printing",
                "Previous or next printing",
                FLIP_ROW,
                IMAGE_ROW,
                "Pick the printing",
                "Move between themes",
                "Move between themes",
                "First or last theme",
                "Pick the theme",
            ]
        );
        assert_eq!(rows.first().map(|(keys, _)| *keys), Some(&["→", "l"][..]));
        assert_eq!(
            rows.iter()
                .find(|(_, does)| *does == "Undo")
                .map(|(keys, _)| *keys),
            Some(&["↓", "j", "u", UNDO_COMBO][..]),
            "u and Ctrl+Z undo beside the down swipe"
        );
        // Every listed key really does what its row says; the theme sheet's own rows are checked
        // in `every_theme_sheet_key_works_there`.
        let typed = |label: &str| match label {
            "→" => "ArrowRight".to_owned(),
            "←" => "ArrowLeft".to_owned(),
            "↑" => "ArrowUp".to_owned(),
            "↓" => "ArrowDown".to_owned(),
            "Shift+H" => "H".to_owned(),
            "Shift+P" => "P".to_owned(),
            other => other.to_owned(),
        };
        for (keys, does) in rows
            .iter()
            .filter(|row| !in_theme_sheet(row) && !in_printings_sheet(row))
        {
            for label in *keys {
                let key = typed(label);
                let known = swipe_screen_shortcut(&key).is_some()
                    || page_key_label(label)
                    || global_key(&key).is_some()
                    || key == "Esc"
                    || key == UNDO_COMBO;
                assert!(known, "{label} for {does}");
            }
        }
    }

    /// Whether `label` is one of orangui's page keys the root answers on every screen, as a sheet
    /// writes them: `gg` and Shift+G (orangui's tests hold what they do).
    fn page_key_label(label: &str) -> bool {
        matches!(label, "gg" | "Shift+G")
    }

    /// Whether `row` is one of the theme sheet's own keys, which work in that sheet rather than on
    /// the screen.
    fn in_theme_sheet(row: &SheetRow) -> bool {
        THEME_SHEET_ROWS.contains(row)
    }

    /// Whether `row` is one of the Printings sheet's own keys, which work in that sheet rather
    /// than on the screen.
    fn in_printings_sheet(row: &SheetRow) -> bool {
        PRINTINGS_SHEET_ROWS.contains(row)
    }

    #[test]
    fn every_printings_sheet_key_works_there() {
        for (keys, does) in PRINTINGS_SHEET_ROWS {
            for label in keys {
                let key = match *label {
                    "←" => "ArrowLeft",
                    "→" => "ArrowRight",
                    other => other,
                };
                assert!(flow_key(key).is_some(), "{label} for {does}");
            }
        }
    }

    #[test]
    fn a_screen_whose_keys_use_j_and_k_keeps_them_and_the_rest_scroll() {
        assert!(claims_steps(&ShortcutsScreen::Swipe(ADD_LABELS)));
        assert!(claims_steps(&ShortcutsScreen::DeckCards));
        assert!(claims_steps(&ShortcutsScreen::Examples));
        assert!(
            claims_steps(&ShortcutsScreen::CardRows(ListLayout::One))
                && claims_steps(&ShortcutsScreen::CardRows(ListLayout::SideBySide)),
            "the card-row screens' cursor moves on j and k"
        );
    }

    #[test]
    fn the_card_row_screens_list_their_cursor_keys_then_the_card_keys() {
        let rows = sheet_rows(&ShortcutsScreen::CardRows(ListLayout::One));
        let actions: Vec<&str> = rows.iter().take(10).map(|(_, does)| *does).collect();
        assert_eq!(
            actions,
            [
                "Move between cards",
                "Move between cards",
                "First or last card",
                "To the top",
                "To the bottom",
                "Open the card",
                "Printings",
                zwipe_ui::shortcuts::SEND_TO_ROW.1,
                zwipe_ui::shortcuts::card_read_rows()[1].1,
                FLIP_ROW,
            ]
        );
        assert_eq!(rows.first().map(|(keys, _)| *keys), Some(&["↑", "↓"][..]));
    }

    #[test]
    fn every_theme_sheet_key_works_there() {
        for (keys, does) in THEME_SHEET_ROWS {
            for label in keys {
                let key = match *label {
                    "↑" => "ArrowUp",
                    "↓" => "ArrowDown",
                    "←" => "ArrowLeft",
                    "→" => "ArrowRight",
                    other => other,
                };
                let works =
                    cursor::move_for(key).is_some() || key == "Enter" || page_key_label(label);
                assert!(works, "{label} for {does}");
            }
        }
        for screen in [
            ShortcutsScreen::Swipe(ADD_LABELS),
            ShortcutsScreen::DeckCards,
            ShortcutsScreen::Examples,
            ShortcutsScreen::CardRows(ListLayout::One),
            ShortcutsScreen::CardRows(ListLayout::SideBySide),
        ] {
            let rows = sheet_rows(&screen);
            assert!(
                THEME_SHEET_ROWS.iter().all(|row| rows.contains(row))
                    && rows.iter().any(|(keys, _)| keys.contains(&"t")),
                "{screen:?} lists the theme sheet's keys"
            );
        }
    }

    /// Every key a keyboard types without a modifier, as `KeyboardEvent.key` names it.
    fn printable_keys() -> impl Iterator<Item = String> {
        (b' '..=b'~').map(|byte| char::from(byte).to_string())
    }

    #[test]
    fn the_global_keys_are_exactly_the_ones_global_key_acts_on() {
        for key in printable_keys() {
            assert_eq!(
                global_key(&key).is_some(),
                GLOBAL_KEYS.contains(&key.as_str()),
                "{key}"
            );
        }
    }

    #[test]
    fn f_filters_v_flips_and_d_shows_details_on_every_swipe_screen() {
        for key in printable_keys() {
            let shortcut = swipe_screen_shortcut(&key);
            assert_eq!(
                shortcut == Some(Shortcut::Filter),
                card_key(&key) == Some(CardKey::Filter),
                "{key}"
            );
            assert_eq!(
                shortcut == Some(Shortcut::FilterByName),
                card_key(&key) == Some(CardKey::FilterByName),
                "{key}"
            );
            assert_eq!(
                shortcut == Some(Shortcut::Flip),
                card_key(&key) == Some(CardKey::Flip),
                "{key}"
            );
            assert_eq!(
                shortcut == Some(Shortcut::Details),
                card_key(&key) == Some(CardKey::Details),
                "{key}"
            );
        }
        assert_eq!(card_key("f"), Some(CardKey::Filter));
        assert_eq!(card_key("v"), Some(CardKey::Flip));
        assert_eq!(card_key("d"), Some(CardKey::Details));
    }

    #[test]
    fn every_key_the_examples_sheet_lists_works_there() {
        let rows = sheet_rows(&ShortcutsScreen::Examples);
        for (keys, does) in rows
            .iter()
            .filter(|row| !in_theme_sheet(row) && !in_printings_sheet(row))
        {
            for label in *keys {
                let key = match *label {
                    "←" => "ArrowLeft",
                    "↓" => "ArrowDown",
                    "↑" => "ArrowUp",
                    "→" => "ArrowRight",
                    "Shift+H" => "H",
                    "Shift+P" => "P",
                    other => other,
                };
                // The pile only goes on (a left swipe) or back one (down), whichever way it's pressed.
                let works = match swipe_screen_shortcut(key) {
                    Some(Shortcut::Swipe(swipe)) => {
                        let goes = components::swipe_stack::browse_swipe(swipe);
                        goes == if *does == "Next" {
                            Swipe::Left
                        } else {
                            Swipe::Down
                        }
                    }
                    Some(Shortcut::Image) => true,
                    _ => card_key(key).is_some_and(|k| k != CardKey::Filter),
                } || global_key(key).is_some()
                    || page_key_label(label)
                    || key == SEND_TO_KEY
                    || key == "Esc";
                assert!(works, "{label} for {does}");
            }
        }
    }

    #[test]
    fn the_swipe_letters_are_exactly_the_letters_that_swipe() {
        for key in printable_keys() {
            let swipes = matches!(swipe_screen_shortcut(&key), Some(Shortcut::Swipe(_)));
            assert_eq!(swipes, SWIPE_LETTERS.contains(&key.as_str()), "{key}");
        }
    }

    #[test]
    fn the_card_page_answers_p_with_printings_shift_p_with_send_to_and_slash_with_the_search() {
        assert_eq!(card_page_key("p"), Some(CardPageKey::Printings));
        assert_eq!(card_page_key("P"), Some(CardPageKey::SendTo));
        assert_eq!(card_page_key("/"), Some(CardPageKey::Search));
        for key in ["i", "d", "v", "S"] {
            assert_eq!(card_page_key(key), None, "{key}");
        }
    }

    #[test]
    fn every_key_the_card_page_sheet_lists_on_the_page_works_there() {
        let rows = sheet_rows(&ShortcutsScreen::CardPage);
        assert!(rows.contains(&(&["p"][..], "Printings")), "{rows:?}");
        assert!(rows.contains(&shortcuts::SEND_TO_ROW), "{rows:?}");
        assert!(!claims_steps(&ShortcutsScreen::CardPage));
    }

    /// The set swipe's sheet lists its own swipes as its dock names them and the keys that read the
    /// card on top, each one a key the set swipe acts on; up and right, which no drag plays there,
    /// are no row.
    #[test]
    fn the_set_swipe_lists_next_back_one_and_the_card_keys() {
        let rows = sheet_rows(&ShortcutsScreen::BrowseSwipe);
        assert!(rows.contains(&(&["←", "h"][..], "Next")), "{rows:?}");
        assert!(
            rows.contains(&(&["↓", "j", "u"][..], "Back one")),
            "{rows:?}"
        );
        // Its own rows: the Printings and Themes sheets' keys, listed under their own heads,
        // answer inside those sheets.
        let own: Vec<_> = rows
            .iter()
            .filter(|row| !PRINTINGS_SHEET_ROWS.contains(row) && !THEME_SHEET_ROWS.contains(row))
            .collect();
        for key in ["→", "↑", "l", "k"] {
            assert!(
                !own.iter().any(|(keys, _)| keys.contains(&key)),
                "{key} is no set swipe key: {rows:?}"
            );
        }
        for key in ["p", "Shift+P", "i", "v", "d"] {
            assert!(
                rows.iter().any(|(keys, _)| keys.contains(&key)),
                "{key}: {rows:?}"
            );
        }
        for key in ["h", "j", "u", "p", "i", "v", "d", shortcuts::SEND_TO_KEY] {
            assert!(swipe_screen_shortcut(key).is_some(), "{key} acts");
        }
        assert!(
            claims_steps(&ShortcutsScreen::BrowseSwipe),
            "j and k never scroll it"
        );
        let sheet = sheet_groups(&ShortcutsScreen::BrowseSwipe);
        assert!(
            !rows
                .iter()
                .any(|(_, does)| does.contains("Filter") || does.contains("Refresh")),
            "no tools the set swipe lacks: {sheet:?}"
        );
    }
}
