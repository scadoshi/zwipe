//! A cut's reason: the bubble over the card, its ghost, and the modal that grows out of it, with
//! the question under the reason that asks what the player thought of the cut.

use std::cell::Cell;
use std::rc::Rc;

use dioxus::prelude::*;
use orangui::{Chip, FieldLabel, use_overlay_back_action, use_typed_text};
use zwipe_core::http::contracts::tune::{NOTE_MAX_CHARS, TuneRatingReason};
use zwipe_ui::screens::tune_cuts;
use zwipe_ui::screens::tune_cuts::feedback::{self, Attempt, Drafts, Sent};

use crate::Remount;
use crate::icons::DockIcon;
use crate::popout::{Align, Popout, use_popout};

/// The `data-action` the bubble carries, which the modal grows out of.
pub const REASON_ACTION: &str = "cut-reason";

/// The modal, as the popout shell runs it: it grows out of the bubble, on its left edge. The
/// close button, the dim, Keep and Cut close it.
const MODAL: Popout = Popout {
    id: "reason-modal",
    action: REASON_ACTION,
    dock: "",
    body: ".reason-modal-body",
    closers: ".reason-backdrop, .reason-modal .sheet-close, .reason-modal-actions > button",
    align: Align::Start,
    drop: false,
    focus: ".reason-modal .sheet-close",
};

/// The thumbs up, drawn in the dock icons' stroke.
pub const THUMBS_UP: &str = "M7 10v11M7 10l4-8a2.5 2.5 0 0 1 2.5 2.5V8h5a2 2 0 0 1 2 2.3l-1.2 7A2.5 2.5 0 0 1 16.8 21H7M7 10H4a1 1 0 0 0-1 1v9a1 1 0 0 0 1 1h3";

/// The thumbs down, the thumbs up turned over.
pub const THUMBS_DOWN: &str = "M17 14V3M17 14l-4 8a2.5 2.5 0 0 1-2.5-2.5V16h-5a2 2 0 0 1-2-2.3l1.2-7A2.5 2.5 0 0 1 7.2 3H17M17 14h3a1 1 0 0 0 1-1V4a1 1 0 0 0-1-1h-3";

/// Brings the thanks into view once the charts are back over it, in a window short enough that
/// the modal's middle scrolls: the thanks is the last thing in the middle, so the middle goes to
/// its end.
const SHOW_THANKS_JS: &str = r"setTimeout(() => {
  const middle = document.querySelector('#reason-modal .reason-modal-middle');
  if (!middle || middle.scrollHeight <= middle.clientHeight + 1) return;
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  middle.scrollTo({ top: middle.scrollHeight, behavior: still ? 'auto' : 'smooth' });
}, 200);";

/// Brings the reason back to the top of the modal's middle as the questions open, in a window
/// short enough that the middle scrolls, so the reason being asked about stays on screen with the
/// thumbs under it.
const SHOW_REASON_JS: &str = r"(() => {
  const middle = document.querySelector('#reason-modal .reason-modal-middle');
  if (!middle || middle.scrollTop < 1) return;
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  middle.scrollTo({ top: 0, behavior: still ? 'auto' : 'smooth' });
})();";

/// Tells the page where the open modal's left and right edges are, once it has grown to its
/// place and again when the window changes size, so a hint opened from inside it can be kept
/// between them.
const FENCE_JS: &str = r"(() => {
  const root = document.documentElement;
  const fence = () => {
    const pop = document.getElementById('reason-modal');
    if (!pop) return;
    const box = pop.getBoundingClientRect();
    root.style.setProperty('--reason-left', box.left + 'px');
    root.style.setProperty('--reason-right', box.right + 'px');
  };
  let tries = 0;
  const settled = () => {
    const pop = document.getElementById('reason-modal');
    if (!pop) return;
    if (pop.classList.contains('popout-placed') && !pop.classList.contains('popout-morphing')) return fence();
    if (++tries < 60) setTimeout(settled, 50);
  };
  settled();
  if (!window.reasonFenced) {
    window.reasonFenced = true;
    addEventListener('resize', () => setTimeout(fence, 100));
  }
})();";

/// The note field's id, which its label points at.
const NOTE_ID: &str = "reason-note";

/// Marks the bubble as clipped when its reason runs past the lines it shows, which brings in its
/// More.
const CLIPPED_JS: &str = r"requestAnimationFrame(() => {
  const text = document.querySelector('.reason-bubble .reason-text');
  if (text) text.parentElement.classList.toggle('reason-clipped', text.scrollHeight > text.clientHeight + 1);
});";

/// The reason over the card: a filled box four lines tall that holds its place while the card
/// under it swipes. A longer reason is cut at the fourth line with a More at its end. A press
/// anywhere on it calls `onclick`, which opens the [`ReasonModal`]. `id` is the cut's card: a
/// new one fades its reason in.
#[component]
pub fn ReasonBubble(id: String, reason: String, onclick: EventHandler<()>) -> Element {
    use_effect(use_reactive!(|reason| {
        let _ = reason;
        document::eval(CLIPPED_JS);
    }));
    rsx! {
        button {
            r#type: "button",
            class: "reason-bubble",
            "data-action": REASON_ACTION,
            "aria-haspopup": "dialog",
            onclick: move |_| onclick.call(()),
            span { key: "{id}", class: "reason-text", "{reason}" }
            span { class: "reason-more", "aria-hidden": "true", {tune_cuts::MORE} }
        }
    }
}

