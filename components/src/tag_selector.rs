//! The one tag selector: deck tags, oracle tags, other tags and formats on the deck form, and
//! the filter's tags. Picked chips lead in the accent fill and stay while a search filters the
//! rest, the options follow in the neutral fill with the typed match in bold, every chip its own
//! squircle. At the cap the options dim. A list with no search, and a picker's ([`PickOrder`]),
//! keeps its picks in place in the list's order. A search that matches nothing says so.

use dioxus::prelude::*;

use crate::{PickerChoice, PickerSearch};

/// One chip: the key its tap hands back, the words it shows, and whether it is picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagChoice {
    /// What a tap hands back.
    pub key: String,
    /// What the chip says.
    pub label: String,
    /// Whether it is picked.
    pub picked: bool,
}

/// The search above a long list: its field's id, its name, the query it types into, and
/// what Enter does with the text typed.
#[derive(Debug, Clone, PartialEq)]
pub struct TagSearch {
    /// The field's id.
    pub id: &'static str,
    /// What a screen reader calls the field.
    pub name: &'static str,
    /// The query typed.
    pub query: Signal<String>,
    /// Enter, with the text the field held.
    pub on_enter: Option<EventHandler<String>>,
}

/// Where a searched list draws its picked chips.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PickOrder {
    /// The picks lead in their own row above the rest, so a search never hides them.
    #[default]
    PicksLead,
    /// Every choice keeps its place in the list and a pick lights where it sits, for a
    /// one-pick list (formats) whose order the reader learns. The last tapped choice's meaning
    /// shows under the chips.
    InPlace,
    /// [`Self::InPlace`] for a list too long to show anything under it (deck tags, Oracle tags):
    /// the meaning shows over the chips, in room held for its longest, so a pick moves nothing.
    InPlaceLong,
}

/// `label` split around the first match of `query`, ignoring case and reading hyphens as spaces,
/// as tag search does: before, the match, after.
fn split_match<'a>(label: &'a str, query: &str) -> (&'a str, &'a str, &'a str) {
    let query = query.trim();
    if query.is_empty() {
        return (label, "", "");
    }
    let fold = |text: &str| text.to_lowercase().replace('-', " ");
    let at = fold(label).find(&fold(query));
    match at.and_then(|at| {
        let end = at.checked_add(query.len())?;
        Some((label.get(..at)?, label.get(at..end)?, label.get(end..)?))
    }) {
        Some(parts) => parts,
        None => (label, "", ""),
    }
}

