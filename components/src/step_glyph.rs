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

impl StepSign {
    /// The glyph's strokes in a 10 by 10 box.
    const fn path(self) -> &'static str {
        match self {
            Self::Minus => "M1.5 5h7",
            Self::Plus => "M1.5 5h7M5 1.5v7",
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
