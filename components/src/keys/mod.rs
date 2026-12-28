//! The keys a screen answers in the browser: the guard that decides whether a key reaches a
//! screen at all, the listeners screens register for their own keys and undo, the focus a keyed sheet takes as it opens, Enter on an open sheet's main action, and the shortcuts
//! sheet with the keys that work everywhere (`?` and Shift+H). The key maps themselves are pure
//! and live in `zwipe_ui::shortcuts`.

mod guard;
mod held_escape;
mod page_keys;
mod sheet_enter;
mod sheet_focus;
mod shortcuts_sheet;
mod swipe_shortcut;

pub use guard::{
    DICTIONARY, KEYED_MODAL, MODAL_HINT_BUTTON, MODAL_SELECTORS, OVERLAY_SELECTORS, PRESSED_KEY,
    STACK_DETAILS_CLASS, TYPING_TAGS, cursor_guard_js, guard_js, guard_js_through,
    guard_js_with_modifiers, hint_guard_js, keyed_modal_guard_js_through, modal_hint_js,
    press_first_js, top_modal_guard_js,
};
pub use held_escape::HELD_ESCAPE_JS;
pub use page_keys::{
    focus_by_id, use_fallback_page_keys, use_keyed_modal_keys_through, use_modal_keys,
    use_page_keys, use_page_keys_through, use_scoped_keys, use_scoped_keys_through, use_undo_key,
};
pub use sheet_enter::{ENTER_APPLIES, SHEET_ENTER, SHEET_ENTER_JS, SHEET_ENTER_OR_CLOSE};
pub use sheet_focus::{SheetFocus, tab_round_js, use_sheet_focus, use_sheet_focus_handing_back};
pub use shortcuts_sheet::{
    SUBMIT_FORMS, ShortcutsList, ShortcutsSheet, use_global_keys, use_offer_shortcuts,
    use_shortcuts_action, use_shortcuts_root,
};
pub use swipe_shortcut::{Shortcut, swipe_screen_shortcut};
