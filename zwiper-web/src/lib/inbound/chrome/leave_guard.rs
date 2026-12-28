//! Asks before a screen with unsaved changes is left. A screen arms the
//! guard while it holds changes ([`use_leave_guard`]); while it is armed,
//! every way out waits on [`LeaveDialog`]:
//!
//! - the router's moves (a link, the nav, a back arrow, a pushed route),
//!   which [`GuardedHistory`] holds back;
//! - the browser's back and forward, which it undoes by putting the
//!   screen's URL back as a new entry;
//! - a reload or a closed tab, which the browser asks about itself.
//!
//! Stay drops the move and leaves every layer on the screen as it was.
//! Leave disarms the guard and makes the move. Every move it lets through
//! then goes past `fresh_build::after_move`, which loads the page in full
//! once a newer build is live.
//!
//! Each sheet or dialog that opens owns a browser history entry
//! (`overlay_steps`), so the browser's back closes the
//! top one instead, armed or not, and the guard only asks once nothing is
//! open. One closed another way takes its entry back out. An overlay with no
//! entry of its own, such as one open as the screen showed, still closes on a
//! back, which puts the screen's URL back. A route replaced while overlays own
//! entries, such as a pick a sheet writes into the URL, lands on each entry
//! the browser comes back to as they close.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Arc;

use components::{LeaveCopy, LeavePrompt, OverlayBackStack};
use dioxus::history::History;
use dioxus::prelude::*;

use crate::inbound::chrome::fresh_build;
use crate::inbound::chrome::overlay_steps::{OverlaySteps, PopMeaning, StepMove};
use crate::inbound::router::Route;

/// A move the guard held back.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Held {
    /// A new route.
    Push(String),
    /// A route in place of this one.
    Replace(String),
    /// The router's back.
    Back,
    /// The router's forward.
    Forward,
    /// The browser's back or forward, already undone: the screen's URL went
    /// back on as a new entry, so going back from it lands where the
    /// browser went.
    Popped,
    /// A page outside the app.
    External(String),
}

/// The guard, one per tab. The history the router calls and the popstate
/// listener it registers run outside any component, so the state lives here.
#[derive(Default)]
struct Guard {
    /// The armed screen's copy; `None` while disarmed.
    copy: Cell<Option<LeaveCopy>>,
    /// The armed screen's route, which an undone back or forward puts back.
    route: RefCell<String>,
    /// The move waiting on the dialog.
    held: RefCell<Option<Held>>,
    /// The platform's history, under [`GuardedHistory`].
    inner: RefCell<Option<Rc<dyn History>>>,
    /// The dialog's open state, from the first [`LeaveDialog`] to mount.
    asking: Cell<Option<Signal<bool>>>,
    /// Whether a screen is armed, which every mounted [`LeaveDialog`] marks
    /// for the unload prompt.
    armed: Cell<Option<Signal<bool>>>,
    /// The open sheets and dialogs, from [`watch_overlays`].
    overlays: Cell<Option<OverlayBackStack>>,
    /// The route on screen, which a back or forward that closes an overlay
    /// puts back.
    shown: RefCell<String>,
    /// The history entries the open overlays own.
    steps: Cell<OverlaySteps>,
    /// How many open overlays a route's entry stands for ([`RouteOverlays`]).
    route_overlays: Cell<usize>,
    /// A route replaced while overlays owned entries, put on each entry a closing overlay's pop
    /// comes back to until none is owned.
    replaced_under: RefCell<Option<String>>,
}

thread_local! {
    static GUARD: Guard = Guard::default();
}

/// Holds `held` and opens the dialog while the guard is armed. Returns
/// whether it held it.
fn hold(held: Held) -> bool {
    GUARD.with(|g| {
        if g.copy.get().is_none() {
            return false;
        }
        *g.held.borrow_mut() = Some(held);
        if let Some(mut asking) = g.asking.get() {
            asking.set(true);
        }
        true
    })
}

#[cfg(test)]
thread_local! {
    /// The mark [`entry_mark`] reads off the browser.
    static MARK: Cell<usize> = const { Cell::new(0) };
    /// How many times [`retitle`] ran.
    static RETITLED: Cell<usize> = const { Cell::new(0) };
}

