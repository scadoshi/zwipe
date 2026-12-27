//! Values that outlive their screen, so Back to a screen finds it as it was left.
//!
//! A route change unmounts the screen and its signals go with it. A signal from [`use_kept`] is saved as its component unmounts, under the route's path (its query left out) and a slot name. A component that mounts on that path asking for that slot takes it back when the move that brought it there was a return (Back or Forward); a fresh visit (a push or a replace) starts fresh, as every tap is a route. [`KeptHistory`], provided once above the router, tells the two apart. The last [`ROUTES`] paths are kept, so Back through a short trail (a swipe screen, a set page, a card) finds each one as it was. With no history provider above it, as in a test, the signal is a plain one.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use dioxus::history::History;
use dioxus::prelude::*;

/// How many paths keep their values. The oldest path's values go when a new one is saved.
const ROUTES: usize = 4;

/// One path's kept values by slot.
type Slots = HashMap<String, Box<dyn Any>>;

/// The last move through [`KeptHistory`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    /// A push or a replace.
    Opened,
    /// Back or Forward, the router's or the browser's.
    Returned,
}

// `default()`, as clippy for Android turns down a `const` initializer here as one that could be `const`.
thread_local! {
    /// The kept values, the latest path first.
    static KEPT: RefCell<VecDeque<(String, Slots)>> = RefCell::default();
    /// The router's last move, `None` before the first.
    static LAST_MOVE: RefCell<Option<Move>> = RefCell::default();
}

/// A signal for `slot`, starting from the value kept for this route's path and slot when the route was returned to, else from `init`. Its value is kept as the component unmounts, under the path it last drew on. Two calls on one screen take distinct slots.
pub fn use_kept<T: Clone + 'static>(slot: &str, init: impl FnOnce() -> T) -> Signal<T> {
    let at: Rc<RefCell<Option<(String, String)>>> =
        use_hook(|| Rc::new(RefCell::new(path().map(|path| (path, slot.to_owned())))));
    // A route that changes under a mounted screen (a query, another set) keeps its value under the path it last drew on.
    if let (Some(now), Some((path, _))) = (path(), at.borrow_mut().as_mut()) {
        *path = now;
    }
    let taken = at.borrow().clone();
    let value = use_signal(move || {
        taken
            .and_then(|(path, slot)| {
                let kept = take(&path, &slot);
                returned().then_some(kept).flatten()
            })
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

/// A [`use_kept`] signal under `slot`, or a plain one when there is no slot. `slot` is read once, at mount, so the hooks stay in the same order on every render.
pub fn use_kept_if<T: Clone + 'static>(
    slot: Option<String>,
    init: impl FnOnce() -> T,
) -> Signal<T> {
    match use_hook(|| slot) {
        Some(slot) => use_kept(&slot, init),
        None => use_signal(init),
    }
}

/// Provided by a screen that keeps which role and tag chips are open for Back, under this prefix. Each chip component under it takes a slot from the prefix and its own name through [`use_kept_if`]; without a provider they start closed every visit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeptChips(pub &'static str);

impl KeptChips {
    /// The slot for `name` under this prefix.
    #[must_use]
    pub fn slot(self, name: &str) -> String {
        format!("{} {name}", self.0)
    }
}

/// Whether the screen on show came back through Back or Forward: the last move was one.
fn returned() -> bool {
    LAST_MOVE.with_borrow(|last| *last == Some(Move::Returned))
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
    Some(bare(&history.current_route()))
}

/// `route` without its query or fragment.
fn bare(route: &str) -> String {
    let end = route.find(['?', '#']).unwrap_or(route.len());
    route.get(..end).unwrap_or(route).to_owned()
}

/// A history that notes whether the last move opened a route or returned to one, for [`use_kept`]: a push or a replace opens one, and Back or Forward returns, the router's or the browser's own buttons, which the history under it reports through its updater. Everything else goes to the history under it.
pub struct KeptHistory {
    inner: Rc<dyn History>,
}

impl std::fmt::Debug for KeptHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptHistory").finish_non_exhaustive()
    }
}

impl KeptHistory {
    /// Provides it over the history already provided to the calling component and everything under it. Call it once above the router.
    pub fn provide() {
        let kept: Rc<dyn History> = Rc::new(Self {
            inner: dioxus::history::history(),
        });
        provide_context(kept);
    }

