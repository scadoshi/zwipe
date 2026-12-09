//! A short single choice inline on its screen: the row's plain label, then one chip per option,
//! 8px apart, the picked one filled. Import's From, Mode and Board and Activity's Show draw it.

use dioxus::prelude::*;

use crate::Chip;

/// `label`, then a chip per `(value, words)` in `choices`, `picked` filled. A tap on any chip
/// calls `on_pick` with its value.
#[component]
pub fn PickRow<T: Copy + PartialEq + 'static>(
    label: &'static str,
    choices: Vec<(T, &'static str)>,
    picked: T,
    on_pick: EventHandler<T>,
    #[props(default)] class: &'static str,
) -> Element {
    rsx! {
        div { class: "chip-row {class}",
            span { class: "chip-row-label", {label} }
            for (value, words) in choices {
                Chip {
                    key: "{words}",
                    selected: picked == value,
                    onclick: move |_| on_pick.call(value),
                    {words}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_leads_and_only_the_pick_is_filled() {
        fn app() -> Element {
            rsx! {
                PickRow {
                    label: "Mode",
                    choices: vec![(1, "Add"), (2, "Replace")],
                    picked: 2,
                    on_pick: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let label = html.find("chip-row-label").unwrap();
        let add = html.find("Add").unwrap();
        assert!(label < add, "{html}");
        assert_eq!(html.matches("selected").count(), 1, "{html}");
        assert!(
            html[add..].find("Replace").unwrap() > html[add..].find("selected").unwrap(),
            "{html}"
        );
    }
}
