//! One open filter section's rows, drawn from zwipe-ui's row model with the
//! app's classes: labels with their mode chip and `×`, text and number
//! boxes, chip rows, steppers and the searchable pickers.

use std::sync::atomic::{AtomicU64, Ordering};

use dioxus::prelude::*;
use orangui::use_typed_text;
use zwipe_ui::deck::form;
use zwipe_ui::deck::type_symbol::TypeSymbol;
use zwipe_ui::filter::chips as filter_chips;
use zwipe_ui::filter::draft::FilterDraft;
use zwipe_ui::filter::fields::{End, Stat, TextField};
use zwipe_ui::filter::picker::{PickerField, Sources};
use zwipe_ui::filter::sections::{
    self, ChipSet, Clear, ModeChip, NumberField, Row, Section, StepRow,
};
use zwipe_ui::stores::catalog::Catalog;
use zwipe_ui::toast::Toast;

use crate::icons::DockIcon;
use crate::sleep::sleep_ms;
use crate::step_glyph::{StepGlyph, StepSign};
use crate::type_icon::TypeIcon;
use crate::{
    Chip, ClearWrap, ClearX, EntryEase, EntryPhase, MatchButton, MatchPane, PipChipFace,
    use_entries,
};

/// The open book on the Oracle tags rows that opens the tag dictionary.
pub(crate) const BOOK: &str = "M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z";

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
    let mut i = 0usize;
    while let Some(mut row) = rows.get(i).copied() {
        let pair = match row {
            Row::Label { text, .. } => pair_label(text),
            Row::Text(_) | Row::Number(_) | Row::Chips(_) | Row::Stepper(_) | Row::Picker(_) => {
                None
            }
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
            groups.push((class, Vec::new()));
        }
        let Some((_, out)) = groups.last_mut() else {
            break;
        };
        let next = rows.get(i.saturating_add(1)).copied();
        // A text box clears from the × beside it, so its label keeps none.
        // Every other label that can show a × keeps its place at the end of
        // the label's line, hidden until something is picked.
        let reserve =
            matches!(row, Row::Label { controls: true, .. }) && !matches!(next, Some(Row::Text(_)));
        if let (Row::Label { clear, .. }, Some(Row::Text(_))) = (&mut row, next) {
            *clear = None;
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
                reserve,
                draft,
                epoch,
                sources: sources.clone(),
                catalog,
                on_toast,
                on_dictionary,
            }
        });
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

/// The class of a row under a pair's shared heading. Like every group it
/// stacks: its label line, then its picks or chips, then its field.
const STACKED: &str = "filter-group filter-sub filter-sub-stacked";

/// The endings a pair of labels differs by, with the words each shows under
/// the pair's shared heading and its group's class.
const PAIR_ENDS: [(&str, &str, &str); 4] = [
    (" contains", "Includes", STACKED),
    (" doesn't contain", "Excludes", STACKED),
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
/// words; a label that `reserve`s keeps its ×'s place while it is hidden.
#[component]
fn RowView(
    row: Row,
    label_as: Option<&'static str>,
    #[props(default)] reserve: bool,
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
                row,
                draft,
                epoch,
                on_dictionary,
            }
        },
        Row::Text(field) => rsx! {
            WordsBox { draft, field, epoch }
        },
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
            Picker { draft, field, sources, catalog }
        },
    }
}

