//! The minus and plus a stepper's buttons carry, drawn as strokes in the button's text color so they sit on its center line at any text size.

use dioxus::prelude::*;

/// Which way a stepper's button steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepSign {
    /// One fewer: a bar.
    Minus,
    /// One more: a cross.
    Plus,
}

/// A round-ended bar in a 10 by 10 box.
const MINUS: &str =
    "M1.5 4.25H8.5Q9.25 4.25 9.25 5Q9.25 5.75 8.5 5.75H1.5Q0.75 5.75 0.75 5Q0.75 4.25 1.5 4.25Z";

/// The bar crossed by an upright one, as one outline.
const PLUS: &str = "M5.75 1.5V4.25H8.5Q9.25 4.25 9.25 5Q9.25 5.75 8.5 5.75H5.75V8.5Q5.75 9.25 5 9.25Q4.25 9.25 4.25 8.5V5.75H1.5Q0.75 5.75 0.75 5Q0.75 4.25 1.5 4.25H4.25V1.5Q4.25 0.75 5 0.75Q5.75 0.75 5.75 1.5Z";

impl StepSign {
    /// The glyph's filled shape in a 10 by 10 box.
    const fn path(self) -> &'static str {
        match self {
            Self::Minus => MINUS,
            Self::Plus => PLUS,
        }
    }
}

/// A stepper button's glyph, hidden from assistive tech: its button names the step.
#[component]
pub(crate) fn StepGlyph(sign: StepSign) -> Element {
    rsx! {
        svg {
            class: "step-glyph",
            view_box: "0 0 10 10",
            xmlns: "http://www.w3.org/2000/svg",
            "aria-hidden": "true",
            path { d: sign.path() }
        }
    }
}
