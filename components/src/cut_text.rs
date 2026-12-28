//! One line of text that ends in an ellipsis where it runs out of room, and says when it does.

use std::rc::Rc;

use dioxus::prelude::*;

/// How far a line may run past its box and still count as fitting: the browser rounds the line's
/// width to a whole pixel and leaves the box's width a fraction.
const ROUNDING: f64 = 0.5;

/// Whether a line `content` pixels long is cut in a box `room` pixels wide.
fn is_cut(content: f64, room: f64) -> bool {
    content > room + ROUNDING
}

/// Draws `text` on one line, ending in an ellipsis where it runs out of room. `oncut` hears
/// whether it is cut as drawn, in the font and at the size the page has, when that first shows
/// and whenever it changes. The text itself is always whole, so a control named by it keeps its
/// full name.
#[component]
pub(crate) fn CutText(text: String, oncut: Callback<bool>) -> Element {
    let mut cut = use_signal(|| false);
    let mut line = use_signal(|| None::<Rc<MountedData>>);
    let measure = move || async move {
        let Some(el) = line.peek().clone() else {
            return;
        };
        if let (Ok(scroll), Ok(rect)) = (el.get_scroll_size().await, el.get_client_rect().await) {
            let now = is_cut(scroll.width, rect.width());
            if *cut.peek() != now {
                cut.set(now);
                oncut.call(now);
            }
        }
    };
    rsx! {
        span {
            class: "cut-text",
            onmounted: move |event| async move {
                line.set(Some(event.data()));
                measure().await;
            },
            onresize: move |_| async move { measure().await },
            {text}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_cut_only_past_the_browser_s_rounding() {
        assert!(!is_cut(86.0, 86.4), "fits");
        assert!(!is_cut(87.0, 86.5), "rounded up, still fits");
        assert!(is_cut(88.0, 86.4), "a pixel and more too long");
        assert!(is_cut(187.0, 86.4), "a long name");
    }
}
