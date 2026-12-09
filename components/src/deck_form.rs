//! The deck create and edit form, drawn from the shared form model: Profile, Tags and Budget as
//! full-width sections in one column, and the Format, Deck tags and Oracle tags pickers as side
//! drawers on the one tag selector. Every tap goes out as the model's [`Action`].

use dioxus::prelude::*;
use zwipe_core::domain::card::oracle_tag::OracleTag;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{self, DeckOtherTag, DeckTagView, Format, PowerLevel, deck_name};
use zwipe_ui::deck::form::{Slot, Step, format_details};
use zwipe_ui::deck::pickers::{self, Picker, TagPicker};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::deck_form::{self as model, Action, Results, State};
use zwipe_ui::text::sentence_case;

use crate::hint::{ContentHintDialog, HintButton, guide_for_screen, open_topic};
use crate::{
    AlertDialog, ClearWrap, DialogAction, PickerSheet, Pressable, TagChoice, TagSearch,
    TagSelector, TextInput, use_overlay_back_action, use_picker_search,
};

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

/// A field's label row: its words, its `?`, then `children` (a count or options).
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

/// A tag field: its picks as accent chips, or Not set, opening `picker`.
#[component]
fn TagField(labels: Vec<String>, picker: Picker, on_action: EventHandler<Action>) -> Element {
    rsx! {
        Pressable { class: "tag-field", onpress: move |()| on_action.call(Action::OpenPicker(picker)),
            if labels.is_empty() {
                span { class: "tag-field-empty", {model::NOT_SET} }
            }
            for label in labels {
                span { key: "{label}", class: "tag-chip picked", "{label}" }
            }
        }
    }
}

