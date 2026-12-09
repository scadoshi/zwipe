//! Shared screen header.
//!
//! Every screen opens with the same bar, the kit's `NavBar` folded into its
//! menu drawer: a back arrow on the left on every screen but Home and the
//! auth screens, then the card search's chip, and the hamburger on the right
//! opens the [main menu](crate::inbound::components::navigation::menu). The
//! bar carries no title: the screen puts `components::ScreenTitle`, with its
//! `?`, at the top of its content.

use components::{BackArrow, NavBar, NavFold};
use dioxus::prelude::*;

use crate::inbound::components::card_search::HeaderSearch;
use crate::inbound::components::navigation::menu::{MenuFooter, MenuLinks, MenuOpen};
use crate::inbound::router::Router;

/// The header bar with the main menu.
///
/// Pass `back` on a screen below a section: the left corner then shows a back
/// arrow that calls it; without it the corner is empty. `search: false` leaves
/// the card search's chip out, for a picker that opens as a screen over
/// another, whose own header stays mounted under it: that header's drawer
/// opens on a signal of its own, so the hamburger never opens both.
#[component]
pub fn ScreenHeader(back: Option<Callback<()>>, #[props(default = true)] search: bool) -> Element {
    let route: Router = use_route();
    let shared = use_context::<MenuOpen>().0;
    let own = use_signal(|| false);
    let mut open = if search { shared } else { own };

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