/// Sets the page's title to another string and back. The browser keeps showing the title of the
/// entry a back or forward went to until the title changes, and setting the same string again is
/// no change. It runs from the browser's popstate, outside any component, so it goes through the
/// document itself rather than an eval.
fn retitle() {
    #[cfg(test)]
    RETITLED.with(|r| r.set(r.get().saturating_add(1)));
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        let title = document.title();
        document.set_title(&format!("{title}\u{200b}"));
        document.set_title(&title);
    }
}

/// On the browser's back or forward while armed, puts the screen's URL and
/// title back and holds the move. Returns whether it did.
fn undo_pop() -> bool {
    let inner = GUARD.with(|g| {
        g.copy.get()?;
        g.inner
            .borrow()
            .clone()
            .map(|inner| (inner, g.route.borrow().clone()))
    });
    let Some((inner, route)) = inner else {
        return false;
    };
    inner.push(route);
    retitle();
    hold(Held::Popped)
}

/// On the browser's back or forward with a sheet or dialog open, closes the
/// top one and puts the screen's URL back. Returns whether it did. The URL is
/// read once the overlay has closed, so an overlay the route holds open (a
/// deck's Cards layer), whose close moves the route itself, keeps that move.
fn close_overlay_on_pop() -> bool {
    // With only an overlay its route stands for open (a deck's Cards), the pop is the route's
    // own: the router moves and the overlay closes with its route.
    let route_owned = GUARD.with(|g| g.route_overlays.get() > 0 && g.steps.get().owned() == 0);
    if route_owned {
        return false;
    }
    let found = GUARD.with(|g| {
        let overlays = g.overlays.get()?;
        let inner = g.inner.borrow().clone()?;
        Some((overlays, inner))
    });
    let Some((mut overlays, inner)) = found else {
        return false;
    };
    if !overlays.close_top() {
        return false;
    }
    let shown = GUARD.with(|g| g.shown.borrow().clone());
    inner.push(shown);
    true
}

/// After a pop that took an overlay's entry out, puts a route replaced while it was open on the
/// entry the browser came back to.
fn carry_replace_down() {
    GUARD.with(|g| {
        let Some(path) = g.replaced_under.borrow().clone() else {
            return;
        };
        if let Some(inner) = g.inner.borrow().as_ref()
            && inner.current_route() != path
        {
            replace_marked(inner.as_ref(), path);
        }
        if g.steps.get().owned() == 0 {
            *g.replaced_under.borrow_mut() = None;
        }
    });
}

/// Stands the page on the browser's entry it loads at: after a reload with a drawer open, that
/// drawer's own. Call it before the app launches, since the platform's history writes over the
/// entry's mark as it starts.
pub fn stand_on_loaded_entry() {
    with_steps(|steps| steps.stand_on(entry_mark()));
}

/// Runs `f` on the overlays' history entries.
fn with_steps<R>(f: impl FnOnce(&mut OverlaySteps) -> R) -> R {
    GUARD.with(|g| {
        let mut steps = g.steps.get();
        let out = f(&mut steps);
        g.steps.set(steps);
        out
    })
}

/// Follows the overlay stack at `depth` open overlays, returning the move the browser's history
/// makes so each open overlay owns an entry. Call it from an effect that reads the stack's depth.
pub(crate) fn follow_overlays(depth: usize) -> Option<StepMove> {
    with_steps(|steps| steps.follow(depth))
}

/// Follows whether a question about the overlay under it is open. One the browser's back raised
/// sends the page forward again, so it stands on that overlay's own entry.
pub(crate) fn follow_question(asking: bool) {
    if with_steps(|steps| steps.set_question(asking)) {
        go_forward_again();
    }
}

/// Undoes the browser's back, onto the entry it left.
fn go_forward_again() {
    if let Some(inner) = GUARD.with(|g| g.inner.borrow().clone()) {
        inner.go_forward();
    }
}

