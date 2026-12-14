//! What a key does on a swipe screen (Add, Remove, Commander swipe), shared by the web and
//! zwipe.net's demo so both answer the same keys.

use zwipe_ui::shortcuts::{self, CardKey, card_key};

use crate::swipe_stack::{Swipe, swipe_key};

/// What a key does on a swipe screen (Add, Remove, Commander swipe): the same action as its
/// swipe or dock button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// A swipe in this direction: right adds, left skips, up maybeboards, down undoes.
    Swipe(Swipe),
    /// Opens Printings for the card on top.
    Printings,
    /// Opens Send to for the card on top.
    SendTo,
    /// Shows or hides the card details.
    Details,
    /// Lifts the card on top, as the dock's Image button does.
    Image,
    /// Flips the card on top to its other face, for a card with two.
    Flip,
    /// Opens the filter.
    Filter,
    /// Opens the filter at its Text section, the name field focused.
    FilterByName,
    /// Deals the pile again.
    Refresh,
    /// Turns Synergy on or off.
    Synergy,
}

/// The shortcut `key` (a `KeyboardEvent.key`) stands for on a swipe screen. Letters answer in
/// either case, so Caps Lock doesn't turn them off, except `H`, which opens the shortcuts sheet.
#[must_use]
pub fn swipe_screen_shortcut(key: &str) -> Option<Shortcut> {
    match card_key(key) {
        Some(CardKey::Filter) => return Some(Shortcut::Filter),
        Some(CardKey::FilterByName) => return Some(Shortcut::FilterByName),
        Some(CardKey::Flip) => return Some(Shortcut::Flip),
        Some(CardKey::Details) => return Some(Shortcut::Details),
        None => {}
    }
    if let Some(swipe) = swipe_key(key) {
        return Some(Shortcut::Swipe(swipe));
    }
    let shortcut = match key {
        "p" => Shortcut::Printings,
        "i" | "I" => Shortcut::Image,
        shortcuts::SEND_TO_KEY => Shortcut::SendTo,
        "r" | "R" => Shortcut::Refresh,
        "s" | "S" => Shortcut::Synergy,
        _ => return None,
    };
    Some(shortcut)
}
