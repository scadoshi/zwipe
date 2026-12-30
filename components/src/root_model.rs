//! A swipe screen's model kept in the root with the writes it has out, so a write that answers
//! after the screen goes still lands in the model; the last one to land drops both.

use std::future::Future;

use dioxus::prelude::*;
use uuid::Uuid;

use crate::{spawn_deck_write, spawn_write};

/// The writes a screen's model has out, and whether the screen has gone.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Writes {
    out: u32,
    gone: bool,
}

impl Writes {
    /// Counts a write out.
    fn start(&mut self) {
        self.out = self.out.saturating_add(1);
    }

    /// Counts a write back in; whether it was the last of a screen that has gone.
    fn end(&mut self) -> bool {
        self.out = self.out.saturating_sub(1);
        self.gone && self.out == 0
    }

    /// Marks the screen gone; whether no write is out.
    fn leave(&mut self) -> bool {
        self.gone = true;
        self.out == 0
    }
}

/// A screen's model in the root, with its count of writes out. Its `model` is read and written as
/// any signal is, from the screen and from its writes.
pub struct RootModel<S: 'static> {
    /// The screen's model.
    pub model: Signal<S>,
    writes: Signal<Writes>,
}

impl<S> std::fmt::Debug for RootModel<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RootModel")
            .field("writes", &self.writes)
            .finish_non_exhaustive()
    }
}

impl<S> Clone for RootModel<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for RootModel<S> {}