/// The selector over `choices`. With `search`, the picked ones lead and the rest follow, the one
/// keyed `target` marked as what Enter takes; without, they keep their order. `full` dims the
/// unpicked. `definition` is the last tapped choice's name and meaning, one muted line under the
/// search, or its name over `facts` as a dotted list when there are any. `order` says whether
/// a search's picks lead or stay in place. The chip keyed `enter_pick`, the one Enter just took,
/// carries `data-enter-pick` for a script to find it by.
#[component]
pub fn TagSelector(
    choices: Vec<TagChoice>,
    on_toggle: EventHandler<String>,
    #[props(default)] search: Option<TagSearch>,
    #[props(default)] full: bool,
    #[props(default)] target: Option<String>,
    #[props(default)] enter_pick: Option<String>,
    #[props(default)] definition: Option<(String, String)>,
    #[props(default)] loading: bool,
    #[props(default)] facts: Vec<String>,
    #[props(default)] order: PickOrder,
) -> Element {
    let searched = search.is_some();
    let typed = search
        .as_ref()
        .map_or_else(String::new, |s| s.query.read().clone());
    let (picked, options): (Vec<TagChoice>, Vec<TagChoice>) =
        if search.is_some() && order == PickOrder::PicksLead {
            choices.into_iter().partition(|c| c.picked)
        } else {
            (Vec::new(), choices)
        };
    let typed_now = typed.clone();
    let chip = move |choice: TagChoice| {
        let (before, hit, after) = split_match(&choice.label, &typed);
        let (before, hit, after) = (before.to_owned(), hit.to_owned(), after.to_owned());
        let key = choice.key.clone();
        let on_enter = target.as_deref() == Some(choice.key.as_str());
        let just_entered = enter_pick.as_deref() == Some(choice.key.as_str());
        rsx! {
            PickerChoice { key: "{choice.key}", target: on_enter,
                button {
                    r#type: "button",
                    class: if choice.picked { "tag-chip picked" } else { "tag-chip" },
                    "aria-pressed": choice.picked,
                    "data-enter-pick": just_entered.then_some("true"),
                    disabled: full && !choice.picked,
                    onclick: move |_| on_toggle.call(key.clone()),
                    // One inline box for the label: Firefox drops the text after a match at the
                    // label's start when these text runs sit straight in the inline-flex chip.
                    span {
                        "{before}"
                        if !hit.is_empty() {
                            b { "{hit}" }
                        }
                        "{after}"
                    }
                    // A pick in a searched list shows the × a tap takes it off by.
                    if searched && choice.picked && order == PickOrder::PicksLead {
                        span { class: "tag-chip-x", "aria-hidden": "true" }
                    }
                }
            }
        }
    };
    // The last tapped choice's name and meaning. A list whose picks stay in place shows it
    // under the chips, or over them in held room, so its growing never moves them.
    let about = rsx! {
        if let Some((name, _)) = definition.as_ref().filter(|_| !facts.is_empty()) {
            div { class: "tag-definition",
                b { "{name}" }
                ul { class: "card-detail-bullets tag-definition-facts",
                    for fact in facts {
                        li { "{fact}" }
                    }
                }
            }
        } else if let Some((name, meaning)) = definition {
            p { class: "tag-definition",
                b { "{name}" }
                " {meaning}"
            }
        }
    };
    rsx! {
        div { class: "tag-selector",
            if let Some(search) = search {
                PickerSearch {
                    id: search.id,
                    name: search.name,
                    query: search.query,
                    on_enter: search.on_enter,
                }
            }
            match order {
                PickOrder::PicksLead => about.clone(),
                PickOrder::InPlaceLong => rsx! {
                    div { class: "tag-definition-held", {about.clone()} }
                },
                PickOrder::InPlace => rsx! {},
            }
            if !picked.is_empty() {
                div { class: "tag-chips",
                    for choice in picked {
                        {chip.clone()(choice)}
                    }
                }
            }
            if loading {
                div { class: "tag-chips",
                    for i in 0..12_u8 {
                        span { key: "{i}", class: "skeleton-bar tag-chip-ghost" }
                    }
                }
            } else if !options.is_empty() {
                div { class: "tag-chips",
                    for choice in options {
                        {chip.clone()(choice)}
                    }
                }
            } else if searched && !typed_now.trim().is_empty() {
                div { class: "chip-unselected", "No results" }
            }
            if order == PickOrder::InPlace {
                {about}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_match_is_split_out_ignoring_case() {
        assert_eq!(split_match("land-ramp", "RAMP"), ("land-", "ramp", ""));
        assert_eq!(split_match("Ramp", ""), ("Ramp", "", ""));
        assert_eq!(split_match("Ramp", "zzz"), ("Ramp", "", ""));
    }

    #[test]
    fn a_hyphen_in_the_search_matches_a_space_in_the_name() {
        assert_eq!(
            split_match("Spot removal", "spot-rem"),
            ("", "Spot rem", "oval")
        );
    }

    fn render(searched: bool, full: bool) -> String {
        #[component]
        fn Host(searched: bool, full: bool) -> Element {
            let query = use_signal(|| "ra".to_owned());
            let choices = ["burn", "ramp", "rally"]
                .into_iter()
                .map(|key| TagChoice {
                    key: key.to_owned(),
                    label: key.to_owned(),
                    picked: key == "rally",
                })
                .collect::<Vec<_>>();
            rsx! {
                TagSelector {
                    choices,
                    on_toggle: |_| {},
                    search: searched.then_some(TagSearch { id: "t", name: "Search tags", query, on_enter: None }),
                    full,
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { searched, full });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_searched_list_leads_with_its_picks_and_marks_the_match() {
        let html = render(true, false);
        let rally = html.find(">ra</b>lly").expect("rally shows");
        let burn = html.find(">burn<").expect("burn shows");
        assert!(rally < burn, "the pick leads: {html}");
        assert!(html.contains("tag-chip picked"), "{html}");
        assert_eq!(
            html.matches("tag-chip-x").count(),
            1,
            "the pick shows its ×: {html}"
        );
        assert!(
            html.contains(r#"<label class="chip-row-label" for="t">Search</label>"#),
            "{html}"
        );
        assert!(!html.contains("placeholder"), "{html}");
        assert!(!html.contains("No results"), "{html}");
    }

    #[test]
    fn a_short_list_keeps_its_order_and_a_full_one_dims_the_rest() {
        let html = render(false, true);
        let burn = html.find(">burn<").expect("burn shows");
        let rally = html.find(">rally<").expect("rally shows");
        assert!(burn < rally, "in the list's order: {html}");
        assert!(!html.contains("chip-row-label"), "no search: {html}");
        assert_eq!(html.matches("disabled").count(), 2, "{html}");
    }
}
