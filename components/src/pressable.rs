//! Keyboard access for an element that acts as a button without being one:
//! a row, a group header or a field that opens a picker.

use dioxus::prelude::*;

/// Whether `evt` presses a button: Enter or Space. Cancels the key's default
/// for them, so Space never scrolls the page.
#[must_use]
pub fn is_press(evt: &KeyboardEvent) -> bool {
    let pressed = evt.key() == Key::Enter || evt.key() == Key::Character(" ".into());
    if pressed {
        evt.prevent_default();
    }
    pressed
}

/// Whether a click on a link is followed in this tab, which cancels the browser's own way.
/// With Cmd, Ctrl, Shift or Alt held the browser keeps the click, as for a router link.
pub(crate) fn follows_here(evt: &MouseEvent) -> bool {
    let held = Modifiers::CONTROL | Modifiers::META | Modifiers::SHIFT | Modifiers::ALT;
    if evt.modifiers().intersects(held) {
        return false;
    }
    evt.prevent_default();
    true
}

/// A `div` that a click, Enter or Space presses, in the tab order as a
/// `role="button"` and ringed while focused. `expanded` sets
/// `aria-expanded` for a header that folds, and `label` names it for a screen reader where its
/// own text doesn't (a field whose label sits beside it).
///
/// It suits an element with nothing interactive inside. A header holding its
/// own buttons makes only its title the toggle, with [`is_press`].
#[component]
pub fn Pressable(
    #[props(into)] class: String,
    #[props(default)] style: Option<String>,
    #[props(default, into)] expanded: Option<bool>,
    #[props(default, into)] label: Option<String>,
    /// Names it for the page's settling ([`crate::settle`]), as `data-settle-key`.
    #[props(default, into)]
    settle_key: Option<String>,
    /// Names it as a row the keyboard cursor walks ([`crate::deck_cursor`]), as `data-row`.
    #[props(default, into)]
    row: Option<String>,
    onpress: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        div {
            class,
            style,
            "data-settle-key": settle_key,
            "data-row": row,
            role: "button",
            tabindex: "0",
            "aria-expanded": expanded.map(|open| open.to_string()),
            "aria-label": label,
            onclick: move |_| onpress.call(()),
            onkeydown: move |evt: KeyboardEvent| {
                if is_press(&evt) {
                    onpress.call(());
                }
            },
            {children}
        }
    }
}
