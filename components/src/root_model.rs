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
}
