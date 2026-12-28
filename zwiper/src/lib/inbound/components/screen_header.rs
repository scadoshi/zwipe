//! Shared screen header.
//!
//! Every screen opens with the same bar, the kit's `NavBar` folded into its
//! menu drawer: a back arrow on the left on every screen but Home and the
//! auth screens, then the card search's chip, a section's title with its `?`
//! in the middle, and the hamburger on the right opens the
//! [main menu](crate::inbound::components::navigation::menu). A screen named
//! for what it shows (a card, a set) leaves the middle empty and puts
//! `components::ScreenTitle` at the top of its content.

use components::tune::ProgressRule;
use components::{BackArrow, HeaderTitle, NavBar, TitleAction};
use dioxus::prelude::*;

use crate::inbound::components::card_search::HeaderSearch;
use crate::inbound::components::navigation::menu::{MenuFooter, MenuLinks, MenuOpen};
use crate::inbound::router::Router;

/// The header bar with the main menu.
///
/// Pass `back` on a screen below a section: the left corner then shows a back
/// arrow that calls it; without it the corner is empty. Pass `overlay` for a
/// picker that opens as a screen over another, whose own header stays mounted
/// under it: this header's drawer then opens on a signal of its own, so the
/// hamburger never opens both. The card search's chip shows either way.
///
/// `title` is the screen's section title, its one `h1`, centered in the bar
/// with the `?` (`on_hint`) after it ([`HeaderTitle`]); the screen then puts
/// no title on the page. With `title_ghost` the screen is loading and the title is a bar its
/// length. `title_count` follows the title in the muted color, as Cuts' place among its cards
/// does. `title_action` is the title's button, after the `?`.
///
/// While a Tune run shows, the bar's bottom rule is the run's [`ProgressRule`].
#[component]
pub fn ScreenHeader(
    back: Option<Callback<()>>,
    #[props(default)] overlay: bool,
    #[props(default, into)] title: Option<String>,
    #[props(default)] title_count: Option<String>,
    #[props(default)] on_hint: Option<Callback<()>>,
    #[props(default)] title_ghost: bool,
    #[props(default)] title_action: Option<TitleAction>,
) -> Element {
    let route: Router = use_route();
    let shared = use_context::<MenuOpen>().0;
    let own = use_signal(|| false);
    let mut open = if overlay { own } else { shared };
    // What the menu holds (its Themes button) closes this header's menu, not the shared one.
    use_context_provider(|| MenuOpen(open));

    // A new route closes the menu. A menu row closes it before it navigates,
    // so the next screen's header, whose drawer is empty until it measures
    // its fold, mounts closed; this catches a route changed any other way.
    use_effect(use_reactive!(|route| {
        let _ = route;
        open.set(false);
    }));

    rsx! {
        div { class: "app-nav header-hides",
            NavBar {
                open,
                brand: rsx! {
                    if let Some(back) = back {
                        BackArrow {
                            onclick: move |()| {
                                open.set(false);
                                back.call(());
                            },
                        }
                    }
                    HeaderSearch {}
                },
                persistent: title.map(|title| rsx! {
                    HeaderTitle { title, count: title_count.clone(), on_hint, ghost: title_ghost, action: title_action }
                }),
                links: rsx! {
                    MenuLinks { open, route }
                },
                trailing: rsx! {
                    MenuFooter { open }
                },
            }
            ProgressRule {}
        }
    }
}
