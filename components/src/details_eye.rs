//! The swipe surfaces' eye (card details) button. Below the breakpoint it opens the details sheet,
//! as in the app. On a wide window the details always sit beside the card, so the eye draws nothing
//! there and a press does nothing.

use dioxus::prelude::*;

use crate::icons::EyeIcon;
use crate::media::use_wide;

/// One surface's eye: the window's width and the surface's details sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetailsEye {
    wide: Signal<bool>,
    sheet: Signal<bool>,
}

impl DetailsEye {
    /// Toggles the details sheet below the breakpoint.
    pub fn press(self) {
        let Self { wide, mut sheet } = self;
        if !*wide.peek() {
            sheet.toggle();
        }
    }
}

/// The eye for a surface whose details sheet opens on `sheet`.
#[must_use]
pub fn use_details_eye(sheet: Signal<bool>) -> DetailsEye {
    DetailsEye {
        wide: use_wide(),
        sheet,
    }
}

/// The eye as a dock button below the breakpoint, disabled while there is no card, and its ghost
/// while `ghost`.
#[component]
pub fn DockEye(eye: DetailsEye, disabled: bool, #[props(default)] ghost: bool) -> Element {
    if (eye.wide)() {
        return rsx! {};
    }
    if ghost {
        return rsx! { crate::DockButtonGhost {} };
    }
    rsx! {
        button {
            class: "action-dock-btn web-dock-eye",
            "aria-label": "Card details",
            disabled,
            onclick: move |_| eye.press(),
            EyeIcon {}
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    /// Renders an eye at `wide`, pressed `presses` times, then its dock button and whether the
    /// details sheet is open.
    fn render(wide: bool, presses: usize) -> String {
        fn app(props: (bool, usize)) -> Element {
            let (wide, presses) = props;
            let eye = DetailsEye {
                wide: use_signal(|| wide),
                sheet: use_signal(|| false),
            };
            use_hook(|| (0..presses).for_each(|_| eye.press()));
            let open = (eye.sheet)();
            rsx! {
                DockEye { eye, disabled: false }
                span { "open={open}" }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, (wide, presses));
        dom.rebuild(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn below_the_breakpoint_the_eye_shows_and_opens_the_sheet() {
        let html = render(false, 1);
        assert!(html.contains("web-dock-eye"), "{html}");
        assert!(html.contains("open=true"), "{html}");
        assert!(
            render(false, 2).contains("open=false"),
            "a second press shuts it"
        );
    }

    #[test]
    fn on_a_wide_window_the_eye_draws_nothing_and_a_press_does_nothing() {
        let html = render(true, 1);
        assert!(!html.contains("web-dock-eye"), "{html}");
        assert!(html.contains("open=false"), "{html}");
    }
}