/// The bubble while no cut is there, at the same height. While a run works it says what the run
/// is doing in `status`, where the reason's first line lands, and a screen reader hears each
/// change. With no `status` it holds four bars for its lines.
#[component]
pub fn ReasonGhost(#[props(default)] status: Option<String>) -> Element {
    rsx! {
        div { class: "reason-bubble reason-ghost",
            p { class: "reason-status", "aria-live": "polite",
                if let Some(line) = &status {
                    "{line}"
                }
            }
            if status.is_none() {
                for line in 0..4 {
                    span { key: "{line}", class: "skeleton-bar reason-ghost-line", "aria-hidden": "true" }
                }
            }
        }
    }
}

/// The full reason, open while `open`: it grows out of the [`ReasonBubble`] as one box over a
/// dimmed, blurred page and runs back into it. `id` is the cut's card and `title` its name;
/// `children` are the charts the reason points at ([`crate::tune::ReasonCharts`]). Keep and Cut
/// at the bottom call `on_keep` and `on_cut` and close it. In a short window the middle scrolls
/// and the title and the buttons stay. It stays mounted while closed so it can run back in.
///
/// Under the reason and its charts the modal asks what the player thought of the cut. A thumbs
/// up calls `on_rate` at once. A thumbs down eases the charts away and a reason to pick, a note
/// and Send in, the box easing to its new height, and a second press takes them back; Send
/// calls `on_rate`. `rating` is how the newest rating sent for this cut stands: the line gives
/// way to a thanks once it is accepted, and one that failed leaves the thumbs and the questions
/// as they were, to press again, with a line under Send saying the questions weren't sent. A
/// cut that is `rated` opens on "Thanks" beside the thumbs, which rate it again.
///
/// `drafts` is the screen's, made once with `use_signal` and handed to every cut's modal: it
/// holds what was picked and written for each cut, so closing the modal and opening it again
/// loses nothing until the answers are sent.
#[component]
pub fn ReasonModal(
    open: Signal<bool>,
    id: String,
    title: String,
    reason: String,
    rated: bool,
    rating: Option<Attempt>,
    drafts: Signal<Drafts>,
    on_keep: EventHandler<()>,
    on_cut: EventHandler<()>,
    on_rate: EventHandler<Sent>,
    children: Element,
) -> Element {
    let close = Callback::new(move |()| {
        let mut open = open;
        open.set(false);
    });
    let layer = use_overlay_back_action(open.into(), close);
    use_popout(MODAL, open.into(), "");
    // Counts the openings, so the middle mounts afresh in the render that opens the modal and
    // holds still while it runs back in.
    let opened = use_hook(|| Rc::new(Cell::new(0_u32)));
    let visit = use_memo(move || {
        if open() {
            opened.set(opened.get().wrapping_add(1));
        }
        opened.get()
    });
    use_effect(move || {
        if open() {
            document::eval(FENCE_JS);
        }
    });
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    rsx! {
        div { class: if open() { "reason nav-dropdown-open" } else { "reason" }, style: z,
            if open() {
                div { class: "alert-dialog-overlay reason-backdrop", "data-state": "open", onclick: move |_| close.call(()) }
            }
            div {
                id: MODAL.id,
                class: "popout reason-modal",
                role: "dialog",
                aria_modal: "true",
                "aria-labelledby": "reason-title",
                "aria-hidden": if open() { "false" } else { "true" },
                div { class: "reason-modal-body",
                    div { class: "reason-modal-head",
                        h2 { id: "reason-title", class: "panel-title", "{title}" }
                        button {
                            r#type: "button",
                            class: "sheet-close",
                            "aria-label": "Close",
                            onclick: move |_| close.call(()),
                            "\u{00d7}"
                        }
                    }
                    Remount { id: "{id} {visit}",
                        ReasonMiddle {
                            id,
                            reason,
                            rated,
                            rating,
                            drafts,
                            on_rate,
                            {children}
                        }
                    }
                    div { class: "alert-dialog-actions reason-modal-actions",
                        button {
                            r#type: "button",
                            class: "alert-dialog-cancel",
                            onclick: move |_| {
                                close.call(());
                                on_keep.call(());
                            },
                            {tune_cuts::KEEP}
                        }
                        button {
                            r#type: "button",
                            class: "alert-dialog-cancel",
                            onclick: move |_| {
                                close.call(());
                                on_cut.call(());
                            },
                            {tune_cuts::CUT}
                        }
                    }
                }
            }
        }
    }
}

/// A fold's classes: shut, it takes no room and shows nothing.
fn fold(shut: bool) -> &'static str {
    if shut {
        "reason-fold reason-fold-shut"
    } else {
        "reason-fold"
    }
}

