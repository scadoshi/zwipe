//! The deck create and edit form, drawn from the shared form model: Profile, Tags and Budget as
//! full-width sections in one column, and the Format, Deck tags and Oracle tags pickers as side
//! drawers on the one tag selector. Every tap goes out as the model's [`Action`].

mod pickers;
mod skeleton;
mod slot_field;

use dioxus::prelude::*;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{self, DeckOtherTag, Format, PowerLevel, deck_name};
use zwipe_ui::deck::form::{Slot, Step};
use zwipe_ui::deck::pickers::{Picker, TagPicker};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::deck_form::{self as model, Action, State};
use zwipe_ui::text::sentence_case;

pub use self::pickers::DeckFormPickers;
pub use self::skeleton::DeckFormSkeleton;
use self::slot_field::SlotField;
use crate::hint::{HintButton, open_topic};
use crate::{ClearWrap, Pressable, TagChoice, TagSelector, TextInput};

/// One option button: a squircle in the neutral fill, the accent fill while `on`.
#[component]
fn OptionButton(on: bool, onclick: EventHandler<()>, children: Element) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: if on { "tag-chip picked" } else { "tag-chip" },
            "aria-pressed": on,
            onclick: move |_| onclick.call(()),
            {children}
        }
    }
}

/// A field's ×, which empties it; `label` says what it clears.
#[component]
fn ClearX(label: String, onclick: EventHandler<()>) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "clear-btn",
            "aria-label": label,
            onclick: move |evt| {
                evt.stop_propagation();
                onclick.call(());
            },
            // Its keys stay with it: Enter clears without opening the field it sits in.
            onkeydown: move |evt| evt.stop_propagation(),
            "\u{00d7}"
        }
    }
}

/// A field's label row: its words, its `?`, then `children` (a count, options or its ×).
#[component]
fn LabelRow(text: &'static str, topic: HintTopic, children: Element) -> Element {
    rsx! {
        div { class: "label-row",
            label { class: "label", {text} }
            HintButton { topic }
            {children}
        }
    }
}

/// A tag field: its label row with the count and the × that empties it, then its picks as
/// accent chips, each with its own ×, or Not set. The field opens `picker`.
#[component]
fn TagField(
    text: &'static str,
    topic: HintTopic,
    picker: TagPicker,
    picks: Vec<(String, String)>,
    on_action: EventHandler<Action>,
) -> Element {
    let count = format!("{}/{}", picks.len(), picker.cap());
    rsx! {
        div { class: "form-field",
            LabelRow { text, topic,
                span { class: "field-count", "{count}" }
                if !picks.is_empty() {
                    ClearX { label: format!("Clear {}", text.to_lowercase()), onclick: move |()| on_action.call(Action::ClearTags(picker)) }
                }
            }
            Pressable { class: "tag-field", onpress: move |()| on_action.call(Action::OpenPicker(Picker::from(picker))),
                if picks.is_empty() {
                    span { class: "tag-field-empty", {model::NOT_SET} }
                }
                for (slug, label) in picks {
                    span { key: "{slug}", class: "tag-chip picked",
                        "{label}"
                        ClearX {
                            label: format!("Remove {label}"),
                            onclick: move |()| on_action.call(Action::RemoveTag { picker, slug: slug.clone() }),
                        }
                    }
                }
            }
        }
    }
}

