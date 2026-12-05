//! Values that outlive their screen, so Back to a screen finds it as it was left.
//!
//! A route change unmounts the screen and its signals go with it. A signal from [`use_kept`] is saved as its component unmounts, under the route's path (its query left out) and a slot name, and a component that mounts on that path asking for that slot takes it back. The last [`ROUTES`] paths are kept, so Back through a short trail (a swipe screen, a set page, a card) finds each one as it was. With no history provider above it, as in a test, the signal is a plain one.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use dioxus::core::Runtime;
use dioxus::history::History;
use dioxus::prelude::*;

/// How many paths keep their values. The oldest path's values go when a new one is saved.
const ROUTES: usize = 4;

/// One path's kept values by slot.
type Slots = HashMap<String, Box<dyn Any>>;

thread_local! {
    /// The kept values, the latest path first.
    static KEPT: RefCell<VecDeque<(String, Slots)>> = const { RefCell::new(VecDeque::new()) };
}

/// A signal for `slot`, starting from the value kept for this route's path and slot when there is one, else from `init`. Its value is kept as the component unmounts, under the path it last drew on.
pub fn use_kept<T: Clone + 'static>(slot: &str, init: impl FnOnce() -> T) -> Signal<T> {
    // The component's depth joins the slot, so the same hook in a screen and in a component nested under it keep apart.
    let at: Rc<RefCell<Option<(String, String)>>> = use_hook(|| {
        let depth = Runtime::current().height(dioxus::core::current_scope_id());
        Rc::new(RefCell::new(
            path().map(|path| (path, format!("{slot}@{depth}"))),
        ))
    });
    // A route that changes under a mounted screen (a query, another set) keeps its value under the path it last drew on.
    if let (Some(now), Some((path, _))) = (path(), at.borrow_mut().as_mut()) {
        *path = now;
    }
    let taken = at.borrow().clone();
    let value = use_signal(move || {
        taken
            .and_then(|(path, slot)| take(&path, &slot))
            .unwrap_or_else(init)
    });
    use_drop(move || {
        let Some((path, slot)) = at.borrow_mut().take() else {
            return;
        };
        if let Ok(kept) = value.try_peek() {
            put(path, slot, Box::new(kept.clone()));
        }
    });
    value
}

/// Keeps whether the host's overlay behind `open` is up, under `slot`, and opens it again when its screen comes back on the same path, so Back from a page opened over it (a set chip) finds the overlay up. Call it before the overlay's other hooks, so their first effects see it open.
pub fn use_kept_open(slot: &str, open: Signal<bool>) {
    let mut kept = use_kept(slot, || false);
    let restored = use_hook(|| Rc::new(Cell::new(false)));
    use_effect(move || {
        let mut open = open;
        let now = open();
        if !restored.replace(true) && !now && *kept.peek() {
            open.set(true);
            return;
        }
        kept.set(now);
    });
}

/// The current route's path without its query or fragment, when a history is provided.
fn path() -> Option<String> {
    let history = try_consume_context::<Rc<dyn History>>()?;
    let route = history.current_route();
    let end = route.find(['?', '#']).unwrap_or(route.len());
    route.get(..end).map(str::to_owned)
}

/// Takes the value kept for `path` and `slot`, if it is a `T`.
fn take<T: 'static>(path: &str, slot: &str) -> Option<T> {
    KEPT.with_borrow_mut(|kept| {
        let (_, slots) = kept.iter_mut().find(|(at, _)| at == path)?;
        slots.remove(slot)?.downcast::<T>().ok().map(|value| *value)
    })
}

/// Keeps `value` for `path` and `slot`, moving `path` to the front and dropping the oldest path past [`ROUTES`].
fn put(path: String, slot: String, value: Box<dyn Any>) {
    KEPT.with_borrow_mut(|kept| {
        let mut slots = kept
            .iter()
            .position(|(at, _)| *at == path)
            .and_then(|i| kept.remove(i))
            .map_or_else(Slots::new, |(_, slots)| slots);
        slots.insert(slot, value);
        kept.push_front((path, slots));
        kept.truncate(ROUTES);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_value_comes_back_once_for_its_path_and_slot() {
        put("/a".to_owned(), "n@1".to_owned(), Box::new(7_u32));
        assert_eq!(take::<u32>("/b", "n@1"), None, "another path");
        assert_eq!(take::<u32>("/a", "m@1"), None, "another slot");
        assert_eq!(take::<String>("/a", "n@1"), None, "another type");
        put("/a".to_owned(), "n@1".to_owned(), Box::new(7_u32));
        assert_eq!(take::<u32>("/a", "n@1"), Some(7));
        assert_eq!(take::<u32>("/a", "n@1"), None, "taken");
    }

    #[test]
    fn only_the_latest_paths_keep_their_values() {
        for i in 0..=ROUTES {
            put(format!("/p{i}"), "v@1".to_owned(), Box::new(i));
        }
        assert_eq!(take::<usize>("/p0", "v@1"), None, "the oldest path went");
        assert_eq!(take::<usize>("/p1", "v@1"), Some(1));
        assert_eq!(take::<usize>(&format!("/p{ROUTES}"), "v@1"), Some(ROUTES));
    }
}
