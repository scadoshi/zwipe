//! One open filter section's rows, drawn from zwipe-ui's row model with the
//! app's classes: labels with their mode chip and `×`, text and number
//! boxes, chip rows, steppers and the searchable pickers.

use std::sync::atomic::{AtomicU64, Ordering};

use dioxus::prelude::*;
use zwipe_ui::filter::chips as filter_chips;
use zwipe_ui::filter::draft::FilterDraft;
use zwipe_ui::filter::fields::{End, Stat, TextField};
use zwipe_ui::filter::picker::{self, PickerField, Sources};
use zwipe_ui::filter::sections::{
    self, ChipSet, Clear, ModeChip, NumberField, Row, Section, StepRow,
};
use zwipe_ui::stores::catalog::Catalog;
use zwipe_ui::toast::Toast;

use super::raise;
use crate::icons::DockIcon;
use crate::step_glyph::{StepGlyph, StepSign};
use crate::{Chip, ClearWrap, ClearX, MatchButton, MatchNote, MatchPane};

/// The open book on the Oracle tags rows that opens the tag dictionary.
const BOOK: &str = "M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z";

/// What the book does, read by a screen reader and shown on hover.
const BROWSE_LABEL: &str = "Browse oracle tags";

/// Whether `field` is the box `/` focuses as its section opens ([`super::open_at_name`]).
fn takes_name_focus(field: TextField) -> bool {
    field == TextField::NameContains
}

/// Moves `epoch` on, remounting the boxes that hold typed text.
pub(super) fn bump(mut epoch: Signal<u32>) {
    let next = epoch.peek().wrapping_add(1);
    epoch.set(next);
}

