//! The card page's column, shared by the app and the web.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

use crate::ScreenTitle;

/// Whether `sd`'s card is printed sideways: a split card (Fire // Ice, a Room), whose two halves
/// read along the card's long side. An aftermath card shares the split layout but prints its
/// first half upright, so it isn't one.
#[must_use]
pub fn prints_sideways(sd: &ScryfallData) -> bool {
    let aftermath = sd
        .keywords
        .as_ref()
        .is_some_and(|k| k.iter().any(|k| k == "Aftermath"));
    sd.layout == "split" && !aftermath
}

/// The card page's column (`class` on its box): `title` with the `?` (`on_hint`) on its own row at
/// the top when the column draws the title itself, then the card (`children`), centered in the
/// room under the title. A card taller than that room runs on below the title, never over it.
/// With `sideways` (see [`prints_sideways`]) the card is turned a quarter clockwise so its
/// text reads upright, in a box as wide as the card stood upright and as tall as it turned.
#[component]
pub fn CardColumn(
    class: String,
    #[props(default)] title: Option<String>,
    #[props(default)] on_hint: Option<Callback<()>>,
    #[props(default)] sideways: bool,
    children: Element,
) -> Element {
    rsx! {
        div { class,
            if let Some(title) = title {
                ScreenTitle { title, on_hint }
            }
            if sideways {
                div { class: "card-page-image card-page-image-turned",
                    div { class: "card-page-turn", {children} }
                }
            } else {
                div { class: "card-page-image", {children} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;
    use zwipe_core::domain::card::Card;

    use super::*;

    fn render(title: Option<&'static str>) -> String {
        let mut dom = VirtualDom::new_with_props(
            |title: Option<&'static str>| {
                rsx! {
                    CardColumn { class: "card-page", title: title.map(String::from), img { alt: "card" } }
                }
            },
            title,
        );
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_title_takes_its_row_before_the_card() {
        let html = render(Some("Sol Ring"));
        let title = html.find(">Sol Ring</h1>").expect("the title");
        let card = html.find("card-page-image").expect("the card");
        assert!(title < card, "{html}");
    }

    #[test]
    fn only_a_split_card_that_is_not_aftermath_prints_sideways() {
        let card: Card =
            serde_json::from_str(include_str!("../../zwipe-ui/src/test_support/card.json"))
                .unwrap();
        let mut sd = card.scryfall_data;
        sd.layout = "normal".to_owned();
        assert!(!prints_sideways(&sd));
        sd.layout = "split".to_owned();
        assert!(prints_sideways(&sd));
        sd.keywords = Some(vec!["Aftermath".to_owned()]);
        assert!(!prints_sideways(&sd));
    }

    #[test]
    fn a_column_without_a_title_draws_only_the_card() {
        let html = render(None);
        assert!(!html.contains("<h1"), "{html}");
        assert!(html.contains(r#"<img alt="card""#), "{html}");
    }
}
