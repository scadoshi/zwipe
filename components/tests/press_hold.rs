//! A double tap that closes one of Zwipe's own popups presses nothing behind it: each names what
//! closes it to the kit's press hold as it mounts, and closes by nothing else a pointer can press.

use std::cell::RefCell;
use std::rc::Rc;

use components::{
    LeaveCopy, LeavePrompt, MoreMenu, MoreMenuItem, OracleTagExamples, SendToPopup, SetList,
};
use dioxus::document::{Document, Eval, NoOpDocument};
use dioxus::prelude::*;
use zwipe_ui::screens::set_list::{Body, Listing};

/// A page that keeps every script it is asked to run.
#[derive(Clone, Default)]
struct Page(Rc<RefCell<Vec<String>>>);

impl Document for Page {
    fn eval(&self, js: String) -> Eval {
        self.0.borrow_mut().push(js);
        NoOpDocument.eval(String::new())
    }
}

/// The scripts `app` runs as it mounts that name a closer to the kit's hold.
fn held(app: fn() -> Element) -> Vec<String> {
    let page = Page::default();
    let mut dom = VirtualDom::new(app);
    let document: Rc<dyn Document> = Rc::new(page.clone());
    dom.provide_root_context(document);
    dom.rebuild_in_place();
    let scripts = page.0.borrow();
    scripts
        .iter()
        .filter(|js| js.starts_with("(window.__oranguiHoldClosers"))
        .cloned()
        .collect()
}

/// Whether one of `held` names `closer`.
fn names(held: &[String], closer: &str) -> bool {
    held.iter().any(|js| js.contains(closer))
}

#[test]
fn send_to_holds_after_its_close_its_dim_and_a_deck() {
    let held = held(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: Some(Vec::new()), current: None, on_send: move |_| {} }
        }
    });
    for closer in [
        ".send-to-close",
        ".send-to-backdrop",
        ".send-to-list .chip:not(.send-to-ghost)",
    ] {
        assert!(names(&held, closer), "{closer}: {held:?}");
    }
}

#[test]
fn year_holds_after_its_close_and_its_dim() {
    let held = held(|| {
        let years_open = use_signal(|| true);
        let search = use_signal(String::new);
        let body = Body::Years(Listing {
            years: Vec::new(),
            picked: Vec::new(),
            choices: Vec::new(),
            searching: false,
        });
        rsx! {
            SetList { body, class: "", years_open, search, on_action: |_| {} }
        }
    });
    for closer in [".set-year-close", ".set-year-backdrop"] {
        assert!(names(&held, closer), "{closer}: {held:?}");
    }
}

#[test]
fn the_dots_menu_holds_after_its_dim_and_an_item() {
    let held = held(|| {
        rsx! {
            MoreMenu {
                id: "demo-more",
                items: vec![MoreMenuItem::new("Import cards", Callback::new(|()| {}))],
            }
        }
    });
    for closer in [".more-menu-backdrop", ".more-menu-item"] {
        assert!(names(&held, closer), "{closer}: {held:?}");
    }
}

#[test]
fn the_leave_prompt_holds_after_its_dim_and_its_buttons() {
    let held = held(|| {
        rsx! {
            LeavePrompt {
                copy: LeaveCopy {
                    title: "Leave without saving?",
                    body: "Your changes are lost.",
                    stay: "Stay",
                    leave: "Leave",
                },
                on_stay: |()| {},
                on_leave: |()| {},
            }
        }
    });
    for closer in [
        ".leave-overlay",
        ".leave-dialog .alert-dialog-actions > button",
    ] {
        assert!(names(&held, closer), "{closer}: {held:?}");
    }
}

#[test]
fn a_tag_s_examples_hold_after_their_close() {
    let held = held(|| {
        let open = use_signal(|| true);
        let hint_open = use_signal(|| false);
        rsx! {
            OracleTagExamples { open, slug: "ramp", hint_open }
        }
    });
    assert!(
        names(&held, ".examples-overlay > .sheet-header > .sheet-close"),
        "{held:?}"
    );
}
