//! The page's own word that the app couldn't load, which `index.html` draws with no app to draw it.

use components::ScreenLoadFailed;
use dioxus::prelude::*;

const INDEX: &str = include_str!("../index.html");

/// The body of `index.html`'s first script.
fn script() -> &'static str {
    INDEX
        .split_once("<script>")
        .and_then(|(_, rest)| rest.split_once("</script>"))
        .map_or("", |(script, _)| script)
}

#[test]
fn the_page_draws_the_shared_failed_screen() {
    let mut dom = VirtualDom::new(|| {
        rsx! {
            ScreenLoadFailed { message: "Couldn't load Zwipe", on_retry: move |()| {} }
        }
    });
    dom.rebuild_in_place();
    let screen = dioxus_ssr::render(&dom);
    assert!(
        script().contains(&format!("var screen = '{screen}';")),
        "index.html's screen differs from components': {screen}"
    );
}

#[test]
fn only_a_failed_load_says_so_never_a_wait() {
    let script = script();
    assert!(script.contains(r#"e.target.type === "module") failed();"#));
    assert!(script.contains(r#"addEventListener("unhandledrejection", failed)"#));
    for wait in ["setTimeout", "setInterval"] {
        assert!(!script.contains(wait), "a slow load is no failure: {wait}");
    }
}

#[test]
fn a_page_whose_app_runs_holds_nothing_of_the_failed_screen() {
    let (_, body) = INDEX.split_once("<body>").unwrap_or_default();
    let (body, _) = body.split_once("</body>").unwrap_or_default();
    assert_eq!(body.trim(), r#"<div id="main"></div>"#);
    assert!(script().contains("if (window.__dx_mainWasm || !main || main.firstChild"));
    assert!(script().contains("shell.remove();"));
}
