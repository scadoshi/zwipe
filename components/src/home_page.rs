//! Home's page, which the app and the web draw alike: the counts line, the hand, Recent decks
//! with Explore beside it (under it on a phone), then the Playstyle colors bar. Sections are a
//! heading and space, never boxes. The layout is the `.home-page` rules in `magic.css`.

use dioxus::prelude::*;
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{Destination, Explore, Hand, PlayStyle, RecentDecks};

use crate::{HomeColors, HomeCounts, HomeExplore, HomeHand, HomeRecentDecks};

/// Home's page from its model's parts. `href` gives a destination's address for each link and
/// `on_go` goes there; `on_scope` picks the counts' scope, `on_retry_decks` and
/// `on_retry_play_style` fetch a failed part again, `on_colors_info` opens the colors bar's
/// hint, and `on_flavor_expired` fires once when the featured card's countdown reaches zero.
#[component]
pub fn HomePage(
    figures: Figures,
    scope: Scope,
    hand: Hand,
    decks: RecentDecks,
    explore: Explore,
    play_style: PlayStyle,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_scope: EventHandler<Scope>,
    on_retry_decks: EventHandler,
    on_retry_play_style: EventHandler,
    on_colors_info: EventHandler,
    on_flavor_expired: EventHandler,
) -> Element {
    rsx! {
        div { class: "home-page",
            HomeCounts { figures, scope, on_scope }
            HomeHand { hand, href, on_go, on_flavor_expired }
            div { class: "home-split",
                div { class: "home-split-main",
                    HomeRecentDecks { decks, href, on_go, on_retry: on_retry_decks }
                }
                div { class: "home-split-side",
                    HomeExplore { explore, href, on_go }
                }
            }
            HomeColors {
                play_style,
                href,
                on_go,
                on_info: on_colors_info,
                on_retry: on_retry_play_style,
            }
        }
    }
}
