//! Extracted components for deck screens.

/// The Budget currency picked on each deck this session.
pub(crate) mod budget_pick;
/// Clone deck dialog with text input for the new deck name.
pub(crate) mod clone_deck_dialog;
/// The Create and Edit screen: the form's model, its effects and its overlays.
pub(crate) mod deck_form;
/// Deck warnings section with remove buttons for card-specific warnings.
pub(crate) mod deck_warnings;
/// The view screen's Share and Clear skips dialogs.
pub(crate) mod more_buttons;
/// Skeleton placeholders shown while deck data loads.
pub(crate) mod skeletons;
/// Full-screen "Zwipe select" command-zone swipe picker.
pub(crate) mod swipe_select;
/// The Workshop button in the deck page's docks and the Tune popup it opens.
pub(crate) mod tune;