/// A label's line: the label, the Oracle tags book (when the host has a
/// dictionary), the label's mode chip as both its words side by side, the
/// one in force lit, and its `×`. The mode chip always shows, so a row looks
/// the same before and after its first pick; a mode chip that comes with a
/// pick sets how the first pick lands. A label that `reserve`s its `×` keeps
/// its place at the line's end, hidden while nothing is picked, so it fades
/// in and out and moves nothing.
#[component]
fn LabelRow(
    text: &'static str,
    shown: &'static str,
    mode: Option<ModeChip>,
    pick_chip: Option<ModeChip>,
    clear: Option<Clear>,
    #[props(default)] reserve: bool,
    row: Row,
    mut draft: Signal<FilterDraft>,
    mut epoch: Signal<u32>,
    on_dictionary: Option<EventHandler<PickerField>>,
) -> Element {
    let dictionary = on_dictionary.and_then(|_| sections::dictionary_for(row));
    let chip = mode.or(pick_chip);
    let clear_class: &'static str = if clear.is_some() { "" } else { "clear-x-held" };
    let mode_label = chip.map(|chip| {
        let d = draft.read();
        d.modes.label(&d.draft, chip)
    });
    rsx! {
        div { class: "label-row mt-2",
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
            if let (Some(chip), Some(label)) = (chip, mode_label) {
                span { class: "mode-pair", role: "group", "aria-label": "{shown} mode",
                    for word in chip.words() {
                        button {
                            key: "{word}",
                            class: if word == label { "chip-xs selected" } else { "chip-xs" },
                            r#type: "button",
                            "aria-pressed": if word == label { "true" } else { "false" },
                            onclick: move |_| {
                                if word != label {
                                    draft.write().flip(chip);
                                    if matches!(chip, ModeChip::Range(_)) {
                                        bump(epoch);
                                    }
                                }
                            },
                            "{word}"
                        }
                    }
                }
            }
            if clear.is_some() || reserve {
                ClearX {
                    label: format!("Clear {}", text.to_lowercase()),
                    class: clear_class,
                    onclick: move |()| {
                        if let Some(clear) = clear {
                            draft.write().clear(clear);
                            bump(epoch);
                        }
                    },
                }
            }
        }
    }
}

