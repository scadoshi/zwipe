//! A cut's reason in its box over the card: the reason, cut at three lines, with the thumbs in a
//! row right under it. See more grows the box in place over the card to show a reason cut short
//! and, where the deck's charts aren't on screen, the ones the reason points at. A thumbs down
//! opens the questions in a panel right under the box.

use dioxus::prelude::*;
use orangui::{Chip, FieldLabel, use_overlay_back_action, use_typed_text};
use zwipe_core::http::contracts::tune::{NOTE_MAX_CHARS, TuneVerdict};
use zwipe_ui::screens::tune_cuts;
use zwipe_ui::screens::tune_cuts::feedback::{self, Attempt, Drafts, Feedback, Sent};
use zwipe_ui::screens::tune_run::List;

use super::reason::{THUMBS_DOWN, THUMBS_UP};
use crate::icons::DockIcon;
use crate::{DiscardAsking, Remount};

/// The note field's id, which its label points at.
const NOTE_ID: &str = "reason-box-note";

/// The questions panel's id, which the thumbs down points at.
const ASK_ID: &str = "reason-ask";

/// The id of Send, which the app's keyboard script keeps in view with the note.
const SEND_ID: &str = "reason-send";

/// The kit button See more is drawn as: `chip` is the 26px one, `btn` the 36px one. The sheet
/// styles both, so this word alone picks the size.
const MORE_SIZE: &str = "btn";

/// The reason's id, which See more points at.
const TEXT_ID: &str = "reason-box-text";

/// Tells the box whether its reason is cut short, which brings in See more, and how tall the
/// whole reason is, which the box eases to as it grows. Read from the hidden copy, which stays
/// cut, now and whenever the box changes width. A new cut's row of thumbs eases from where the
/// last one's stood.
const MEASURE_JS: &str = r"requestAnimationFrame(() => {
  const slot = document.querySelector('.reason-slot');
  if (!slot) return;
  const measure = () => {
    const cut = slot.querySelector('.reason-box-sizer .reason-box-text');
    const shown = slot.querySelector('.reason-float .reason-box-text');
    if (!cut || !shown) return;
    if (cut.scrollHeight > cut.clientHeight + 1) slot.dataset.clamped = '1';
    else delete slot.dataset.clamped;
    shown.style.setProperty('--reason-text-h', cut.scrollHeight + 'px');
  };
  measure();
  // The row of thumbs slides from where the last cut's row stood, so it never jumps.
  const column = slot.parentElement;
  const row = slot.querySelector('.reason-float .reason-foot');
  if (column && row) {
    const at = row.getBoundingClientRect().top - column.getBoundingClientRect().top;
    const was = column.reasonRowAt;
    column.reasonRowAt = at;
    if (was !== undefined && Math.abs(was - at) >= 1 && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
      row.animate(
        [{ transform: `translateY(${was - at}px)` }, { transform: 'translateY(0)' }],
        { duration: 240, easing: 'cubic-bezier(0.2, 0.8, 0.3, 1)' },
      );
    }
  }
  if (slot.reasonMeasured) return;
  slot.reasonMeasured = true;
  new ResizeObserver(measure).observe(slot);
});";

/// Eases what stands under the box to its new place when the box's height changes, as a new
/// reason or the first cut lands: the column's next element starts where it stood and slides the
/// difference. Under reduced motion it moves at once.
const SLIDE_JS: &str = r"requestAnimationFrame(() => {
  const box = document.querySelector('.reason-slot, .reason-ghost');
  const column = box && box.parentElement;
  if (!column) return;
  // Where the waiting box's row stands, for the first reason's row to ease from.
  const row = column.querySelector('.reason-ghost .reason-foot');
  if (row) column.reasonRowAt = row.getBoundingClientRect().top - column.getBoundingClientRect().top;
  if (column.reasonSlide) return;
  column.reasonSlide = true;
  let height = column.offsetHeight;
  new ResizeObserver(() => {
    const now = column.offsetHeight;
    const moved = now - height;
    height = now;
    const under = column.nextElementSibling;
    if (!under || Math.abs(moved) < 1 || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    under.animate(
      [{ transform: `translateY(${-moved}px)` }, { transform: 'translateY(0)' }],
      { duration: 240, easing: 'cubic-bezier(0.2, 0.8, 0.3, 1)' },
    );
  }).observe(column);
});";

