//! The card page's column, shared by the app and the web.

use dioxus::prelude::*;

use crate::ScreenTitle;

/// The card page's column (`class` on its box): `title` with the `?` (`on_hint`) on its own row at
/// the top when the column draws the title itself, then the card (`children`), centered in the
/// room under the title. A card taller than that room runs on below the title, never over it.
#[component]
pub fn CardColumn(
    class: String,
    #[props(default)] title: Option<String>,
    #[props(default)] on_hint: Option<Callback<()>>,
    children: Element,
) -> Element {
    rsx! {
        div { class,
            if let Some(title) = title {
                ScreenTitle { title, on_hint }
            }
            div { class: "card-page-image", {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;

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
    fn a_column_without_a_title_draws_only_the_card() {
        let html = render(None);
        assert!(!html.contains("<h1"), "{html}");
        assert!(html.contains(r#"<img alt="card""#), "{html}");
    }
}