/// The rows of `section` as the draft stands. `epoch` changes whenever the
/// draft is replaced from outside the boxes (Apply, Back, Reset, a clear),
/// which remounts the boxes so their typed text follows.
#[component]
pub(super) fn SectionRows(
    section: Section,
    show_format: bool,
    draft: Signal<FilterDraft>,
    epoch: Signal<u32>,
    sources: Sources,
    catalog: ReadSignal<Catalog>,
    on_toast: Option<EventHandler<Toast>>,
    on_dictionary: Option<EventHandler<PickerField>>,
) -> Element {
    let rows = {
        let d = draft.read();
        sections::rows(section, &d.draft, &d.modes, show_format)
    };
    let generation = epoch();
    // Each label opens a group that holds it and the rows it names, so a
    // short control can share the label's line without the next label
    // joining it.
    let mut groups: Vec<(&'static str, Vec<Element>)> = Vec::new();
    // The heading the last label sat under, so a pair draws its shared
    // words once.
    let mut head_shown: Option<&'static str> = None;
    // A picker label's clear, held for the picker under it.
    let mut held: Option<(Clear, &'static str)> = None;
    // Whether the group being filled stacks its rows.
    let mut stacked = false;
    let mut i = 0usize;
    while let Some(mut row) = rows.get(i).copied() {
        let pair = match row {
            Row::Label { text, .. } => pair_label(text),
            Row::Text(_) | Row::Number(_) | Row::Chips(_) | Row::Stepper(_) | Row::Picker(_) => None,
        };
        if matches!(row, Row::Label { .. }) || groups.is_empty() {
            let head = pair.map(|(head, ..)| head);
            if let Some(head) = head.filter(|head| head_shown != Some(*head)) {
                groups.push((
                    "filter-group",
                    vec![rsx! { div { class: "filter-pair-head", "{head}" } }],
                ));
            }
            head_shown = head;
            let class = pair.map_or("filter-group", |(.., class)| class);
            stacked = class == STACKED;
            groups.push((class, Vec::new()));
        }
        let Some((_, out)) = groups.last_mut() else { break };
        let next = rows.get(i.saturating_add(1)).copied();
        let picks_clear = held.take().filter(|_| matches!(row, Row::Picker(_)));
        // A text box clears from the × beside it and a lone picker from the ×
        // after its picks; neither label keeps one of its own. A stacked
        // label keeps its picks' × on its own line. Any other label that can
        // show a mode chip or a × keeps their room from the start.
        let reserve = matches!(row, Row::Label { controls: true, .. })
            && !stacked
            && !matches!(next, Some(Row::Text(_) | Row::Picker(_)));
        match (&mut row, next) {
            (Row::Label { clear, .. }, Some(Row::Text(_))) => *clear = None,
            (Row::Label { clear, text, .. }, Some(Row::Picker(_))) if !stacked => {
                held = clear.take().map(|clear| (clear, *text));
            }
            _ => {}
        }
        let paired = match (row, next) {
            (Row::Number(NumberField::ManaMin), Some(Row::Number(NumberField::ManaMax))) => {
                Some((NumberField::ManaMin, NumberField::ManaMax))
            }
            (Row::Number(NumberField::PriceMin), Some(Row::Number(NumberField::PriceMax))) => {
                Some((NumberField::PriceMin, NumberField::PriceMax))
            }
            _ => None,
        };
        if let Some((min, max)) = paired {
            out.push(rsx! {
                NumberPair { key: "{generation}-{min:?}", draft, min, max, on_toast }
            });
            i = i.saturating_add(2);
            continue;
        }
        // A label keeps its key through a clear, so a folding mode chip eases
        // shut instead of remounting already gone.
        let key = if matches!(row, Row::Label { .. }) {
            format!("label-{section:?}-{i}")
        } else {
            format!("{generation}-{i}")
        };
        out.push(rsx! {
            RowView {
                key: "{key}",
                row,
                label_as: pair.map(|(_, shown, _)| shown),
                stacked,
                picks_clear,
                reserve,
                draft,
                epoch,
                sources: sources.clone(),
                catalog,
                on_toast,
                on_dictionary,
            }
        });
        // A paired row draws its label, its field (a text box or a picker),
        // then the label's mode chip and ×; the field goes first in the page
        // so Tab follows that line. A stacked row reads top down as drawn.
        if !stacked
            && pair.is_none()
            && matches!(row, Row::Text(_) | Row::Picker(_))
            && i.checked_sub(1).and_then(|p| rows.get(p)).copied().and_then(|r| match r {
                Row::Label { text, .. } => pair_label(text),
                Row::Text(_) | Row::Number(_) | Row::Chips(_) | Row::Stepper(_) | Row::Picker(_) => None,
            }).is_some()
            && out.len() >= 2
            && let Some(field) = out.pop()
        {
            out.insert(out.len().saturating_sub(1), field);
        }
        i = i.saturating_add(1);
    }
    rsx! {
        div { class: "flex-col gap-half",
            for (g, (class, group)) in groups.into_iter().enumerate() {
                div { key: "group-{g}", class,
                    for row in group {
                        {row}
                    }
                }
            }
        }
    }
}

/// The class of an include or exclude group: its label line holds the label
/// and its controls, its chips or field take the lines under it, and a
/// picker's picks go under the field.
const STACKED: &str = "filter-group filter-sub filter-sub-stacked";

/// The endings a pair of labels differs by, with the words each shows under
/// the pair's shared heading and its group's class. A text pair's label sits
/// beside its field, both labels one width; every other pair stacks.
const PAIR_ENDS: [(&str, &str, &str); 4] = [
    (" contains", "Includes", "filter-group filter-sub filter-sub-even"),
    (" doesn't contain", "Excludes", "filter-group filter-sub filter-sub-even"),
    (" include", "Includes", STACKED),
    (" exclude", "Excludes", STACKED),
];

/// A paired label's heading, the words it shows under it and its group's
/// class: `Name contains` is `Contains` under `Name`. `None` for a label that
/// stands alone.
fn pair_label(text: &'static str) -> Option<(&'static str, &'static str, &'static str)> {
    PAIR_ENDS
        .iter()
        .find_map(|(end, shown, class)| text.strip_suffix(end).map(|head| (head, *shown, *class)))
}

/// One row. `label_as` is what a paired label shows in place of its full
/// words; `picks_clear` is a picker's clear with its label's words; a label
/// that `reserve`s keeps its mode chip's and ×'s room while they are hidden;
/// a `stacked` label shows Any and All as two chips.
#[component]
fn RowView(
    row: Row,
    label_as: Option<&'static str>,
    picks_clear: Option<(Clear, &'static str)>,
    #[props(default)] reserve: bool,
    #[props(default)] stacked: bool,
    draft: Signal<FilterDraft>,
    epoch: Signal<u32>,
    sources: Sources,
    catalog: ReadSignal<Catalog>,
    on_toast: Option<EventHandler<Toast>>,
    on_dictionary: Option<EventHandler<PickerField>>,
) -> Element {
    match row {
        Row::Label {
            text,
            mode,
            pick_chip,
            clear,
            ..
        } => rsx! {
            LabelRow {
                text,
                shown: label_as.unwrap_or(text),
                mode,
                pick_chip,
                clear,
                reserve,
                stacked,
                row,
                draft,
                epoch,
                on_dictionary,
            }
        },
        Row::Text(field) => {
            let value = field.get(&draft.read().draft).to_owned();
            rsx! {
                ClearWrap {
                    filled: !value.is_empty(),
                    on_clear: move |()| {
                        field.set(&mut draft.write().draft, "");
                        bump(epoch);
                    },
                    input {
                        class: "input input-compact",
                        "aria-label": field.placeholder(),
                        value,
                        r#type: "text",
                        autocapitalize: "none",
                        autocorrect: "off",
                        spellcheck: "false",
                        "data-enter-applies": "true",
                        "data-filter-name": takes_name_focus(field).then_some("true"),
                        oninput: move |e| field.set(&mut draft.write().draft, &e.value()),
                    }
                }
            }
        }
        Row::Number(field) => rsx! {
            NumberBox { draft, field, on_toast }
        },
        Row::Chips(set) => rsx! {
            ChipRow { draft, set }
        },
        Row::Stepper(step) => rsx! {
            StepperRow { draft, step }
        },
        Row::Picker(field) => rsx! {
            Picker { draft, epoch, field, clear: picks_clear, sources, catalog }
        },
    }
}

/// The class of a label's mode chip, `mode` being the chip it shows and
/// `pick_chip` the one that comes with a pick: that one carries `label-chip`,
/// and while nothing is picked it folds, or holds its room hidden where the
/// label `reserve`s it.
fn mode_chip_class(mode: Option<ModeChip>, pick_chip: Option<ModeChip>, reserve: bool) -> &'static str {
    match (pick_chip, mode, reserve) {
        (None, ..) => "chip-xs",
        (Some(_), Some(_), _) => "chip-xs label-chip",
        (Some(_), None, true) => "chip-xs label-chip label-chip-held",
        (Some(_), None, false) => "chip-xs label-chip label-chip-folded",
    }
}

/// A label with its mode chip, the Oracle tags book (when the
/// host has a dictionary) and its `×`. A chip that comes with a pick stays in
/// the row folded while nothing is picked, so the centered label eases over
/// as it opens and folds. A `stacked` label shows an Any or All chip as two
/// chips, Any and All, the one in force lit.
#[component]
fn LabelRow(
    text: &'static str,
    shown: &'static str,
    mode: Option<ModeChip>,
    pick_chip: Option<ModeChip>,
    clear: Option<Clear>,
    #[props(default)] reserve: bool,
    #[props(default)] stacked: bool,
    row: Row,
    mut draft: Signal<FilterDraft>,
    mut epoch: Signal<u32>,
    on_dictionary: Option<EventHandler<PickerField>>,
) -> Element {
    let dictionary = on_dictionary.and_then(|_| sections::dictionary_for(row));
    let chip = mode.or(pick_chip);
    let folded = mode.is_none();
    let clear_class: &'static str = if clear.is_some() { "" } else { "clear-x-held" };
    let mode_label = chip.map(|chip| {
        let d = draft.read();
        d.modes.label(&d.draft, chip)
    });
    rsx! {
        div { class: "label-row mt-2",
            class: if reserve { "label-row-reserve" },
            label { class: "label-xs", "{shown}" }
            if let Some(field) = dictionary {
                button {
                    class: "btn-action btn-icon",
                    r#type: "button",
                    "aria-label": BROWSE_LABEL,
                    title: BROWSE_LABEL,
                    onclick: move |_| {
                        if let Some(handler) = on_dictionary {
                            handler.call(field);
                        }
                    },
                    DockIcon { path: BOOK }
                }
            }
            if let (Some(chip @ ModeChip::Match(_)), Some(label), true, false) = (chip, mode_label, stacked, folded) {
                span { class: "mode-pair",
                    for word in ["Any", "All"] {
                        button {
                            key: "{word}",
                            class: if word == label { "chip-xs selected" } else { "chip-xs" },
                            "aria-pressed": if word == label { "true" } else { "false" },
                            onclick: move |_| {
                                if word != label {
                                    let d = &mut *draft.write();
                                    d.modes.flip(&mut d.draft, chip);
                                }
                            },
                            "{word}"
                        }
                    }
                }
            } else if let (Some(chip), Some(label)) = (chip, mode_label) {
                button {
                    class: mode_chip_class(mode, pick_chip, reserve),
                    disabled: folded,
                    tabindex: if folded { "-1" },
                    "aria-hidden": if folded { "true" },
                    onclick: move |_| {
                        let d = &mut *draft.write();
                        d.modes.flip(&mut d.draft, chip);
                        if matches!(chip, ModeChip::Range(_)) {
                            bump(epoch);
                        }
                    },
                    "{label}"
                }
            }
            // A label that reserves the × keeps it in place, hidden while nothing is picked, so
            // it fades both in and out.
            if clear.is_some() || reserve {
                ClearX {
                    label: format!("Clear {}", text.to_lowercase()),
                    class: clear_class,
                    onclick: move |()| {
                        if let Some(clear) = clear {
                            clear.apply(&mut draft.write().draft);
                            bump(epoch);
                        }
                    },
                }
            }
        }
    }
}

/// A row of chips.
#[component]
fn ChipRow(mut draft: Signal<FilterDraft>, set: ChipSet) -> Element {
    let (options, selected): (Vec<filter_chips::ChipOption>, Vec<bool>) = {
        let d = draft.read();
        let options = filter_chips::options(set, &d.draft);
        let selected = options
            .iter()
            .map(|o| filter_chips::is_lit(set, &d, &o.value))
            .collect();
        (options, selected)
    };
    let class = if matches!(set, ChipSet::Currency) {
        "chip-row card-filter-chips-center"
    } else if matches!(set, ChipSet::Config(_)) {
        // One three-way choice, so its chips wrap as one.
        "flex flex-wrap gap-1 mb-1 flex-center card-filter-choice"
    } else {
        "flex flex-wrap gap-1 mb-1 flex-center"
    };
    rsx! {
        div { class,
            for (option, on) in options.into_iter().zip(selected) {
                {
                    let value = option.value.clone();
                    rsx! {
                        span { key: "{option.value}", title: option.title.unwrap_or_default(), class: "card-filter-chip",
                            Chip {
                                selected: on,
                                onclick: move |_| {
                                    let d = &mut *draft.write();
                                    filter_chips::tap_draft(set, d, &value);
                                },
                                if let Some(symbol) = option.symbol.as_ref() {
                                    i { class: "ms ms-{symbol} ms-cost", "aria-hidden": "true" }
                                    span { class: "sr-only", "{option.label}" }
                                } else {
                                    "{option.label}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A power or toughness stepper, or a range's two on one line.
#[component]
fn StepperRow(mut draft: Signal<FilterDraft>, step: StepRow) -> Element {
    match step {
        StepRow::Exact(stat) => {
            let shown = stat
                .exact(&draft.read().draft)
                .map_or_else(|| "-".to_owned(), |v| v.to_string());
            rsx! {
                div { class: "stepper",
                    button { class: "stepper-btn", onclick: move |_| stat.step_exact(&mut draft.write().draft, -1), "aria-label": "One fewer", StepGlyph { sign: StepSign::Minus } }
                    span { class: "stepper-value", "{shown}" }
                    button { class: "stepper-btn", onclick: move |_| stat.step_exact(&mut draft.write().draft, 1), "aria-label": "One more", StepGlyph { sign: StepSign::Plus } }
                }
            }
        }
        StepRow::Range(stat) => {
            let range = stat.range(&draft.read().draft);
            let end_text = |end: End| {
                range.map_or_else(
                    || "-".to_owned(),
                    |(min, max)| match end {
                        End::Min => min.to_string(),
                        End::Max => max.to_string(),
                    },
                )
            };
            rsx! {
                div { class: "flex-row gap-2 flex-center",
                    RangeStepper { draft, stat, end: End::Min, shown: end_text(End::Min) }
                    span { class: "text-muted", "to" }
                    RangeStepper { draft, stat, end: End::Max, shown: end_text(End::Max) }
                }
            }
        }
    }
}

/// One end of a range stepper.
#[component]
fn RangeStepper(mut draft: Signal<FilterDraft>, stat: Stat, end: End, shown: String) -> Element {
    rsx! {
        div { class: "stepper",
            button { class: "stepper-btn", onclick: move |_| stat.step_range(&mut draft.write().draft, end, -1), "aria-label": "One fewer", StepGlyph { sign: StepSign::Minus } }
            span { class: "stepper-value", "{shown}" }
            button { class: "stepper-btn", onclick: move |_| stat.step_range(&mut draft.write().draft, end, 1), "aria-label": "One more", StepGlyph { sign: StepSign::Plus } }
        }
    }
}

/// How long typing rests before a number box writes to the draft, in
/// milliseconds: long enough that `1` on the way to `12` is not applied.
const NUMBER_SETTLE_MS: u32 = 300;

/// A number box's write that waits for typing to rest. Apply runs it first,
/// so a value typed just before Apply is in the filter, and Back and Reset
/// drop it, so it never lands in the draft that follows.
struct Pending {
    /// The box's keystroke count.
    keystrokes: Signal<u32>,
    /// The keystroke this write is for.
    count: u32,
    /// Writes the box's text to the draft.
    commit: Box<dyn FnOnce()>,
}

/// The panel's one waiting number write: typing goes to one box at a time,
/// and a box the user leaves writes on its way out.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct PendingNumber(Signal<Option<Pending>>);

impl PendingNumber {
    /// Provides the panel's slot to its number boxes.
    pub(super) fn provide() -> Self {
        use_context_provider(|| Self(Signal::new(None)))
    }

    /// Runs the waiting write now, if there is one.
    pub(super) fn flush(mut self) {
        let waiting = self.0.write().take();
        if let Some(waiting) = waiting {
            (waiting.commit)();
        }
    }

    /// Whether a write is waiting, read so the caller redraws as it changes.
    pub(super) fn is_waiting(self) -> bool {
        self.0.read().is_some()
    }

    /// Drops the waiting write.
    pub(super) fn discard(mut self) {
        self.0.set(None);
    }

    /// Holds `commit` as the waiting write, first running one another box left waiting.
    fn hold(mut self, keystrokes: Signal<u32>, count: u32, commit: Box<dyn FnOnce()>) {
        let replaced = self.0.write().replace(Pending {
            keystrokes,
            count,
            commit,
        });
        if let Some(replaced) = replaced.filter(|p| p.keystrokes != keystrokes) {
            (replaced.commit)();
        }
    }

    /// Runs the waiting write if it is still the one for `keystrokes` at `count`.
    fn run_if_current(self, keystrokes: Signal<u32>, count: u32) {
        let current = self
            .0
            .peek()
            .as_ref()
            .is_some_and(|p| p.keystrokes == keystrokes && p.count == count);
        if current {
            self.flush();
        }
    }
}

/// Runs `commit` once typing in a box has rested for [`NUMBER_SETTLE_MS`],
/// or sooner if Apply flushes it. Each keystroke moves `keystrokes` on and
/// replaces the waiting write, so a timer that wakes to a newer count does
/// nothing.
fn settle(mut keystrokes: Signal<u32>, pending: PendingNumber, commit: impl FnOnce() + 'static) {
    let count = keystrokes.peek().wrapping_add(1);
    keystrokes.set(count);
    pending.hold(keystrokes, count, Box::new(commit));
    spawn(async move {
        crate::sleep::sleep_ms(NUMBER_SETTLE_MS).await;
        pending.run_if_current(keystrokes, count);
    });
}

/// Clicks the open sheet's main action two frames on, once the sheet has drawn the value Enter
/// wrote, so Apply is on when that value changed the draft. It finds the sheet from the focused
/// element then, so focus that leaves the sheet in those two frames applies nothing.
const APPLY_AFTER_DRAW_JS: &str = "requestAnimationFrame(() => requestAnimationFrame(() => { const sheet = document.activeElement && document.activeElement.closest('.bottom-sheet.show'); const action = sheet && sheet.querySelector('.sheet-enter'); if (action && !action.disabled) action.click(); }))";

/// Enter in a number box: writes `typed` to the draft at once instead of when typing rests. A
/// value that changes the draft applies it once the sheet has drawn; invalid text raises its
/// toast and keeps the sheet open; a value already in the draft leaves Enter to the sheet.
/// Returns whether the text was a number.
fn enter_writes(
    e: &Event<KeyboardData>,
    mut draft: Signal<FilterDraft>,
    field: NumberField,
    typed: &str,
    other: &str,
    on_toast: Option<EventHandler<Toast>>,
) -> bool {
    if e.key() != Key::Enter || !e.modifiers().is_empty() {
        return false;
    }
    let before = draft.peek().draft.clone();
    let result = draft.write().set_number(field, typed, other);
    match result {
        Ok(()) => {
            if draft.peek().draft != before {
                e.prevent_default();
                document::eval(APPLY_AFTER_DRAW_JS);
            }
            true
        }
        Err(t) => {
            e.prevent_default();
            raise(on_toast, t);
            false
        }
    }
}

/// A number box for the exact mana value. It writes to the draft as typing
/// rests, quietly passing over text that isn't a number yet, and on losing
/// focus, where invalid text raises a toast and valid text is tidied.
#[component]
fn NumberBox(
    mut draft: Signal<FilterDraft>,
    field: NumberField,
    on_toast: Option<EventHandler<Toast>>,
) -> Element {
    let mut text = use_signal(|| field.text(&draft.peek().draft));
    let keystrokes = use_signal(|| 0u32);
    let pending: PendingNumber = use_context();
    rsx! {
        input {
            class: "input input-compact input-narrow input-number-single",
            "aria-label": field.placeholder(),
            value: text(),
            r#type: "text",
            inputmode: "decimal",
            autocapitalize: "none",
            autocorrect: "off",
            spellcheck: "false",
            "data-enter-applies": "true",
            oninput: move |e| {
                text.set(e.value());
                settle(keystrokes, pending, move || {
                    let typed = text.peek().clone();
                    // Text that isn't a number yet waits for the blur's toast.
                    draft.write().set_number(field, &typed, "").ok();
                });
            },
            onkeydown: move |e: Event<KeyboardData>| {
                let typed = text.peek().clone();
                if enter_writes(&e, draft, field, &typed, "", on_toast) {
                    text.set(field.text(&draft.peek().draft));
                }
            },
            onblur: move |_| {
                let typed = text.peek().clone();
                let result = draft.write().set_number(field, &typed, "");
                match result {
                    Ok(()) => text.set(field.text(&draft.peek().draft)),
                    Err(t) => raise(on_toast, t),
                }
            },
        }
    }
}

/// A min box, `to` and a max box. Each writes to the draft as typing rests,
/// quietly passing over text that isn't a number yet, and on losing focus,
/// where invalid text raises a toast.
#[component]
fn NumberPair(
    mut draft: Signal<FilterDraft>,
    min: NumberField,
    max: NumberField,
    on_toast: Option<EventHandler<Toast>>,
) -> Element {
    let mut min_text = use_signal(|| min.text(&draft.peek().draft));
    let mut max_text = use_signal(|| max.text(&draft.peek().draft));
    let keystrokes = use_signal(|| 0u32);
    let pending: PendingNumber = use_context();
    let texts = move |field: NumberField| {
        if field == min {
            (min_text.peek().clone(), max_text.peek().clone())
        } else {
            (max_text.peek().clone(), min_text.peek().clone())
        }
    };
    let quiet = move |field: NumberField| {
        settle(keystrokes, pending, move || {
            let (typed, other) = texts(field);
            // Text that isn't a number yet waits for the blur's toast.
            draft.write().set_number(field, &typed, &other).ok();
        });
    };
    let mut commit = move |field: NumberField| {
        let (typed, other) = texts(field);
        let result = draft.write().set_number(field, &typed, &other);
        if let Err(t) = result {
            raise(on_toast, t);
        }
    };
    rsx! {
        div { class: "flex-row gap-1 flex-center mb-1",
            input {
                class: "input input-compact input-narrow",
                "aria-label": min.placeholder(),
                value: min_text(),
                r#type: "text",
                inputmode: "decimal",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                "data-enter-applies": "true",
                oninput: move |e| {
                    min_text.set(e.value());
                    quiet(min);
                },
                onkeydown: move |e: Event<KeyboardData>| {
                    let (typed, other) = texts(min);
                    enter_writes(&e, draft, min, &typed, &other, on_toast);
                },
                onblur: move |_| commit(min),
            }
            span { class: "text-muted", "to" }
            input {
                class: "input input-compact input-narrow",
                "aria-label": max.placeholder(),
                value: max_text(),
                r#type: "text",
                inputmode: "decimal",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                "data-enter-applies": "true",
                oninput: move |e| {
                    max_text.set(e.value());
                    quiet(max);
                },
                onkeydown: move |e: Event<KeyboardData>| {
                    let (typed, other) = texts(max);
                    enter_writes(&e, draft, max, &typed, &other, on_toast);
                },
                onblur: move |_| commit(max),
            }
        }
    }
}

/// A searchable picker: the search box with its results floating under it,
/// then the picks as removable pills with the row's clear after the last.
/// ↑ and ↓ move through the results, Enter or a tap picks the highlighted
/// one, and a picked result stays listed, reading as picked, where the same
/// unpicks it. The pills keep to the picks as they stood while the results
/// show, so nothing under the box moves until they close: on Escape, on
/// leaving the box, or as a pick empties the search. The card roles list
/// every role while their box has focus.
#[component]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "keyboard_types::Key is a foreign enum of every key; only the keys handled act"
)]
fn Picker(
    mut draft: Signal<FilterDraft>,
    epoch: Signal<u32>,
    field: PickerField,
    clear: Option<(Clear, &'static str)>,
    sources: Sources,
    catalog: ReadSignal<Catalog>,
) -> Element {
    // Names this picker's field, so a blur can tell its own box from another picker's.
    let mark = use_hook(|| NEXT_PICKER.fetch_add(1, Ordering::Relaxed));
    let mut query = use_signal(String::new);
    let mut highlight = use_signal(|| 0usize);
    let mut open = use_signal(|| false);
    // The pills and their clear as last drawn with the results closed. Not
    // a signal: it is written while rendering.
    let mut closed_row = use_hook(|| CopyValue::new((Vec::new(), None)));
    let (picked, results, more) = {
        let d = draft.read();
        let catalog = catalog.read();
        let (results, more) = if open() {
            field.results_and_more(&d.draft, &query(), &sources, &catalog)
        } else {
            (Vec::new(), false)
        };
        let labeled = |values: Vec<String>| -> Vec<(String, String)> {
            let pair = |value: String| (field.label(&catalog, &value), value);
            values.into_iter().map(pair).collect()
        };
        (labeled(field.picked(&d.draft)), labeled(results), more)
    };
    if results.is_empty() {
        closed_row.set((picked.clone(), clear));
    }
    let (pills, clear) = closed_row.cloned();
    let lit = highlight().min(results.len().saturating_sub(1));
    let results_for_keys: Vec<String> = results.iter().map(|(_, v)| v.clone()).collect();
    // A pick leaves the typed search and its results in place, so more can
    // be picked from the same list.
    let mut toggle = move |value: String| {
        let d = &mut *draft.write();
        field.toggle(&mut d.draft, &d.modes, &value);
    };
    // Leaving the list spends the typed search with it.
    let mut dismiss = move || {
        open.set(false);
        query.set(String::new());
        highlight.set(0);
    };
    rsx! {
        if !pills.is_empty() {
            div { class: "flex flex-wrap gap-1 mb-1",
                for (label, value) in pills {
                    div { key: "{value}", class: "chip selected flex items-center gap-05",
                        "{label}"
                        button {
                            class: "chip-remove",
                            onclick: {
                                move |_| {
                                    open.set(false);
                                    let d = &mut *draft.write();
                                    field.unpick(&mut d.draft, &d.modes, &value);
                                }
                            },
                            "\u{00d7}"
                        }
                    }
                }
                if let Some((clear, text)) = clear {
                    ClearX {
                        label: format!("Clear {}", text.to_lowercase()),
                        onclick: move |()| {
                            clear.apply(&mut draft.write().draft);
                            bump(epoch);
                        },
                    }
                }
            }
        }
        ClearWrap {
            filled: !query().is_empty(),
            on_clear: move |()| dismiss(),
            input {
                class: "input input-compact match-field",
                style: "flex: 1; margin-bottom: 0;",
                "aria-label": field.placeholder(),
                value: query(),
                r#type: "text",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                "data-picker": "{mark}",
                onfocus: move |_| open.set(true),
                onclick: move |_| open.set(true),
                // Tab from the box into its × or its matches keeps the list open; anywhere
                // else spends it.
                onblur: move |_| {
                    spawn(async move {
                        if !focus_stays(&picker_hold_js(mark)).await {
                            dismiss();
                        }
                    });
                },
                oninput: move |e| {
                    query.set(e.value());
                    highlight.set(0);
                    open.set(true);
                },
                onkeydown: move |e: Event<KeyboardData>| match e.key() {
                    // Escape closes the list and keeps the text, as Quick add does.
                    Key::Escape => {
                        open.set(false);
                        highlight.set(0);
                    }
                    Key::ArrowDown => {
                        e.prevent_default();
                        let last = results_for_keys.len().saturating_sub(1);
                        highlight.set(lit.saturating_add(1).min(last));
                    }
                    Key::ArrowUp => {
                        e.prevent_default();
                        highlight.set(lit.saturating_sub(1));
                    }
                    Key::Enter => {
                        if let Some(value) = results_for_keys.get(lit) {
                            e.prevent_default();
                            toggle(value.clone());
                        }
                    }
                    _ => {}
                },
            }
            if !results.is_empty() {
                // A press anywhere in the list, its scrollbar included, leaves
                // the focus in the box, so the list stays open.
                MatchPane { class: "card-filter-results",
                    on_focus_out: move |()| {
                        spawn(async move {
                            if !focus_stays(&picker_hold_js(mark)).await {
                                dismiss();
                            }
                        });
                    },
                    for (i, (label, value)) in results.into_iter().enumerate() {
                        MatchButton {
                            key: "{value}",
                            label,
                            lit: i == lit,
                            picked: picked.iter().any(|(_, v)| *v == value),
                            index: i,
                            on_pick: move |()| toggle(value.clone()),
                        }
                    }
                    if more {
                        MatchNote { {picker::MORE_MATCHES} }
                    }
                }
            }
        }
    }
}

/// The next picker's mark, unique across the page.
static NEXT_PICKER: AtomicU64 = AtomicU64::new(0);

/// Whether the focus, once it has moved, is still in the field box of the picker marked `mark`:
/// its field, its × or one of its matches, not another picker's.
fn picker_hold_js(mark: u64) -> String {
    format!(
        "await new Promise((r) => setTimeout(r, 0)); const a = document.activeElement; const own = a && a.closest('.input-clear-wrap'); return !!(own && own.querySelector(':scope > input[data-picker=\"{mark}\"]'));"
    )
}

/// Runs `js`, which answers whether the focus stays, and reads its answer; false when it fails.
async fn focus_stays(js: &str) -> bool {
    document::eval(js).join::<bool>().await.unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
    use zwipe_ui::filter::draft::SheetConfig;
    use zwipe_ui::filter::fields::MatchGroup;
    use zwipe_ui::filter::sections::Modes;

    use super::*;
    use crate::keys::ENTER_APPLIES;

    const ANY_ALL: ModeChip = ModeChip::Match(MatchGroup::BasicTypes);

    #[test]
    fn slash_lands_on_name_contains_alone() {
        assert!(takes_name_focus(TextField::NameContains));
        for field in [
            TextField::NameNotContains,
            TextField::OracleContains,
            TextField::OracleNotContains,
            TextField::FlavorContains,
            TextField::FlavorNotContains,
        ] {
            assert!(!takes_name_focus(field), "{field:?}");
        }
    }

    #[test]
    fn a_chip_that_comes_with_a_pick_folds_or_holds_its_room_until_then() {
        assert_eq!(mode_chip_class(Some(ANY_ALL), None, true), "chip-xs");
        assert_eq!(
            mode_chip_class(Some(ANY_ALL), Some(ANY_ALL), true),
            "chip-xs label-chip"
        );
        assert_eq!(
            mode_chip_class(None, Some(ANY_ALL), false),
            "chip-xs label-chip label-chip-folded"
        );
        assert_eq!(
            mode_chip_class(None, Some(ANY_ALL), true),
            "chip-xs label-chip label-chip-held"
        );
    }

    fn roles_section() -> Element {
        let mut picked = CardQueryBuilder::default();
        PickerField::Include(MatchGroup::Roles).pick(&mut picked, &Modes::default(), "ramp");
        let draft = use_signal(|| FilterDraft::new(&picked, SheetConfig::default()));
        let epoch = use_signal(|| 0u32);
        let catalog = use_signal(Catalog::default);
        rsx! {
            SectionRows {
                section: Section::RolesTags,
                show_format: false,
                draft,
                epoch,
                sources: Sources::Catalog,
                catalog,
                on_toast: None,
                on_dictionary: None,
            }
        }
    }

    /// A picker row's clear sits on its label line, after Any and All and
    /// before the field, and a closed picker draws no results.
    #[test]
    fn a_picker_clears_from_its_label_line() {
        let mut dom = VirtualDom::new(roles_section);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(html.matches("clear-x").count(), 1, "{html}");
        let all = html.find(">All<").unwrap_or(usize::MAX);
        let clear = html.find("clear-x").unwrap_or(0);
        let field = html.find("match-field").unwrap_or(0);
        assert!(all < clear && clear < field, "{html}");
        assert!(!html.contains("card-filter-results"), "{html}");
    }

    /// Every section with something picked in each include row, so every
    /// Any and All chip shows.
    fn every_section_picked() -> Element {
        PendingNumber::provide();
        let mut b = CardQueryBuilder::default();
        let modes = Modes::default();
        for (group, value) in [
            (MatchGroup::OracleWords, "draw"),
            (MatchGroup::Keywords, "flying"),
            (MatchGroup::TypeLine, "dragon"),
            (MatchGroup::Roles, "ramp"),
            (MatchGroup::Tags, "ramp"),
        ] {
            PickerField::Include(group).pick(&mut b, &modes, value);
        }
        filter_chips::tap(ChipSet::BasicIncludes, &mut b, &modes, "Creature");
        filter_chips::tap(ChipSet::ProducedIncludes, &mut b, &modes, "W");
        let draft = use_signal(|| FilterDraft::new(&b, SheetConfig::default()));
        let epoch = use_signal(|| 0u32);
        let catalog = use_signal(Catalog::default);
        rsx! {
            for section in Section::ALL {
                SectionRows {
                    key: "{section:?}",
                    section,
                    show_format: true,
                    draft,
                    epoch,
                    sources: Sources::Catalog,
                    catalog,
                    on_toast: None,
                    on_dictionary: None,
                }
            }
        }
    }

    /// Any and All never sit in or over a field or a chip row: a row that
    /// shows them stacks, the label line over its field or chips. The web
    /// and the app both draw these rows.
    #[test]
    fn any_and_all_stand_on_the_label_line() {
        let mut dom = VirtualDom::new(every_section_picked);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let groups: Vec<&str> = html.split("<div class=\"filter-group").skip(1).collect();
        let with_mode: Vec<&&str> = groups
            .iter()
            .filter(|g| g.contains(">Any<") || g.contains(">All<"))
            .collect();
        // A pair's row (under a shared heading) that shows Any or All stacks.
        // A lone row's label line already stands over its chips.
        for group in &with_mode {
            assert!(
                !group.starts_with(" filter-sub") || group.starts_with(" filter-sub filter-sub-stacked\""),
                "{group}"
            );
        }
        let stacked = with_mode.iter().filter(|g| g.starts_with(" filter-sub filter-sub-stacked")).count();
        assert_eq!(stacked, 7, "{html}");
    }

    fn number_boxes() -> Element {
        PendingNumber::provide();
        let draft =
            use_signal(|| FilterDraft::new(&CardQueryBuilder::default(), SheetConfig::default()));
        rsx! {
            NumberBox { draft, field: NumberField::ManaValue, on_toast: None }
            NumberPair { draft, min: NumberField::PriceMin, max: NumberField::PriceMax, on_toast: None }
        }
    }

    /// Enter in a number box applies the filter, as it does in the name box.
    #[test]
    fn enter_in_a_number_box_reaches_the_sheet() {
        let mut dom = VirtualDom::new(number_boxes);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let inputs = html.matches("<input").count();
        assert_eq!(inputs, 3, "{html}");
        assert_eq!(
            html.matches(&format!(r#"{ENTER_APPLIES}="true""#)).count(),
            inputs,
            "{html}"
        );
    }

    thread_local! {
        static RAN: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn ran(name: &'static str) -> Box<dyn FnOnce()> {
        Box::new(move || RAN.with(|r| r.borrow_mut().push(name)))
    }

    fn pending_slot() -> Element {
        let pending = PendingNumber::provide();
        use_hook(move || {
            let (a, b) = (Signal::new(0u32), Signal::new(0u32));
            pending.hold(a, 1, ran("a1"));
            pending.hold(a, 2, ran("a2"));
            pending.run_if_current(a, 1);
            pending.hold(b, 1, ran("b1"));
            pending.flush();
            pending.flush();
            pending.hold(a, 3, ran("a3"));
            pending.discard();
            pending.run_if_current(a, 3);
            pending.hold(b, 2, ran("b2"));
            pending.run_if_current(b, 2);
        });
        rsx! {}
    }

    /// A newer keystroke replaces the box's waiting write; another box's
    /// write runs it first; Apply's flush runs it once; Back and Reset drop it.
    #[test]
    fn the_waiting_number_write_runs_once_or_not_at_all() {
        let mut dom = VirtualDom::new(pending_slot);
        dom.rebuild_in_place();
        assert_eq!(RAN.with(|r| r.borrow().clone()), ["a2", "b1", "b2"]);
    }
}
