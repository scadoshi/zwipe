//! The main menu, the kit's drawer behind the header's hamburger.
//!
//! Signed in, it lists the deck sections as rows, then the shared footer
//! ([`MenuFoot`]) at the drawer's foot. Signed out, it lists the auth
//! screens. The row for the screen on view, or the section it sits under, is
//! lit.
//!
//! The open state is app-wide, provided at the root as
//! [`MenuOpen`], so a
//! tap on a row only navigates: the new screen's header mounts with the
//! drawer still open and closes it over its own content.

/// The menu's sections, the shape shared with zwiper-web; the routes they
/// open are this app's, in [`route_of`] and [`section_of`].
pub use components::MenuSection as Section;
use components::{DialogAction, LogoutDialog, MenuFoot, SupportDialog};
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
        Section::Playstyle => Router::Playstyle {},
        Section::Maybeboard => Router::Commanders {},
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
        | Router::AddDeckCard { .. }
        | Router::RemoveDeckCard { .. }
        | Router::TuneCuts { .. }
        | Router::TuneAdds { .. } => Some(Section::Decks),
        Router::Playstyle {} => Some(Section::Playstyle),
        Router::Commanders {} => Some(Section::Maybeboard),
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
///
/// A layer over a screen that stays mounted takes its own, with [`use_own_menu`].
#[derive(Debug, Clone, Copy)]
pub struct MenuOpen(pub Signal<bool>);

/// Gives a layer over another screen a menu of its own: the headers under the caller open and
/// close that one, and the covered screen's header, still mounted, keeps its drawer shut. Call
/// it in the layer, above its header.
pub fn use_own_menu() {
    use_context_provider(|| MenuOpen(Signal::new(false)));
}

/// The menu's rows for `route`, signed in or not: every entry, always in the same place, each
/// with its label, the screen it opens and whether it is the one on view. Nothing hides the
/// current entry; it is lit instead.
fn menu_rows(signed_in: bool, route: &Router) -> Vec<(&'static str, Router, bool)> {
    let here = section_of(route);
    if !signed_in {
        return SIGNED_OUT
            .into_iter()
            .map(|(label, to)| {
                let current =
                    to == *route || (to == Router::Sets {} && here == Some(Section::Sets));
                (label, to, current)
            })
            .collect();
    }
    Section::LISTED
        .into_iter()
        .map(|section| (section.label(), route_of(section), here == Some(section)))
        .collect()
}

/// The menu's link rows, for the nav's `links` slot. Each navigates and
/// leaves the menu to the next screen's header to close.
#[component]
pub fn MenuLinks(open: Signal<bool>, route: Router) -> Element {
    let session: Signal<Option<Session>> = use_context();
    let rows = menu_rows(session.read().is_some(), &route);
    rsx! {
        for (label, to, current) in rows {
            li { key: "{label}",
                MenuEntry { label, to, current, open }
            }
        }
    }
}

/// One menu row, lit when it is `current`. A tap closes the menu and, off
/// the screen it opens, pushes `to`.
#[component]
fn MenuEntry(label: &'static str, to: Router, current: bool, mut open: Signal<bool>) -> Element {
    let route: Router = use_route();
    let nav = use_navigator();
    rsx! {
        button {
            class: if current { "nav-link active" } else { "nav-link" },
            "aria-current": current.then_some("page"),
            onclick: move |_| {
                open.set(false);
                if to != route {
                    nav.push(to.clone());
                }
            },
            "{label}"
        }
    }
}

/// The menu's footer, the shared [`MenuFoot`], for the nav's `trailing` slot. The `!` opens
/// [`HelpDialog`] and Log out asks first, each over the menu, which stays open behind it.
#[component]
pub fn MenuFooter(open: Signal<bool>) -> Element {
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let route: Router = use_route();
    let nav = use_navigator();
    let mut help = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    let here = route.clone();
    rsx! {
        MenuFoot {
            current: section_of(&route),
            signed_in: session.read().is_some(),
            on_section: move |section| {
                let to = route_of(section);
                let mut open = open;
                open.set(false);
                if to != here {
                    nav.push(to);
                }
            },
            on_help: move |()| help.set(true),
            theme: rsx! {
                MenuTheme {}
            },
            on_log_out: move |()| confirm.set(true),
        }
        HelpDialog { open: help }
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

/// Help and feedback, the shared [`SupportDialog`]. The report opens the problem report
/// email through the OS: a plain `mailto:` link does nothing in the webview, whose
/// navigation handler rejects non-http(s) URLs.
#[component]
fn HelpDialog(open: Signal<bool>) -> Element {
    let mailto = support::report_mailto(APP_VERSION, PLATFORM);
    let report = use_callback(move |()| open_url::open(&mailto));
    rsx! {
        SupportDialog {
            open,
            report: DialogAction::Confirm {
                label: support::REPORT.into(),
                danger: false,
                on_confirm: report,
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
            Router::AddDeckCard { deck_id },
            Router::RemoveDeckCard { deck_id },
            Router::TuneCuts { deck_id },
            Router::TuneAdds { deck_id },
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

    /// A sample of every kind of screen: each section's own, one inside a deck, the auth
    /// screens and a card page.
    fn routes() -> Vec<Router> {
        let mut routes: Vec<Router> = Section::ALL.into_iter().map(route_of).collect();
        routes.extend([
            Router::AddDeckCard {
                deck_id: Uuid::nil(),
            },
            Router::Login {},
            Router::Register {},
            Router::ForgotPassword {},
            Router::PrivacyPolicy {},
        ]);
        routes
    }

    #[test]
    fn the_menu_lists_every_entry_on_every_screen_with_the_current_one_lit() {
        for signed_in in [true, false] {
            let all: Vec<&str> = menu_rows(signed_in, &Router::Home {})
                .into_iter()
                .map(|(label, _, _)| label)
                .collect();
            for route in routes() {
                let rows = menu_rows(signed_in, &route);
                let labels: Vec<&str> = rows.iter().map(|(label, _, _)| *label).collect();
                assert_eq!(labels, all, "{route:?}, signed in {signed_in}");
                let lit: Vec<&Router> = rows.iter().filter(|r| r.2).map(|r| &r.1).collect();
                assert!(lit.len() <= 1, "{route:?}: {lit:?}");
                if let Some(to) = lit.first() {
                    assert!(
                        **to == route || section_of(to) == section_of(&route),
                        "{route:?} lit {to:?}"
                    );
                }
            }
        }
        // A section's own screen lights its row.
        let rows = menu_rows(true, &Router::Activity {});
        assert!(rows.iter().any(|r| r.0 == Section::Activity.label() && r.2));
        let rows = menu_rows(false, &Router::Login {});
        assert!(rows.iter().any(|r| r.0 == "Log in" && r.2));
    }

    #[test]
    fn the_privacy_policy_sits_under_about() {
        assert_eq!(section_of(&Router::PrivacyPolicy {}), Some(Section::About));
    }
}
