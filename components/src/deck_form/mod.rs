//! The deck create and edit form, drawn from the shared form model: Profile, Tags and Targets as
//! full-width sections in one column, the Format, Deck tags and Oracle tags pickers as side
//! drawers on the one tag selector, and Card targets as a drawer of steppers. Every tap goes out
//! as the model's [`Action`].

mod card_targets;
mod deck_targets;
mod pickers;
mod skeleton;
mod slot_field;

use dioxus::prelude::*;
use orangui::use_typed_text;
use zwipe_core::domain::card::oracle_tag;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{self, DeckOtherTag, Format, PowerLevel, deck_name};
use zwipe_ui::deck::form::Slot;
use zwipe_ui::deck::pickers::{Picker, TagPicker};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::deck_form::{self as model, Action, State};
use zwipe_ui::text::sentence_case;

use self::card_targets::CardTargetsField;
pub use self::deck_targets::{DeckTargetsDrawer, TargetsEditor, TargetsSave, use_targets_editor};
pub use self::pickers::{DeckFormPickers, DiscardAsking};
pub use self::skeleton::DeckFormSkeleton;
use self::slot_field::SlotField;
use crate::card_filter::NumberErrorLine;
use crate::hint::HintButton;
use crate::{ClearWrap, ClearX, Pressable, TagChoice, TagSelector, TextInput};

/// Scrolls the price box's red line into view once it has grown in (250 ms), clear of the header
/// and the save button over the screen's end. While the on-screen keyboard is up its script
/// (`keyboard.js`) does the placing, which it does for a field that takes focus, so the box takes
/// it, or says so again where it already has it.
const SHOW_PRICE_ERROR_JS: &str = "setTimeout(() => { const box = document.getElementById('price_target'); const line = box && box.closest('.form-field').querySelector('.message-error'); if (!line) return; if (document.documentElement.classList.contains('keyboard-up')) { if (document.activeElement === box) box.dispatchEvent(new FocusEvent('focusin', { bubbles: true })); else box.focus({ preventScroll: true }); return; } line.style.scrollMarginBlock = '96px'; line.scrollIntoView({ behavior: 'smooth', block: 'nearest' }); }, 300);";

/// Brings the deck form's price box and the line under it into view, as
/// [`Effect::ShowPriceError`](model::Effect::ShowPriceError) asks.
pub fn show_price_error() {
    document::eval(SHOW_PRICE_ERROR_JS);
}

/// One option button: a squircle in the neutral fill, the accent fill while `on`. `label` is what a
/// screen reader calls it where its own words don't say enough.
#[component]
fn OptionButton(
    on: bool,
    #[props(default)] label: Option<String>,
    onclick: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: if on { "tag-chip picked" } else { "tag-chip" },
            "aria-label": label,
            "aria-pressed": on,
            onclick: move |_| onclick.call(()),
            {children}
        }
    }
}

/// A field's label row: its words, tied to the input `for_id` names when there is one, its `?`,
/// then `children` (a count, options or its ×).
#[component]
fn LabelRow(
    text: &'static str,
    topic: HintTopic,
    #[props(default)] for_id: Option<&'static str>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "label-row",
            label { class: "label chip-row-label", r#for: for_id, {text} }
            HintButton { topic }
            {children}
        }
    }
}