/// The browser's history, for what the platform's leaves out.
#[cfg(target_arch = "wasm32")]
fn browser_history() -> Option<web_sys::History> {
    web_sys::window()?.history().ok()
}

/// The mark on the entry the browser stands on ([`OverlaySteps`]): zero for a screen's own.
fn entry_mark() -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        browser_history()
            .and_then(|history| history.state().ok())
            .and_then(|state| js_sys::Reflect::get_u32(&state, 2).ok())
            .and_then(|mark| mark.as_f64()?.to_string().parse().ok())
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[cfg(test)]
        return MARK.with(Cell::get);
        #[cfg(not(test))]
        0
    }
}

/// Replaces the route of the entry the browser stands on, keeping its mark, which the platform's
/// history writes over.
fn replace_marked(inner: &dyn History, path: String) {
    #[cfg(target_arch = "wasm32")]
    let mark = entry_mark();
    inner.replace(path);
    #[cfg(target_arch = "wasm32")]
    mark_entry(mark);
}

/// Puts `mark` back on the entry the browser stands on, after the platform's history wrote over
/// its state.
#[cfg(target_arch = "wasm32")]
fn mark_entry(mark: usize) {
    if mark > 0
        && let Some(history) = browser_history()
        && let Ok(state) = history.state()
        && let Ok(mark) = u32::try_from(mark)
        && js_sys::Reflect::set_u32(&state, 2, &mark.into()).is_ok()
        && let Err(error) = history.replace_state(&state, "")
    {
        tracing::warn!("history entry mark: {error:?}");
    }
}

/// Goes back over `entries` in one move.
fn go_back_over(inner: &dyn History, entries: usize) {
    #[cfg(target_arch = "wasm32")]
    if let Some(history) = browser_history()
        && let Ok(entries) = i32::try_from(entries)
        && history.go_with_delta(entries.saturating_neg()).is_ok()
    {
        return;
    }
    for _ in 0..entries {
        inner.go_back();
    }
}

/// On a pop between entries of the screen on show, one a closed overlay left behind: a forward
/// onto it goes back to where the page stood, and a back off it goes on past the screen's own
/// entry. Returns whether it did either.
fn undo_leftover() -> bool {
    let Some(inner) = GUARD.with(|g| g.inner.borrow().clone()) else {
        return false;
    };
    if GUARD.with(|g| inner.current_route() != *g.shown.borrow()) {
        return false;
    }
    let mark = entry_mark();
    let past = with_steps(|steps| steps.leftover(mark).or_else(|| steps.under_leftover(mark)));
    let Some(past) = past else {
        return false;
    };
    go_back_over(inner.as_ref(), past);
    true
}

/// On a pop of the browser's history, closes the top overlay when the pop went back over its
/// entry, and swallows the page's own moves. Returns whether the pop is handled.
fn pop_overlay_step() -> bool {
    match with_steps(OverlaySteps::pop) {
        PopMeaning::Own => true,
        PopMeaning::CloseTop => {
            if let Some(mut overlays) = GUARD.with(|g| g.overlays.get()) {
                overlays.close_top();
            }
            true
        }
        PopMeaning::CloseQuestion => {
            if let Some(mut overlays) = GUARD.with(|g| g.overlays.get()) {
                overlays.close_top();
            }
            go_forward_again();
            true
        }
        PopMeaning::Route => false,
    }
}

/// Whether a screen holds unsaved changes.
#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(dead_code, reason = "the browser build's fresh-build check reads it")
)]
pub(crate) fn is_armed() -> bool {
    GUARD.with(|g| g.copy.get().is_some())
}

/// Records the platform's current route as the one on screen.
fn show_current() {
    GUARD.with(|g| {
        if let Some(inner) = g.inner.borrow().as_ref() {
            *g.shown.borrow_mut() = inner.current_route();
        }
    });
}

/// Records `route` as the one on screen.
fn show(route: String) {
    GUARD.with(|g| *g.shown.borrow_mut() = route);
}

/// How many open overlays a route's own history entry already stands for, such as a deck's
/// Cards layer at `?view=cards`. They sit on the overlay stack for their place and Esc, but own
/// no entry of their own, so one open adds one entry and one close takes one away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RouteOverlays(pub Signal<usize>);