/// The modal's scrolling middle for one opening on the cut of the card `id`: the reason, the
/// charts in `children`, and the question with its thumbs. While the questions a thumbs down
/// asks are open the charts are folded away and the reasons, the note and Send take their room;
/// what is folded away takes no press and no focus. The opening starts from what `drafts` kept
/// of the cut and keeps every change there.
#[component]
fn ReasonMiddle(
    id: String,
    reason: String,
    rated: bool,
    rating: Option<Attempt>,
    drafts: Signal<Drafts>,
    on_rate: EventHandler<Sent>,
    children: Element,
) -> Element {
    let mut block = use_signal(|| {
        let delivery = rating.map(|attempt| attempt.delivery);
        drafts.peek().reopen(&id, rated, delivery)
    });
    use_effect(move || {
        let mut drafts = drafts;
        drafts.write().keep(&id, &block.read());
    });
    use_effect(use_reactive!(|rating| {
        if let Some(attempt) = rating
            && block.peek().is_waiting()
        {
            block.write().settle(attempt.delivery);
        }
    }));
    let (asking, thanks, picked, error) = {
        let block = block.read();
        (
            block.asking_why(),
            block.thanks(),
            block.reason(),
            block.error(),
        )
    };
    let thanked = thanks.is_some();
    use_effect(move || {
        if block.read().thanks().is_some() {
            document::eval(SHOW_THANKS_JS);
        }
    });
    let asked = use_memo(move || block.read().asking_why());
    let note = use_typed_text(move || block.read().note().to_owned());
    use_effect(move || {
        if asked() {
            document::eval(SHOW_REASON_JS);
        }
    });
    rsx! {
        div {
            class: if asking {
                "reason-modal-middle scroll-fade-y reason-asking"
            } else {
                "reason-modal-middle scroll-fade-y"
            },
            p { class: "reason-full", "{reason}" }
            div { class: fold(asking), "inert": asking.then_some("true"),
                div { class: "reason-fold-in reason-charts", {children} }
            }
            div { class: "reason-rate-swap",
                div {
                    class: if thanked { "reason-rate reason-gone" } else { "reason-rate" },
                    "inert": thanked.then_some("true"),
                    span { class: "reason-rate-line", {block.read().line()} }
                    button {
                        r#type: "button",
                        class: if asking { "chip reason-thumb disabled" } else { "chip reason-thumb" },
                        "aria-label": feedback::GOOD,
                        disabled: asking,
                        onclick: move |_| {
                            let sent = block.write().offer_up();
                            if let Some(sent) = sent {
                                on_rate.call(sent);
                            }
                        },
                        DockIcon { path: THUMBS_UP }
                    }
                    button {
                        r#type: "button",
                        class: if asking { "chip reason-thumb selected" } else { "chip reason-thumb" },
                        "aria-label": feedback::BAD,
                        "aria-pressed": if asking { "true" } else { "false" },
                        "aria-expanded": if asking { "true" } else { "false" },
                        onclick: move |_| block.write().down(),
                        DockIcon { path: THUMBS_DOWN }
                    }
                }
                p {
                    class: if thanked { "reason-thanks" } else { "reason-thanks reason-gone" },
                    role: "status",
                    {thanks.unwrap_or_default()}
                }
            }
            div { class: fold(!asking), "inert": (!asking).then_some("true"),
                div { class: "reason-fold-in reason-form",
                    div { class: "reason-why", role: "group", "aria-label": feedback::BAD,
                        for why in TuneRatingReason::ALL {
                            Chip {
                                key: "{why:?}",
                                selected: picked == Some(why),
                                toggle: true,
                                onclick: move |_| block.write().pick(why),
                                {feedback::reason_label(why)}
                            }
                        }
                    }
                    div { class: "reason-note-field",
                        FieldLabel { label: feedback::NOTE, for_id: NOTE_ID.to_owned() }
                        textarea {
                            id: NOTE_ID,
                            class: "input reason-note",
                            maxlength: "{NOTE_MAX_CHARS}",
                            "value": "{note.opening}",
                            "data-typed": "{note.mark}",
                            oninput: move |e| note.typed(&e.value(), |kept| block.write().write(&kept)),
                        }
                        p { class: "reason-note-count", {block.read().note_count()} }
                    }
                    button {
                        r#type: "button",
                        class: "btn reason-send",
                        disabled: !block.read().can_send(),
                        onclick: move |_| {
                            let sent = block.write().offer_send();
                            if let Some(sent) = sent {
                                on_rate.call(sent);
                            }
                        },
                        {feedback::SEND}
                    }
                    div {
                        class: if error.is_some() {
                            "reason-fold reason-send-fold"
                        } else {
                            "reason-fold reason-send-fold reason-fold-shut"
                        },
                        "aria-hidden": error.is_none().then_some("true"),
                        div { class: "reason-fold-in",
                            p { class: "reason-send-error", role: "alert", {feedback::NOT_SENT} }
                        }
                    }
                }
            }
        }
    }
}