/// A tag field: its label row with the count and the × that empties it, then its picks as
/// accent chips, each with its own ×, or nothing. The field opens `picker`.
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
            Pressable { class: "tag-field", label: text, onpress: move |()| on_action.call(Action::OpenPicker(Picker::from(picker))),
                if picks.is_empty() {
                    span { class: "tag-field-empty" }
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

/// The form's fields from `model`, in Profile, Tags and Targets. A field's Swipe asks the screen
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
    let price = use_typed_text(move || model.read().values().price_text.clone());
    let state = model.read();
    let values = state.values().clone();
    let name_error = state.name_error().map(sentence_case);
    let price_error = state.price_error();
    let card_targets = state.card_targets();
    let saving = state.is_saving();
    drop(state);
    let format = values.format;
    let deck_tags = values
        .tags
        .iter()
        .map(|t| (t.clone(), deck::deck_tag_label(t)))
        .collect();
    let oracle_tags = values
        .oracle_tags
        .iter()
        .map(|t| (t.clone(), oracle_tag::display_name(t)))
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
            // The save out holds the form as it was, so a change made here would be lost.
            "inert": saving.then_some("true"),
            onsubmit: move |event| {
                event.prevent_default();
                on_action.call(Action::Save);
            },
            button { r#type: "submit", hidden: true }
            section { class: "form-section",
                h2 { {model::PROFILE} }
                div { class: "form-field",
                    LabelRow { text: model::DECK_NAME, topic: HintTopic::DeckName, for_id: "deck_name" }
                    TextInput {
                        value: name,
                        id: "deck_name",
                        maxlength: deck_name::MAX_LENGTH,
                        error: name_error,
                        on_clear: |()| {},
                    }
                }
                div { class: "form-field",
                    LabelRow { text: model::FORMAT, topic: HintTopic::Format }
                    ClearWrap {
                        filled: format.is_some(),
                        on_clear: move |()| on_action.call(Action::ClearFormat),
                        Pressable {
                            class: "input input-tappable",
                            label: match format.as_ref() {
                                Some(picked) => format!("{}: {}", model::FORMAT, picked.display_name()),
                                None => model::FORMAT.to_owned(),
                            },
                            onpress: move |()| on_action.call(Action::OpenPicker(Picker::Format)),
                            {format.as_ref().map_or("", Format::display_name)}
                        }
                    }
                }
                for slot in Slot::ALL {
                    SlotField { key: "{slot:?}", slot, model, on_action, on_swipe, tap_clears }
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
                h2 { {model::TARGETS} }
                CardTargetsField { rows: card_targets, on_action }
                div { class: "form-field",
                    LabelRow { text: model::PRICE_TARGET, topic: HintTopic::PriceTarget }
                    div { class: "price-row",
                        ClearWrap {
                            filled: !values.price_text.is_empty(),
                            on_clear: move |()| on_action.call(Action::ClearPrice),
                            input { class: if price_error.is_some() { "input input-error" } else { "input" },
                            id: "price_target",
                            "aria-label": model::PRICE_TARGET,
                            r#type: "text",
                            inputmode: "decimal",
                            "value": "{price.opening}",
                            "data-typed": "{price.mark}",
                            autocapitalize: "none",
                            autocorrect: "off",
                            spellcheck: "false",
                            oninput: move |event| price.typed(&event.value(), |text| on_action.call(Action::TypePrice(text))),
                            onblur: move |_| on_action.call(Action::LeavePrice),
                        }
                        }
                        for currency in PriceCurrency::all().iter().copied() {
                            OptionButton {
                                key: "{currency.label()}",
                                on: values.currency == currency,
                                onclick: move |()| on_action.call(Action::PickCurrency(currency)),
                                "{currency.label()}"
                            }
                        }
                    }
                    NumberErrorLine { error: price_error }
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

    /// The matches open above the box when the keyboard leaves no room under it, so what they
    /// hang from holds the box.
    #[test]
    fn a_command_zone_fields_matches_hang_from_its_box() {
        let html = render(vec![
            Action::TapFormat(Format::Commander),
            Action::Type {
                slot: Slot::Commander,
                text: "atraxa".to_owned(),
            },
        ]);
        let (before, _) = html
            .split_once(r#"class="match-pane"#)
            .expect("typing opens the matches");
        let (_, anchor) = before
            .rsplit_once(r#"<div class="match-anchor">"#)
            .expect("the matches hang from an anchor");
        assert!(anchor.contains(r#"id="commander""#), "{anchor}");
        // Still open where the matches start: every div the box opened has closed.
        assert_eq!(
            anchor.matches("<div").count(),
            anchor.matches("</div>").count().saturating_add(1),
            "{anchor}"
        );
    }
}
