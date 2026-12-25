//! The more options menu: a three-dots button that drops a short menu of what its header keeps
//! off the page at rest, such as a list's clear or a deck's delete. The menu is orangui's; its
//! rules come first in [`crate::MAGIC_CSS`], and Zwipe's own sizes for it follow there.

#[cfg(test)]
use dioxus::prelude::*;
pub use orangui::{MORE_DOTS, MORE_OPTIONS, MoreMenu, MoreMenuGhost, MoreMenuItem};

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn menu() -> Element {
        rsx! {
            MoreMenu {
                id: "demo-more",
                items: vec![
                    MoreMenuItem::danger("Clear maybeboard", Callback::new(|()| {})).disabled(true),
                ],
            }
        }
    }

    #[test]
    fn the_dots_button_names_itself_and_says_it_opens_a_menu() {
        let html = render(menu);
        assert!(
            html.contains(r#"class="btn-action btn-icon more-menu-button""#),
            "{html}"
        );
        for want in [
            r#"data-action="demo-more""#,
            r#"aria-label="More options""#,
            r#"aria-haspopup="menu""#,
            r#"aria-expanded="false""#,
        ] {
            assert!(html.contains(want), "{want}: {html}");
        }
        assert!(html.contains(MORE_DOTS), "the dots: {html}");
    }

    #[test]
    fn the_menu_stays_mounted_and_hidden_with_each_item_a_menu_item() {
        let html = render(menu);
        for want in [
            r#"id="demo-more""#,
            r#"class="popout more-menu-popout""#,
            r#"role="menu""#,
            r#"aria-hidden="true""#,
        ] {
            assert!(html.contains(want), "{want}: {html}");
        }
        assert!(!html.contains("nav-dropdown-open"), "shut: {html}");
        assert!(!html.contains("more-menu-backdrop"), "{html}");
        let item = html
            .split_once(r#"<div class="more-menu-body">"#)
            .map_or("", |(_, rest)| rest);
        let tag = item.split_once('>').map_or("", |(tag, _)| tag);
        for want in [
            "<button",
            r#"role="menuitem""#,
            r#"class="more-menu-item more-menu-item-danger""#,
            "disabled",
        ] {
            assert!(tag.contains(want), "{want}: {tag}");
        }
        assert!(item.contains(">Clear maybeboard</button>"), "{item}");
    }

    #[test]
    fn a_group_break_marks_only_the_group_s_first_item() {
        let html = render(|| {
            rsx! {
                MoreMenu {
                    id: "demo-more",
                    items: vec![
                        MoreMenuItem::new("Import cards", Callback::new(|()| {})),
                        MoreMenuItem::danger("Clear skips", Callback::new(|()| {})).after_break(),
                        MoreMenuItem::danger("Delete deck", Callback::new(|()| {})),
                    ],
                }
            }
        });
        for (label, class) in [
            ("Import cards", "more-menu-item"),
            (
                "Clear skips",
                "more-menu-item more-menu-item-danger more-menu-break",
            ),
            ("Delete deck", "more-menu-item more-menu-item-danger"),
        ] {
            let item = html
                .split("<button")
                .find(|b| b.contains(&format!(">{label}</button>")))
                .unwrap_or_default();
            assert!(
                item.contains(&format!(r#"class="{class}""#)),
                "{label}: {html}"
            );
        }
    }

    #[test]
    fn the_ghost_is_the_button_s_box() {
        let html = render(|| rsx! { MoreMenuGhost {} });
        assert_eq!(
            html,
            r#"<span class="btn-action btn-icon more-menu-button ghost-box"></span>"#
        );
    }
}
