//! The main menu, the kit's drawer behind the header's hamburger.
//!
//! Signed in, it lists the deck sections as rows, then the shared footer
//! ([`MenuFoot`](components::MenuFoot)) at the drawer's foot. Signed out, it lists the auth
//! screens. The row for the screen on view, or the section it sits under, is
//! lit.
//!
//! The open state is app-wide, provided at the root as
//! [`MenuOpen`](crate::inbound::components::navigation::menu::MenuOpen), so a
//! tap on a row only navigates: the new screen's header mounts with the
//! drawer still open and closes it over its own content.

/// The menu's sections, the shape shared with zwiper-web; the routes they
/// open are this app's, in [`route_of`] and [`section_of`].
pub use components::MenuSection as Section;
use components::{DialogAction, LogoutDialog, MenuFoot};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::support;

use crate::inbound::components::auth::signal_logout::SignalLogout;
use crate::inbound::components::navigation::menu_theme::MenuTheme;
use crate::inbound::router::Router;
use crate::outbound::open_url;

/// App version, baked at compile time, for the problem report email.
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Platform label for the problem report email.
#[cfg(target_os = "android")]
const PLATFORM: &str = "Android";
#[cfg(not(target_os = "android"))]
const PLATFORM: &str = "iOS";

/// The screen `section` opens.
#[must_use]
pub const fn route_of(section: Section) -> Router {
    match section {
        Section::Home => Router::Home {},
        Section::Decks => Router::DeckList {},
        Section::Playstyle => Router::SuggestedCommanders {},
        Section::Maybeboard => Router::CommanderMaybeboard {},
        Section::Activity => Router::Activity {},
        Section::Sets => Router::Sets {},
        Section::Account => Router::Account {},
        Section::Config => Router::Config {},
        Section::About => Router::About {},
    }
}

/// The section `route` sits under, lit in the menu; `None` for the auth
/// screens and the card pages.
#[must_use]
pub const fn section_of(route: &Router) -> Option<Section> {
    match route {
        Router::Home {} => Some(Section::Home),
        Router::DeckList {}
        | Router::CreateDeck
        | Router::EditDeck { .. }
        | Router::ViewDeck { .. }
        | Router::ImportDeck { .. }
        | Router::ExportDeck { .. }
        | Router::AddDeckCard { .. }
        | Router::RemoveDeckCard { .. } => Some(Section::Decks),
        Router::SuggestedCommanders {} => Some(Section::Playstyle),
        Router::CommanderMaybeboard {} => Some(Section::Maybeboard),
        Router::Activity {} => Some(Section::Activity),
        Router::Sets {} | Router::SetCards { .. } => Some(Section::Sets),
        Router::Account {} => Some(Section::Account),
        Router::Config {} => Some(Section::Config),
        Router::About {} | Router::PrivacyPolicy {} => Some(Section::About),
        Router::Login {}
        | Router::Register {}
        | Router::ForgotPassword {}
        | Router::CardNamed { .. }
        | Router::CardPrinting { .. }
        | Router::Search { .. } => None,
    }
}

/// The signed-out menu: Sets, then the auth screens, with their labels.
const SIGNED_OUT: [(&str, Router); 4] = [
    (Section::Sets.label(), Router::Sets {}),
    ("Log in", Router::Login {}),
    ("Create account", Router::Register {}),
    ("Forgot password", Router::ForgotPassword {}),
];

/// Whether the main menu is open, shared by every screen's header. Provided
/// once at the app root so the drawer outlives the screen it was opened on
/// and its close transition plays over the next one.
#[derive(Debug, Clone, Copy)]
pub struct MenuOpen(pub Signal<bool>);

/// The menu's link rows, for the nav's `links` slot. Each navigates and
/// leaves the menu to the next screen's header to close.
#[component]
pub fn MenuLinks(open: Signal<bool>, route: Router) -> Element {
    let session: Signal<Option<Session>> = use_context();
    if session.read().is_none() {
        return rsx! {
            for (label, to) in SIGNED_OUT {
                li { key: "{label}",
                    MenuEntry { label, current: to == route || (to == Router::Sets {} && section_of(&route) == Some(Section::Sets)), to, open }
                }
            }
        };
    }
    let current = section_of(&route);
    rsx! {
        for section in Section::LISTED {
            li { key: "{section.label()}",
                MenuEntry {
                    label: section.label(),
                    to: route_of(section),
                    current: current == Some(section),
                    open,
                }
            }
        }
    }
}

/// One menu row, lit when it is `current`. A tap pushes `to`; on the screen
/// it opens, it closes the menu instead.
#[component]
fn MenuEntry(label: &'static str, to: Router, current: bool, mut open: Signal<bool>) -> Element {
    let route: Router = use_route();
    let nav = use_navigator();
    rsx! {
        button {
            class: if current { "nav-link active" } else { "nav-link" },
            "aria-current": current.then_some("page"),
            onclick: move |_| {
                if to == route {
                    open.set(false);
                } else {
                    nav.push(to.clone());
                }
            },
            "{label}"
        }
    }
}

/// The menu's footer, the shared [`MenuFoot`], for the nav's `trailing` slot.
/// The report opens the problem report email through the OS: a plain
/// `mailto:` link does nothing in the webview, whose navigation handler
/// rejects non-http(s) URLs. Log out asks first.
#[component]
pub fn MenuFooter(open: Signal<bool>) -> Element {
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let route: Router = use_route();
    let nav = use_navigator();
    let mut confirm = use_signal(|| false);
    let mailto = support::report_mailto(APP_VERSION, PLATFORM);
    let report = use_callback(move |()| open_url::open(&mailto));
    let here = route.clone();
    rsx! {
        MenuFoot {
            current: section_of(&route),
            signed_in: session.read().is_some(),
            on_section: move |section| {
                let to = route_of(section);
                if to == here {
                    let mut open = open;
                    open.set(false);
                } else {
                    nav.push(to);
                }
            },
            report: DialogAction::Confirm {
                label: support::REPORT.into(),
                danger: false,
                on_confirm: report,
            },
            theme: rsx! {
                MenuTheme {}
            },
            on_log_out: move |()| confirm.set(true),
        }
        LogoutDialog {
            open: confirm,
            on_confirm: move |()| {
                let mut open = open;
                open.set(false);
                session.logout(client);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn every_section_lights_up_on_its_own_screen() {
        for section in Section::ALL {
            assert_eq!(section_of(&route_of(section)), Some(section), "{section:?}");
        }
    }

    #[test]
    fn the_screens_inside_a_deck_light_up_decks() {
        let deck_id = Uuid::nil();
        for route in [
            Router::CreateDeck,
            Router::EditDeck { deck_id },
            Router::ViewDeck {
                deck_id,
                view: None,
            },
            Router::ImportDeck { deck_id },
            Router::ExportDeck { deck_id },
            Router::AddDeckCard { deck_id },
            Router::RemoveDeckCard { deck_id },
        ] {
            assert_eq!(section_of(&route), Some(Section::Decks), "{route:?}");
        }
    }

    #[test]
    fn the_auth_screens_light_up_nothing() {
        for route in [
            Router::Login {},
            Router::Register {},
            Router::ForgotPassword {},
        ] {
            assert_eq!(section_of(&route), None, "{route:?}");
        }
    }

    #[test]
    fn the_privacy_policy_sits_under_about() {
        assert_eq!(section_of(&Router::PrivacyPolicy {}), Some(Section::About));
    }
}
