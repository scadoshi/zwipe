//! The action colors: the swipe dock's buttons and the Totals bars light in them.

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
    /// Passing over or undoing: gray.
    Pass,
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
        }
    }
}
