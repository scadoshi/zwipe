//! Home's Recent decks: the latest decks as the Decks list's own rows, under a heading with All
//! decks and Create deck. The look is the `.home-section-head` rules in `magic.css` and the
//! Decks list's.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::screens::home::{self, Destination, LATEST_DECKS, RecentDecks};

use crate::{DeckEntry, DeckRowsGhost, DeckUngrouped, LoadFailed};

/// The ghost rows' names, each its words' widths in characters, as short as most deck names, so
/// each fits on one line wherever a typical name does and a ghost row stands as tall as the row
/// that lands in its place.
const GHOST_NAMES: [&[u8]; LATEST_DECKS] = [&[5, 4, 7], &[7, 9], &[6, 5, 5]];

/// Recent decks for `decks`: the rows, their ghosts while they load, a line with no deck, or the
/// failure with `on_retry`. `plain` sets the no-deck line as text instead of a chip, for a new
/// account's page, and that line's ghost stands in for the rows'. `href` gives a destination's address for a link and `on_go` goes
/// there.
#[component]
pub fn HomeRecentDecks(
    decks: RecentDecks,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_retry: EventHandler,
    #[props(default)] plain: bool,
) -> Element {
    let loading = decks == RecentDecks::Loading;
    rsx! {
        section { class: "home-recent",
            div { class: "home-section-head",
                h2 {
                    if loading {
                        span { class: "ghost-box", "aria-hidden": "true", {home::RECENT_DECKS} }
                    } else {
                        {home::RECENT_DECKS}
                    }
                }
                if loading {
                    span { class: "btn-action ghost-box", "aria-hidden": "true", {home::NEW_DECK} }
                } else {
                    Button {
                        variant: ButtonVariant::Action,
                        onclick: move |_| on_go.call(Destination::CreateDeck),
                        {home::NEW_DECK}
                    }
                }
            }
            match decks {
                RecentDecks::Loaded(latest) => rsx! {
                    DeckUngrouped {
                        for profile in latest {
                            DeckEntry {
                                key: "{profile.id}",
                                on_open: {
                                    let id = profile.id;
                                    move |()| on_go.call(Destination::Deck(id))
                                },
                                profile,
                            }
                        }
                    }
                },
                RecentDecks::Loading if plain => rsx! {
                    p { class: "home-recent-none", "aria-hidden": "true",
                        span { class: "ghost-box", {home::NO_DECKS} }
                    }
                },
                RecentDecks::Loading => rsx! {
                    DeckRowsGhost { names: &GHOST_NAMES }
                },
                RecentDecks::Empty if plain => rsx! {
                    p { class: "home-recent-none", {home::NO_DECKS} }
                },
                RecentDecks::Empty => rsx! {
                    div { class: "message-empty home-section-line",
                        span { class: "chip-note", {home::NO_DECKS} }
                    }
                },
                RecentDecks::Failed => rsx! {
                    LoadFailed { message: home::DECKS_FAILED, on_retry, class: "home-section-line" }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(decks: RecentDecks, plain: bool) -> String {
        crate::test_render::render(move || {
            rsx! {
                HomeRecentDecks {
                    decks: decks.clone(),
                    href: Callback::new(|d: Destination| format!("{d:?}")),
                    on_go: move |_| {},
                    on_retry: move |()| {},
                    plain,
                }
            }
        })
    }

    #[test]
    fn a_new_accounts_ghost_is_the_no_deck_line_and_not_deck_rows() {
        let new = render(RecentDecks::Loading, /* plain */ true);
        assert_eq!(new.matches("home-recent-none").count(), 1, "{new}");
        assert!(!new.contains("deck-list-row"), "{new}");
        let known = render(RecentDecks::Loading, /* plain */ false);
        assert!(known.contains("deck-list-row"), "{known}");
        assert!(!known.contains("home-recent-none"), "{known}");
    }
}
