//! The deck form's Format, Deck tags and Oracle tags pickers: side drawers on the one tag
//! selector, with Card targets beside them and the ask before a Back throws changes away.

use dioxus::prelude::*;
use zwipe_core::domain::card::oracle_tag::{self, OracleTag};
use zwipe_core::domain::deck::{DeckTagView, Format};
use zwipe_ui::deck::form::format_details;
use zwipe_ui::deck::pickers::{self, Picker, TagPicker};
use zwipe_ui::screens::deck_form::{Action, State};
use zwipe_ui::screens::oracle_tag_dictionary;

use super::card_targets::CardTargetsDrawer;
use crate::hint::{ContentHintDialog, guide_for_screen};
use crate::{
    AlertDialog, DialogAction, LoadFailed, PickOrder, PickerSheet, TagChoice, TagSearch,
    TagSelector, use_overlay_back_action, use_picker_search,
};

/// The form's pickers and its Card targets as side drawers, each open while the model's picker is
/// it, with the ask before a Back throws changes away. `deck_tags` and `oracle_tags` are the catalogs, `None`
/// while they load; `on_dictionary` opens the oracle tag dictionary. A host gives
/// `on_retry_deck_tags` or `on_retry_oracle_tags` only while that catalog could not load, and its
/// picker then says so with a Retry that calls it.
#[component]
pub fn DeckFormPickers(
    model: ReadSignal<State>,
    deck_tags: Option<Vec<DeckTagView>>,
    oracle_tags: Option<Vec<OracleTag>>,
    on_action: EventHandler<Action>,
    on_dictionary: EventHandler<()>,
    #[props(default)] on_retry_deck_tags: Option<EventHandler>,
    #[props(default)] on_retry_oracle_tags: Option<EventHandler>,
) -> Element {
    rsx! {
        PickerDrawer { model, picker: Picker::Format, catalog: Catalog::Formats, on_action }
        PickerDrawer {
            model,
            picker: Picker::DeckTags,
            catalog: Catalog::DeckTags(deck_tags),
            on_action,
            failed: on_retry_deck_tags.map(|retry| (pickers::DECK_TAGS_LOAD_FAILED, retry)),
        }
        PickerDrawer {
            model,
            picker: Picker::OracleTags,
            catalog: Catalog::OracleTags(oracle_tags),
            on_action,
            on_dictionary,
            failed: on_retry_oracle_tags.map(|retry| (oracle_tag_dictionary::LOAD_FAILED, retry)),
        }
        CardTargetsDrawer { model, bars: model.read().target_bars().to_vec(), on_action }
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
/// the key Enter takes, the definition of the choice keyed `focused` (`None` before a choice is
/// tapped) with its facts as a list where it has them, and whether it is loading.
struct View {
    choices: Vec<TagChoice>,
    target: Option<String>,
    definition: Option<(String, String)>,
    facts: Vec<String>,
    loading: bool,
}

impl Catalog {
    fn view(&self, picked: &[String], typed: &str, focused: Option<&str>) -> View {
        self.view_keeping(picked, &[], typed, focused)
    }

    /// [`Self::view`] with `kept`, the tags unpicked under this search, whose chips hold their
    /// places unlit.
    fn view_keeping(
        &self,
        picked: &[String],
        kept: &[String],
        typed: &str,
        focused: Option<&str>,
    ) -> View {
        let held: Vec<String> = picked.iter().chain(kept).cloned().collect();
        let choice = |key: String, label: String| TagChoice {
            picked: picked.contains(&key),
            key,
            label,
        };
        match self {
            Self::Formats => {
                let format =
                    focused.and_then(|key| Format::all().iter().find(|f| f.display_name() == key));
                let definition =
                    format.map(|f| (f.display_name().to_owned(), format_details(*f).join(". ")));
                let facts = format.map_or_else(Vec::new, |f| format_details(*f));
                View {
                    choices: pickers::formats_matching(typed)
                        .into_iter()
                        .map(|f| choice(f.display_name().to_owned(), f.display_name().to_owned()))
                        .collect(),
                    target: pickers::format_on_enter(typed).map(|f| f.display_name().to_owned()),
                    definition,
                    facts,
                    loading: false,
                }
            }
            Self::DeckTags(catalog) => {
                let all = catalog.as_deref().unwrap_or_default();
                let mut shown = pickers::deck_tags_matching(all, typed);
                let unmatched: Vec<&DeckTagView> = all
                    .iter()
                    .filter(|t| held.contains(&t.slug) && !shown.contains(t))
                    .collect();
                shown.extend(unmatched);
                View {
                    choices: shown
                        .into_iter()
                        .map(|t| choice(t.slug.clone(), t.display_name.clone()))
                        .collect(),
                    target: pickers::deck_tag_on_enter(all, typed).map(|t| t.slug.clone()),
                    definition: focused
                        .and_then(|key| all.iter().find(|t| t.slug == key))
                        .map(|t| (t.display_name.clone(), t.description.clone())),
                    facts: Vec::new(),
                    loading: catalog.is_none(),
                }
            }
            Self::OracleTags(catalog) => {
                let all = catalog.as_deref().unwrap_or_default();
                let mut shown = pickers::oracle_tag_results(all, &held, typed);
                let unmatched: Vec<OracleTag> = all
                    .iter()
                    .filter(|t| held.contains(&t.slug) && !shown.contains(t))
                    .cloned()
                    .collect();
                shown.extend(unmatched);
                View {
                    choices: shown
                        .into_iter()
                        .map(|t| {
                            let name = oracle_tag::display_name(&t.slug);
                            choice(t.slug, name)
                        })
                        .collect(),
                    target: pickers::oracle_tag_on_enter(all, picked, typed).map(|t| t.slug),
                    definition: focused
                        .and_then(|key| all.iter().find(|t| t.slug == key))
                        .map(|t| {
                            let meaning = t
                                .description
                                .clone()
                                .unwrap_or_else(|| pickers::ORACLE_TAG_NO_DESCRIPTION.to_owned());
                            (oracle_tag::display_name(&t.slug), meaning)
                        }),
                    facts: Vec::new(),
                    loading: catalog.is_none(),
                }
            }
        }
    }
}

/// The search field's id and what a screen reader calls it, for `picker`. Card targets has steppers
/// and no search.
fn search_of(picker: Picker) -> (&'static str, &'static str) {
    match picker {
        Picker::Format => ("format-search", "Search formats"),
        Picker::DeckTags => ("tag-search", "Search tags"),
        Picker::OracleTags => ("oracle-tag-search", "Search all oracle tags"),
        Picker::CardTargets => ("", ""),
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
        Picker::CardTargets => Vec::new(),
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
        Picker::CardTargets => None,
    }
}

/// Whether `picker` is the one open in `model`, as the signal its drawer opens on.
pub(super) fn use_picker_open(model: ReadSignal<State>, picker: Picker) -> Signal<bool> {
    let mut open = use_signal(|| false);
    use_effect(move || {
        // Set only on a change, so an edit in the open drawer never reruns what opening does.
        let now = model.read().picker() == Some(picker);
        if *open.peek() != now {
            open.set(now);
        }
    });
    open
}

/// Scrolls the drawer's body, and nothing outside it, until the chip Enter just took sits midway
/// down what shows between the body's top and the dock or keyboard; a chip already in there stays
/// put. The chip carries `data-enter-pick` only once the whole list is back, so it waits for that,
/// up to 60 frames. iOS can still hold the filtered list's height then and put the body back at
/// its top, so each scroll of the body shows the chip again until a touch, a wheel or a key.
const SHOW_ENTER_PICK_JS: &str = "(function seek(tries) { const pick = () => document.querySelector('.picker-body [data-enter-pick]'); const first = pick(); if (!first) { if (tries > 0) requestAnimationFrame(() => seek(tries - 1)); return; } const box = first.closest('.picker-body'); const acts = ['touchstart', 'pointerdown', 'wheel', 'keydown']; const stop = () => { box.removeEventListener('scroll', show); for (const act of acts) document.removeEventListener(act, stop, true); }; const show = () => { const chip = pick(); if (!chip) { stop(); return; } const area = box.getBoundingClientRect(); const view = window.visualViewport; const bottom = Math.min(area.bottom - parseFloat(getComputedStyle(box).paddingBottom), view ? view.offsetTop + view.height - 8 : window.innerHeight); const rect = chip.getBoundingClientRect(); if (rect.top >= area.top && rect.bottom <= bottom) return; box.scrollBy({ top: (rect.top + rect.bottom - area.top - bottom) / 2 }); }; box.addEventListener('scroll', show); for (const act of acts) document.addEventListener(act, stop, { capture: true, passive: true }); show(); })(60);";

/// One picker: the side drawer at every width, its count, its selector, and Save in its dock. With
/// `failed` its catalog could not load: that message and its Retry stand in the selector's place.
#[component]
fn PickerDrawer(
    model: ReadSignal<State>,
    picker: Picker,
    catalog: Catalog,
    on_action: EventHandler<Action>,
    #[props(default)] on_dictionary: Option<EventHandler<()>>,
    #[props(default)] failed: Option<(&'static str, EventHandler)>,
) -> Element {
    let open = use_picker_open(model, picker);
    let query = use_picker_search(open.into());
    let mut focused: Signal<Option<String>> = use_signal(|| None);
    use_effect(move || {
        if open() {
            focused.set(None);
        }
    });
    let mut kept: Signal<Vec<String>> = use_signal(Vec::new);
    let mut enter_pick: Signal<Option<String>> = use_signal(|| None);
    use_effect(move || {
        // Both last until the search changes or the picker closes. Enter's own emptying of the
        // search leaves its pick marked.
        let searching = !query.read().is_empty();
        let shut = !open();
        if !kept.peek().is_empty() {
            kept.set(Vec::new());
        }
        if (searching || shut) && enter_pick.peek().is_some() {
            enter_pick.set(None);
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
    // Before a tap the bar shows the format already picked, so it never asks for one it has.
    let shown = focused().or_else(|| {
        (picker == Picker::Format)
            .then(|| picked.first().cloned())
            .flatten()
    });
    let view = catalog.view_keeping(&picked, &kept.read(), &typed, shown.as_deref());
    let tags = match picker {
        Picker::Format | Picker::CardTargets => None,
        Picker::DeckTags => Some(TagPicker::DeckTags),
        Picker::OracleTags => Some(TagPicker::OracleTags),
    };
    let cap = tags.map(TagPicker::cap);
    let definition = view.definition.unwrap_or_else(|| {
        (
            pickers::PICKER_BAR_HINT.to_owned(),
            picker.bar_empty().to_owned(),
        )
    });
    let full = cap.is_some_and(|cap| picked.len() >= cap);
    let (id, name) = search_of(picker);
    // Enter takes the top match and empties the search: a format is picked and the drawer saves; a
    // tag goes in once and the drawer stays for the next, scrolled to the pick.
    let on_enter = move |typed: String| {
        let picked = picked_in(&model.peek(), picker);
        let Some(key) = catalog.view(&picked, &typed, None).target else {
            return;
        };
        focused.set(Some(key.clone()));
        let mut query = query;
        query.set(String::new());
        if !picked.contains(&key) {
            if let Some(action) = tap(picker, key.clone()) {
                on_action.call(action);
            }
            if picker == Picker::Format {
                on_action.call(Action::SavePicker);
                return;
            }
        }
        enter_pick.set(Some(key));
        document::eval(SHOW_ENTER_PICK_JS);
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
            inset: true,
            on_back: move |()| back.call(()),
            on_save: move |()| on_action.call(Action::SavePicker),
            if cap.is_some() || on_dictionary.is_some() {
                div { class: "tag-selector-head",
                    if let Some(on_dictionary) = on_dictionary {
                        button {
                            r#type: "button",
                            class: "btn-action",
                            onclick: move |_| on_dictionary.call(()),
                            "Browse"
                        }
                    }
                    if let Some(cap) = cap {
                        span { class: "field-count", "{picked.len()}/{cap}" }
                    }
                    // A worded Clear, so it never reads as a second close or the search's ×.
                    if let Some(tags) = tags.filter(|_| !picked.is_empty()) {
                        button {
                            r#type: "button",
                            class: "btn-action",
                            "aria-label": format!("Clear {}", picker.title().to_lowercase()),
                            onclick: move |_| {
                                focused.set(None);
                                kept.write().extend(picked_in(&model.peek(), picker));
                                on_action.call(Action::ClearTags(tags));
                            },
                            "Clear"
                        }
                    }
                }
            }
            if let Some((message, on_retry)) = failed {
                LoadFailed { message, on_retry }
            } else {
                TagSelector {
                    choices: view.choices,
                    on_toggle: move |key: String| {
                        focused.set(Some(key.clone()));
                        kept.write().push(key.clone());
                        if let Some(action) = tap(picker, key) {
                            on_action.call(action);
                        }
                    },
                    search: TagSearch { id, name, query, on_enter: Some(EventHandler::new(on_enter)) },
                    full,
                    target: view.target,
                    enter_pick: enter_pick(),
                    definition,
                    loading: view.loading,
                    facts: view.facts,
                    // Every picker keeps its fixed order and lights a pick where it sits.
                    order: if picker == Picker::Format { PickOrder::InPlace } else { PickOrder::InPlaceLong },
                }
            }
        }
        ContentHintDialog { open: hint_open, content, actions: guide_for_screen(picker.topic()) }
    }
}

/// Whether a picker is asking before it throws its picks away, or a cut's questions stay open
/// while their rating waits. A browser host provides it above the router, set to false, and keeps
/// its history on the overlay that stays. Without it, as in the app, nothing is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscardAsking(pub Signal<bool>);

/// Asks before a picker's Back throws its picks away, while the model asks: Keep stays in the
/// picker, Discard puts back what it opened on.
#[component]
pub(super) fn DiscardAsk(model: ReadSignal<State>, on_action: EventHandler<Action>) -> Element {
    let mut open = use_signal(|| false);
    let told = try_use_context::<DiscardAsking>();
    let asking = use_memo(move || model.read().is_asking_discard());
    use_effect(move || {
        let asking = asking();
        if asking {
            open.set(true);
        }
        if let Some(DiscardAsking(mut told)) = told
            && *told.peek() != asking
        {
            told.set(asking);
        }
    });
    use_drop(move || {
        if let Some(DiscardAsking(mut told)) = told
            && *told.peek()
        {
            told.set(false);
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
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::text::sentence_case;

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
