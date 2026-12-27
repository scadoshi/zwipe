//! Card targets: the form's field with the deck's numbers at a glance, and the side drawer of
//! steppers it opens.

use dioxus::prelude::*;
use zwipe_ui::deck::form::Step;
use zwipe_ui::deck::pickers::Picker;
use zwipe_ui::deck::targets::TargetBar;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::deck_form::{self as model, Action, CardTargetRow, State};

use super::pickers::use_picker_open;
use super::{LabelRow, OptionButton};
use crate::hint::{ContentHintDialog, guide_for_screen};
use crate::step_glyph::{StepGlyph, StepSign};
use crate::{ClearX, PickerSheet, Pressable, use_overlay_back_action};

/// The Card targets field: each target with a number as a chip, in the accent once it is the
/// user's own. A target that is off has no chip, and with every one off the field says so. The field
/// opens the drawer.
#[component]
pub(super) fn CardTargetsField(
    rows: Vec<CardTargetRow>,
    on_action: EventHandler<Action>,
) -> Element {
    let all_off = rows.iter().all(|row| row.is_off);
    let chips: Vec<(String, bool)> = rows
        .into_iter()
        .filter_map(|row| row.summary.map(|text| (text, row.is_set)))
        .collect();
    let texts: Vec<&str> = chips.iter().map(|(text, _)| text.as_str()).collect();
    let label = if all_off {
        format!("{}: {}", model::CARD_TARGETS, model::ALL_OFF)
    } else if texts.is_empty() {
        model::CARD_TARGETS.to_owned()
    } else {
        format!("{}: {}", model::CARD_TARGETS, texts.join(", "))
    };
    rsx! {
        div { class: "form-field",
            LabelRow { text: model::CARD_TARGETS, topic: HintTopic::CardTargets }
            Pressable { class: "tag-field", label, onpress: move |()| on_action.call(Action::OpenCardTargets),
                if all_off {
                    span { class: "text-muted", {model::ALL_OFF} }
                } else if chips.is_empty() {
                    span { class: "tag-field-empty" }
                }
                for (text, is_set) in chips {
                    span { key: "{text}", class: if is_set { "tag-chip picked" } else { "tag-chip" }, "{text}" }
                }
            }
        }
    }
}

/// The Card targets drawer, open while the model's picker is it, with Save in its dock. `bars`
/// holds the deck's counts for the rows that are off, empty where the deck has no cards to count.
#[component]
pub(super) fn CardTargetsDrawer(
    model: ReadSignal<State>,
    bars: Vec<TargetBar>,
    on_action: EventHandler<Action>,
) -> Element {
    let picker = Picker::CardTargets;
    let open = use_picker_open(model, picker);
    let hint_open = use_signal(|| false);
    let back = use_callback(move |(): ()| on_action.call(Action::BackPicker));
    let listening = use_memo(move || open() && !model.read().is_asking_discard());
    let layer = use_overlay_back_action(listening.into(), back);

    let state = model.read();
    let rows = state.card_targets();
    let unchanged = state.picker_unchanged();
    drop(state);
    rsx! {
        PickerSheet {
            open,
            layer: layer(),
            title: picker.title(),
            search_id: "",
            search_key: false,
            hint_open,
            unchanged,
            inset: true,
            on_back: move |()| back.call(()),
            on_save: move |()| on_action.call(Action::SavePicker),
            CardTargetRows { rows, bars, on_action }
        }
        ContentHintDialog { open: hint_open, content: picker.hint(), actions: guide_for_screen(picker.topic()) }
    }
}

/// The drawer's rows: a target's name, its stepper, its × once the user has set it, then its On or
/// Off. One that is off has its count from `bars` in place of the stepper.
#[component]
fn CardTargetRows(
    rows: Vec<CardTargetRow>,
    bars: Vec<TargetBar>,
    on_action: EventHandler<Action>,
) -> Element {
    rsx! {
        div { class: "card-targets",
            for row in rows {
                CardTargetLine {
                    key: "{row.name}",
                    count: bars.iter().find(|bar| bar.target == row.target).map(|bar| bar.count),
                    row,
                    on_action,
                }
            }
        }
    }
}

