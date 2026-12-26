//! The app's stack has one swipe for everyone, reduced motion or not: on a page asking for reduced
//! motion the stack still hears the swipe's reports, a swipe made while an undo's card comes back
//! ends that return and counts, and the dock's buttons play the same way.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test helper: a card fixture that will not read fails the test"
)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use components::swipe_stack::{Swipe, SwipeControl, use_swipe_control};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::document::{Document, Eval, EvalError, Evaluator, NoOpDocument};
use dioxus::prelude::*;
use serde_json::{Value, json};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwiper::inbound::components::interactions::swipe::config::SwipeConfig;
use zwiper::inbound::components::interactions::swipe::direction::Direction;
use zwiper::inbound::components::interactions::swipe::stack::SwipeStack;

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

/// The stack's host: five cards with the cursor on the fourth, whose undo is still bringing it
/// back from the left. Each down swipe undoes one more step.
#[derive(Clone, Copy)]
struct Host {
    index: Signal<usize>,
    undos: Signal<usize>,
    rights: Signal<Vec<String>>,
    entering: Signal<Option<Direction>>,
    control: SwipeControl,
}

fn card(id: u128) -> Card {
    let mut card: Card = serde_json::from_str(CARD_JSON).unwrap();
    card.scryfall_data.id = Uuid::from_u128(id);
    card.scryfall_data.name = format!("Card {id}");
    card
}

fn app() -> Element {
    let cards: Vec<Card> = (0..5).map(card).collect();
    let mut index = use_signal(|| 3_usize);
    let mut undos = use_signal(|| 0_usize);
    let mut rights = use_signal(Vec::new);
    let mut entering = use_signal(|| Some(Direction::Left));
    let control = use_swipe_control();
    use_context_provider(|| Host {
        index,
        undos,
        rights,
        entering,
        control,
    });
    let window: Vec<Card> = cards.get(index()..).map_or_else(Vec::new, <[Card]>::to_vec);
    let config = SwipeConfig::new(
        vec![Direction::Left, Direction::Right, Direction::Down],
        90.0,
        2.5,
    );
    let none = move |_: Card| {};
    rsx! {
        SwipeStack {
            cards: window,
            config,
            on_swipe_left: none,
            on_swipe_right: move |card: Card| {
                rights.write().push(card.scryfall_data.name);
                *index.write() += 1;
            },
            on_swipe_up: move |_: Card| rights.write().push("up".to_owned()),
            on_swipe_down: move |_: Card| {
                let back = index.peek().saturating_sub(1);
                index.set(back);
                entering.set(Some(Direction::Left));
                *undos.write() += 1;
            },
            entering,
            control,
        }
    }
}

/// The stack on a page asking for reduced motion.
struct Stack {
    dom: VirtualDom,
    page: Page,
    host: Host,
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
        let host = dom.in_scope(ScopeId::APP, consume_context::<Host>);
        let mut stack = Self { dom, page, host };
        stack.settle();
        stack
    }

    /// Runs what is waiting and draws it.
    fn settle(&mut self) {
        for _ in 0..4 {
            self.dom.process_events();
            self.dom.render_immediate(&mut NoOpMutations);
        }
    }

    /// The script reports `report`, which the stack has yet to read.
    fn report(&mut self, report: Value) {
        let mut reports = self.page.reports.borrow_mut();
        reports.queue.push_back(report);
        let waiting = reports.waiting.take();
        drop(reports);
        if let Some(waker) = waiting {
            waker.wake();
        }
    }

    /// The script reports a throw toward `swipe`.
    fn throw(&mut self, swipe: Swipe) {
        self.report(json!([
            0,
            direction(swipe),
            40.0,
            5.0,
            3.0,
            900.0,
            10.0,
            0.07
        ]));
    }

    /// The script reports a drag leaning half way toward `swipe`.
    fn lean(&mut self, swipe: Swipe) {
        self.report(json!([2, direction(swipe), 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]));
    }

    /// The dock's button for `swipe` is pressed.
    fn press(&mut self, swipe: Swipe) {
        let control = self.host.control;
        self.dom.in_scope(ScopeId::APP, || control.press(swipe));
        self.settle();
    }

    fn undos(&self) -> usize {
        *self.host.undos.peek()
    }

    fn rights(&self) -> Vec<String> {
        self.host.rights.peek().clone()
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Three undos counted, and only the last card of them on its way in.
    fn assert_three_undos(&self) {
        let html = self.html();
        assert_eq!(self.undos(), 3, "{html}");
        assert_eq!(*self.host.index.peek(), 0, "{html}");
        assert_eq!(
            html.matches("card-stack-enter-").count(),
            1,
            "only the last card comes in: {html}"
        );
    }

    /// No card is on its way in, in the host's signal or on the page.
    fn assert_no_return(&self) {
        let html = self.html();
        assert_eq!(*self.host.entering.peek(), None, "{html}");
        assert!(!html.contains("card-stack-enter-"), "{html}");
    }
}

