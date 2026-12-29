//! What each swipe screen calls its swipes, the color each lights in, and what its shortcuts
//! sheet lists.

pub use zwipe_ui::tone::Tone;

use crate::swipe_stack::Swipe;

/// The color `swipe`'s button lights in, where the right swipe does `right`. The left swipe
/// skips in red, except where the right swipe removes: there the left swipe keeps the card, and
/// red already means Remove.
#[must_use]
pub(crate) fn tone_of(swipe: Swipe, right: Tone) -> Tone {
    match swipe {
        Swipe::Right => right,
        Swipe::Up => Tone::SetAside,
        Swipe::Left if right == Tone::Remove => Tone::Pass,
        Swipe::Left => Tone::Skip,
        Swipe::Down => Tone::Undo,
    }
}

/// What one swipe screen calls its four swipes, as its dock buttons say them, and whether it has
/// Synergy. `up` is `None` on a screen with no up swipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeLabels {
    /// The right swipe.
    pub right: &'static str,
    /// What the right swipe does to the card.
    pub right_tone: Tone,
    /// The left swipe.
    pub left: &'static str,
    /// The up swipe, if the screen has one.
    pub up: Option<&'static str>,
    /// The down swipe.
    pub down: &'static str,
    /// Whether the screen has Synergy, which `s` turns on or off.
    pub synergy: bool,
    /// What `s` turns on or off on a screen whose bolt isn't Synergy, as its shortcuts say it.
    pub bolt_row: Option<&'static str>,
    /// Whether `p` opens Printings for the card on top.
    pub printings: bool,
    /// Whether Esc goes back from the screen once nothing is open: a deck's Add and Remove.
    pub goes_back: bool,
}

impl SwipeLabels {
    /// The labels without the up swipe, for a screen that offers none.
    #[must_use]
    pub const fn without_up(self) -> Self {
        Self { up: None, ..self }
    }

    /// The screen's swipe dock: left, up, down, right, each with its label.
    #[must_use]
    pub fn buttons(self) -> Vec<(Swipe, &'static str)> {
        [
            Some((Swipe::Left, self.left)),
            self.up.map(|up| (Swipe::Up, up)),
            Some((Swipe::Down, self.down)),
            Some((Swipe::Right, self.right)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// Add's swipes.
pub const ADD_LABELS: SwipeLabels = SwipeLabels {
    right: "Add",
    right_tone: Tone::Add,
    left: "Skip",
    up: Some("Maybeboard"),
    down: "Undo",
    synergy: true,
    bolt_row: None,
    printings: true,
    goes_back: true,
};

/// Remove's swipes.
pub const REMOVE_LABELS: SwipeLabels = SwipeLabels {
    right: "Remove",
    right_tone: Tone::Remove,
    left: "Keep",
    up: Some("Move"),
    down: "Undo",
    synergy: false,
    bolt_row: None,
    printings: true,
    goes_back: true,
};

/// Cuts' swipes: right cuts, left keeps, and no up swipe.
pub const CUTS_LABELS: SwipeLabels = SwipeLabels {
    right: "Cut",
    right_tone: Tone::Remove,
    left: "Keep",
    up: None,
    down: "Undo",
    synergy: false,
    bolt_row: None,
    printings: true,
    goes_back: true,
};

/// Commander swipe's swipes; a mode that saves nothing for later has no up swipe.
pub const SELECT_LABELS: SwipeLabels = SwipeLabels {
    right: "Pick",
    right_tone: Tone::Add,
    left: "Skip",
    up: Some("Save"),
    down: "Undo",
    synergy: false,
    bolt_row: None,
    printings: true,
    goes_back: false,
};

/// The Commanders swipe's swipes, commander swipe's with the bolt that keeps the suggested order.
pub const SUGGESTED_LABELS: SwipeLabels = SwipeLabels {
    bolt_row: Some("Suggested on or off"),
    ..SELECT_LABELS
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_lights_in_its_actions_color() {
        let tone = |labels: SwipeLabels, swipe| tone_of(swipe, labels.right_tone);
        assert_eq!(tone(ADD_LABELS, Swipe::Right), Tone::Add);
        assert_eq!(tone(REMOVE_LABELS, Swipe::Right).attr(), "error");
        assert_eq!(tone(REMOVE_LABELS, Swipe::Up), Tone::SetAside);
        assert_eq!(tone(ADD_LABELS, Swipe::Left).attr(), "skip");
        assert_eq!(tone(SELECT_LABELS, Swipe::Left), Tone::Skip);
        assert_eq!(tone(REMOVE_LABELS, Swipe::Left).attr(), "muted");
        assert_eq!(tone(ADD_LABELS, Swipe::Down).attr(), "undo");
        assert_eq!(tone(REMOVE_LABELS, Swipe::Down), Tone::Undo);
    }
}