/// The charts' id, which See more points at.
const CHARTS_ID: &str = "reason-box-charts";

/// The reason over the card for the cut of the card `id`: a filled box that is not itself
/// pressed, holding `reason` and, in a row right under it, the thumbs. The box is as tall as its
/// reason up to three lines, where a longer one is cut with an ellipsis, and what stands under it
/// eases to its place when that height changes.
///
/// See more stands at the row's end whenever there is more to see: a reason cut short, or the
/// charts the reason points at where they are `charted`, which is where the deck's own charts
/// aren't on screen. It grows the box in place, over the card, to the whole reason and, when
/// `charted`, `children` (the charts, [`crate::tune::ReasonCharts`]) between the reason and the
/// row, and calls `on_more`; See less shuts it. The box keeps its place in the column at its
/// resting height, so nothing under it moves.
///
/// A thumbs up calls `on_rate` at once. A thumbs down opens a reason to pick, a note and Send
/// in a panel under the box, over the card, and a second press shuts it; Send calls `on_rate`.
/// `rating` is how the newest rating sent for this cut stands: once it is accepted the row says
/// thanks beside the thumbs, which rate the cut again, and questions that failed stay open as
/// they were with a line under Send saying they weren't sent. The line is there each time the
/// questions open, on this visit to the card or a later one, until a reason is picked, the note
/// is changed or a rating goes out. A cut that is `rated` says
/// "Thanks" from the start, and the thumb it was `given` with, when that is known, is lit as a
/// picked chip is; the other stays plain to change the rating with. Only one of the grown box and the questions is open at a time, and
/// Escape or a press outside shuts whichever is.
///
/// Grown, the box is headed by the card's `name` and a close x, the charts stand under a line
/// that names them, and the page behind is dimmed and blurred.
///
/// `list` says whether the card is a cut or an add, which picks the reasons a thumbs down
/// offers; left out, it is a cut.
///
/// `drafts` is the screen's, made once with `use_signal`: it holds what was picked and written
/// for each cut, so shutting the questions or leaving the card loses nothing until the answers
/// are sent.
#[component]
pub fn ReasonBox(
    id: String,
    name: String,
    reason: String,
    rated: bool,
    #[props(default)] given: Option<TuneVerdict>,
    #[props(default)] list: List,
    rating: Option<Attempt>,
    drafts: Signal<Drafts>,
    charted: bool,
    on_more: EventHandler<()>,
    on_rate: EventHandler<Sent>,
    children: Element,
) -> Element {
    rsx! {
        Remount { id: "{id}",
            ReasonBoxFor {
                id,
                name,
                reason,
                rated,
                given,
                list,
                rating,
                drafts,
                charted,
                on_more,
                on_rate,
                {children}
            }
        }
    }
}

