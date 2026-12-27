//! The Oracle tag examples hear the card keys through their own open details drawer, and only
//! those keys.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed read or render fails the test"
)]

use std::cell::RefCell;
use std::rc::Rc;

use components::{ExamplesPage, ExamplesSource, OracleTagExamples};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::document::{Document, Eval, NoOpDocument};
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::shortcuts::CARD_READ_KEYS;

/// A real card as the API serves it, shared with zwipe-ui's tests.
const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

/// A page that keeps the scripts it is asked to run.
#[derive(Clone, Default)]
struct Page(Rc<RefCell<Vec<String>>>);

impl Document for Page {
    fn eval(&self, js: String) -> Eval {
        self.0.borrow_mut().push(js.clone());
        NoOpDocument.eval(js)
    }
}

/// The examples of `burn`, dealing one card.
fn app() -> Element {
    let dialogs = components::use_dialog_host();
    use_context_provider(|| dialogs);
    use_context_provider(|| ExamplesSource {
        fetch: Callback::new(|page: ExamplesPage| {
            let card: Card = serde_json::from_str(CARD_JSON).unwrap();
            page.reply.call(Some(vec![card]));
        }),
    });
    rsx! {
        OracleTagExamples {
            open: use_signal(|| true),
            slug: "burn".to_owned(),
            hint_open: use_signal(|| false),
        }
    }
}

#[test]
fn every_card_key_reaches_the_examples_through_their_open_details_drawer() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let _runtime = runtime.enter();
    let page = Page::default();
    let document: Rc<dyn Document> = Rc::new(page.clone());
    let mut dom = VirtualDom::new(app);
    dom.provide_root_context(document);
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }

    let scripts = page.0.borrow();
    let keys = scripts
        .iter()
        .find(|js| js.contains("__zwipePageKeys.push("))
        .unwrap();
    assert!(
        keys.contains("top.matches('.web-examples .bottom-sheet.show.card-details-drawer')"),
        "the examples' own details drawer lets keys by: {keys}"
    );
    let listed = CARD_READ_KEYS.map(|key| format!("'{key}'")).join(", ");
    assert!(
        keys.contains(&format!("[{listed}].includes(")),
        "the card keys and no others: {keys}"
    );
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("card-details-drawer"),
        "the drawer carries the class the keys look for: {html}"
    );
}
