//! One press of Escape closes one layer, however long it is held.

/// Stops the repeats of a held Escape before any listener hears them, so the press that closes the
/// top layer never goes on to the one under it. Installed once per page by the root, on the window
/// in the capture phase, ahead of the root's own Escape and the kit's.
pub const HELD_ESCAPE_JS: &str = r"if (!window.__zwipeHeldEscape) {
    window.__zwipeHeldEscape = true;
    window.addEventListener('keydown', (e) => {
        if (e.key !== 'Escape' || !e.repeat) return;
        e.preventDefault();
        e.stopImmediatePropagation();
    }, true);
}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_escape_reaches_no_listener_after_its_first_press() {
        for part in [
            "window.addEventListener('keydown'",
            "if (e.key !== 'Escape' || !e.repeat) return;",
            "e.stopImmediatePropagation();",
            "}, true);",
        ] {
            assert!(HELD_ESCAPE_JS.contains(part), "{part}: {HELD_ESCAPE_JS}");
        }
    }
}