/// A row of chips, a basic type's led by its icon.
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
                    let type_icon = matches!(set, ChipSet::BasicIncludes | ChipSet::BasicExcludes)
                        .then(|| TypeSymbol::named(&value))
                        .flatten();
                    rsx! {
                        span { key: "{option.value}", title: option.title.unwrap_or_default(), class: "card-filter-chip",
                            Chip {
                                selected: on,
                                onclick: move |_| {
                                    let d = &mut *draft.write();
                                    filter_chips::tap_draft(set, d, &value);
                                },
                                if let Some(symbol) = option.symbol.as_ref() {
                                    PipChipFace { symbol: symbol.clone(), name: option.label.clone() }
                                } else {
                                    if let Some(symbol) = type_icon {
                                        TypeIcon { symbol }
                                    }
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
/// value that changes the draft applies it once the sheet has drawn; invalid text keeps the
/// sheet open for the box to mark; a value already in the draft leaves Enter to the sheet.
/// Returns whether the text was a number.
fn enter_writes(
    e: &Event<KeyboardData>,
    mut draft: Signal<FilterDraft>,
    field: NumberField,
    typed: &str,
    other: &str,
) -> bool {
    if e.key() != Key::Enter || !e.modifiers().is_empty() {
        return false;
    }
    let before = draft.peek().draft.clone();
    let is_number = draft.write().set_number(field, typed, other).is_ok();
    if !is_number || draft.peek().draft != before {
        e.prevent_default();
    }
    if is_number && draft.peek().draft != before {
        document::eval(APPLY_AFTER_DRAW_JS);
    }
    is_number
}

/// Takes a box's mark off as soon as `typed` is a number, by writing it to the draft at once. Text
/// going bad waits for the box to lose focus.
fn unmark(mut draft: Signal<FilterDraft>, field: NumberField, typed: &str, other: &str) {
    if draft.peek().is_marked(field) && field.error(typed).is_none() {
        // The other end's own text can still be bad, which its own box marks.
        draft.write().set_number(field, typed, other).ok();
    }
}

/// A number box's input classes, which mark the box red while it is `bad`.
fn number_class(bad: bool) -> &'static str {
    if bad {
        "input input-compact input-narrow input-error"
    } else {
        "input input-compact input-narrow"
    }
}

/// The red line under a number box or a pair of them, growing in as `error` comes and shrinking
/// out as it goes, so the section around it eases to its new height.
#[component]
fn NumberErrorLine(error: Option<&'static str>) -> Element {
    let lines = use_entries(error.map(|e| (e.to_owned(), e)).into_iter().collect());
    rsx! {
        for line in lines {
            EntryEase { key: "{line.key}", phase: line.phase,
                div { class: "message-error", "{line.item}" }
            }
        }
    }
}

/// What a number box keeps of `typed`: what the deck form's price target keeps.
fn number_chars(typed: &str) -> String {
    typed.chars().filter(|&c| form::price_char(c)).collect()
}

/// The box for `field`'s words, written to the draft on every key.
#[component]
fn WordsBox(mut draft: Signal<FilterDraft>, field: TextField, epoch: Signal<u32>) -> Element {
    let typed = use_typed_text(move || field.get(&draft.read().draft).to_owned());
    rsx! {
        ClearWrap {
            filled: !field.get(&draft.read().draft).is_empty(),
            on_clear: move |()| {
                field.set(&mut draft.write().draft, "");
                bump(epoch);
            },
            input {
                class: "input input-compact",
                "aria-label": field.placeholder(),
                "value": "{typed.opening}",
                r#type: "text",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                "data-enter-applies": "true",
                "data-filter-name": takes_name_focus(field).then_some("true"),
                "data-typed": "{typed.mark}",
                oninput: move |e| {
                    typed.typed(&e.value(), |text| field.set(&mut draft.write().draft, &text));
                },
            }
        }
    }
}

/// A number box for the exact mana value. It takes no letters
/// ([`number_chars`]). It writes to the draft as typing rests, quietly
/// passing over text that isn't a number yet, and on losing focus, where
/// valid text is tidied and invalid text turns the box red over a line that
/// says what to type, until it is fixed.
#[component]
fn NumberBox(
    mut draft: Signal<FilterDraft>,
    field: NumberField,
    on_toast: Option<EventHandler<Toast>>,
) -> Element {
    let _: Option<EventHandler<Toast>> = on_toast;
    let mut text = use_signal(|| draft.peek().number_text(field));
    let marked = use_memo(move || draft.read().is_marked(field));
    let error = field.error(&text.read()).filter(|_| marked());
    let box_text = use_typed_text(move || text.read().clone());
    let keystrokes = use_signal(|| 0u32);
    let pending: PendingNumber = use_context();
    rsx! {
        input {
            class: "{number_class(error.is_some())} input-number-single",
            "aria-label": field.placeholder(),
            value: text(),
            "data-typed": "{box_text.mark}",
            r#type: "text",
            inputmode: "decimal",
            autocapitalize: "none",
            autocorrect: "off",
            spellcheck: "false",
            "data-enter-applies": "true",
            oninput: move |e| {
                box_text.typed(&e.value(), |typed| {
                    let kept = number_chars(&typed);
                    // A draw writes the bound text and drops the caret's place, so a key that
                    // changed nothing draws nothing.
                    if *text.peek() != kept {
                        unmark(draft, field, &kept, "");
                        text.set(kept);
                    }
                });
                settle(keystrokes, pending, move || {
                    let typed = text.peek().clone();
                    // Text that isn't a number yet is marked on the blur.
                    draft.write().set_number(field, &typed, "").ok();
                });
            },
            onkeydown: move |e: Event<KeyboardData>| {
                let typed = text.peek().clone();
                if enter_writes(&e, draft, field, &typed, "") {
                    text.set(field.text(&draft.peek().draft));
                } else if e.key() == Key::Enter {
                    draft.write().mark_number(field);
                }
            },
            onblur: move |_| {
                let typed = text.peek().clone();
                let is_number = draft.write().set_number(field, &typed, "").is_ok();
                if is_number {
                    text.set(field.text(&draft.peek().draft));
                } else {
                    draft.write().mark_number(field);
                }
            },
        }
        NumberErrorLine { error }
    }
}

/// A min box, `to` and a max box, which take no letters ([`number_chars`]).
/// Each writes to the draft as typing rests, quietly passing over text that
/// isn't a number yet, and on losing focus, where invalid text turns its box
/// red over a line under the pair that says what to type, until it is fixed.
#[component]
fn NumberPair(
    mut draft: Signal<FilterDraft>,
    min: NumberField,
    max: NumberField,
    on_toast: Option<EventHandler<Toast>>,
) -> Element {
    let _: Option<EventHandler<Toast>> = on_toast;
    let mut min_text = use_signal(|| draft.peek().number_text(min));
    let mut max_text = use_signal(|| draft.peek().number_text(max));
    let min_typed = use_typed_text(move || min_text.read().clone());
    let max_typed = use_typed_text(move || max_text.read().clone());
    let keystrokes = use_signal(|| 0u32);
    let pending: PendingNumber = use_context();
    let min_marked = use_memo(move || draft.read().is_marked(min));
    let max_marked = use_memo(move || draft.read().is_marked(max));
    let min_error = min.error(&min_text.read()).filter(|_| min_marked());
    let max_error = max.error(&max_text.read()).filter(|_| max_marked());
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
            // Text that isn't a number yet is marked on the blur.
            draft.write().set_number(field, &typed, &other).ok();
        });
    };
    let unmark_typed = move |field: NumberField| {
        let (typed, other) = texts(field);
        unmark(draft, field, &typed, &other);
    };
    let mut commit = move |field: NumberField| {
        let (typed, other) = texts(field);
        let mut d = draft.write();
        d.set_number(field, &typed, &other).ok();
        d.mark_number(field);
    };
    rsx! {
        div { class: "flex-row gap-1 flex-center mb-1",
            input {
                class: number_class(min_error.is_some()),
                "aria-label": min.placeholder(),
                "value": "{min_typed.opening}",
                "data-typed": "{min_typed.mark}",
                r#type: "text",
                inputmode: "decimal",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                "data-enter-applies": "true",
                oninput: move |e| {
                    min_typed.typed(&e.value(), |text| min_text.set(number_chars(&text)));
                    unmark_typed(min);
                    quiet(min);
                },
                onkeydown: move |e: Event<KeyboardData>| {
                    let (typed, other) = texts(min);
                    enter_writes(&e, draft, min, &typed, &other);
                    if e.key() == Key::Enter {
                        draft.write().mark_number(min);
                    }
                },
                onblur: move |_| commit(min),
            }
            span { class: "text-muted", "to" }
            input {
                class: number_class(max_error.is_some()),
                "aria-label": max.placeholder(),
                "value": "{max_typed.opening}",
                "data-typed": "{max_typed.mark}",
                r#type: "text",
                inputmode: "decimal",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                "data-enter-applies": "true",
                oninput: move |e| {
                    max_typed.typed(&e.value(), |text| max_text.set(number_chars(&text)));
                    unmark_typed(max);
                    quiet(max);
                },
                onkeydown: move |e: Event<KeyboardData>| {
                    let (typed, other) = texts(max);
                    enter_writes(&e, draft, max, &typed, &other);
                    if e.key() == Key::Enter {
                        draft.write().mark_number(max);
                    }
                },
                onblur: move |_| commit(max),
            }
        }
        NumberErrorLine { error: min_error.or(max_error) }
    }
}

