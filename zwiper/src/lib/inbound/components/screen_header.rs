//! Shared screen header.
//!
//! Every screen opens with the same bar, the kit's `NavBar` folded into its
//! menu drawer: a back arrow on the left on every screen but Home and the
//! auth screens, then the card search's chip, and the hamburger on the right
//! opens the [main menu](crate::inbound::components::navigation::menu). The
//! bar carries no title: the screen puts `components::ScreenTitle`, with its
//! `?`, at the top of its content.

use components::{BackArrow, NavBar, NavFold, use_overlay_back};
use dioxus::prelude::*;

use crate::inbound::components::card_search::HeaderSearch;
use crate::inbound::components::navigation::menu::{MenuFooter, MenuLinks, MenuOpen};
use crate::inbound::router::Router;

/// The header bar with the main menu.
///
/// Pass `back` on a screen below a section: the left corner then shows a back
/// arrow that calls it; without it the corner is empty. `search: false` leaves
/// the card search's chip out, for a picker that opens as a screen over
/// another, whose own header stays mounted under it.
#[component]
pub fn ScreenHeader(back: Option<Callback<()>>, #[props(default = true)] search: bool) -> Element {
    let route: Router = use_route();
    let mut open = use_context::<MenuOpen>().0;
    // While the menu is open, Android back and the iOS edge swipe close it
    // instead of leaving the screen.
    use_overlay_back(open);

    // A new route closes the menu. The menu's open state is app-wide, so
    // this header mounts with the drawer open and the kit's close transition
    // plays over the new screen.
    use_effect(use_reactive!(|route| {
        let _ = route;
        open.set(false);
    }));

    rsx! {
        div { class: "app-nav",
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
                    if search {
                        HeaderSearch {}
                    }
                },
                links: rsx! {
                    MenuLinks { open, route }
                },
                trailing: rsx! {
                    MenuFooter { open }
                },
                fold: NavFold::Drawer,
            }
        }
    }
}
