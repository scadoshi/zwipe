//! The web app's menu footer, the shared [`MenuFoot`](components::MenuFoot): in the bar on a wide window, at the
//! foot of the drawer below the breakpoint, and its Help and feedback dialog, whose report
//! fills the problem report email with the version and the platform.

use components::{DialogAction, LogoutDialog, MenuFoot, SupportDialog};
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
/// next screen to close; on its own screen it closes the menu instead. The `!` closes the
/// menu and opens `help`, the [`HelpDialog`] the nav mounts outside the menu. Log out asks
/// first.
#[component]
pub fn MenuFooter(open: Signal<bool>, help: Signal<bool>, signed_in: bool) -> Element {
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
            on_help: move |()| {
                let mut open = open;
                let mut help = help;
                open.set(false);
                help.set(true);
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

/// Help and feedback, the shared [`SupportDialog`]. The report is the dialog's one
/// affirmative, as on the phone app, and sends the browser to the problem report email.
#[component]
pub fn HelpDialog(open: Signal<bool>) -> Element {
    let report = use_callback(move |()| {
        let mailto = support::report_mailto(APP_VERSION, PLATFORM);
        if let Ok(quoted) = serde_json::to_string(&mailto) {
            document::eval(&format!("window.location.href = {quoted};"));
        }
    });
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