/// The form's fields from `model`, in Profile, Tags and Budget. A field's Swipe asks the screen
/// to open that slot's swipe picker through `on_swipe`. `name` is the name field's text, which
/// the screen keeps in step with the model. Enter in a field saves.
#[component]
pub fn DeckFields(
    model: ReadSignal<State>,
    name: Signal<String>,
    on_action: EventHandler<Action>,
    on_swipe: EventHandler<Slot>,
) -> Element {
    let state = model.read();
    let values = state.values().clone();
    let name_error = state.name_error().map(sentence_case);
    drop(state);
    let format = values.format;
    let deck_tags = values
        .tags
        .iter()
        .map(|t| deck::deck_tag_label(t))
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
                    SlotField { key: "{slot:?}", slot, model, on_action, on_swipe }
                }
                div { class: "form-field",
                    LabelRow { text: model::POWER_LEVEL, topic: HintTopic::PowerLevel }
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
                div { class: "form-field",
                    LabelRow { text: model::DECK_TAGS, topic: HintTopic::DeckTags,
                        span { class: "field-count", "{values.tags.len()}/{deck::MAX_DECK_TAGS}" }
                    }
                    TagField { labels: deck_tags, picker: Picker::DeckTags, on_action }
                }
                div { class: "form-field",
                    LabelRow { text: model::ORACLE_TAGS, topic: HintTopic::OracleTags,
                        span { class: "field-count", "{values.oracle_tags.len()}/{deck::MAX_DECK_ORACLE_TAGS}" }
                    }
                    TagField { labels: values.oracle_tags.clone(), picker: Picker::OracleTags, on_action }
                }
                div { class: "form-field",
                    LabelRow { text: model::OTHER_TAGS, topic: HintTopic::OtherTags }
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
                            button {
                                r#type: "button",
                                class: "clear-btn",
                                "aria-label": "Clear the land target",
                                onclick: move |_| on_action.call(Action::ClearLand),
                                "\u{00d7}"
                            }
                        }
                    }
                    div { class: "option-row",
                        button {
                            class: "tag-chip",
                            r#type: "button",
                            "aria-label": "Fewer lands",
                            onclick: move |_| on_action.call(Action::StepLand(Step::Down)),
                            "-"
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

/// One ghost field for the skeleton: its label, then an empty box shaped as `box_class`, or the
/// `chips` ghost chips (each chip's width in ch).
#[component]
fn GhostField(
    label: &'static str,
    #[props(default)] box_class: Option<&'static str>,
    #[props(default)] chips: Vec<u8>,
) -> Element {
    rsx! {
        div { class: "form-field",
            div { class: "label-row", label { class: "label", {label} } }
            if let Some(class) = box_class {
                div { class }
            }
            if !chips.is_empty() {
                div { class: "option-row",
                    for (i, ch) in chips.into_iter().enumerate() {
                        span { key: "{i}", class: "skeleton-bar tag-chip-ghost", style: "width: {ch}ch;" }
                    }
                }
            }
        }
    }
}

/// Edit deck while the deck loads: the form's own sections and labels, with empty fields and
/// ghost chips where the values will be.
#[component]
pub fn DeckFormSkeleton() -> Element {
    rsx! {
        div { class: "deck-form",
            section { class: "form-section",
                h2 { {model::PROFILE} }
                GhostField { label: model::DECK_NAME, box_class: "input" }
                GhostField { label: model::FORMAT, box_class: "input" }
                GhostField { label: model::POWER_LEVEL, chips: vec![14, 8, 12, 13, 8] }
            }
            section { class: "form-section",
                h2 { {model::TAGS} }
                GhostField { label: model::DECK_TAGS, box_class: "tag-field" }
                GhostField { label: model::ORACLE_TAGS, box_class: "tag-field" }
                GhostField { label: model::OTHER_TAGS, chips: vec![9, 7, 7, 9, 17] }
            }
            section { class: "form-section",
                h2 { {model::BUDGET} }
                GhostField { label: model::LAND_TARGET, chips: vec![4, 7, 4] }
                GhostField { label: model::PRICE_TARGET, box_class: "input" }
            }
        }
    }
}

/// One command-zone field: its label row with Filter and Swipe, its input, and the results in
/// the flow under it, eased open and shut as the format calls for it.
#[component]
fn SlotField(
    slot: Slot,
    model: ReadSignal<State>,
    on_action: EventHandler<Action>,
    on_swipe: EventHandler<Slot>,
) -> Element {
    let state = model.read();
    let show = state.shows(slot);
    let label = state.label(slot);
    let filter_on = state.filter_on(slot);
    let has_card = state.values().slot(slot).is_some();
    let results = state.results(slot);
    let display = state.display(slot).to_owned();
    let has_query = state.has_query(slot);
    let topic = state.hint(slot);
    drop(state);
    let id = match slot {
        Slot::Commander => "commander",
        Slot::Partner => "partner_commander",
        Slot::Background => "background",
        Slot::SignatureSpell => "signature_spell",
    };
    rsx! {
        div { class: if show { "collapsible open" } else { "collapsible" },
            div { class: "collapsible-inner form-field",
                div { class: "label-row",
                    label { class: "label", r#for: id, {label} }
                    HintButton { topic }
                    OptionButton { on: filter_on, onclick: move |()| on_action.call(Action::ToggleFilter(slot)), {model::FILTER} }
                    OptionButton { on: false, onclick: move |()| on_swipe.call(slot), {model::SWIPE} }
                }
                // The × clears what the box shows: the search typed, or the card picked.
                ClearWrap {
                    filled: has_query || has_card,
                    on_clear: move |()| {
                        on_action.call(if has_query { Action::ClearSearch(slot) } else { Action::ClearSlot(slot) });
                    },
                    input { class: "input",
                        id,
                        r#type: "text",
                        placeholder: model::NOT_SET,
                        value: "{display}",
                        autocapitalize: "none",
                        autocorrect: "off",
                        spellcheck: "false",
                        onclick: move |_| on_action.call(Action::TapInput(slot)),
                        oninput: move |event| on_action.call(Action::Type { slot, text: event.value() }),
                    }
                }
                if let Some(results) = results {
                    div { class: "search-float-anchor search-float-flow",
                        div { class: "search-float-results",
                            match results {
                                Results::Searching => rsx! {
                                    div { class: "chip-unselected search-float-chip", {model::SEARCHING} }
                                },
                                Results::Empty => rsx! {
                                    div { class: "chip-unselected search-float-chip", {model::NO_RESULTS} }
                                },
                                Results::Found(cards) => rsx! {
                                    for (i, card) in cards.into_iter().enumerate() {
                                        div {
                                            key: "{card.scryfall_data.id}",
                                            class: "chip-unselected search-float-chip",
                                            style: "animation-delay: {i * 40}ms, {250 + i * 40}ms;",
                                            onclick: move |_| on_action.call(Action::PickResult { slot, card: Box::new(card.clone()) }),
                                            "{card.scryfall_data.name}"
                                        }
                                    }
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The form's three pickers as side drawers, each open while the model's picker is it, with the
/// ask before a Back throws picks away. `deck_tags` and `oracle_tags` are the catalogs, `None`
/// while they load; `on_dictionary` opens the oracle tag dictionary.
#[component]
pub fn DeckFormPickers(
    model: ReadSignal<State>,
    deck_tags: Option<Vec<DeckTagView>>,
    oracle_tags: Option<Vec<OracleTag>>,
    on_action: EventHandler<Action>,
    on_dictionary: EventHandler<()>,
) -> Element {
    rsx! {
        PickerDrawer { model, picker: Picker::Format, catalog: Catalog::Formats, on_action }
        PickerDrawer { model, picker: Picker::DeckTags, catalog: Catalog::DeckTags(deck_tags), on_action }
        PickerDrawer {
            model,
            picker: Picker::OracleTags,
            catalog: Catalog::OracleTags(oracle_tags),
            on_action,
            on_dictionary,
        }
        DiscardAsk { model, on_action }
    }
}

/// What a picker chooses from.
#[derive(Debug, Clone, PartialEq)]
enum Catalog {
    Formats,
    DeckTags(Option<Vec<DeckTagView>>),
    OracleTags(Option<Vec<OracleTag>>),
}

/// The selector's view of one picker: its choices for the search `typed` with `picked` held,
/// the key Enter takes, the definition of the choice keyed `focused`, and whether it is loading.
struct View {
    choices: Vec<TagChoice>,
    target: Option<String>,
    definition: Option<(String, String)>,
    loading: bool,
}

impl Catalog {
    fn view(&self, picked: &[String], typed: &str, focused: Option<&str>) -> View {
        let choice = |key: String, label: String| TagChoice {
            picked: picked.contains(&key),
            key,
            label,
        };
        match self {
            Self::Formats => {
                let definition = focused
                    .and_then(|key| Format::all().iter().find(|f| f.display_name() == key))
                    .map(|f| (f.display_name().to_owned(), format_details(*f).join(". ")));
                View {
                    choices: pickers::formats_matching(typed)
                        .into_iter()
                        .map(|f| choice(f.display_name().to_owned(), f.display_name().to_owned()))
                        .collect(),
                    target: pickers::format_on_enter(typed).map(|f| f.display_name().to_owned()),
                    definition,
                    loading: false,
                }
            }
            Self::DeckTags(catalog) => {
                let all = catalog.as_deref().unwrap_or_default();
                let mut shown = pickers::deck_tags_matching(all, typed);
                let held: Vec<&DeckTagView> = all
                    .iter()
                    .filter(|t| picked.contains(&t.slug) && !shown.contains(t))
                    .collect();
                shown.extend(held);
                View {
                    choices: shown
                        .into_iter()
                        .map(|t| choice(t.slug.clone(), t.display_name.clone()))
                        .collect(),
                    target: pickers::deck_tag_on_enter(all, typed).map(|t| t.slug.clone()),
                    definition: focused
                        .and_then(|key| all.iter().find(|t| t.slug == key))
                        .map(|t| (t.display_name.clone(), t.description.clone())),
                    loading: catalog.is_none(),
                }
            }
            Self::OracleTags(catalog) => {
                let all = catalog.as_deref().unwrap_or_default();
                let mut shown = pickers::oracle_tag_results(all, picked, typed);
                let held: Vec<OracleTag> = all
                    .iter()
                    .filter(|t| picked.contains(&t.slug) && !shown.contains(t))
                    .cloned()
                    .collect();
                shown.extend(held);
                View {
                    choices: shown
                        .into_iter()
                        .map(|t| choice(t.slug.clone(), t.slug))
                        .collect(),
                    target: pickers::oracle_tag_on_enter(all, picked, typed).map(|t| t.slug),
                    definition: focused
                        .and_then(|key| all.iter().find(|t| t.slug == key))
                        .map(|t| {
                            let meaning = t
                                .description
                                .clone()
                                .unwrap_or_else(|| pickers::ORACLE_TAG_NO_DESCRIPTION.to_owned());
                            (t.slug.clone(), meaning)
                        }),
                    loading: catalog.is_none(),
                }
            }
        }
    }
}

/// The search field's id and placeholder for `picker`.
fn search_of(picker: Picker) -> (&'static str, &'static str) {
    match picker {
        Picker::Format => ("format-search", "Search formats"),
        Picker::DeckTags => ("tag-search", "Search tags"),
        Picker::OracleTags => ("oracle-tag-search", "Search all oracle tags"),
    }
}

/// What `picker` holds now in `state`: its tags, or the format's name.
fn picked_in(state: &State, picker: Picker) -> Vec<String> {
    match picker {
        Picker::Format => state
            .values()
            .format
            .map(|f| f.display_name().to_owned())
            .into_iter()
            .collect(),
        Picker::DeckTags => state.tags(TagPicker::DeckTags).to_vec(),
        Picker::OracleTags => state.tags(TagPicker::OracleTags).to_vec(),
    }
}

/// The action a tap on the choice keyed `key` in `picker` sends.
fn tap(picker: Picker, key: String) -> Option<Action> {
    match picker {
        Picker::Format => Format::all()
            .iter()
            .find(|f| f.display_name() == key)
            .map(|f| Action::TapFormat(*f)),
        Picker::DeckTags => Some(Action::ToggleTag {
            picker: TagPicker::DeckTags,
            slug: key,
        }),
        Picker::OracleTags => Some(Action::ToggleTag {
            picker: TagPicker::OracleTags,
            slug: key,
        }),
    }
}

/// One picker: the side drawer at every width, its count, its selector, and Save in its dock.
#[component]
fn PickerDrawer(
    model: ReadSignal<State>,
    picker: Picker,
    catalog: Catalog,
    on_action: EventHandler<Action>,
    #[props(default)] on_dictionary: Option<EventHandler<()>>,
) -> Element {
    let mut open = use_signal(|| false);
    use_effect(move || open.set(model.read().picker() == Some(picker)));
    let query = use_picker_search(open.into());
    let mut focused: Signal<Option<String>> = use_signal(|| None);
    use_effect(move || {
        if open() {
            focused.set(None);
        }
    });
    let hint_open = use_signal(|| false);
    let back = use_callback(move |(): ()| on_action.call(Action::BackPicker));
    let listening = use_memo(move || open() && !model.read().is_asking_discard());
    let layer = use_overlay_back_action(listening.into(), back);

    let state = model.read();
    let picked = picked_in(&state, picker);
    let unchanged = state.picker_unchanged();
    drop(state);
    let typed = query();
    let view = catalog.view(&picked, &typed, focused().as_deref());
    let cap = match picker {
        Picker::Format => None,
        Picker::DeckTags => Some(TagPicker::DeckTags.cap()),
        Picker::OracleTags => Some(TagPicker::OracleTags.cap()),
    };
    let full = cap.is_some_and(|cap| picked.len() >= cap);
    let (id, placeholder) = search_of(picker);
    // Enter takes the top match: a format is picked and the drawer saves; a tag goes in once and
    // the drawer stays for the next.
    let on_enter = move |typed: String| {
        let picked = picked_in(&model.peek(), picker);
        let Some(key) = catalog.view(&picked, &typed, None).target else {
            return;
        };
        focused.set(Some(key.clone()));
        let mut query = query;
        query.set(String::new());
        if picked.contains(&key) {
            return;
        }
        if let Some(action) = tap(picker, key) {
            on_action.call(action);
        }
        if picker == Picker::Format {
            on_action.call(Action::SavePicker);
        }
    };
    let content = picker.hint();
    rsx! {
        PickerSheet {
            open,
            layer: layer(),
            title: picker.title(),
            search_id: id,
            hint_open,
            unchanged,
            every_width: true,
            on_back: move |()| back.call(()),
            on_save: move |()| on_action.call(Action::SavePicker),
            if cap.is_some() || on_dictionary.is_some() {
                div { class: "tag-selector-head",
                    if let Some(on_dictionary) = on_dictionary {
                        button {
                            r#type: "button",
                            class: "tag-chip",
                            onclick: move |_| on_dictionary.call(()),
                            "Dictionary"
                        }
                    }
                    if let Some(cap) = cap {
                        span { class: "field-count", "{picked.len()}/{cap}" }
                    }
                }
            }
            TagSelector {
                choices: view.choices,
                on_toggle: move |key: String| {
                    focused.set(Some(key.clone()));
                    if let Some(action) = tap(picker, key) {
                        on_action.call(action);
                    }
                },
                search: TagSearch { id, placeholder, query, on_enter: Some(EventHandler::new(on_enter)) },
                full,
                target: view.target,
                definition: view.definition,
                loading: view.loading,
            }
        }
        ContentHintDialog { open: hint_open, content, actions: guide_for_screen(picker.topic()) }
    }
}

/// Asks before a picker's Back throws its picks away, while the model asks: Keep stays in the
/// picker, Discard puts back what it opened on.
#[component]
fn DiscardAsk(model: ReadSignal<State>, on_action: EventHandler<Action>) -> Element {
    let mut open = use_signal(|| false);
    use_effect(move || {
        if model.read().is_asking_discard() {
            open.set(true);
        }
    });
    use_effect(move || {
        if !open() && model.peek().is_asking_discard() {
            on_action.call(Action::KeepPicker);
        }
    });
    let title = model
        .read()
        .picker()
        .unwrap_or(Picker::DeckTags)
        .discard_title()
        .to_owned();
    rsx! {
        AlertDialog {
            open,
            title,
            actions: vec![
                DialogAction::Dismiss(pickers::KEEP.into()),
                DialogAction::Confirm {
                    label: pickers::DISCARD.into(),
                    danger: true,
                    on_confirm: Callback::new(move |()| on_action.call(Action::DiscardPicker)),
                },
            ],
            {pickers::DISCARD_BODY}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(slug: &str) -> DeckTagView {
        DeckTagView {
            slug: slug.to_owned(),
            display_name: sentence_case(slug),
            description: format!("{slug} decks"),
            seed_otags: Vec::new(),
        }
    }

    #[test]
    fn a_picked_deck_tag_stays_while_a_search_filters_the_rest() {
        let catalog = Catalog::DeckTags(Some(vec![tag("aggro"), tag("ramp"), tag("burn")]));
        let view = catalog.view(&["aggro".to_owned()], "ra", Some("ramp"));
        let keys: Vec<(&str, bool)> = view
            .choices
            .iter()
            .map(|c| (c.key.as_str(), c.picked))
            .collect();
        assert_eq!(keys, [("ramp", false), ("aggro", true)]);
        assert_eq!(view.target.as_deref(), Some("ramp"));
        assert_eq!(
            view.definition,
            Some(("Ramp".to_owned(), "ramp decks".to_owned()))
        );
        assert!(!view.loading);
        assert!(Catalog::DeckTags(None).view(&[], "", None).loading);
    }

    #[test]
    fn a_format_tap_and_a_tag_tap_send_their_actions() {
        assert_eq!(
            tap(Picker::Format, Format::Commander.display_name().to_owned()),
            Some(Action::TapFormat(Format::Commander))
        );
        assert_eq!(
            tap(Picker::OracleTags, "ramp".to_owned()),
            Some(Action::ToggleTag {
                picker: TagPicker::OracleTags,
                slug: "ramp".to_owned()
            })
        );
        assert_eq!(tap(Picker::Format, "Nope".to_owned()), None);
    }
}
