//! A data table's bar (`DataBar`): a thin bar in its column's color, its length the value's share
//! of the column's most, the value inside it in the text color. Its ghost is the same bar in the
//! same color, pulsing, with no value.

use components::{DataBar, DataBarGhost};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

#[test]
fn a_bar_carries_its_tone_its_share_and_its_value() {
    let html =
        render(|| rsx! { DataBar { percent: 57, tone: "p3", value: "17".to_owned(), index: 2 } });
    assert_eq!(
        html,
        r#"<span class="data-bar data-bar-p3"><span class="data-bar-fill chart-bar" style="width: 57%; animation-delay:90ms;"></span><span class="data-bar-value chart-value" style="animation-delay:90ms;">17</span></span>"#,
        "the fill grows in and the value fades in as a chart's bar and value do, staggered by row"
    );
}

#[test]
fn a_ghost_bar_is_the_bar_in_its_own_color_with_no_value() {
    let html = render(|| rsx! { DataBarGhost { percent: 40, tone: "p2" } });
    assert_eq!(
        html,
        r#"<span class="skeleton-bar data-bar data-bar-p2 data-bar-ghost"><span class="data-bar-fill" style="width: 40%;"></span></span>"#
    );
}