/// Counts the caller as an overlay its route stands for, while it is mounted.
pub fn use_route_overlay() {
    let held = try_use_context::<RouteOverlays>();
    use_hook(move || {
        GUARD.with(|g| {
            g.route_overlays
                .set(g.route_overlays.get().saturating_add(1));
        });
        if let Some(RouteOverlays(mut count)) = held {
            let now = *count.peek();
            count.set(now.saturating_add(1));
        }
    });
    use_drop(move || {
        GUARD.with(|g| {
            g.route_overlays
                .set(g.route_overlays.get().saturating_sub(1));
        });
        if let Some(RouteOverlays(mut count)) = held {
            let now = *count.peek();
            count.set(now.saturating_sub(1));
        }
    });
}

/// Lets the browser's back and forward close the top of `overlays` before
/// they move or ask. Call it once, where the stack is provided.
pub fn watch_overlays(overlays: OverlayBackStack) {
    GUARD.with(|g| g.overlays.set(Some(overlays)));
}

/// Arms the guard with `copy`, recording the route it guards, or disarms
/// it with `None`.
fn arm(copy: Option<LeaveCopy>) {
    GUARD.with(|g| {
        if copy.is_some()
            && g.copy.get().is_none()
            && let Some(inner) = g.inner.borrow().as_ref()
        {
            *g.route.borrow_mut() = inner.current_route();
        }
        g.copy.set(copy);
        if let Some(mut armed) = g.armed.get()
            && *armed.peek() != copy.is_some()
        {
            armed.set(copy.is_some());
        }
    });
}

/// The platform's history with the guard in front: while a screen is armed,
/// each move the router makes is held for the dialog instead.
pub struct GuardedHistory {
    inner: Rc<dyn History>,
}

impl std::fmt::Debug for GuardedHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuardedHistory").finish_non_exhaustive()
    }
}

impl GuardedHistory {
    /// Puts the guard in front of `inner`.
    pub fn new(inner: Rc<dyn History>) -> Self {
        show(inner.current_route());
        #[cfg(target_arch = "wasm32")]
        mark_entry(with_steps(|steps| steps.mark()));
        GUARD.with(|g| *g.inner.borrow_mut() = Some(Rc::clone(&inner)));
        Self { inner }
    }

    /// Provides the guard in front of the platform's history to the calling
    /// component and everything under it. Call it once above the router.
    pub fn provide() {
        let guarded: Rc<dyn History> = Rc::new(Self::new(dioxus::history::history()));
        provide_context(guarded);
    }
}

impl History for GuardedHistory {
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
        if hold(Held::Back) {
            return;
        }
        // With overlays open, the back goes past their entries to the route before.
        let owned = with_steps(OverlaySteps::leave);
        if owned > 0 {
            if let Some(script) = StepMove::Back(owned.saturating_add(1)).script() {
                document::eval(&script);
            }
        } else {
            self.inner.go_back();
        }
    }

    fn can_go_forward(&self) -> bool {
        self.inner.can_go_forward()
    }

    fn go_forward(&self) {
        if !hold(Held::Forward) {
            self.inner.go_forward();
        }
    }

    fn push(&self, route: String) {
        if route == self.inner.current_route() || !hold(Held::Push(route.clone())) {
            // A route opened from inside an overlay takes that overlay's entry, unless the entry
            // holds a route picked there that the screen's own doesn't have yet.
            let takes_entry = route != self.inner.current_route() && {
                let picked = GUARD
                    .with(|g| g.replaced_under.borrow_mut().take())
                    .is_some();
                with_steps(OverlaySteps::route_moved) && !picked
            };
            if takes_entry {
                self.inner.replace(route.clone());
            } else {
                self.inner.push(route.clone());
            }
            show(route);
            fresh_build::after_move();
        }
    }

    fn replace(&self, path: String) {
        if !hold(Held::Replace(path.clone())) {
            replace_marked(self.inner.as_ref(), path.clone());
            GUARD.with(|g| {
                let owned = g.steps.get().owned() > 0;
                *g.replaced_under.borrow_mut() = owned.then(|| path.clone());
            });
            show(path);
            fresh_build::after_move();
        }
    }

    fn external(&self, url: String) -> bool {
        hold(Held::External(url.clone())) || self.inner.external(url)
    }

    fn updater(&self, callback: Arc<dyn Fn() + Send + Sync>) {
        self.inner.updater(Arc::new(move || {
            if undo_leftover() {
                return;
            }
            if pop_overlay_step() {
                carry_replace_down();
                return;
            }
            let undone = close_overlay_on_pop() || undo_pop();
            with_steps(|steps| steps.stand_on(entry_mark()));
            if undone {
                return;
            }
            show_current();
            callback();
            fresh_build::after_move();
        }));
    }

    fn include_prevent_default(&self) -> bool {
        self.inner.include_prevent_default()
    }
}

