//! Light and dark, as two icon squares for the Themes sheet's header, in the
//! kit's `.mode-pair` look. The kit's `ModePair` sets the theme signal alone;
//! zwipe's press also saves the mode, so it takes a callback.

use dioxus::prelude::*;

use crate::ModeSquare;

/// The sun for light and the moon for dark, two squares, the mode in use filled in
/// the accent. A press on the other one calls `on_toggle`, which flips the mode and saves it;
/// a press on the one in use does nothing. With `dark_only`, for a theme with no light mode,
/// the moon is the one filled and the sun is disabled.
#[component]
pub fn ModeSwitch(is_dark: bool, dark_only: bool, on_toggle: Callback<()>) -> Element {
    let is_dark = is_dark || dark_only;
    rsx! {
        div { class: "mode-pair", role: "group", "aria-label": "Mode",
            for dark in [false, true] {
                ModeSquare {
                    key: "{dark}",
                    dark,
                    lit: dark == is_dark,
                    dark_only,
                    on_press: move |pressed: bool| {
                        if pressed != is_dark {
                            on_toggle.call(());
                        }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Props, Clone, Copy, PartialEq)]
    struct Shape {
        is_dark: bool,
        dark_only: bool,
    }

    fn render_shape(shape: Shape) -> String {
        fn app(shape: Shape) -> Element {
            rsx! {
                ModeSwitch { is_dark: shape.is_dark, dark_only: shape.dark_only, on_toggle: |()| {} }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, shape);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn render(is_dark: bool) -> String {
        render_shape(Shape {
            is_dark,
            dark_only: false,
        })
    }

    #[test]
    fn a_dark_only_theme_disables_light_and_fills_dark() {
        // A light mode stored before the theme lost it still draws the pair as dark.
        for is_dark in [false, true] {
            let html = render_shape(Shape {
                is_dark,
                dark_only: true,
            });
            let mut buttons = html.split("<button").skip(1);
            let light = buttons.next().expect("light");
            let dark = buttons.next().expect("dark");
            assert!(
                light.contains(r#"aria-label="Light""#) && light.contains("disabled"),
                "{light}"
            );
            assert!(!light.contains("active"), "{light}");
            assert!(
                dark.contains("nav-icon active") && !dark.contains("disabled"),
                "{dark}"
            );
        }
        assert!(!render(false).contains("disabled"));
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
