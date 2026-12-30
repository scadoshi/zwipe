//! What a page holds back while something is open over it.

use dioxus::prelude::*;

use crate::OverlayBackStack;

/// Holds one move of a page until every dialog, sheet or menu opened over it since
/// [`begin`](Self::begin) has closed, so an answer that lands late never shuts one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayWait {
    /// The fewest overlays open at once since the wait began; `None` before the first.
    fewest: Signal<Option<usize>>,
    /// What runs once no more than `fewest` are open.
    held: Signal<Option<Callback<()>>>,
}

impl OverlayWait {
    /// Counts what opens over the page as new from here on. What is open already does not hold
    /// the move, closed or not.
    pub fn begin(self) {
        let Self {
            mut fewest,
            mut held,
        } = self;
        held.set(None);
        fewest.set(Some(usize::MAX));
    }

    /// Runs `run` in the page's own scope once nothing opened since [`begin`](Self::begin) is
    /// still open: at once when nothing is. Dropped with the page.
    pub fn then(self, run: Callback<()>) {
        let mut held = self.held;
        held.set(Some(run));
    }
}

/// The current page's [`OverlayWait`]. `under` is how many places on the overlay stack are the
/// page's own layers, such as a deck's Cards over its Profile, which hold nothing back.
pub fn use_overlay_wait(under: usize) -> OverlayWait {
    let stack = try_use_context::<OverlayBackStack>();
    let wait = OverlayWait {
        fewest: use_signal(|| None),
        held: use_signal(|| None),
    };
    use_effect(use_reactive!(|under| {
        let open = stack.map_or(0, |stack| stack.depth()).saturating_sub(under);
        let OverlayWait {
            mut fewest,
            mut held,
        } = wait;
        let Some(least) = fewest() else {
            return;
        };
        if open < least {
            fewest.set(Some(open));
        }
        if open <= least
            && let Some(run) = held()
        {
            held.set(None);
            fewest.set(None);
            run.call(());
        }
    }));
    wait
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::{use_overlay_back, use_overlay_back_stack};

    /// The page's wait, its move, and the overlays over it: its own layer, one open from the
    /// start and one opened later.
    #[derive(Clone, Copy)]
    struct Page {
        wait: OverlayWait,
        leave: Callback<()>,
        early: Signal<bool>,
        late: Signal<bool>,
    }

    thread_local! {
        static PAGE: Cell<Option<Page>> = const { Cell::new(None) };
        static LEFT: Cell<u32> = const { Cell::new(0) };
    }

    fn app() -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        rsx! { Screen {} }
    }

    #[component]
    fn Screen() -> Element {
        let layer = use_signal(|| true);
        let early = use_signal(|| true);
        let late = use_signal(|| false);
        let _ = use_overlay_back(layer);
        let _ = use_overlay_back(early);
        let _ = use_overlay_back(late);
        let wait = use_overlay_wait(1);
        let leave = use_callback(|()| LEFT.set(LEFT.get().saturating_add(1)));
        PAGE.set(Some(Page {
            wait,
            leave,
            early,
            late,
        }));
        rsx! {}
    }

    fn settle(dom: &mut VirtualDom) {
        for _ in 0..6 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
    }

    /// A fresh page with its layer and one overlay open.
    fn page() -> (VirtualDom, Page) {
        LEFT.set(0);
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        settle(&mut dom);
        (dom, PAGE.get().expect("the page"))
    }

    /// Runs `act` in the app, then lets the page settle.
    fn act(dom: &mut VirtualDom, act: impl FnOnce()) {
        dom.in_scope(ScopeId::APP, act);
        settle(dom);
    }

    #[test]
    fn a_move_goes_at_once_with_nothing_opened_since() {
        let (mut dom, mut page) = page();
        act(&mut dom, || page.wait.begin());
        act(&mut dom, || page.wait.then(page.leave));
        assert_eq!(LEFT.get(), 1, "what was open before holds nothing");
        act(&mut dom, || page.early.set(false));
        assert_eq!(LEFT.get(), 1, "it goes once");
    }

    #[test]
    fn a_move_waits_for_a_dialog_opened_since() {
        let (mut dom, mut page) = page();
        act(&mut dom, || page.wait.begin());
        // The dialog that asked closes, then another opens in its place.
        act(&mut dom, || page.early.set(false));
        act(&mut dom, || page.late.set(true));
        act(&mut dom, || page.wait.then(page.leave));
        assert_eq!(LEFT.get(), 0, "the open dialog holds it");
        act(&mut dom, || page.late.set(false));
        assert_eq!(LEFT.get(), 1);
    }
}
