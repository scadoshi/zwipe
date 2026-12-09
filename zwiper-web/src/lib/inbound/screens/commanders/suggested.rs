//! The Commanders screen's Suggested list: the suggested commanders with their
//! Swipe and Clear skips, its Show row over the list at every width. The
//! screen's one filter narrows it.

use components::{DangerZoneAction, DangerZoneGhost, LoadFailed};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::commander::deal::LIST_PAGE_ROWS;
use zwipe_ui::screens::{
    commander_maybeboard as maybeboard_model, suggested_commanders as suggested,
};

use crate::inbound::cards::card_row::ShowRowArt;
use crate::inbound::chrome::ghost::GhostChip;
use crate::inbound::screens::playstyle::{SuggestedFold, Suggestions};

/// The list's header.
const LIST_TITLE: &str = suggested::LIST_TITLE;

/// The Suggested list over the screen's `list`, which the screen's filter narrows; its rows open
/// into `expanded_card`. Its Show row's Art chip shows or hides this list's art only. Its
/// overlays render at the screen's root.
#[component]
pub(super) fn SuggestedPanel(list: Suggestions, expanded_card: Signal<Option<Uuid>>) -> Element {
    let mut show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));
    rsx! {
        div {
            class: "web-commanders-list web-commanders-suggested",
            "data-cursor-list": "",
            div { class: "flex-col web-suggested",
                if list.is_loading() {
                    components::CardListFoldGhost { chars: suggested::LIST_TITLE.len(), action: maybeboard_model::SWIPE, hint: true, rows: LIST_PAGE_ROWS,
                        components::ChipRowGhost { label: maybeboard_model::SHOW, chips: vec![components::ChipGhostItem::words(maybeboard_model::ART, show_row_art())] }
                    }
                    div { class: "card-list-more", GhostChip { chars: 9, button: true } }
                    DangerZoneGhost { label: suggested::CLEAR_SKIPS, button: maybeboard_model::CLEAR }
                } else if list.load_failed() {
                    LoadFailed { message: suggested::LOAD_FAILED, on_retry: move |()| list.retry() }
                } else {
                    SuggestedFold {
                        list,
                        title: LIST_TITLE,
                        expanded_card,
                        controls: rsx! {
                            components::ShowArtRow { art: show_row_art(), on_toggle: move |()| show_row_art.toggle() }
                        },
                    }
                    DangerZoneAction {
                        label: suggested::CLEAR_SKIPS,
                        button: maybeboard_model::CLEAR,
                        onclick: move |()| list.ask_clear(),
                    }
                }
            }
        }
    }
}
