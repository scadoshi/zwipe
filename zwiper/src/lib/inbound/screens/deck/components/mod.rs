//! Extracted components for deck screens.

/// Clone deck dialog with text input for the new deck name.
pub(crate) mod clone_deck_dialog;
/// Collapsible titled card wrapper for deck-view sections.
pub(crate) mod collapsible_section;
/// A one-action Danger zone panel for the foot of a list screen.
pub(crate) mod danger_zone;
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