impl<S: 'static> RootModel<S> {
    /// The model from `init`, made once, in the root.
    pub fn use_new(init: impl FnOnce() -> S) -> Self {
        use_hook(|| Self {
            model: Signal::new_in_scope(init(), ScopeId::ROOT),
            writes: Signal::new_in_scope(Writes::default(), ScopeId::ROOT),
        })
    }

    /// The model `left` hands over when a gone screen's writes still hold it, else a new one from
    /// `init`: the screen Back opens then shares its model with the writes the last one left out.
    pub fn use_rejoined(left: impl FnOnce() -> Option<Self>, init: impl FnOnce() -> S) -> Self {
        use_hook(|| {
            left().filter(|root| root.rejoin()).unwrap_or_else(|| Self {
                model: Signal::new_in_scope(init(), ScopeId::ROOT),
                writes: Signal::new_in_scope(Writes::default(), ScopeId::ROOT),
            })
        })
    }

    /// Takes the model up again for a new screen; whether its last screen had gone with a write
    /// still out.
    fn rejoin(self) -> bool {
        let mut writes = self.writes;
        writes
            .try_write()
            .is_ok_and(|mut writes| std::mem::take(&mut writes.gone))
    }

    /// Whether no screen shows the model.
    #[must_use]
    pub fn is_left(self) -> bool {
        self.writes.try_peek().map_or(true, |writes| writes.gone)
    }

    /// Runs `task` in the root, keyed by deck and card when it must reach the server after the
    /// card's earlier writes, counting it out until it ends.
    pub fn write(self, key: Option<(Uuid, Uuid)>, task: impl Future<Output = ()> + 'static) {
        let mut writes = self.writes;
        writes.write().start();
        let counted = async move {
            task.await;
            let mut writes = self.writes;
            let spent = writes.write().end();
            if spent {
                self.release();
            }
        };
        match key {
            Some((deck, card)) => spawn_deck_write(deck, card, counted),
            None => spawn_write(counted),
        }
    }

    /// Marks the screen gone, dropping the model now if no write is out.
    pub fn leave(self) {
        let mut writes = self.writes;
        let idle = writes.write().leave();
        if idle {
            self.release();
        }
    }

    /// Drops the model and its write count.
    fn release(self) {
        self.model.manually_drop();
        self.writes.manually_drop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_left_with_nothing_out_drops_its_model_at_once() {
        assert!(Writes::default().leave());
    }

    #[test]
    fn the_last_write_to_land_after_the_screen_goes_drops_the_model() {
        let mut writes = Writes::default();
        writes.start();
        writes.start();
        assert!(!writes.leave(), "two writes are out");
        assert!(!writes.end(), "one is still out");
        assert!(writes.end(), "the last one drops it");
    }

    #[test]
    fn a_write_that_lands_while_the_screen_is_up_keeps_the_model() {
        let mut writes = Writes::default();
        writes.start();
        assert!(!writes.end(), "the screen is still up");
        assert!(writes.leave(), "leaving with nothing out drops it at once");
    }

    #[test]
    fn a_write_waiting_behind_another_still_lands_after_the_screen_goes() {
        use std::cell::RefCell;
        use std::time::Duration;

        use dioxus::dioxus_core::NoOpMutations;
        use futures_channel::oneshot;

        thread_local! {
            static UP: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
            static ROOT: RefCell<Option<RootModel<Vec<&'static str>>>> = const { RefCell::new(None) };
            static GATE: RefCell<Option<oneshot::Receiver<()>>> = const { RefCell::new(None) };
            static LANDED: RefCell<Vec<Vec<&'static str>>> = const { RefCell::new(Vec::new()) };
        }
        fn land(root: RootModel<Vec<&'static str>>, name: &'static str) {
            let mut model = root.model;
            model.write().push(name);
            LANDED.with(|l| l.borrow_mut().push(model.peek().clone()));
        }
        #[component]
        fn Screen() -> Element {
            let root = RootModel::use_new(Vec::new);
            use_hook(|| {
                ROOT.with(|r| *r.borrow_mut() = Some(root));
                let gate = GATE.with(|g| g.borrow_mut().take());
                let key = Some((Uuid::from_u128(1), Uuid::from_u128(1129)));
                root.write(key, async move {
                    if let Some(gate) = gate {
                        let _ = gate.await;
                    }
                    land(root, "first");
                });
                root.write(key, async move { land(root, "second") });
            });
            use_drop(move || root.leave());
            rsx! {}
        }
        fn app() -> Element {
            let up = use_signal(|| true);
            use_hook(|| UP.with(|u| *u.borrow_mut() = Some(up)));
            rsx! {
                if up() {
                    Screen {}
                }
            }
        }
        fn run(rt: &tokio::runtime::Runtime, dom: &mut VirtualDom) {
            rt.block_on(async {
                for _ in 0..10 {
                    tokio::select! {
                        () = dom.wait_for_work() => {}
                        () = tokio::time::sleep(Duration::from_millis(5)) => {}
                    }
                }
            });
            dom.render_immediate(&mut NoOpMutations);
        }

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let (open, gate) = oneshot::channel();
        GATE.with(|g| *g.borrow_mut() = Some(gate));
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        run(&rt, &mut dom);
        let mut up = UP.with(|u| *u.borrow()).unwrap();
        dom.in_scope(ScopeId::ROOT, || up.set(false));
        run(&rt, &mut dom);
        let root = ROOT.with(|r| *r.borrow()).unwrap();
        assert!(LANDED.with(|l| l.borrow().is_empty()), "both still wait");
        assert!(root.model.try_peek().is_ok(), "the writes keep the model");
        open.send(()).unwrap();
        run(&rt, &mut dom);
        assert_eq!(
            LANDED.with(|l| l.borrow().clone()),
            [vec!["first"], vec!["first", "second"]]
        );
        assert!(root.model.try_peek().is_err(), "the last one drops it");
    }

    #[test]
    fn a_screen_opened_again_takes_the_model_its_writes_still_hold() {
        use std::cell::Cell;

        thread_local! {
            static SEEN: Cell<[bool; 6]> = const { Cell::new([false; 6]) };
        }
        fn new() -> RootModel<u32> {
            RootModel {
                model: Signal::new_in_scope(0, ScopeId::ROOT),
                writes: Signal::new_in_scope(Writes::default(), ScopeId::ROOT),
            }
        }
        fn app() -> Element {
            use_hook(|| {
                let mut held = new();
                let while_up = held.rejoin();
                held.writes.write().start();
                held.leave();
                let left = held.is_left();
                let rejoined = held.rejoin();
                let left_again = held.is_left();
                let dropped = held.writes.write().end();
                let idle = new();
                idle.leave();
                SEEN.set([while_up, left, rejoined, left_again, dropped, idle.rejoin()]);
            });
            rsx! {}
        }
        VirtualDom::new(app).rebuild_in_place();
        assert_eq!(
            SEEN.get(),
            [false, true, true, false, false, false],
            "only a model whose screen has gone with a write out is taken up again"
        );
    }
}
