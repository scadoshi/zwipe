//! The Commanders screen: [`MaybeboardPanel`] and [`SuggestedPanel`] in the
//! page grammar's two columns on a wide window, Maybeboard on the left, and
//! one after the other below the breakpoint. One filter narrows both lists,
//! the action dock's funnel; the title's Swipe deals Suggested's ranking; each list keeps its own Show row. The card keys, the cursor, the hover image, the
//! image and Printings overlays and one open row are the screen's too, over
//! both lists' cards.

use components::deck_cursor::use_card_list_cursor;
use components::{HoverStackHost, TitleAction, use_hover_stack, use_kept, use_kept_scroll};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::screens::commander_maybeboard::SWIPE;
use zwipe_ui::telemetry::vocabulary::Screen;

use super::filter::{FilterButton, FilterSheet};
use super::maybeboard::{MaybeboardOverlays, MaybeboardPanel, use_board};
use super::suggested::SuggestedPanel;
use crate::inbound::cards::card_row::{CardOverlaysHost, use_card_overlays};
use crate::inbound::cards::otag::{OtagExamplesHost, use_otag_reveals};
use crate::inbound::cards::row_keys::use_card_row_keys_and;
use crate::inbound::cards::stack_view::use_row_faces;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::chrome::shortcuts::{self, CardKey, ShortcutsScreen};
use crate::inbound::remembered::use_remembered;
use crate::inbound::screens::playstyle::{SuggestedOverlays, use_suggestions};
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// The screen's title.
const TITLE: &str = "Commanders";

/// An anchor inside the box the page scrolls in.
const COMMANDERS_SCROLLERS: [&str; 1] = [".web-commanders"];

/// What a key does on the Commanders screen, past the card keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScreenKey {
    /// Focuses the Maybeboard's Quick add.
    QuickAdd,
    /// Opens the filter.
    Filter,
    /// Opens the filter at its Text section, the name field focused.
    FilterByName,
}

/// The screen action `key` stands for: `q` Quick add, `f` the filter over both lists and `/` that
/// filter at its name field ([`shortcuts::card_key`]).
fn screen_key(key: &str) -> Option<ScreenKey> {
    match shortcuts::card_key(key) {
        Some(CardKey::Filter) => Some(ScreenKey::Filter),
        Some(CardKey::FilterByName) => Some(ScreenKey::FilterByName),
        Some(CardKey::Flip | CardKey::Details) | None => {
            (key == shortcuts::QUICK_ADD_KEY).then_some(ScreenKey::QuickAdd)
        }
    }
}

/// The Commanders screen, at `/commanders`.
#[component]
pub fn Commanders() -> Element {
    telemetry::use_telemetry_screen(Screen::CommanderMaybeboard);
    let hint_open = use_one_time_hint(OneTimeHint::Commanders);
    // The one filter over both lists, and whether its sheet is open.
    // It stays for the tab's session, so a reload and a revisit find it as left.
    let filter = use_remembered(
        "commanders filter".to_owned(),
        CardQueryBuilder::new,
        Clone::clone,
        |filter: CardQueryBuilder| Some(filter),
    );
    let mut filter_open = use_signal(|| false);
    let examples = use_otag_reveals("commanders");
    let overlays = use_card_overlays();
    let hover_stack = use_hover_stack();
    let expanded_card: Signal<Option<Uuid>> = use_kept("expanded card", || None);
    use_row_faces();

    // The saved commanders, which the Maybeboard list loads and edits, and the suggestions.
    let saved: Signal<Vec<Card>> = use_signal(Vec::new);
    let board = use_board(saved);
    let suggestions = use_suggestions(filter);
    let listed = use_memo(move || !board.is_loading() && (suggestions.settled)());
    use_kept_scroll("commanders scroll", &COMMANDERS_SCROLLERS, listed.into());

    let open_swipe = use_callback(move |()| {
        let mut open = suggestions.swipe_open;
        open.set(true);
    });

    // Every card on the screen, which the card keys act on.
    let listed_cards = use_memo(move || {
        saved()
            .into_iter()
            .chain(suggestions.cards())
            .collect::<Vec<Card>>()
    });
    let screen_keys = Callback::new(move |key: String| match screen_key(&key) {
        Some(ScreenKey::QuickAdd) => board.focus_quick_add(),
        Some(ScreenKey::Filter) => filter_open.set(true),
        Some(ScreenKey::FilterByName) => components::open_at_name(filter_open),
        None => {}
    });
    use_card_row_keys_and(
        listed_cards,
        expanded_card,
        ShortcutsScreen::Commanders,
        Some(screen_keys),
    );
    // The arrow keys and h, j, k and l move a cursor through the rows: h and l cross between
    // the two lists, each marked as a cursor list.
    use_card_list_cursor();

    rsx! {
        ScreenFrame {
            title: TITLE,
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            title_action: TitleAction {
                label: SWIPE,
                onpress: open_swipe,
            },
            div {
                class: "screen-content",
                div { class: "web-page web-commanders content-enter",
                    div { class: "web-columns",
                        MaybeboardPanel { board, filter, expanded_card }
                        SuggestedPanel { list: suggestions, expanded_card }
                    }
                }
            }
            // The one filter floats at the bottom right as the dock's funnel.
            FilterButton { filter, filter_open }
        }
        OneTimeHintDialog { hint: OneTimeHint::Commanders, open: hint_open }
        FilterSheet { filter, filter_open }
        HoverStackHost { stack: hover_stack }
        CardOverlaysHost { overlays }
        OtagExamplesHost { examples }
        // Each list's overlays sit outside the page: its entrance animation would make it their
        // containing block.
        MaybeboardOverlays { board }
        SuggestedOverlays { list: suggestions }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q_focuses_quick_add_and_f_and_slash_open_the_filter_as_everywhere() {
        assert_eq!(screen_key("q"), Some(ScreenKey::QuickAdd));
        assert_eq!(screen_key("/"), Some(ScreenKey::FilterByName));
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            assert_eq!(
                screen_key(&key) == Some(ScreenKey::Filter),
                shortcuts::card_key(&key) == Some(CardKey::Filter),
                "{key}"
            );
            assert_eq!(
                screen_key(&key) == Some(ScreenKey::FilterByName),
                shortcuts::card_key(&key) == Some(CardKey::FilterByName),
                "{key}"
            );
        }
    }

    #[test]
    fn shift_h_lists_the_filter_and_quick_add_keys_that_work_here() {
        let listed: Vec<&str> = shortcuts::sheet_rows(&ShortcutsScreen::Commanders)
            .into_iter()
            .flat_map(|(keys, _)| keys.iter().copied())
            .collect();
        for key in ["f", "/", "q"] {
            assert!(listed.contains(&key), "{key} is listed: {listed:?}");
            assert!(screen_key(key).is_some(), "{key} works here");
        }
        for key in ["p", "i", "v", "d", "Enter", "Shift+H"] {
            assert!(listed.contains(&key), "{key} is listed: {listed:?}");
        }
    }
}
