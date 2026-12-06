//! Where a `key` gives a component a fresh mount when it changes, the rule the screens' one-item
//! keyed lists (`for card in [card] { Panel { key, .. } }`) rely on. A key counts only on a node
//! that roots a dynamic slot: a list item, an `if` or `match` branch, an expression block or a
//! component's children. On a component's whole render (`Fragment` included), or on a node nested
//! under an element, it does nothing and the old mount takes the new props. (A key on a block's
//! second node is a compile warning already.)

use std::cell::RefCell;

use dioxus::prelude::*;

thread_local! {
    /// Each mount of a [`Leaf`], as `shape value`.
    static MOUNTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Notes its mount once.
#[component]
fn Leaf(shape: &'static str, k: u32) -> Element {
    use_hook(|| MOUNTS.with(|m| m.borrow_mut().push(format!("{shape} {k}"))));
    rsx! {
        span { "{k}" }
    }
}

/// Draws its children inside an element.
#[component]
fn Wrap(children: Element) -> Element {
    rsx! {
        div { {children} }
    }
}

/// The places a keyed node can sit.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    WholeRender,
    InElement,
    InFragment,
    ListOfOne,
    ListOfOneInElement,
    IfBranch,
    MatchArm,
    Children,
    Remount,
    RemountSameId,
}

/// One keyed [`Leaf`] in `shape`.
#[component]
fn Host(shape: Shape, k: u32) -> Element {
    match shape {
        Shape::WholeRender => rsx! { Leaf { key: "{k}", shape: "whole", k } },
        Shape::InElement => rsx! { div { Leaf { key: "{k}", shape: "element", k } } },
        Shape::InFragment => rsx! { Fragment { Leaf { key: "{k}", shape: "fragment", k } } },
        Shape::ListOfOne => rsx! {
            for k in [k] {
                Leaf { key: "{k}", shape: "list", k }
            }
        },
        Shape::ListOfOneInElement => rsx! {
            div {
                for k in [k] {
                    Leaf { key: "{k}", shape: "list-in-element", k }
                }
            }
        },
        Shape::IfBranch => rsx! {
            if k > 0 {
                Leaf { key: "{k}", shape: "if", k }
            }
        },
        Shape::MatchArm => rsx! {
            {match k {
                0 => rsx! {},
                k => rsx! { Leaf { key: "{k}", shape: "match", k } },
            }}
        },
        Shape::Children => rsx! { Wrap { Leaf { key: "{k}", shape: "children", k } } },
        Shape::Remount => rsx! { components::Remount { id: "{k}", Leaf { shape: "remount", k } } },
        Shape::RemountSameId => {
            rsx! { components::Remount { id: "one", Leaf { shape: "same", k } } }
        }
    }
}

/// `shape` with the key 1, then 2 after the first render.
#[component]
fn Switch(shape: Shape) -> Element {
    let mut k = use_signal(|| 1_u32);
    use_effect(move || {
        if *k.peek() == 1 {
            k.set(2);
        }
    });
    rsx! {
        Host { shape, k: k() }
    }
}

/// The mounts `shape` makes as its key goes from 1 to 2.
fn mounts(shape: Shape) -> Vec<String> {
    MOUNTS.with(|m| m.borrow_mut().clear());
    let mut dom = VirtualDom::new_with_props(Switch, SwitchProps { shape });
    dom.rebuild_in_place();
    for _ in 0..6 {
        dom.process_events();
        dom.render_immediate(&mut dioxus::core::NoOpMutations);
    }
    MOUNTS.with(|m| m.borrow().clone())
}

#[test]
fn a_key_remounts_where_it_roots_a_dynamic_slot() {
    for (shape, name) in [
        (Shape::ListOfOne, "list"),
        (Shape::ListOfOneInElement, "list-in-element"),
        (Shape::IfBranch, "if"),
        (Shape::MatchArm, "match"),
        (Shape::Children, "children"),
        (Shape::Remount, "remount"),
    ] {
        assert_eq!(
            mounts(shape),
            [format!("{name} 1"), format!("{name} 2")],
            "{shape:?} mounts afresh for the new key"
        );
    }
}

#[test]
fn a_key_does_nothing_on_a_whole_render_or_under_an_element() {
    for (shape, name) in [
        (Shape::WholeRender, "whole"),
        (Shape::InElement, "element"),
        (Shape::InFragment, "fragment"),
        (Shape::RemountSameId, "same"),
    ] {
        assert_eq!(
            mounts(shape),
            [format!("{name} 1")],
            "{shape:?} keeps its first mount under the new key"
        );
    }
}
