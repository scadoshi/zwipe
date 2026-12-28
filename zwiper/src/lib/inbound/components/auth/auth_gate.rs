//! Route-level authentication gate.
//!
//! A router layout wrapping every authed route: if no valid session exists it
//! redirects to the login screen, otherwise it renders the matched child route
//! via `Outlet`. "Authed" is the default and only the pre-auth screens (login /
//! register / forgot-password), About, the privacy policy, the card pages, the
//! card search's results, the Sets page and the set pages are public: a
//! new authed screen is gated by being under this layout, with nothing to
//! remember to wrap.

use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;

use crate::inbound::router::Router;

/// Router layout that admits only authenticated users, redirecting to `/login`
/// when no valid (unexpired) session exists. Login takes the gated screen's place in the history,
/// so Back from it doesn't land on the gate again.
#[component]
pub fn AuthGate() -> Element {
    let navigator = use_navigator();
    let session: Signal<Option<Session>> = use_context();

    let has_session = use_memo(move || {
        session()
            .as_ref()
            .is_some_and(|current| !current.is_expired())
    });

    use_effect(move || {
        if !has_session() {
            navigator.replace(Router::Login {});
        }
    });

    rsx! {
        Outlet::<Router> {}
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use dioxus::history::{History, MemoryHistory};
    use reqwest::Url;
    use zwipe_client::ZwipeClient;
    use zwipe_core::domain::user::models::settings::GameColors;
    use zwipe_ui::hint::HintTopic;

    use super::*;
    use crate::inbound::components::catalog_cache::use_catalog_cache;
    use crate::inbound::components::navigation::leave_guard;
    use crate::inbound::components::navigation::menu::MenuOpen;
    use crate::inbound::components::navigation::menu_theme::ThemeSheetOpen;
    use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
    use crate::inbound::screens::auth::login::LoginPrefill;
    use crate::inbound::screens::deck::card::components::undo_log::use_undo_store;
    use crate::inbound::screens::deck::create::CreateDeckCommanderSeed;

    /// The app's router with nobody signed in, and the contexts its layouts and screens read.
    fn signed_out_app() -> Element {
        use_context_provider(|| Signal::new(None::<Session>));
        use_context_provider(|| {
            Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
        });
        use_context_provider(|| Signal::new(UsageBuffer::new()));
        use_context_provider(|| Signal::new(components::ThemeConfig::default()));
        use_context_provider(|| Signal::new(GameColors::default()));
        use_context_provider(|| Signal::new(components::Font::default()));
        let catalog = use_catalog_cache();
        use_context_provider(|| catalog);
        let overlays = components::use_overlay_back_stack();
        use_context_provider(|| overlays);
        let dialogs = components::use_dialog_host();
        use_context_provider(|| dialogs);
        let undo_store = use_undo_store();
        use_context_provider(|| undo_store);
        use_context_provider(|| CreateDeckCommanderSeed(Signal::new(None)));
        use_context_provider(|| Signal::new(None::<HintTopic>));
        use_context_provider(|| LoginPrefill(Signal::new(None)));
        use_context_provider(|| MenuOpen(Signal::new(false)));
        use_context_provider(|| ThemeSheetOpen(Signal::new(false)));
        rsx! {
            components::ToastStack { default_duration: components::TOAST_NORMAL,
                Router::<Router> {}
            }
        }
    }

    /// Runs what the last move queued: the router's repaint, then the gate's effect.
    fn settle(dom: &mut VirtualDom) {
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
    }

    // Off a phone, screens start their timers on tokio.
    #[tokio::test]
    async fn back_from_the_login_the_gate_opened_leaves_the_gated_screen_behind() {
        let _turn = leave_guard::tests::fresh();
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/privacy"));
        history.push("/playstyle".to_owned());
        let mut dom = VirtualDom::new(signed_out_app);
        dom.provide_root_context(Rc::clone(&history));
        dom.rebuild_in_place();
        settle(&mut dom);
        assert_eq!(
            history.current_route(),
            "/login",
            "the gate asks for a login"
        );

        dom.in_scope(ScopeId::APP, || {
            dioxus::router::root_router().unwrap().go_back();
        });
        settle(&mut dom);
        assert_eq!(history.current_route(), "/privacy", "one Back leaves Login");
    }
}
