//! Back over a Quick add's matches: it shuts them, and the keyboard with them, before it leaves
//! the screen.

use dioxus::prelude::*;

/// Takes the focus off the Quick add box, so its keyboard goes.
const BLUR_JS: &str = "document.querySelector('.quick-add .match-field:focus')?.blur();";

/// Puts a Quick add's matches on the overlay stack while they are `open`, so Back calls `close`
/// and the next Back is the screen's. Android gives an open keyboard the first Back itself.
pub(crate) fn use_matches_back(open: bool, close: Callback<()>) {
    let open = use_memo(use_reactive!(|open| open));
    let shut = use_callback(move |()| {
        document::eval(BLUR_JS);
        close.call(());
    });
    components::use_overlay_back_action(open.into(), shut);
}

#[cfg(test)]
mod tests {
    use components::OverlayBackStack;

    use super::*;

    #[derive(Clone, Copy)]
    struct Probe {
        open: Signal<bool>,
        stack: OverlayBackStack,
    }

    #[component]
    fn Matches(open: Signal<bool>) -> Element {
        let mut open = open;
        let close = use_callback(move |()| open.set(false));
        use_matches_back(open(), close);
        rsx! {}
    }

    fn app() -> Element {
        let stack = components::use_overlay_back_stack();
        use_context_provider(|| stack);
        let open = use_signal(|| false);
        use_context_provider(|| Probe { open, stack });
        rsx! { Matches { open } }
    }

    fn settle(dom: &mut VirtualDom) {
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
    }

    /// QW498: Back left the deck with the matches still open.
    #[tokio::test]
    async fn back_shuts_open_matches_and_the_next_back_is_the_screens() {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        settle(&mut dom);
        let Probe {
            mut open,
            mut stack,
        } = dom.in_scope(ScopeId::APP, use_context::<Probe>);
        dom.in_scope(ScopeId::APP, || {
            assert!(!stack.close_top(), "shut matches take no Back");
            open.set(true);
        });
        settle(&mut dom);
        dom.in_scope(ScopeId::APP, || {
            assert!(stack.close_top(), "Back is the open matches'");
        });
        settle(&mut dom);
        dom.in_scope(ScopeId::APP, || {
            assert!(!open(), "shut");
            assert!(!stack.close_top(), "the next Back is the screen's");
        });
    }
}
