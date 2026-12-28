//! The action colors: the swipe dock's buttons and the parts of Activity's Totals bar light in them.

/// An action's color.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Adding: green.
    #[default]
    Add,
    /// Removing: red.
    Remove,
    /// Setting aside: the maybe color, blue where the theme has one.
    SetAside,
    /// Passing over: gray. A part of Totals, or a left swipe that keeps the card.
    Pass,
    /// Skipping a card on the swipe dock: red.
    Skip,
    /// Undoing the last swipe on the swipe dock: purple.
    Undo,
}

impl Tone {
    /// The `data-tone` the stylesheet colors it by, also the name of its theme color.
    #[must_use]
    pub fn attr(self) -> &'static str {
        match self {
            Self::Add => "success",
            Self::Remove => "error",
            Self::SetAside => "maybe",
            Self::Pass => "muted",
            Self::Skip => "skip",
            Self::Undo => "undo",
        }
    }
}
