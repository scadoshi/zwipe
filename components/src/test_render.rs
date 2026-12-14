//! Server-side renders for tests whose markup carries callbacks. A callback needs a Dioxus
//! runtime to exist while it is made, so the markup is built inside the render's own
//! runtime instead of before it.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus::prelude::*;

/// The HTML of what `make` builds, built as the root component of a fresh render.
pub(crate) fn render(make: impl FnOnce() -> Element + 'static) -> String {
    let make = Rc::new(RefCell::new(Some(make)));
    let root = move || {
        make.borrow_mut()
            .take()
            .map_or_else(VNode::empty, |make| make())
    };
    let mut dom = VirtualDom::new_with_props(root, ());
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}