/// [`ReasonBox`] for one cut: every hook in it belongs to the card `id`.
#[component]
fn ReasonBoxFor(
    id: String,
    name: String,
    reason: String,
    rated: bool,
    #[props(default)] given: Option<TuneVerdict>,
    #[props(default)] list: List,
    rating: Option<Attempt>,
    drafts: Signal<Drafts>,
    charted: bool,
    on_more: EventHandler<()>,
    on_rate: EventHandler<Sent>,
    children: Element,
) -> Element {
    use_effect(|| {
        document::eval(MEASURE_JS);
        document::eval(SLIDE_JS);
    });
    // A cut left with its questions open comes back with them shut and its answers kept.
    let mut block = use_signal(|| {
        let delivery = rating.map(|attempt| attempt.delivery);
        let mut block = drafts.peek().reopen(&id, rated, delivery);
        if block.asking_why() {
            block.flip();
        }
        block
    });
    let mut more = use_signal(|| false);
    // What the row says of a rating sent on this visit.
    let mut thanks = use_signal(|| None::<&'static str>);
    use_effect(move || {
        let mut drafts = drafts;
        drafts.write().keep(&id, &block.read());
    });
    use_effect(use_reactive!(|rating| {
        if let Some(attempt) = rating
            && block.peek().is_waiting()
        {
            let mut settled = block.peek().clone();
            settled.settle(attempt.delivery);
            // Thanked, the thumbs stay to rate the cut again.
            if let Some(said) = settled.thanks() {
                thanks.set(Some(said));
                settled = Feedback::new(true);
            }
            block.set(settled);
        }
    }));
    let is_open = use_memo(move || more() || block.read().asking_why());
    // What the Back list follows. Back takes the box off the list before it asks it to shut, so
    // questions that stay open while a rating waits set this again, which puts the box back.
    let mut any_open = use_signal(|| false);
    use_effect(move || any_open.set(is_open()));
    let shut = Callback::new(move |()| {
        more.set(false);
        if block.peek().asking_why() {
            block.write().flip();
        }
        if block.peek().asking_why() {
            any_open.set(true);
        }
    });
    // A browser's Back over questions that stay open goes forward again, as over a question.
    let told = try_use_context::<DiscardAsking>();
    let held = use_memo(move || {
        let block = block.read();
        block.asking_why() && block.is_waiting()
    });
    use_effect(move || {
        let held = held();
        if let Some(DiscardAsking(mut told)) = told
            && *told.peek() != held
        {
            told.set(held);
        }
    });
    use_drop(move || {
        if let Some(DiscardAsking(mut told)) = told
            && *told.peek()
        {
            told.set(false);
        }
    });
    let layer = use_overlay_back_action(any_open.into(), shut);
    let (asking, picked, error, said) = {
        let block = block.read();
        let said = thanks().or_else(|| block.is_rated().then_some(feedback::THANKS));
        (
            block.asking_why(),
            block.reason(),
            block.error(),
            said.filter(|_| !block.asking_why()),
        )
    };
    // The thumb a rating the server has was given with is lit; the questions' own thumbs down
    // is lit while they are open, whatever was given.
    let lit_up = !asking && given == Some(TuneVerdict::Up);
    let lit_down = asking || given == Some(TuneVerdict::Down);
    // Pressed is said of the thumbs up only while it is lit: it is no toggle the rest of the time.
    let pressed_up: Vec<Attribute> = if lit_up {
        vec![Attribute::new("aria-pressed", "true", None, false)]
    } else {
        Vec::new()
    };
    let note = use_typed_text(move || block.read().note().to_owned());
    let grown = more();
    let controls = if charted {
        format!("{TEXT_ID} {CHARTS_ID}")
    } else {
        TEXT_ID.to_owned()
    };
    let slot = match (is_open(), charted) {
        (false, false) => "reason-slot",
        (false, true) => "reason-slot reason-charted",
        (true, false) => "reason-slot reason-slot-open",
        (true, true) => "reason-slot reason-charted reason-slot-open",
    };
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    rsx! {
        div {
            class: slot,
            style: z,
            // Holds the box's place in the column at its resting height.
            div { class: "reason-box reason-box-sizer", "aria-hidden": "true",
                p { class: "reason-box-text", "{reason}" }
                div { class: "reason-foot" }
            }
            // The page dims and blurs behind the grown box, and a press on it shuts the box.
            div {
                class: if grown { "sheet-backdrop reason-dim show" } else { "sheet-backdrop reason-dim" },
                onclick: move |_| shut.call(()),
            }
            if asking {
                div { class: "reason-away", onclick: move |_| shut.call(()) }
            }
            div { class: "reason-float",
                div { class: if grown { "reason-box reason-box-grown" } else { "reason-box" },
                    div {
                        class: if grown { "reason-grow reason-head-fold" } else { "reason-grow reason-head-fold reason-grow-shut" },
                        "inert": (!grown).then_some("true"),
                        div { class: "reason-box-head",
                            h2 { class: "panel-title", "{name}" }
                            button {
                                r#type: "button",
                                class: "sheet-close",
                                "aria-label": "Close",
                                onclick: move |_| shut.call(()),
                                "\u{00d7}"
                            }
                        }
                    }
                    p { id: TEXT_ID, class: "reason-box-text reason-text-in", "{reason}" }
                    if charted {
                        div {
                            id: CHARTS_ID,
                            class: if grown { "reason-grow" } else { "reason-grow reason-grow-shut" },
                            "inert": (!grown).then_some("true"),
                            div { class: "reason-grow-in",
                                p { class: "reason-charts-title", {tune_cuts::RELEVANT_CHARTS} }
                                div { class: "reason-charts", {children} }
                            }
                        }
                    }
                    div { class: "reason-foot",
                        button {
                            r#type: "button",
                            class: if asking {
                                "chip reason-thumb disabled"
                            } else if lit_up {
                                "chip reason-thumb selected"
                            } else {
                                "chip reason-thumb"
                            },
                            "aria-label": feedback::GOOD,
                            disabled: asking,
                            onclick: move |_| {
                                let sent = block.write().offer_up();
                                if let Some(sent) = sent {
                                    on_rate.call(sent);
                                }
                            },
                            ..pressed_up,
                            DockIcon { path: THUMBS_UP }
                        }
                        button {
                            r#type: "button",
                            class: if lit_down { "chip reason-thumb selected" } else { "chip reason-thumb" },
                            "aria-label": feedback::BAD,
                            "aria-pressed": if lit_down { "true" } else { "false" },
                            "aria-expanded": if asking { "true" } else { "false" },
                            "aria-controls": ASK_ID,
                            onclick: move |_| {
                                more.set(false);
                                block.write().flip();
                            },
                            DockIcon { path: THUMBS_DOWN }
                        }
                        span { class: "reason-box-thanks", role: "status", {said.unwrap_or_default()} }
                        button {
                            r#type: "button",
                            class: "{MORE_SIZE} reason-more-btn",
                            "aria-expanded": if grown { "true" } else { "false" },
                            "aria-controls": controls,
                            onclick: move |_| {
                                if block.peek().asking_why() {
                                    block.write().flip();
                                }
                                let opening = !more();
                                more.set(opening);
                                if opening {
                                    on_more.call(());
                                }
                            },
                            if grown {
                                {tune_cuts::SEE_LESS}
                            } else {
                                {tune_cuts::SEE_MORE}
                            }
                        }
                    }
                }
                div {
                    id: ASK_ID,
                    class: if asking { "reason-ask" } else { "reason-ask reason-ask-shut" },
                    role: "group",
                    "aria-label": feedback::BAD,
                    "inert": (!asking).then_some("true"),
                    p { class: "reason-ask-title", {feedback::WHAT_WAS_WRONG} }
                    div { class: "reason-why",
                        for why in feedback::reasons(list) {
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
                        div { class: "reason-note-head",
                            FieldLabel { label: feedback::NOTE, for_id: NOTE_ID.to_owned() }
                            span { class: "reason-note-limit", {block.read().note_count()} }
                        }
                        textarea {
                            id: NOTE_ID,
                            class: "input reason-note",
                            "data-keep-with": SEND_ID,
                            maxlength: "{NOTE_MAX_CHARS}",
                            "value": "{note.opening}",
                            "data-typed": "{note.mark}",
                            oninput: move |e| note.typed(&e.value(), |kept| block.write().edit(&kept)),
                            // The page's own Escape only leaves a field, so the note shuts the
                            // questions itself.
                            onkeydown: move |event| {
                                if event.key() == Key::Escape {
                                    shut.call(());
                                }
                            },
                        }
                    }
                    button {
                        id: SEND_ID,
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

/// The box while no cut is there: three bars where a reason's three lines stand, over two
/// ghosts in the thumbs' places. While a run works it says what the run is doing in `status`,
/// a small line over the bars, and a screen reader hears each change.
#[component]
pub fn ReasonGhost(#[props(default)] status: Option<String>) -> Element {
    use_effect(|| {
        document::eval(SLIDE_JS);
    });
    rsx! {
        div { class: "reason-box reason-ghost",
            div { class: "reason-box-text reason-ghost-lines",
                p { class: "reason-status", "aria-live": "polite",
                    if let Some(line) = &status {
                        "{line}"
                    }
                }
                for line in 0..3 {
                    span { key: "{line}", class: "skeleton-bar reason-ghost-line", "aria-hidden": "true" }
                }
            }
            div { class: "reason-foot", "aria-hidden": "true",
                span { class: "reason-thumb-ghost" }
                span { class: "reason-thumb-ghost" }
            }
        }
    }
}