/// A searchable picker: its picks as removable pills, then the search box
/// with its results floating under it, over whatever follows. ↑ and ↓ move
/// through the results, Enter or a tap picks the highlighted one, and a
/// picked result stays listed, reading as picked, where the same unpicks it.
/// The pills stay on screen above the box and follow the picks as they are
/// made, results showing or not: new ones grow in and removed ones shrink
/// out ([`use_entries`]) while the pills' box eases to its new height and
/// the pills that stay slide to their places ([`settle_picks_js`]), so the
/// rows under them move smoothly. The card roles list every role while their
/// box has focus.
///
/// Closing the results (Escape, leaving the box, a pick that empties the
/// search) only eases them away ([`PANE_OUT`]); the pills are already in
/// place, so nothing jumps.
#[component]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "keyboard_types::Key is a foreign enum of every key; only the keys handled act"
)]
fn Picker(
    mut draft: Signal<FilterDraft>,
    field: PickerField,
    sources: Sources,
    catalog: ReadSignal<Catalog>,
) -> Element {
    // Names this picker's field, so a blur can tell its own box from another picker's.
    let mark = use_hook(|| NEXT_PICKER.fetch_add(1, Ordering::Relaxed));
    let mut query = use_signal(String::new);
    let typed = use_typed_text(move || query.read().clone());
    let mut highlight = use_signal(|| 0usize);
    let mut open = use_signal(|| false);
    // While the results ease away: whether the typed search goes with them.
    let mut leaving = use_signal(|| None::<Spend>);
    let (picked, results) = {
        let d = draft.read();
        let catalog = catalog.read();
        let results = if open() {
            field
                .results_and_more(&d.draft, &query(), &sources, &catalog)
                .0
        } else {
            Vec::new()
        };
        let labeled = |values: Vec<String>| -> Vec<(String, String)> {
            let pair = |value: String| (field.label(&catalog, &value), value);
            values.into_iter().map(pair).collect()
        };
        (labeled(field.picked(&d.draft)), labeled(results))
    };
    let pills = use_entries(
        picked
            .iter()
            .cloned()
            .map(|(label, value)| (value.clone(), (label, value)))
            .collect(),
    );
    use_effect(move || {
        document::eval(&settle_picks_js(mark));
    });
    let lit = highlight().min(results.len().saturating_sub(1));
    let results_for_keys: Vec<String> = results.iter().map(|(_, v)| v.clone()).collect();
    // A pick leaves the typed search and its results in place, so more can
    // be picked from the same list.
    let mut toggle = move |value: String| {
        let d = &mut *draft.write();
        field.toggle(&mut d.draft, &d.modes, &value);
    };
    // Shuts the list at once, spending the typed search with it or keeping it.
    let mut shut = move |spend: Spend| {
        leaving.set(None);
        open.set(false);
        highlight.set(0);
        if spend == Spend::Search {
            query.set(String::new());
        }
    };
    // Leaving the list eases it away first, where it shows; the pills above
    // it settle once it is gone. A timer stands in for an end that never
    // comes.
    let mut ease_out = move |spend: Spend| {
        if !open() || leaving().is_some() {
            shut(spend);
            return;
        }
        leaving.set(Some(spend));
        spawn(async move {
            sleep_ms(PANE_OUT_FALLBACK_MS).await;
            if let Some(spend) = leaving() {
                shut(spend);
            }
        });
    };
    let mut dismiss = move || ease_out(Spend::Search);
    let mut reopen = move || {
        leaving.set(None);
        open.set(true);
    };
    let pane_class = if leaving().is_some() {
        "card-filter-results match-pane-leaving"
    } else {
        "card-filter-results"
    };
    rsx! {
        div { class: "picks-ease", "data-picks": "{mark}",
            if !pills.is_empty() {
                div { class: "flex flex-wrap gap-1",
                    for entry in pills {
                        {
                            let (label, value) = entry.item;
                            let gone = entry.phase == EntryPhase::Leaving;
                            let class = match entry.phase {
                                EntryPhase::Settled => "chip selected flex items-center gap-05",
                                EntryPhase::Entering => "chip selected flex items-center gap-05 pick-entering",
                                EntryPhase::Leaving => "chip selected flex items-center gap-05 pick-leaving",
                            };
                            rsx! {
                                div {
                                    key: "{entry.key}",
                                    class,
                                    "data-key": "{entry.key}",
                                    "aria-hidden": gone.then_some("true"),
                                    "{label}"
                                    button {
                                        class: "chip-remove",
                                        "aria-label": "Remove {label}",
                                        tabindex: gone.then_some("-1"),
                                        disabled: gone,
                                        onclick: move |_| {
                                            shut(Spend::Search);
                                            let d = &mut *draft.write();
                                            field.unpick(&mut d.draft, &d.modes, &value);
                                        },
                                        "\u{00d7}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        ClearWrap {
            filled: !query().is_empty(),
            on_clear: move |()| dismiss(),
            input {
                class: "input input-compact match-field",
                "aria-label": field.placeholder(),
                "value": "{typed.opening}",
                "data-typed": "{typed.mark}",
                r#type: "text",
                autocapitalize: "none",
                autocorrect: "off",
                spellcheck: "false",
                "data-picker": "{mark}",
                onfocus: move |_| reopen(),
                onclick: move |_| reopen(),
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
                    typed.typed(&e.value(), |text| query.set(text));
                    highlight.set(0);
                    reopen();
                },
                onkeydown: move |e: Event<KeyboardData>| match e.key() {
                    // Escape closes the list and keeps the text, as Quick add does.
                    Key::Escape => ease_out(Spend::Keep),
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
                MatchPane { class: pane_class,
                    on_left: move |()| {
                        if let Some(spend) = leaving() {
                            shut(spend);
                        }
                    },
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
                }
            }
        }
    }
}

/// Whether a closing list spends the typed search (leaving the box) or keeps it (Escape).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spend {
    /// The search empties with the list.
    Search,
    /// The search stays in the box.
    Keep,
}

/// How long the results take to ease away, in milliseconds: `.match-pane-leaving`'s animation in
/// the stylesheet takes as long, as a drawer's close does.
const PANE_OUT: u32 = 180;

/// How long a closing list waits for its animation's end before it shuts anyway, in
/// milliseconds.
const PANE_OUT_FALLBACK_MS: u32 = PANE_OUT.saturating_mul(2);

/// How long the pills' box takes to ease to its new height, and the pills that stay to slide to
/// their new places, in milliseconds.
const PICKS_SETTLE_MS: u32 = 200;

/// A script that settles the pills' box of the picker marked `mark` whenever its pills change: the
/// box eases from the height it last had to its new one and each pill that moved slides from where
/// it sat, on the kit's enter curve. A mutation observer on the box hears each change in the task
/// that made it, so the moves start before the browser paints the new layout. The box notes its
/// height and its pills' places for the next time; under `prefers-reduced-motion` it only notes
/// them. Installed once per box.
fn settle_picks_js(mark: u64) -> String {
    format!(
        "(() => {{ const box = document.querySelector('[data-picks=\"{mark}\"]'); if (!box || box.__settle) return; const settle = () => {{ const to = box.offsetHeight; const from = box.dataset.h === undefined ? to : Number(box.dataset.h); box.dataset.h = String(to); const was = box.__picks || {{}}; const at = {{}}; const pills = [...box.querySelectorAll('[data-key]')]; for (const p of pills) at[p.dataset.key] = [p.offsetLeft, p.offsetTop]; box.__picks = at; if (matchMedia('(prefers-reduced-motion: reduce)').matches) return; const timing = {{ duration: {PICKS_SETTLE_MS}, easing: getComputedStyle(box).getPropertyValue('--ease-enter').trim() || 'ease-out' }}; for (const p of pills) {{ const a = was[p.dataset.key], b = at[p.dataset.key]; if (a && (a[0] !== b[0] || a[1] !== b[1])) p.animate([{{ translate: (a[0] - b[0]) + 'px ' + (a[1] - b[1]) + 'px' }}, {{ translate: '0px 0px' }}], timing); }} if (from !== to) {{ box.style.overflow = 'hidden'; const run = box.animate([{{ height: from + 'px' }}, {{ height: to + 'px' }}], timing); const done = () => {{ box.style.overflow = ''; }}; run.onfinish = done; run.oncancel = done; }} }}; box.__settle = settle; settle(); new MutationObserver(settle).observe(box, {{ childList: true, subtree: true }}); }})();"
    )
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

    /// How many label `×`s in `html` show: those not held hidden.
    fn shown_clears(html: &str) -> usize {
        html.split("class=\"")
            .filter_map(|rest| rest.split('"').next())
            .filter(|class| {
                let mut words = class.split(' ');
                words.clone().any(|c| c == "clear-x") && !words.any(|c| c == "clear-x-held")
            })
            .count()
    }

    fn types_section() -> Element {
        let draft =
            use_signal(|| FilterDraft::new(&CardQueryBuilder::default(), SheetConfig::default()));
        let epoch = use_signal(|| 0u32);
        let catalog = use_signal(Catalog::default);
        rsx! {
            SectionRows {
                section: Section::Types,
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

    #[test]
    fn every_basic_type_chip_leads_with_its_icon() {
        let mut dom = VirtualDom::new(types_section);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for name in [
            "Artifact",
            "Creature",
            "Planeswalker",
            "Instant",
            "Sorcery",
            "Enchantment",
            "Land",
        ] {
            let symbol = TypeSymbol::named(name).unwrap();
            let led = format!(
                r#"<i class="{} type-icon" aria-hidden="true"></i>{name}"#,
                symbol.class()
            );
            assert_eq!(
                html.matches(&led).count(),
                2,
                "{name} in Includes and Excludes: {html}"
            );
        }
        assert_eq!(html.matches("type-icon").count(), 14, "{html}");
    }

    /// Types with a basic type picked, its Any left as it was.
    fn types_section_picked() -> Element {
        let mut picked = CardQueryBuilder::default();
        filter_chips::tap(
            ChipSet::BasicIncludes,
            &mut picked,
            &Modes::default(),
            "Creature",
        );
        let draft = use_signal(|| FilterDraft::new(&picked, SheetConfig::default()));
        let epoch = use_signal(|| 0u32);
        let catalog = use_signal(Catalog::default);
        rsx! {
            SectionRows {
                section: Section::Types,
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

    /// Each mode chip in `html` as drawn, from its opening tag to its end.
    fn mode_chips(html: &str) -> Vec<&str> {
        html.split("<span class=\"mode-pair")
            .skip(1)
            .filter_map(|rest| rest.split("</span>").next())
            .collect()
    }

    /// A row's mode chip shows both its words before anything is picked, so
    /// the row looks the same before and after its first pick; its × keeps
    /// its place hidden until then.
    #[test]
    fn a_mode_chip_shows_both_words_before_anything_is_picked() {
        let mut dom = VirtualDom::new(types_section);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(">Any<") && html.contains(">All<"), "{html}");
        assert!(!html.contains("label-chip-folded"), "{html}");
        // Nothing folds, hides or turns off the chip until the first pick.
        let mut picked = VirtualDom::new(types_section_picked);
        picked.rebuild_in_place();
        let picked = dioxus_ssr::render(&picked);
        assert_eq!(shown_clears(&picked), 1, "{picked}");
        assert!(!mode_chips(&html).is_empty(), "{html}");
        assert_eq!(mode_chips(&html), mode_chips(&picked));
        assert!(html.contains("clear-x-held"), "{html}");
        assert_eq!(shown_clears(&html), 0, "{html}");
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
        assert_eq!(shown_clears(&html), 1, "{html}");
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
                !group.starts_with(" filter-sub")
                    || group.starts_with(" filter-sub filter-sub-stacked\""),
                "{group}"
            );
        }
        let stacked = with_mode
            .iter()
            .filter(|g| g.starts_with(" filter-sub filter-sub-stacked"))
            .count();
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

    /// The mana value's three boxes and the price's two hold numbers alone, as the price target
    /// does. The two components draw all five.
    #[test]
    fn number_boxes_take_no_letters() {
        assert_eq!(number_chars("x2"), "2");
        assert_eq!(number_chars("$12.5a"), "12.5");
        assert_eq!(number_chars("x"), "");
        let source = include_str!("rows.rs");
        let (drawn, _) = source.split_once("mod tests {").unwrap();
        let boxes = drawn.matches("inputmode: \"decimal\"").count();
        assert_eq!(boxes, 3);
        assert_eq!(drawn.matches("(number_chars(&text))").count(), 2);
        assert_eq!(drawn.matches("= number_chars(&typed);").count(), 1);
    }
}