    /// Notes `to` as the last move.
    fn note(to: Move) {
        LAST_MOVE.with_borrow_mut(|last| *last = Some(to));
    }
}

impl History for KeptHistory {
    fn current_route(&self) -> String {
        self.inner.current_route()
    }

    fn current_prefix(&self) -> Option<String> {
        self.inner.current_prefix()
    }

    fn can_go_back(&self) -> bool {
        self.inner.can_go_back()
    }

    fn go_back(&self) {
        Self::note(Move::Returned);
        self.inner.go_back();
    }

    fn can_go_forward(&self) -> bool {
        self.inner.can_go_forward()
    }

    fn go_forward(&self) {
        Self::note(Move::Returned);
        self.inner.go_forward();
    }

    fn push(&self, route: String) {
        Self::note(Move::Opened);
        self.inner.push(route);
    }

    fn replace(&self, path: String) {
        Self::note(Move::Opened);
        self.inner.replace(path);
    }

    fn external(&self, url: String) -> bool {
        self.inner.external(url)
    }

    fn updater(&self, callback: Arc<dyn Fn() + Send + Sync>) {
        // The history under it calls this when the browser moves (its back and forward buttons).
        self.inner.updater(Arc::new(move || {
            Self::note(Move::Returned);
            callback();
        }));
    }

    fn include_prevent_default(&self) -> bool {
        self.inner.include_prevent_default()
    }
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
        put("/a".to_owned(), "n".to_owned(), Box::new(7_u32));
        assert_eq!(take::<u32>("/b", "n"), None, "another path");
        assert_eq!(take::<u32>("/a", "m"), None, "another slot");
        assert_eq!(take::<String>("/a", "n"), None, "another type");
        put("/a".to_owned(), "n".to_owned(), Box::new(7_u32));
        assert_eq!(take::<u32>("/a", "n"), Some(7));
        assert_eq!(take::<u32>("/a", "n"), None, "taken");
    }

    #[test]
    fn only_the_latest_paths_keep_their_values() {
        for i in 0..=ROUTES {
            put(format!("/p{i}"), "v".to_owned(), Box::new(i));
        }
        assert_eq!(take::<usize>("/p0", "v"), None, "the oldest path went");
        assert_eq!(take::<usize>("/p1", "v"), Some(1));
        assert_eq!(take::<usize>(&format!("/p{ROUTES}"), "v"), Some(ROUTES));
    }

    #[test]
    fn a_chip_slot_is_the_screen_s_prefix_then_the_chip_s_name() {
        assert_eq!(KeptChips("deck").slot("charts role"), "deck charts role");
    }

    /// A browser history whose back and forward buttons are [`Browser::moves`].
    #[derive(Default)]
    struct Browser {
        updater: RefCell<Option<Arc<dyn Fn() + Send + Sync>>>,
    }

    impl Browser {
        /// The browser's back or forward button.
        fn moves(&self) {
            if let Some(updater) = self.updater.borrow().as_ref() {
                updater();
            }
        }
    }

    impl History for Browser {
        fn current_route(&self) -> String {
            "/".to_owned()
        }

        fn go_back(&self) {}

        fn go_forward(&self) {}

        fn push(&self, _route: String) {}

        fn replace(&self, _path: String) {}

        fn updater(&self, callback: Arc<dyn Fn() + Send + Sync>) {
            *self.updater.borrow_mut() = Some(callback);
        }
    }

    #[test]
    fn only_a_return_brings_a_screen_back() {
        assert!(!returned(), "the first screen");
        let browser = Rc::new(Browser::default());
        let inner: Rc<dyn History> = Rc::<Browser>::clone(&browser);
        let kept = KeptHistory { inner };
        kept.updater(Arc::new(|| {}));
        kept.push("/a".to_owned());
        assert!(!returned(), "a push");
        kept.go_back();
        assert!(returned(), "Back");
        kept.replace("/b".to_owned());
        assert!(!returned(), "a replace");
        browser.moves();
        assert!(returned(), "the browser's back or forward button");
        kept.go_forward();
        assert!(returned(), "Forward");
    }
}
