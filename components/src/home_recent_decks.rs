//! Home's Recent decks: the latest decks as the Decks list's own rows, under a heading with All
//! decks and Create deck. The look is the `.home-section-head` rules in `magic.css` and the
//! Decks list's.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::screens::home::{self, Destination, LATEST_DECKS, RecentDecks};

use crate::{DeckEntry, DeckRowsGhost, DeckUngrouped, LoadFailed};

/// Recent decks for `decks`: the rows, their ghosts while they load, a line with no deck, or the
/// failure with `on_retry`. `href` gives a destination's address for a link and `on_go` goes
/// there.
#[component]
pub fn HomeRecentDecks(
    decks: RecentDecks,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_retry: EventHandler,
) -> Element {
    let loading = decks == RecentDecks::Loading;
    rsx! {
        section { class: "home-recent",
            div { class: "home-section-head",
                h2 { {home::RECENT_DECKS} }
                if loading {
                    span { class: "btn-action ghost-box", "aria-hidden": "true", {home::NEW_DECK} }
                } else {
                    a {
                        class: "home-section-link",
                        href: href.call(Destination::Decks),
                        onclick: move |e: MouseEvent| {
                            e.prevent_default();
                            on_go.call(Destination::Decks);
                        },
                        {home::ALL_DECKS}
                    }
                    Button {
                        variant: ButtonVariant::Action,
                        primary: true,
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
                RecentDecks::Loading => rsx! {
                    DeckRowsGhost { rows: LATEST_DECKS }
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
