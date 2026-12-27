//! Past the last Oracle tag example, a next page that failed offers Retry in place of the card,
//! and only a pile that ended says no cards are left.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a missing reply or control fails the test"
)]

use std::cell::RefCell;

use components::{ExamplesPage, ExamplesSource, OracleTagExamples};
use dioxus::dioxus_core::{AttributeValue, ElementId, Mutation, Mutations};
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;

#[path = "support/click.rs"]
mod click;

use click::click;

/// A real card as the API serves it, shared with zwipe-ui's tests.
const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

const CARD: &str = "Research Assistant";
const FAILED: &str = "Couldn't load cards";
const END: &str = "No cards left. Swipe down to go back.";

thread_local! {
    /// The pages asked for and not answered yet.
    static ASKED: RefCell<Vec<ExamplesPage>> = const { RefCell::new(Vec::new()) };
}

fn card() -> Card {
    serde_json::from_str(CARD_JSON).unwrap()
}

/// The examples of `burn`, under a source that holds each page until the test answers it.
fn examples() -> Element {
    let dialogs = components::use_dialog_host();
    use_context_provider(|| dialogs);
    use_context_provider(|| ExamplesSource {
        fetch: Callback::new(|page| ASKED.with_borrow_mut(|asked| asked.push(page))),
    });
    rsx! {
        OracleTagExamples {
            open: use_signal(|| true),
            slug: "burn".to_string(),
            hint_open: use_signal(|| false),
        }
    }
}

/// The open examples, with every element they have drawn a name for.
struct Screen {
    dom: VirtualDom,
    /// Each label or class drawn, with its element, newest last.
    named: Vec<(String, ElementId)>,
}

impl Screen {
    fn open() -> Self {
        let mut screen = Self {
            dom: VirtualDom::new(examples),
            named: Vec::new(),
        };
        let mut edits = Mutations::default();
        screen.dom.rebuild(&mut edits);
        screen.note(edits);
        screen.settle();
        screen
    }

    /// Runs what is waiting and notes the elements it draws.
    fn settle(&mut self) {
        for _ in 0..8 {
            let mut edits = Mutations::default();
            self.dom.process_events();
            self.dom.render_immediate(&mut edits);
            self.note(edits);
        }
    }

    /// Keeps the label or class of each element `edits` draw.
    fn note(&mut self, edits: Mutations) {
        for edit in edits.edits {
            if let Mutation::SetAttribute {
                name: "aria-label" | "class",
                value: AttributeValue::Text(value),
                id,
                ..
            } = edit
            {
                self.named.push((value, id));
            }
        }
    }

    /// Answers the one page out, which must be the one `offset` cards in.
    fn answer(&mut self, offset: u32, cards: Option<Vec<Card>>) {
        let mut asked = ASKED.take();
        assert_eq!(asked.len(), 1, "one page is out");
        let page = asked.pop().unwrap();
        assert_eq!((page.slug.as_str(), page.offset), ("burn", offset));
        self.dom.in_runtime(|| page.reply.call(cards));
        self.settle();
    }

    /// Presses the newest element whose label or class holds `name`.
    fn press(&mut self, name: &str) {
        let (_, id) = self
            .named
            .iter()
            .rfind(|(value, _)| value.contains(name))
            .unwrap();
        click(&mut self.dom, *id);
        self.settle();
    }

    /// Which of the card, the failed line and the end line show.
    fn shows(&self) -> (bool, bool, bool) {
        let html = dioxus_ssr::render(&self.dom).replace("&#39;", "'");
        (
            html.contains(CARD),
            html.contains(FAILED),
            html.contains(END),
        )
    }
}

const ON_CARD: (bool, bool, bool) = (true, false, false);
const ON_FAILED: (bool, bool, bool) = (false, true, false);
const ON_END: (bool, bool, bool) = (false, false, true);
const WAITING: (bool, bool, bool) = (false, false, false);

/// One card landed and swiped past, with the page after it out.
fn past_the_last_card() -> Screen {
    let mut screen = Screen::open();
    screen.answer(0, Some(vec![card()]));
    assert_eq!(screen.shows(), ON_CARD);
    screen.press("Next");
    assert_eq!(
        screen.shows(),
        WAITING,
        "nothing is said while a page is out"
    );
    screen
}

#[test]
fn past_the_last_card_a_failed_page_offers_retry_instead_of_the_end() {
    let mut screen = past_the_last_card();
    screen.answer(25, None);
    assert_eq!(screen.shows(), ON_FAILED);
}

#[test]
fn retry_asks_for_the_same_page_until_its_cards_land() {
    let mut screen = past_the_last_card();
    screen.answer(25, None);
    screen.press("load-failed-retry");
    assert_eq!(screen.shows(), WAITING);
    screen.answer(25, None);
    assert_eq!(
        screen.shows(),
        ON_FAILED,
        "a Retry that fails offers another"
    );
    screen.press("load-failed-retry");
    screen.answer(25, Some(vec![card()]));
    assert_eq!(screen.shows(), ON_CARD);
}

#[test]
fn an_empty_page_ends_the_pile_after_a_retry() {
    let mut screen = past_the_last_card();
    screen.answer(25, None);
    screen.press("load-failed-retry");
    screen.answer(25, Some(Vec::new()));
    assert_eq!(screen.shows(), ON_END);
}

#[test]
fn back_one_leaves_a_failed_page_for_the_last_card() {
    let mut screen = past_the_last_card();
    screen.answer(25, None);
    assert_eq!(screen.shows(), ON_FAILED);
    screen.press("Back one");
    assert_eq!(screen.shows(), ON_CARD);
}

#[test]
fn a_failed_first_page_offers_retry_instead_of_saying_there_are_none() {
    let mut screen = Screen::open();
    screen.answer(0, None);
    assert_eq!(screen.shows(), ON_FAILED);
    let html = dioxus_ssr::render(&screen.dom);
    assert!(!html.contains("No examples yet"), "{html}");
    screen.press("load-failed-retry");
    assert_eq!(screen.shows(), WAITING);
    screen.answer(0, Some(vec![card()]));
    assert_eq!(screen.shows(), ON_CARD);
}