/// How a report numbers `swipe`.
fn direction(swipe: Swipe) -> u8 {
    match swipe {
        Swipe::Left => 0,
        Swipe::Right => 1,
        Swipe::Up => 2,
        Swipe::Down => 3,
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
    assert!(html.contains(r#"data-allowed="left right down""#), "{html}");
    let scripts = stack.page.scripts.borrow();
    let swipe = scripts
        .iter()
        .find(|js| js.contains("__zwipeDynamic.hosts["))
        .expect("the stack runs the swipe's script");
    assert!(
        !swipe.contains("prefers-reduced-motion"),
        "the swipe asks about reduced motion"
    );
}

#[test]
fn a_side_swipe_during_a_return_ends_it_and_flies_on_its_throw() {
    let mut stack = Stack::new();
    stack.throw(Swipe::Right);
    stack.settle();
    assert_eq!(stack.rights(), ["Card 3"]);
    stack.assert_no_return();
    let html = stack.html();
    assert!(
        html.contains(r#"class="swipe-stack-card swipe-stack-exiting dynamic-exit""#)
            && html.contains("translate: 40px 5px; rotate: 3deg;")
            && html.contains(r#"data-throw="40 5 3 900 10 0.07""#),
        "{html}"
    );
}

#[test]
fn three_down_swipes_during_one_return_undo_three_steps() {
    let mut stack = Stack::new();
    for _ in 0..3 {
        stack.throw(Swipe::Down);
        stack.settle();
    }
    stack.assert_three_undos();
}

/// Each undo's frame lands while the finger of the next swipe is down.
#[test]
fn down_swipes_that_each_outlast_the_frame_of_the_undo_before_all_undo() {
    let mut stack = Stack::new();
    for _ in 0..3 {
        stack.lean(Swipe::Down);
        stack.settle();
        stack.throw(Swipe::Down);
        // The stack hears the throw and draws nothing yet.
        stack.dom.process_events();
    }
    stack.settle();
    stack.assert_three_undos();
}

#[test]
fn down_swipes_that_come_faster_than_the_stack_draws_all_undo() {
    let mut stack = Stack::new();
    for _ in 0..3 {
        stack.throw(Swipe::Down);
    }
    stack.settle();
    stack.assert_three_undos();
}

#[test]
fn the_dock_s_undo_counts_every_press_during_a_return() {
    let mut stack = Stack::new();
    for _ in 0..3 {
        stack.press(Swipe::Down);
    }
    stack.assert_three_undos();
}

#[test]
fn a_dock_press_during_a_return_ends_it_and_throws_the_card_from_rest() {
    let mut stack = Stack::new();
    stack.press(Swipe::Right);
    assert_eq!(stack.rights(), ["Card 3"]);
    stack.assert_no_return();
    let html = stack.html();
    assert!(html.contains("swipe-stack-exiting dynamic-exit"), "{html}");
}

#[test]
fn a_direction_the_stack_does_not_allow_does_nothing() {
    let mut stack = Stack::new();
    stack.throw(Swipe::Up);
    stack.settle();
    stack.press(Swipe::Up);
    assert_eq!(stack.rights(), Vec::<String>::new());
    assert_eq!(stack.undos(), 0);
}

/// The swipe's script, as the stack runs it.
fn script() -> String {
    let stack = Stack::new();
    let scripts = stack.page.scripts.borrow();
    scripts
        .iter()
        .find(|js| js.contains("__zwipeDynamic.hosts["))
        .cloned()
        .expect("the stack runs the swipe's script")
}

/// A press beside a card on its way in takes that card, so quick undos off the card all count.
#[test]
fn a_press_on_the_stack_beside_a_returning_card_takes_it() {
    assert!(script().contains(
        "return root && root.querySelector(':scope > .swipe-stack-card.top[class*=card-stack-enter-]');"
    ));
}

/// A side swipe whose card left the top mid-swipe springs back before the stack hears of it.
#[test]
fn a_side_swipe_that_outlives_its_card_s_turn_on_top_is_never_told() {
    let js = script();
    let kept = js
        .find("if (dir !== 'down' && !d.el.classList.contains('top')) { spring(d.root); return; }")
        .expect("the script checks the card is still on top");
    let told = js
        .find("tell(d.root, [0, DIRS.indexOf(dir)")
        .expect("the script tells the stack of a throw");
    assert!(kept < told, "checked before the stack hears");
}
