//! What a prerendered page says when the app itself can't load: [`AppFailed`].

use components::ScreenLoadFailed;
use dioxus::prelude::*;

/// What an account link's page says when the app can't load.
pub(crate) const PAGE_LOAD_FAILED: &str = "Couldn't load this page";

/// The failed screen, `message` over Retry, in a prerendered page that is nothing without the app.
/// It stands just before the element it replaces, and the stylesheet swaps the two only once
/// `index.html` has marked the page `app-failed`. With no app to answer the press, `index.html`
/// reloads the page for its Retry.
#[component]
pub(crate) fn AppFailed(message: &'static str) -> Element {
    rsx! {
        div { class: "zite-app-failed",
            ScreenLoadFailed { message, on_retry: move |()| {} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_waits_hidden_and_takes_the_next_element_s_place_when_the_app_can_t_load() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                AppFailed { message: PAGE_LOAD_FAILED }
            }
        });
        dom.rebuild_in_place();
        let page = dioxus_ssr::render(&dom);
        assert!(
            page.starts_with(r#"<div class="zite-app-failed"><div class="screen-load-failed"#),
            "{page}"
        );
        assert_eq!(page.matches("<button").count(), 1, "{page}");
        let css = include_str!("../../assets/style.css");
        assert!(css.contains("\n.zite-app-failed {\n    display: none;"));
        assert!(css.contains("\n.app-failed .zite-app-failed {\n    display: block;"));
        assert!(css.contains("\n.app-failed .zite-app-failed + * {\n    display: none;"));
        let html = include_str!("../../index.html");
        assert!(html.contains(r#"e.target.closest(".zite-app-failed button")"#));
    }
}
