//! Where a signed-out tap was headed when it asked for a login: Send to or Create deck on a set's page or a card's page saves the screen, and Login's sign-in goes back there instead of Home. It lives for the app's run, as the web's lives for its tab.

use std::cell::RefCell;

use crate::inbound::router::Router;

thread_local! {
    /// The screen the next sign-in returns to.
    static RETURN_TO: RefCell<Option<Router>> = const { RefCell::new(None) };
}

/// Saves `route` for the next sign-in.
pub fn remember(route: Router) {
    RETURN_TO.with_borrow_mut(|saved| *saved = Some(route));
}

/// The saved screen, removed, or `None`.
#[must_use]
pub fn take() -> Option<Router> {
    RETURN_TO.with_borrow_mut(Option::take)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_screen_comes_back_once() {
        assert_eq!(take(), None);
        remember(Router::Sets {});
        assert_eq!(take(), Some(Router::Sets {}));
        assert_eq!(take(), None);
    }
}
