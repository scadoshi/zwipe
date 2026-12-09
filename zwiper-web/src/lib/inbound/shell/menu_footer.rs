//! The web app's menu footer, the shared [`MenuFoot`](components::MenuFoot): in the bar on a wide window, at the
//! foot of the drawer below the breakpoint. The report link fills the problem report email
//! with the version and the platform.

use components::{DialogAction, LogoutDialog, MenuFoot};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::support;

use crate::config::APP_VERSION;
use crate::inbound::router::Route;
use crate::inbound::session::logout;
use crate::inbound::shell::menu_theme::MenuTheme;
use crate::inbound::shell::nav::{route_of, section_of};

/// The platform the problem report email names.
const PLATFORM: &str = "Web";

/// The footer, for the nav's `trailing` slot. An icon navigates and leaves the menu to the
/// next screen to close; on its own screen it closes the menu instead. Log out asks first.
#[component]
pub fn MenuFooter(open: Signal<bool>, signed_in: bool) -> Element {
    let route: Route = use_route();
    let navigator = use_navigator();
    let mut confirm = use_signal(|| false);
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let here = route.clone();
    rsx! {
        MenuFoot {
            current: section_of(&route),
            signed_in,
            on_section: move |section| {
                let to = route_of(section);
                if to == here {
                    let mut open = open;
                    open.set(false);
                } else {
                    navigator.push(to);
                }
            },
            report: DialogAction::Link {
                label: support::REPORT.into(),
                href: support::report_mailto(APP_VERSION, PLATFORM),
            },
            theme: rsx! {
                MenuTheme {}
            },
            on_log_out: move |()| confirm.set(true),
        }
        if signed_in {
            LogoutDialog {
                open: confirm,
                on_confirm: move |()| {
                    let mut open = open;
                    open.set(false);
                    logout::logout(session, client);
                },
            }
        }
    }
}