/// One target's row, with `count` the deck's cards of its kind where they are known.
#[component]
fn CardTargetLine(
    row: CardTargetRow,
    count: Option<usize>,
    on_action: EventHandler<Action>,
) -> Element {
    let target = row.target;
    // Screen reader words only: the row shows the name as the model cases it.
    let spoken = row.name.to_lowercase();
    rsx! {
        div { class: "card-target", role: "group", "aria-label": "{row.name}",
            span { class: "label chip-row-label", "{row.name}" }
            if row.is_off {
                if let Some(count) = count {
                    span { class: "card-target-count text-muted", "{count}" }
                }
            } else {
                div { class: "stepper",
                    button {
                        class: "stepper-btn",
                        r#type: "button",
                        "aria-label": "Lower the {spoken} target",
                        onclick: move |_| on_action.call(Action::StepTarget(target, Step::Down)),
                        StepGlyph { sign: StepSign::Minus }
                    }
                    span {
                        class: if row.is_placeholder { "card-target-value text-muted" } else { "card-target-value" },
                        "{row.value}"
                    }
                    button {
                        class: "stepper-btn",
                        r#type: "button",
                        "aria-label": "Raise the {spoken} target",
                        onclick: move |_| on_action.call(Action::StepTarget(target, Step::Up)),
                        StepGlyph { sign: StepSign::Plus }
                    }
                }
            }
            if row.is_set {
                ClearX { label: format!("Clear the {spoken} target"), onclick: move |()| on_action.call(Action::ClearTarget(target)) }
            }
            OptionButton {
                on: !row.is_off,
                label: "{row.name} target",
                onclick: move |()| on_action.call(Action::ToggleTarget(target)),
                if row.is_off { "Off" } else { "On" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::deck::{Format, TargetRole};
    use zwipe_ui::screens::deck_form::{CardTarget, Open};

    use super::*;

    /// The rows of a new Commander deck with `actions` applied.
    fn rows(actions: Vec<Action>) -> Vec<CardTargetRow> {
        let mut state = State::new();
        let _ = state.update(Action::Load(Open::Create { seed: None }));
        let _ = state.update(Action::TapFormat(Format::Commander));
        for action in actions {
            let _ = state.update(action);
        }
        state.card_targets()
    }

    fn render_rows(rows: Vec<CardTargetRow>) -> String {
        render_counted(rows, Vec::new())
    }

    fn render_counted(rows: Vec<CardTargetRow>, bars: Vec<TargetBar>) -> String {
        #[component]
        fn Host(rows: Vec<CardTargetRow>, bars: Vec<TargetBar>) -> Element {
            rsx! { CardTargetRows { rows, bars, on_action: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { rows, bars });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn render_field(rows: Vec<CardTargetRow>) -> String {
        #[component]
        fn Host(rows: Vec<CardTargetRow>) -> Element {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! { CardTargetsField { rows, on_action: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { rows });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// A ramp target the user stepped up once.
    fn ramp_raised() -> Vec<Action> {
        vec![Action::StepTarget(
            CardTarget::Role(TargetRole::Ramp),
            Step::Up,
        )]
    }

    #[test]
    fn every_target_has_a_stepper_and_only_a_set_one_has_its_clear() {
        let html = render_rows(rows(Vec::new()));
        assert_eq!(html.matches(r#"class="stepper""#).count(), 5, "{html}");
        assert!(!html.contains("clear-x"), "{html}");

        let html = render_rows(rows(ramp_raised()));
        assert_eq!(html.matches("clear-x").count(), 1, "{html}");
        assert!(
            html.contains(r#"aria-label="Clear the ramp target""#),
            "{html}"
        );
    }

    const RAMP: CardTarget = CardTarget::Role(TargetRole::Ramp);

    #[test]
    fn a_target_that_is_off_is_its_name_its_count_and_an_off_button() {
        let mut actions = ramp_raised();
        actions.push(Action::ToggleTarget(RAMP));
        let bars = vec![TargetBar {
            target: RAMP,
            off: true,
            count: 7,
            goal: None,
        }];
        let html = render_counted(rows(actions.clone()), bars);
        assert_eq!(html.matches(r#"class="stepper""#).count(), 4, "{html}");
        assert!(
            !html.contains("clear-x") && !html.contains(">11<"),
            "{html}"
        );
        assert!(
            html.contains(r#"card-target-count text-muted">7</span>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"aria-label="Ramp target" aria-pressed=false>Off</button>"#),
            "{html}"
        );
        assert_eq!(html.matches(">On</button>").count(), 4, "{html}");

        // A new deck has no cards to count, so the row makes up no number.
        let html = render_rows(rows(actions));
        assert!(!html.contains("card-target-count"), "{html}");
    }

    #[test]
    fn turning_a_target_on_again_brings_its_number_back() {
        let mut actions = ramp_raised();
        actions.extend([Action::ToggleTarget(RAMP), Action::ToggleTarget(RAMP)]);
        let html = render_rows(rows(actions));
        assert!(html.contains(">11<"), "{html}");
        assert_eq!(html.matches("clear-x").count(), 1, "{html}");
    }

    #[test]
    fn the_field_leaves_out_a_target_that_is_off_and_says_when_all_are() {
        let html = render_field(rows(vec![Action::ToggleTarget(RAMP)]));
        assert!(
            !html.contains("Ramp") && html.contains("Lands 37"),
            "{html}"
        );

        let off = CardTarget::ALL.into_iter().map(Action::ToggleTarget);
        let html = render_field(rows(off.collect()));
        assert!(
            html.contains(r#"aria-label="Card targets: All off""#),
            "{html}"
        );
        assert!(!html.contains("tag-chip"), "{html}");
    }

    #[test]
    fn the_field_shows_each_number_and_lights_the_users_own() {
        let html = render_field(rows(ramp_raised()));
        for text in ["Lands 37", "Ramp 11", "Draw 10", "Removal 8", "Wipes 3"] {
            assert!(html.contains(text), "{text} in {html}");
        }
        assert_eq!(html.matches("tag-chip picked").count(), 1, "{html}");
    }

    #[test]
    fn the_field_is_an_empty_box_with_no_numbers() {
        let mut rows = rows(Vec::new());
        for row in &mut rows {
            row.summary = None;
        }
        let html = render_field(rows);
        assert!(html.contains("tag-field-empty"), "{html}");
        assert!(!html.contains("tag-chip"), "{html}");
    }
}
