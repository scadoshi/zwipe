use std::collections::HashMap;
use std::time::Duration;

use components::{
    CARD_LIFT_MS, CardLift, share_face, use_card_lift, use_lift_reopen, use_overlay_back_action,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_ui::card::finish::Finish;

use crate::outbound::timer;

/// The card in `card` lifted over the screen ([`CardLift`]), on the face the
/// payload names (0 = front), so it opens on whichever side the caller was
/// showing. A clear tap beside it or the OS back sets it down, back going to
/// the lift before the screen under it; `dismissing` holds while it sets down,
/// and a card opened meanwhile lifts once it has.
/// `full` fills most of the screen, for a swipe card lifted off its stack.
/// `above` and `below` stand over and under the card, as [`CardLift`] places them.
#[component]
pub(crate) fn ImagePreview(
    mut card: Signal<Option<(ScryfallData, usize)>>,
    mut dismissing: Signal<bool>,
    #[props(default)] full: bool,
    /// The finish the card shines in, where the host knows it (a printing picked as a foil
    /// copy). Left out, the lift reads it from the page's copies or the printing.
    #[props(default)]
    finish: Option<Finish>,
    #[props(default)] above: Option<Element>,
    #[props(default)] below: Option<Element>,
    /// The screen's shared faces, which the lift's Flip and a drag that turns it over write, so
    /// every place the card shows on the screen turns with it.
    #[props(default)]
    faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> Element {
    use_card_lift();
    let reopen = use_lift_reopen(card, dismissing);
    let dismiss = use_callback(move |()| {
        if *dismissing.peek() {
            return;
        }
        dismissing.set(true);
        spawn(async move {
            timer::sleep(Duration::from_millis(CARD_LIFT_MS)).await;
            reopen.end().await;
        });
    });
    let open = use_memo(move || card.read().is_some() && !dismissing());
    let layer = use_overlay_back_action(open.into(), dismiss);
    rsx! {
        if let Some((sd, face)) = card() {
            CardLift {
                key: "{sd.id}",
                on_face_change: share_face(faces, sd.id),
                sd,
                face,
                finish,
                above,
                below,
                closing: dismissing(),
                full,
                style: layer().map(|z| format!("--overlay-z: {z};")),
                on_close: move |()| dismiss.call(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use components::{OverlayBackStack, use_overlay_back_stack};
    use zwipe_core::domain::card::Card;

    use super::*;

    /// A real card, as the API serves it.
    const CARD_JSON: &str =
        include_str!("../../../../../../../../zwipe-ui/src/test_support/card.json");

    /// The root's back stack and the preview's signals, reached between renders.
    #[derive(Clone, Copy)]
    struct Probe {
        stack: OverlayBackStack,
        card: Signal<Option<(ScryfallData, usize)>>,
        dismissing: Signal<bool>,
    }

    thread_local! {
        static PROBE: Cell<Option<Probe>> = const { Cell::new(None) };
        static OPEN: Cell<bool> = const { Cell::new(true) };
    }

    #[component]
    fn Root() -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let card = use_signal(|| {
            OPEN.with(Cell::get).then(|| {
                let card: Card = serde_json::from_str(CARD_JSON).unwrap();
                (card.scryfall_data, 0)
            })
        });
        let dismissing = use_signal(|| false);
        PROBE.with(|p| {
            p.set(Some(Probe {
                stack,
                card,
                dismissing,
            }));
        });
        rsx! {
            ImagePreview { card, dismissing }
        }
    }

    fn settle(dom: &mut VirtualDom) {
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
    }

    fn mounted(open: bool) -> (VirtualDom, Probe) {
        OPEN.with(|o| o.set(open));
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        settle(&mut dom);
        let probe = PROBE.with(Cell::get).unwrap();
        (dom, probe)
    }

    /// On a runtime, for the dismiss's timer.
    #[tokio::test]
    async fn back_closes_an_open_preview() {
        let (mut dom, probe) = mounted(true);
        let Probe {
            mut stack,
            dismissing,
            ..
        } = probe;
        assert!(
            dom.in_runtime(|| stack.close_top()),
            "the preview takes the back intent"
        );
        settle(&mut dom);
        assert!(
            dom.in_runtime(|| *dismissing.peek()),
            "and starts its dismiss"
        );
        assert!(
            !dom.in_runtime(|| stack.close_top()),
            "a second back goes to the router"
        );
    }

    #[test]
    fn back_passes_by_a_closed_preview() {
        let (dom, probe) = mounted(false);
        let Probe {
            mut stack, card, ..
        } = probe;
        assert!(dom.in_runtime(|| card.peek().is_none()));
        assert!(
            !dom.in_runtime(|| stack.close_top()),
            "nothing open, so back navigates"
        );
    }
}
