//! The way forward an outcome page offers: the app, one button under the message.

use components::{LinkButton, SkeletonBar};
use dioxus::prelude::*;

use crate::APP_BASE;

/// A button into the web app at `path` ("" for its start, "/login" for sign in), reading `label`.
#[component]
pub(crate) fn OpenApp(#[props(default)] path: &'static str, label: &'static str) -> Element {
    rsx! {
        LinkButton { href: "{APP_BASE}{path}", "{label}" }
    }
}

/// [`OpenApp`]'s ghost: the button's own size, so a loading panel does not grow when its outcome
/// arrives.
#[component]
pub(crate) fn OpenAppGhost() -> Element {
    rsx! {
        SkeletonBar { class: "outcome-ghost-button" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_button_opens_the_app_at_its_path() {
        let html = render(|| rsx! { OpenApp { path: "/login", label: "Log in" } });
        assert!(
            html.contains(&format!("href=\"{APP_BASE}/login\"")),
            "{html}"
        );
        assert!(html.contains("Log in"), "{html}");
    }

    #[test]
    fn the_ghost_is_a_shape_with_no_words() {
        let html = render(|| rsx! { OpenAppGhost {} });
        assert!(html.contains("outcome-ghost-button"), "{html}");
        assert!(!html.contains("Open"), "{html}");
    }
}
