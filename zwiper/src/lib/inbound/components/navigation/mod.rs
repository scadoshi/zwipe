//! Navigation plumbing shared across routes.

/// OS back-intent bridge (edge swipe / hardware back → router `go_back`).
pub mod back_handler;

/// The screen that opened a deck, for the deck view's Back.
pub mod deck_opener;

/// Asks before a screen with unsaved changes is left.
pub mod leave_guard;

/// Back over a Quick add's matches.
pub(crate) mod matches_back;

/// The screen a signed-out tap's login returns to.
pub mod return_to;

/// The main menu behind the header's hamburger.
pub mod menu;

/// The main menu's theme button: the palette opening the Themes sheet, whose
/// header holds light and dark.
pub mod menu_theme;
