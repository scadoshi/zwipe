//! Light and dark, as two icon squares for the Themes sheet's header, in the
//! kit's `.mode-pair` look. The kit's `ModePair` sets the theme signal alone;
//! zwipe's press also saves the mode, so it takes a callback.

use dioxus::prelude::*;

use crate::ModeIcon;

/// The sun for light and the moon for dark, two squares, the mode in use filled in
/// the accent. A press on the other one calls `on_toggle`, which flips the mode and saves it;
/// a press on the one in use does nothing.
#[component]
pub fn ModeSwitch(is_dark: bool, on_toggle: Callback<()>) -> Element {
    rsx! {
        div { class: "mode-pair", role: "group", "aria-label": "Mode",
            for dark in [false, true] {
                button {
                    key: "{dark}",
                    r#type: "button",
                    class: if dark == is_dark { "btn-action nav-icon active" } else { "btn-action nav-icon" },
                    "aria-label": if dark { "Dark" } else { "Light" },
                    title: if dark { "Dark" } else { "Light" },
                    "aria-pressed": if dark == is_dark { "true" } else { "false" },
                    onclick: move |_| {
                        if dark != is_dark {
                            on_toggle.call(());
                        }
                    },
                    ModeIcon { dark }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(is_dark: bool) -> String {
        #[derive(Props, Clone, Copy, PartialEq)]
        struct Shape {
            is_dark: bool,
        }
        fn app(shape: Shape) -> Element {
            rsx! { ModeSwitch { is_dark: shape.is_dark, on_toggle: |()| {} } }
        }
        let mut dom = VirtualDom::new_with_props(app, Shape { is_dark });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn light_then_dark_as_two_buttons_the_mode_in_use_filled() {
        for is_dark in [false, true] {
            let html = render(is_dark);
            let light = html.find(r#"aria-label="Light""#).expect("light");
            let dark = html.find(r#"aria-label="Dark""#).expect("dark");
            assert!(light < dark, "{html}");
            assert_eq!(html.matches("<button").count(), 2, "{html}");
            assert_eq!(html.matches("nav-icon active").count(), 1, "{html}");
            let pressed = if is_dark { dark } else { light };
            let tag_start = html[..pressed].rfind("<button").expect("tag");
            assert!(
                html[tag_start..pressed].contains("active"),
                "dark {is_dark}: {html}"
            );
        }
    }
}