/// The guard as a screen holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaveGuard;

impl LeaveGuard {
    /// Disarms the guard for a move the screen makes itself, such as after
    /// a save.
    pub fn release(self) {
        arm(None);
    }
}

/// Arms the guard with `copy` while `changed` is true, and disarms it when
/// the screen goes.
pub fn use_leave_guard(changed: Memo<bool>, copy: LeaveCopy) -> LeaveGuard {
    use_effect(move || arm(changed().then_some(copy)));
    use_drop(|| arm(None));
    LeaveGuard
}

/// The browser's own prompt on a reload or a closed tab, while the marker
/// [`LeaveDialog`] draws says a screen is armed.
const UNLOAD_JS: &str = r#"
if (!window.__zwipeLeaveUnload) {
    window.__zwipeLeaveUnload = true;
    window.addEventListener('beforeunload', (e) => {
        if (document.querySelector('.web-leave-guard[data-armed="true"]')) {
            e.preventDefault();
            e.returnValue = '';
        }
    });
}
"#;

/// Remembers what had focus and puts it on Stay.
const FOCUS_STAY_JS: &str = "(() => { const stay = document.querySelector('.leave-dialog .leave-stay'); if (!stay) return; window.__zwipeLeaveFrom = document.activeElement; stay.focus(); })()";

/// Gives focus back to what had it before the dialog.
const FOCUS_BACK_JS: &str = "(() => { const from = window.__zwipeLeaveFrom; window.__zwipeLeaveFrom = null; if (from && from.isConnected && from.focus) from.focus(); })()";

/// The guard's dialog state, `(asking, armed)`, which every mounted
/// [`LeaveDialog`] shares. The first one to mount creates it, owned by the
/// root scope, so it outlives any one dialog: a frame that replaces another
/// mounts its dialog before the last one drops, and the guard writes the
/// state from whichever screen or nav button holds a move.
fn use_dialog_slots() -> (Signal<bool>, Signal<bool>) {
    use_hook(|| {
        GUARD.with(|g| {
            let asking = g.asking.get().unwrap_or_else(|| {
                let asking = Signal::new_in_scope(false, ScopeId::ROOT);
                g.asking.set(Some(asking));
                asking
            });
            let armed = g.armed.get().unwrap_or_else(|| {
                let armed = Signal::new_in_scope(g.copy.get().is_some(), ScopeId::ROOT);
                g.armed.set(Some(armed));
                armed
            });
            (asking, armed)
        })
    })
}

#[cfg(test)]
thread_local! {
    /// The scopes of the mounted [`LeaveDialog`]s, oldest first.
    static MOUNTED_DIALOGS: RefCell<Vec<ScopeId>> = const { RefCell::new(Vec::new()) };
}

/// The scope of the newest mounted [`LeaveDialog`], which names it: a frame
/// drawn again mounts a dialog in a new scope.
#[cfg(test)]
pub(crate) fn mounted_dialog() -> Option<ScopeId> {
    MOUNTED_DIALOGS.with(|m| m.borrow().last().copied())
}

