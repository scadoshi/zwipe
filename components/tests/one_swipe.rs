//! The web's stack has one swipe for everyone, reduced motion or not: the stack hears the swipe's
//! reports the same either way, no swipe made while an undo's card comes back is lost, and a
//! thrown card flies on its throw.

#![expect(
    clippy::unwrap_used,
    reason = "a test helper: a card fixture that will not read fails the test"
)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use components::swipe_stack::{Swipe, SwipeStack, use_swipe_control};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::document::{Document, Eval, EvalError, Evaluator, NoOpDocument};
use dioxus::prelude::*;
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::stack::Direction;

const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

/// What the swipe's script has yet to report, and who waits for it.
#[derive(Default)]
struct Reports {
    queue: VecDeque<Value>,
    waiting: Option<Waker>,
}

/// The swipe's script as the stack sees it: it hands back the reports queued for it.
struct SwipeScript(Rc<RefCell<Reports>>);

impl Evaluator for SwipeScript {
    fn send(&self, _: Value) -> Result<(), EvalError> {
        Ok(())
    }

    fn poll_recv(&mut self, cx: &mut Context<'_>) -> Poll<Result<Value, EvalError>> {
        let mut reports = self.0.borrow_mut();
        if let Some(report) = reports.queue.pop_front() {
            return Poll::Ready(Ok(report));
        }
        reports.waiting = Some(cx.waker().clone());
        Poll::Pending
    }

    fn poll_join(&mut self, _: &mut Context<'_>) -> Poll<Result<Value, EvalError>> {
        Poll::Pending
    }
}

/// A page asking for reduced motion, which keeps its scripts and plays the swipe's.
#[derive(Clone)]
struct Page {
    scripts: Rc<RefCell<Vec<String>>>,
    reports: Rc<RefCell<Reports>>,
    owner: Owner<UnsyncStorage>,
}

impl Document for Page {
    fn eval(&self, js: String) -> Eval {
        let reports = if js.contains("__zwipeDynamic.hosts[") && js.contains("dioxus.send") {
            Rc::clone(&self.reports)
        } else if js.contains("prefers-reduced-motion") && js.contains("dioxus.send") {
            let yes = Reports {
                queue: VecDeque::from([json!(true)]),
                waiting: None,
            };
            Rc::new(RefCell::new(yes))
        } else {
            return NoOpDocument.eval(js);
        };
        self.scripts.borrow_mut().push(js);
        let evaluator: Box<dyn Evaluator> = Box::new(SwipeScript(reports));
        Eval::new(self.owner.insert(evaluator))
    }
}

/// What the stack told its host, in order.
#[derive(Clone, Copy)]
struct Log(Signal<Vec<String>>);

fn card(id: u128, name: &str) -> Card {
    let mut card: Card = serde_json::from_str(CARD_JSON).unwrap();
    card.scryfall_data.id = Uuid::from_u128(id);
    name.clone_into(&mut card.scryfall_data.name);
    card
}

/// A stack whose top card is on its way back from an undo until the stack says it is in; each
/// undo after that brings another card back.
fn app() -> Element {
    let mut log = use_signal(Vec::new);
    use_context_provider(|| Log(log));
    let mut entering = use_signal(|| Some(Direction::Left));
    rsx! {
        SwipeStack {
            cards: vec![card(1, "Back"), card(2, "Under")],
            allowed: vec![Swipe::Left, Swipe::Right, Swipe::Down],
            control: use_swipe_control(),
            entering: entering(),
            on_entered: move |()| {
                entering.set(None);
                log.write().push("in".to_owned());
            },
            on_swipe: move |(swipe, card): (Swipe, Card)| {
                if swipe == Swipe::Down {
                    entering.set(Some(Direction::Left));
                }
                log.write().push(format!("{swipe:?} {}", card.scryfall_data.name));
            },
        }
    }
}

/// The stack on a page asking for reduced motion.
struct Stack {
    dom: VirtualDom,
    page: Page,
}

impl Stack {
    fn new() -> Self {
        let page = Page {
            scripts: Rc::default(),
            reports: Rc::default(),
            owner: UnsyncStorage::owner(),
        };
        let mut dom = VirtualDom::new(app);
        let document: Rc<dyn Document> = Rc::new(page.clone());
        dom.provide_root_context(document);
        dom.rebuild_in_place();
        let mut stack = Self { dom, page };
        stack.settle();
        stack
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.dom.process_events();
            self.dom.render_immediate(&mut NoOpMutations);
        }
    }

    /// The script reports a throw `direction` (left, right, up, down, counted from 0).
    fn throw(&mut self, direction: u8) {
        let mut reports = self.page.reports.borrow_mut();
        let report = json!([0, direction, 40.0, 5.0, 3.0, 900.0, 10.0, 0.07]);
        reports.queue.push_back(report);
        let waiting = reports.waiting.take();
        drop(reports);
        if let Some(waker) = waiting {
            waker.wake();
        }
        self.settle();
    }

    fn told(&self) -> Vec<String> {
        let Log(log) = self.dom.in_scope(ScopeId::APP, consume_context::<Log>);
        log.peek().clone()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }
}

#[test]
fn reduced_motion_leaves_the_swipe_on() {
    let stack = Stack::new();
    let html = stack.html();
    assert!(
        html.contains(r#" dynamic-swipe" data-dynamic-host="#),
        "{html}"
    );
    let scripts = stack.page.scripts.borrow();
    let swipe = scripts
        .iter()
        .find(|js| js.contains("__zwipeDynamic.hosts["))
        .unwrap_or_else(|| panic!("the stack runs the swipe's script"));
    assert!(
        !swipe.contains("prefers-reduced-motion"),
        "the swipe asks about reduced motion"
    );
}

#[test]
fn three_quick_undos_during_one_return_all_count() {
    let mut stack = Stack::new();
    for _ in 0..3 {
        stack.throw(3);
    }
    assert_eq!(
        stack.told(),
        ["in", "Down Back", "in", "Down Back", "in", "Down Back"]
    );
}

#[test]
fn a_side_swipe_during_a_return_ends_it_and_flies_on_its_throw() {
    let mut stack = Stack::new();
    stack.throw(1);
    assert_eq!(stack.told(), ["in", "Right Back"]);
    let html = stack.html();
    assert!(
        html.contains(r#"class="swipe-stack-card swipe-stack-exiting dynamic-exit""#)
            && html.contains("translate: 40px 5px; rotate: 3deg;")
            && html.contains(r#"data-throw="40 5 3 900 10 0.07""#),
        "{html}"
    );
}

#[test]
fn a_direction_the_stack_does_not_allow_does_nothing() {
    let mut stack = Stack::new();
    stack.throw(2);
    assert_eq!(stack.told(), Vec::<String>::new());
}