/// The form's fields from `model`, in Profile, Tags and Budget. A field's Swipe asks the screen
/// to open that slot's swipe picker through `on_swipe`. `name` is the name field's text, which
/// the screen keeps in step with the model. Enter in a field saves, except in a command-zone
/// search, where it picks a result. With `tap_clears`, a tap on a command-zone input clears its
/// card, as on a phone, where a tap is how typing starts.
#[component]
pub fn DeckFields(
    model: ReadSignal<State>,
    name: Signal<String>,
    on_action: EventHandler<Action>,
    on_swipe: EventHandler<Slot>,
    #[props(default)] tap_clears: bool,
) -> Element {
    let state = model.read();
    let values = state.values().clone();
    let name_error = state.name_error().map(sentence_case);
    drop(state);
    let format = values.format;
    // Set by a command-zone search that took an Enter, so the submit that Enter goes on to fire
    // saves nothing.
    let mut enter_taken = use_signal(|| false);
    let deck_tags = values
        .tags
        .iter()
        .map(|t| (t.clone(), deck::deck_tag_label(t)))
        .collect();
    let oracle_tags = values
        .oracle_tags
        .iter()
        .map(|t| (t.clone(), t.clone()))
        .collect();
    let other_tags = DeckOtherTag::all()
        .iter()
        .map(|t| TagChoice {
            key: t.to_string(),
            label: t.display_name().to_owned(),
            picked: values.other_tags.contains(t),
        })
        .collect();
    rsx! {
        form {
            class: "deck-form",
            novalidate: true,
            onsubmit: move |event| {
                event.prevent_default();
                if enter_taken() {
                    enter_taken.set(false);
                    return;
                }
                on_action.call(Action::Save);
            },
            button { r#type: "submit", hidden: true }
            section { class: "form-section",
                h2 { {model::PROFILE} }
                TextInput {
                    label: model::DECK_NAME,
                    on_info: open_topic(HintTopic::DeckName),
                    value: name,
                    id: "deck_name",
                    maxlength: deck_name::MAX_LENGTH,
                    placeholder: model::NOT_SET,
                    error: name_error,
                    on_clear: |()| {},
                }
                div { class: "form-field",
                    LabelRow { text: model::FORMAT, topic: HintTopic::Format }
                    ClearWrap {
                        filled: format.is_some(),
                        on_clear: move |()| on_action.call(Action::ClearFormat),
                        Pressable {
                            class: if format.is_some() { "input input-tappable" } else { "input input-placeholder input-tappable" },
                            onpress: move |()| on_action.call(Action::OpenPicker(Picker::Format)),
                            {format.as_ref().map_or(model::NOT_SET, Format::display_name)}
                        }
                    }
                }
                for slot in Slot::ALL {
                    SlotField { key: "{slot:?}", slot, model, on_action, on_swipe, tap_clears, enter_taken }
                }
                div { class: "form-field",
                    LabelRow { text: model::POWER_LEVEL, topic: HintTopic::PowerLevel,
                        if values.power_level.is_some() {
                            ClearX { label: "Clear the power level", onclick: move |()| on_action.call(Action::ClearPowerLevel) }
                        }
                    }
                    div { class: "option-row",
                        for pl in PowerLevel::all().iter().copied() {
                            OptionButton {
                                key: "{pl}",
                                on: values.power_level == Some(pl),
                                onclick: move |()| on_action.call(Action::TogglePowerLevel(pl)),
                                "{pl.display_name()}"
                            }
                        }
                    }
                }
            }
            section { class: "form-section",
                h2 { {model::TAGS} }
                TagField { text: model::DECK_TAGS, topic: HintTopic::DeckTags, picker: TagPicker::DeckTags, picks: deck_tags, on_action }
                TagField { text: model::ORACLE_TAGS, topic: HintTopic::OracleTags, picker: TagPicker::OracleTags, picks: oracle_tags, on_action }
                div { class: "form-field",
                    LabelRow { text: model::OTHER_TAGS, topic: HintTopic::OtherTags,
                        if !values.other_tags.is_empty() {
                            ClearX { label: "Clear other tags", onclick: move |()| on_action.call(Action::ClearOtherTags) }
                        }
                    }
                    TagSelector {
                        choices: other_tags,
                        on_toggle: move |key: String| {
                            if let Some(tag) = DeckOtherTag::all().iter().find(|t| t.to_string() == key) {
                                on_action.call(Action::ToggleOtherTag(*tag));
                            }
                        },
                    }
                }
            }
            section { class: "form-section",
                h2 { {model::BUDGET} }
                div { class: "form-field",
                    LabelRow { text: model::LAND_TARGET, topic: HintTopic::LandTarget,
                        if values.land_target.is_some() {
                            ClearX { label: "Clear the land target", onclick: move |()| on_action.call(Action::ClearLand) }
                        }
                    }
                    div { class: "option-row",
                        button {
                            class: "tag-chip",
                            r#type: "button",
                            "aria-label": "Fewer lands",
                            onclick: move |_| on_action.call(Action::StepLand(Step::Down)),
                            "\u{2212}"
                        }
                        span { class: "land-value", {model::land_target_label(values.land_target, format)} }
                        button {
                            class: "tag-chip",
                            r#type: "button",
                            "aria-label": "More lands",
                            onclick: move |_| on_action.call(Action::StepLand(Step::Up)),
                            "+"
                        }
                    }
                }
                div { class: "form-field",
                    LabelRow { text: model::PRICE_TARGET, topic: HintTopic::PriceTarget,
                        for currency in PriceCurrency::all().iter().copied() {
                            OptionButton {
                                key: "{currency.label()}",
                                on: values.currency == currency,
                                onclick: move |()| on_action.call(Action::PickCurrency(currency)),
                                "{currency.label()}"
                            }
                        }
                    }
                    ClearWrap {
                        filled: !values.price_text.is_empty(),
                        on_clear: move |()| on_action.call(Action::ClearPrice),
                        input { class: "input",
                            id: "price_target",
                            r#type: "text",
                            inputmode: "decimal",
                            placeholder: model::NOT_SET,
                            value: "{values.price_text}",
                            autocapitalize: "none",
                            autocorrect: "off",
                            spellcheck: "false",
                            oninput: move |event| on_action.call(Action::TypePrice(event.value())),
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::screens::deck_form::Open;

    use super::*;

    /// The form rendered once, Create on a blank deck with `actions` applied.
    fn render(actions: Vec<Action>) -> String {
        #[component]
        fn Host(actions: Vec<Action>) -> Element {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            let model = use_signal(|| {
                let mut state = State::new();
                let _ = state.update(Action::Load(Open::Create { seed: None }));
                for action in actions {
                    let _ = state.update(action);
                }
                state
            });
            let name = use_signal(String::new);
            rsx! { DeckFields { model, name, on_action: |_| {}, on_swipe: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { actions });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_first_button_is_the_hidden_submit_and_the_rest_never_submit() {
        let html = render(Vec::new());
        let buttons: Vec<&str> = html.split("<button").skip(1).collect();
        let (first, rest) = buttons.split_first().expect("the form has buttons");
        assert!(
            first.contains(r#"type="submit""#) && first.contains("hidden"),
            "{first}"
        );
        for button in rest {
            assert!(
                button.contains(r#"type="button""#),
                "a button that would submit: {button}"
            );
        }
    }

    #[test]
    fn a_shut_command_zone_field_is_inert() {
        let html = render(Vec::new());
        let (_, shut) = html
            .split_once(r#"class="collapsible""#)
            .expect("Create starts with no format, so every slot is shut");
        let (tag, _) = shut.split_once('>').expect("the tag closes");
        assert!(tag.contains("inert"), "{tag}");
        let open = render(vec![Action::TapFormat(Format::Commander)]);
        let (_, field) = open
            .split_once(r#"class="collapsible open""#)
            .expect("Commander opens its field");
        let (tag, _) = field.split_once('>').expect("the tag closes");
        assert!(!tag.contains("inert"), "{tag}");
    }

    #[test]
    fn every_set_choice_has_its_clear() {
        let html = render(vec![
            Action::TogglePowerLevel(PowerLevel::all()[0]),
            Action::ToggleOtherTag(DeckOtherTag::all()[0]),
        ]);
        assert!(
            html.contains(r#"aria-label="Clear the power level""#),
            "{html}"
        );
        assert!(html.contains(r#"aria-label="Clear other tags""#), "{html}");
    }
}
