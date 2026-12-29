//! The text of a box the user types in, held by the box and followed by the page.
//!
//! Dioxus writes a bound `value` back to the box on every draw. The app's draws run behind its
//! keyboard, so a fast typist's box gets older text back and the keys since are lost. A box here
//! draws its text once and is written again only when the page's text moves another way than
//! typing: a `×`, a reset, a filter that changes what was typed. The kit's `TextInput` holds its
//! own text the same way; this is for the boxes that are not one.

use std::sync::atomic::{AtomicU64, Ordering};

use dioxus::prelude::*;

/// The number the next box is marked with, so a script finds its own box.
static NEXT_MARK: AtomicU64 = AtomicU64::new(0);

/// One box's text, which the page reads with `F`. The box draws `opening` as a quoted `"value"`,
/// which Dioxus writes only when it changes, takes `mark` as its `data-typed-box`, and hands each
/// input event to [`Self::typed`].
#[derive(Debug, Clone)]
pub(crate) struct TypedText<F> {
    pub(crate) opening: String,
    pub(crate) mark: u64,
    page: F,
    /// The text the box holds, as far as its events have said.
    held: Signal<String>,
}

/// Holds the text of a box whose page keeps it where `page` reads it, and writes the box when that
/// text moves another way than typing. Call it in the component that draws the box, so a box that
/// mounts again opens on the page's text as it stands then.
pub(crate) fn use_typed_text<F: Fn() -> String + Copy + 'static>(page: F) -> TypedText<F> {
    let opening = use_hook(page);
    let mark = use_hook(|| NEXT_MARK.fetch_add(1, Ordering::Relaxed));
    let mut held = use_signal(|| opening.clone());
    use_effect(move || {
        let text = page();
        if *held.peek() != text {
            write_box(mark, None, &text);
            held.set(text);
        }
    });
    TypedText {
        opening,
        mark,
        page,
        held,
    }
}

impl<F: Fn() -> String> TypedText<F> {
    /// Hands `typed`, the box's text after a key, to `keep`, which stores it on the page. Text the
    /// page stores changed goes back in the box unless newer keys are already there, whose own
    /// event brings them here.
    pub(crate) fn typed(&self, typed: &str, keep: impl FnOnce(String)) {
        let mut held = self.held;
        held.set(typed.to_owned());
        keep(typed.to_owned());
        let kept = (self.page)();
        if kept != typed {
            write_box(self.mark, Some(typed), &kept);
            held.set(kept);
        }
    }
}

/// Puts `text` in the box marked `mark`, only over `from` when it is given.
fn write_box(mark: u64, from: Option<&str>, text: &str) {
    let write = document::eval(&write_js(mark));
    // An eval that could not start has no box to write.
    let _ = write.send((from, text));
}

/// Writes the box marked `mark` with the text the app sends next. It waits at the script's top
/// level: the app closes an eval's channel once the script returns.
fn write_js(mark: u64) -> String {
    format!(
        "const [from, text] = await dioxus.recv(); const box = document.querySelector('[data-typed-box=\"{mark}\"]'); if (box && box.value !== text && (from === null || box.value === from)) box.value = text;"
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use dioxus::dioxus_core::{AttributeValue, Mutation, Mutations};
    use dioxus::document::{Document, Eval, NoOpDocument};

    use super::*;

    thread_local! {
        /// How many times a script wrote the box.
        static WRITES: RefCell<usize> = const { RefCell::new(0) };
        /// A key in the box, once it is drawn: the text the box then holds.
        static KEY: RefCell<Option<Callback<String>>> = const { RefCell::new(None) };
    }

    /// A document that counts each script and answers none.
    struct Counted;

    impl Document for Counted {
        fn eval(&self, _: String) -> Eval {
            WRITES.with_borrow_mut(|writes| *writes = writes.saturating_add(1));
            NoOpDocument.eval(String::new())
        }
    }

    /// The text the page keeps for the box, its digits alone.
    static TEXT: GlobalSignal<String> = Signal::global(String::new);

    fn page() -> Element {
        use_context_provider(|| {
            let document: Rc<dyn Document> = Rc::new(Counted);
            document
        });
        let typed = use_typed_text(|| TEXT.read().clone());
        let (opening, mark) = (typed.opening.clone(), typed.mark);
        let key = use_callback(move |text: String| {
            typed.typed(&text, |text| {
                *TEXT.write() = text.chars().filter(char::is_ascii_digit).collect();
            });
        });
        use_hook(|| KEY.set(Some(key)));
        rsx! {
            input { "value": "{opening}", "data-typed-box": "{mark}" }
            // Drawn from the text, so a key redraws the page around the box too.
            p { "{TEXT}" }
        }
    }

    /// Runs the page until it rests; every text a draw put in the box.
    fn settle(dom: &mut VirtualDom) -> Vec<String> {
        let mut edits = Mutations::default();
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate(&mut edits);
        }
        drawn(edits)
    }

    fn drawn(edits: Mutations) -> Vec<String> {
        let mut texts = Vec::new();
        for edit in edits.edits {
            if let Mutation::SetAttribute {
                name: "value",
                value: AttributeValue::Text(text),
                ..
            } = edit
            {
                texts.push(text);
            }
        }
        texts
    }

    /// The page holding "7", drawn and at rest, with no script counted yet.
    fn open() -> VirtualDom {
        let mut dom = VirtualDom::new(page);
        dom.in_runtime(|| *TEXT.write() = "7".to_owned());
        let mut edits = Mutations::default();
        dom.rebuild(&mut edits);
        assert_eq!(drawn(edits), ["7"], "the box opens on the page's text");
        settle(&mut dom);
        WRITES.set(0);
        dom
    }

    fn press(dom: &mut VirtualDom, text: &str) -> Vec<String> {
        let key = KEY.with_borrow(|key| key.unwrap());
        dom.in_runtime(|| key.call(text.to_owned()));
        settle(dom)
    }

    #[test]
    fn neither_a_draw_nor_a_script_writes_what_is_typed() {
        let mut dom = open();
        for text in ["78", "786", "7869"] {
            assert!(press(&mut dom, text).is_empty(), "a draw wrote the box");
            assert_eq!(dom.in_runtime(|| TEXT.peek().clone()), text);
        }
        assert_eq!(WRITES.take(), 0);
    }

    #[test]
    fn text_the_page_changes_or_sets_is_written_once() {
        let mut dom = open();
        press(&mut dom, "78a");
        assert_eq!(WRITES.take(), 1, "the letter goes");
        // The page keeps the same text again, and the letter still goes.
        press(&mut dom, "78b");
        assert_eq!(WRITES.take(), 1, "so does the next one");
        for (text, writes) in [("", 1), ("", 0), ("9", 1)] {
            dom.in_runtime(|| *TEXT.write() = text.to_owned());
            assert!(settle(&mut dom).is_empty(), "a draw wrote the box");
            assert_eq!(WRITES.take(), writes, "the page set {text:?}");
        }
    }

    #[test]
    fn a_changed_text_goes_only_over_what_it_was_made_from() {
        let js = write_js(3);
        assert!(js.contains(r#"[data-typed-box="3"]"#), "{js}");
        assert!(js.contains("from === null || box.value === from"), "{js}");
    }
}