/// Records the calling [`LeaveDialog`] in [`MOUNTED_DIALOGS`] while it is
/// mounted.
#[cfg(test)]
fn use_mounted_record() {
    let scope = use_hook(|| {
        let scope = dioxus::core::current_scope_id();
        MOUNTED_DIALOGS.with(|m| m.borrow_mut().push(scope));
        scope
    });
    use_drop(move || MOUNTED_DIALOGS.with(|m| m.borrow_mut().retain(|s| *s != scope)));
}

/// The dialog the guard asks through, over every layer a screen can have
/// open, with the kit's alert dialog's look. Mount it once inside the
/// router.
#[component]
pub fn LeaveDialog() -> Element {
    let navigator = use_navigator();
    let (mut asking, armed) = use_dialog_slots();
    #[cfg(test)]
    use_mounted_record();
    use_hook(|| {
        document::eval(UNLOAD_JS);
    });
    use_effect(move || {
        if asking() {
            document::eval(FOCUS_STAY_JS);
        }
    });

    let mut stay = move || {
        GUARD.with(|g| g.held.borrow_mut().take());
        asking.set(false);
        document::eval(FOCUS_BACK_JS);
    };
    let mut leave = move || {
        let held = GUARD.with(|g| g.held.borrow_mut().take());
        arm(None);
        asking.set(false);
        let to_route = |path: &str| Route::from_str(path).unwrap_or(Route::Home {});
        match held {
            Some(Held::Push(path)) => {
                navigator.push(to_route(&path));
            }
            Some(Held::Replace(path)) => {
                navigator.replace(to_route(&path));
            }
            Some(Held::Back | Held::Popped) => navigator.go_back(),
            Some(Held::Forward) => navigator.go_forward(),
            Some(Held::External(url)) => {
                navigator.push(NavigationTarget::<Route>::External(url));
            }
            None => {}
        }
    };

    let copy = GUARD.with(|g| g.copy.get());
    rsx! {
        div { class: "web-leave-guard", hidden: true, "data-armed": "{armed}" }
        if let (true, Some(copy)) = (asking(), copy) {
            LeavePrompt { copy, on_stay: move |()| stay(), on_leave: move |()| leave() }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::history::MemoryHistory;

    use super::*;

    const COPY: LeaveCopy = LeaveCopy {
        title: "Leave without saving?",
        body: "Your changes are lost.",
        stay: "Stay",
        leave: "Leave",
    };

    thread_local! {
        /// The open sheet's signal, handed out to the test body.
        static OPEN: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    }

    #[component]
    fn Root() -> Element {
        let overlays = components::use_overlay_back_stack();
        use_context_provider(|| overlays);
        watch_overlays(overlays);
        rsx! { Sheet {} }
    }

    #[component]
    fn Bare() -> Element {
        rsx! {}
    }

    #[component]
    fn Sheet() -> Element {
        let open = use_signal(|| true);
        components::use_overlay_back(open);
        OPEN.with(|o| *o.borrow_mut() = Some(open));
        rsx! {}
    }

    thread_local! {
        /// Which of the two dialogs are mounted: the first, the second.
        static MOUNTED: RefCell<Option<Signal<(bool, bool)>>> = const { RefCell::new(None) };
        /// The second dialog's open state, handed out to the test body.
        static SECOND: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    }

    #[component]
    fn TwoFrames() -> Element {
        let mounted = use_signal(|| (true, false));
        MOUNTED.with(|m| *m.borrow_mut() = Some(mounted));
        let (first, second) = mounted();
        rsx! {
            if first {
                Slots { second: false }
            }
            if second {
                Slots { second: true }
            }
        }
    }

    #[component]
    fn Slots(second: bool) -> Element {
        let (asking, _) = use_dialog_slots();
        if second {
            SECOND.with(|s| *s.borrow_mut() = Some(asking));
        }
        rsx! {}
    }

    #[test]
    fn a_dialog_dropped_after_the_next_one_mounts_leaves_the_guard_its_successor() {
        let mut dom = VirtualDom::new(TwoFrames);
        dom.rebuild_in_place();
        let mut mounted = MOUNTED.with(|m| *m.borrow()).unwrap();

        // About's frame to the authed one: the new nav's dialog mounts, then
        // the old one goes.
        dom.in_runtime(|| mounted.set((true, true)));
        dom.render_immediate_to_vec();
        dom.in_runtime(|| mounted.set((false, true)));
        dom.render_immediate_to_vec();

        let second = SECOND.with(|s| *s.borrow()).unwrap();
        assert_eq!(
            GUARD.with(|g| g.asking.get()),
            Some(second),
            "the guard opens the dialog still on screen"
        );
        assert!(
            GUARD.with(|g| g.armed.get()).is_some(),
            "the unload marker survives"
        );

        arm(Some(COPY));
        assert!(hold(Held::Back), "an armed guard holds the move");
        assert!(dom.in_runtime(|| *second.peek()), "and the dialog opens");
        GUARD.with(|g| g.held.borrow_mut().take());
        arm(None);
    }

    #[test]
    fn the_dialog_signals_belong_to_the_root_and_outlive_any_dialog() {
        let mut dom = VirtualDom::new(TwoFrames);
        dom.rebuild_in_place();
        let mut mounted = MOUNTED.with(|m| *m.borrow()).unwrap();
        dom.in_runtime(|| mounted.set((false, false)));
        dom.render_immediate_to_vec();

        let asking = GUARD
            .with(|g| g.asking.get())
            .expect("the slot stays filled");
        let armed = GUARD
            .with(|g| g.armed.get())
            .expect("the slot stays filled");
        assert_eq!(asking.origin_scope(), ScopeId::ROOT, "asking is the root's");
        assert_eq!(armed.origin_scope(), ScopeId::ROOT, "armed is the root's");
        assert!(
            dom.in_runtime(|| asking.try_peek().is_ok() && armed.try_peek().is_ok()),
            "both still read with no dialog mounted"
        );
    }

    #[test]
    fn the_browser_back_closes_an_open_sheet_before_the_guard_asks() {
        let inner: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/decks"));
        let guarded = GuardedHistory::new(Rc::clone(&inner));
        guarded.push("/decks/new".to_owned());
        arm(Some(COPY));
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        dom.render_immediate_to_vec();
        let open = OPEN.with(|o| *o.borrow()).unwrap();

        inner.go_back();
        let closed = dom.in_runtime(close_overlay_on_pop);

        assert!(closed, "the pop closed the sheet");
        assert!(!dom.in_runtime(|| *open.peek()), "the sheet is shut");
        assert_eq!(
            inner.current_route(),
            "/decks/new",
            "the form's URL is back"
        );
        assert!(
            GUARD.with(|g| g.held.borrow().is_none()),
            "the guard did not ask"
        );

        inner.go_back();
        assert!(
            !dom.in_runtime(close_overlay_on_pop),
            "nothing open, so the guard's turn"
        );
        assert!(undo_pop(), "the guard holds the next back");
        arm(None);
    }

    #[test]
    fn a_back_over_a_question_closes_it_and_stands_on_the_drawers_entry_again() {
        // The drawer's entry has a URL of its own here, so the test can tell where it stands.
        let inner: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/decks/1"));
        let _guarded = GuardedHistory::new(Rc::clone(&inner));
        inner.push("/decks/1?drawer".to_owned());
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        dom.render_immediate_to_vec();
        let open = OPEN.with(|o| *o.borrow()).unwrap();
        with_steps(|steps| steps.follow(1));
        inner.go_back();
        assert_eq!(with_steps(OverlaySteps::pop), PopMeaning::CloseTop);

        follow_question(true);
        assert_eq!(inner.current_route(), "/decks/1?drawer", "forward again");
        assert!(dom.in_runtime(pop_overlay_step), "the forward's own pop");
        assert!(dom.in_runtime(|| *open.peek()), "the question stays");
        assert_eq!(follow_overlays(1), None, "no entry is added");

        inner.go_back();
        assert!(dom.in_runtime(pop_overlay_step), "the pop is handled");
        assert!(!dom.in_runtime(|| *open.peek()), "the question is shut");
        assert_eq!(inner.current_route(), "/decks/1?drawer", "forward again");
        follow_question(false);
    }

    #[test]
    fn one_back_leaves_a_page_reloaded_with_a_drawer_open() {
        let inner: Rc<dyn History> = Rc::new(MemoryHistory::default());
        inner.push("/decks".into());
        // The reload stands on the drawer's own entry, and a back lands on the page's.
        MARK.with(|m| m.set(1));
        stand_on_loaded_entry();
        let _guarded = GuardedHistory::new(Rc::clone(&inner));
        MARK.with(|m| m.set(0));
        assert!(undo_leftover(), "the page's own entry, under the drawer's");
        assert_eq!(inner.current_route(), "/", "and on to the screen before");
        assert!(!undo_leftover(), "whose pop is the router's");
        with_steps(|steps| *steps = OverlaySteps::default());
    }

    #[test]
    fn a_forward_onto_an_entry_a_closed_drawer_left_goes_back() {
        let inner: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/decks"));
        let guarded = GuardedHistory::new(Rc::clone(&inner));
        guarded.push("/decks/1".to_owned());
        MARK.with(|m| m.set(1));
        assert!(undo_leftover(), "a closed drawer's entry");
        assert_eq!(inner.current_route(), "/decks", "one entry back");
        assert!(!undo_leftover(), "the page's own move");
        assert!(pop_overlay_step(), "which changes nothing");

        guarded.push("/decks/2".to_owned());
        show("/decks".to_owned());
        assert!(!undo_leftover(), "another screen's entry is the router's");
        MARK.with(|m| m.set(0));
    }

    #[test]
    fn a_page_opened_from_a_drawer_is_one_back_from_the_page_under_it() {
        let inner: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/guides"));
        let guarded = GuardedHistory::new(Rc::clone(&inner));
        for page in ["/decks", "/sets"] {
            // The menu's own entry has a URL of its own here, since this history drops a repeat.
            with_steps(|steps| steps.follow(1));
            inner.push("/menu".to_owned());
            guarded.push(page.to_owned());
            assert_eq!(follow_overlays(0), None, "the menu closing moves nothing");
        }

        inner.go_back();
        assert_eq!(inner.current_route(), "/decks");
        inner.go_back();
        assert_eq!(inner.current_route(), "/guides");
    }

    #[test]
    fn a_route_replaced_under_an_open_sheet_stays_once_the_sheet_closes() {
        let inner: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/card/sol-ring"));
        let guarded = GuardedHistory::new(Rc::clone(&inner));
        let opened = with_steps(|steps| steps.follow(1));
        assert_eq!(opened, Some(StepMove::Push(1)), "the sheet owns an entry");
        inner.push("/card/sol-ring".to_owned());

        guarded.replace("/card/sol-ring?printing=1".to_owned());
        let closed = with_steps(|steps| steps.follow(0));
        assert_eq!(
            closed,
            Some(StepMove::Back(1)),
            "the sheet closes on its pick"
        );
        inner.go_back();
        assert!(pop_overlay_step(), "the page's own pop");
        carry_replace_down();

        assert_eq!(inner.current_route(), "/card/sol-ring?printing=1");
        assert!(
            GUARD.with(|g| g.replaced_under.borrow().is_none()),
            "nothing left to carry"
        );
        GUARD.with(|g| g.steps.set(OverlaySteps::default()));
    }

    #[test]
    fn an_undone_back_puts_the_screens_title_back_on_the_tab() {
        let inner: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/decks/1"));
        let guarded = GuardedHistory::new(Rc::clone(&inner));
        guarded.push("/decks/1/edit".to_owned());
        arm(Some(COPY));
        let mut dom = VirtualDom::new(Bare);
        dom.rebuild_in_place();
        let before = RETITLED.with(Cell::get);

        inner.go_back();
        assert!(dom.in_runtime(undo_pop), "the guard holds the back");

        assert_eq!(
            inner.current_route(),
            "/decks/1/edit",
            "the edit screen's URL is back"
        );
        assert_eq!(
            RETITLED.with(Cell::get),
            before.saturating_add(1),
            "the tab's title is set again"
        );
        GUARD.with(|g| g.held.borrow_mut().take());
        arm(None);
    }
}
