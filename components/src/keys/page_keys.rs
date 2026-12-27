//! Single keys a screen answers while no text field has focus, such as `/`
//! to focus its search.
//!
//! Screens and overlays stack: the newest one registered takes the keys
//! until it unmounts. A fallback, such as the nav search's `/`, sits under
//! every screen however the two mount. No key reaches a screen while a
//! dialog or a sheet is open, or with Ctrl, Alt or Meta held.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::shortcuts;

use crate::keys::guard;

/// Calls `on_key` with each key (`KeyboardEvent.key`, such as `"/"` or
/// `"a"`) pressed while this registration is the newest and no text field,
/// dialog or sheet has focus. The browser's default for the key is kept,
/// except for the keys that open Quick add and the filter's name box, which
/// never type themselves into the field they open.
pub fn use_page_keys(on_key: Callback<String>) {
    use_keys_under_guard(guard::guard_js(), Place::Top, on_key);
}

/// [`use_page_keys`] for keys that answer only while nothing else registered does, such as the
/// nav search's `/`: it goes under every registration, so a screen mounted before it on a fresh
/// page load still takes the keys.
pub fn use_fallback_page_keys(on_key: Callback<String>) {
    use_keys_under_guard(guard::guard_js(), Place::Bottom, on_key);
}

/// [`use_page_keys`], except that while the open sheet is the one with `sheet_class`, `keys`
/// still reach `on_key` ([`guard::guard_js_through`]). Any other sheet or a dialog keeps
/// every key.
pub fn use_page_keys_through(
    sheet_class: &'static str,
    keys: &'static [&'static str],
    on_key: Callback<String>,
) {
    use_keys_under_guard(
        guard::guard_js_through(sheet_class, keys),
        Place::Top,
        on_key,
    );
}

/// [`use_page_keys`] for the [`guard::KEYED_MODAL`], except that while its own sheet with
/// `sheet_class` is open over it, `keys` still reach `on_key`
/// ([`guard::keyed_modal_guard_js_through`]). Any other sheet or a dialog keeps every key.
pub fn use_keyed_modal_keys_through(
    sheet_class: &'static str,
    keys: &'static [&'static str],
    on_key: Callback<String>,
) {
    use_keys_under_guard(
        guard::keyed_modal_guard_js_through(sheet_class, keys),
        Place::Top,
        on_key,
    );
}

/// Calls `on_key` with each key pressed while this registration is the newest and the modal
/// `modal` (a selector) is the topmost open one ([`guard::top_modal_guard_js`]), for a modal that
/// opens over a sheet and answers its own keys, such as the Oracle tags dictionary.
pub fn use_modal_keys(modal: &'static str, on_key: Callback<String>) {
    use_keys_under_guard(guard::top_modal_guard_js(modal), Place::Top, on_key);
}

/// Where a registration joins the stack of screens answering keys.
#[derive(Clone, Copy)]
enum Place {
    /// Newest, taking the keys from every one before it.
    Top,
    /// Under every one, answering only while it is alone.
    Bottom,
}

/// Registers `on_key` at `place` for the keys `guard` (a browser expression) lets reach the screen.
fn use_keys_under_guard(guard: String, place: Place, on_key: Callback<String>) {
    let id = use_hook(Uuid::new_v4);
    use_hook(move || {
        let script = page_keys_js(&guard, place, id);
        spawn(async move {
            let mut keys = document::eval(&script);
            while let Ok(key) = keys.recv::<String>().await {
                on_key.call(key);
            }
        });
    });
    use_drop(move || {
        document::eval(&page_keys_drop_js(id));
    });
}

/// The keys that put focus in a text field (Quick add, the filter's name box). Their own input is
/// held back, so the key never types itself into the field it opens.
const FIELD_KEYS: [&str; 2] = [shortcuts::QUICK_ADD_KEY, shortcuts::FILTER_NAME_KEY];

/// Registers one screen's key listener, registration `id`, which answers while it is the newest
/// and `guard` (a browser expression) holds.
fn page_keys_js(guard: &str, place: Place, id: Uuid) -> String {
    let key = guard::PRESSED_KEY;
    let join = match place {
        Place::Top => "push",
        Place::Bottom => "unshift",
    };
    let field_keys = format!("{FIELD_KEYS:?}");
    format!(
        r"
window.__zwipePageKeys = window.__zwipePageKeys || [];
window.__zwipePageKeys.{join}('{id}');
const onKey = (e) => {{
    const stack = window.__zwipePageKeys;
    if (!stack.length || stack[stack.length - 1] !== '{id}') return;
    if ({key}.length !== 1 || !{guard}) return;
    if ({field_keys}.includes({key})) e.preventDefault();
    dioxus.send({key});
}};
window['__zwipePageKey{id}'] = onKey;
document.addEventListener('keydown', onKey);
"
    )
}

/// Calls `on_undo` for Ctrl+Z (Cmd+Z on a Mac) while this registration is
/// the newest and no text field, dialog or sheet has focus, so a text box
/// keeps its own undo.
pub fn use_undo_key(on_undo: Callback<()>) {
    let id = use_hook(Uuid::new_v4);
    use_hook(move || {
        let script = undo_key_js(id, &guard::guard_js_with_modifiers());
        spawn(async move {
            let mut presses = document::eval(&script);
            while presses.recv::<bool>().await.is_ok() {
                on_undo.call(());
            }
        });
    });
    use_drop(move || {
        document::eval(&undo_key_drop_js(id));
    });
}

/// Calls `on_key` with each of `keys` (`KeyboardEvent.key` names, such as
/// `"ArrowLeft"`) pressed while focus sits inside `scope` (a CSS selector)
/// or on nothing, and no text field, dialog or sheet has focus. The
/// browser's default for the key, a scroll for an arrow, is held back.
pub fn use_scoped_keys(
    scope: &'static str,
    keys: &'static [&'static str],
    on_key: Callback<String>,
) {
    use_scoped_keys_under_guard(scope.to_string(), keys, guard::guard_js(), on_key);
}

/// [`use_scoped_keys`], except that while the open sheet is the one with `sheet_class`, `keys`
/// still reach `on_key` ([`guard::guard_js_through`]), focus in that sheet included, as a card
/// list's keys pass through its details drawer. Any other sheet or a dialog keeps every key.
pub fn use_scoped_keys_through(
    scope: &'static str,
    sheet_class: &'static str,
    keys: &'static [&'static str],
    on_key: Callback<String>,
) {
    let scope = format!("{scope}, .bottom-sheet.{sheet_class}");
    use_scoped_keys_under_guard(
        scope,
        keys,
        guard::guard_js_through(sheet_class, keys),
        on_key,
    );
}

/// Registers `on_key` for `keys` pressed while focus sits in `scope` or on nothing and `guard` (a
/// browser expression) holds.
fn use_scoped_keys_under_guard(
    scope: String,
    keys: &'static [&'static str],
    guard: String,
    on_key: Callback<String>,
) {
    let id = use_hook(Uuid::new_v4);
    use_hook(move || {
        let names = keys
            .iter()
            .map(|key| format!("'{key}'"))
            .collect::<Vec<_>>()
            .join(", ");
        let script = scoped_keys_js(id, &names, &scope, &guard);
        spawn(async move {
            let mut presses = document::eval(&script);
            while let Ok(key) = presses.recv::<String>().await {
                on_key.call(key);
            }
        });
    });
    use_drop(move || {
        document::eval(&scoped_keys_drop_js(id));
    });
}

/// Focuses the element with `id` and selects its text, for a `/` key.
pub fn focus_by_id(id: &str) {
    document::eval(&format!(
        "const el = document.getElementById('{id}'); if (el) {{ el.focus(); if (el.select) el.select(); }}"
    ));
}

/// Registers one scoped key listener, registration `id`, answering `names` (quoted
/// `KeyboardEvent.key` names, comma-separated) while focus sits in `scope` or on nothing and `guard`
/// holds.
fn scoped_keys_js(id: Uuid, names: &str, scope: &str, guard: &str) -> String {
    let key = guard::PRESSED_KEY;
    format!(
        r"
const onKey = (e) => {{
    if (![{names}].includes({key}) || !{guard}) return;
    const at = document.activeElement;
    if (at && at !== document.body && !at.closest('{scope}')) return;
    e.preventDefault();
    dioxus.send({key});
}};
window['__zwipeScopedKey{id}'] = onKey;
document.addEventListener('keydown', onKey);
"
    )
}

/// Removes scoped key listener `id`.
fn scoped_keys_drop_js(id: Uuid) -> String {
    format!(
        r"
const onKey = window['__zwipeScopedKey{id}'];
if (onKey) document.removeEventListener('keydown', onKey);
delete window['__zwipeScopedKey{id}'];
"
    )
}

/// Removes screen key listener `id`.
fn page_keys_drop_js(id: Uuid) -> String {
    format!(
        r"
const onKey = window['__zwipePageKey{id}'];
if (onKey) document.removeEventListener('keydown', onKey);
delete window['__zwipePageKey{id}'];
window.__zwipePageKeys = (window.__zwipePageKeys || []).filter((id) => id !== '{id}');
"
    )
}

/// Registers one screen's Ctrl+Z listener, registration `id`, which answers while it is the newest
/// and `guard` holds.
fn undo_key_js(id: Uuid, guard: &str) -> String {
    format!(
        r"
window.__zwipeUndoKeys = window.__zwipeUndoKeys || [];
window.__zwipeUndoKeys.push('{id}');
const onKey = (e) => {{
    const stack = window.__zwipeUndoKeys;
    if (!stack.length || stack[stack.length - 1] !== '{id}') return;
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'z') return;
    if (!{guard}) return;
    e.preventDefault();
    dioxus.send(true);
}};
window['__zwipeUndoKey{id}'] = onKey;
document.addEventListener('keydown', onKey);
"
    )
}

/// Removes Ctrl+Z listener `id`.
fn undo_key_drop_js(id: Uuid) -> String {
    format!(
        r"
const onKey = window['__zwipeUndoKey{id}'];
if (onKey) document.removeEventListener('keydown', onKey);
delete window['__zwipeUndoKey{id}'];
window.__zwipeUndoKeys = (window.__zwipeUndoKeys || []).filter((id) => id !== '{id}');
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_add_and_filter_keys_never_type_into_the_field_they_open() {
        let js = page_keys_js("true", Place::Top, Uuid::nil());
        assert!(
            js.contains(&format!(
                "if ([\"{}\", \"{}\"].includes(",
                shortcuts::QUICK_ADD_KEY,
                shortcuts::FILTER_NAME_KEY
            )),
            "{js}"
        );
        assert_eq!(
            js.matches("e.preventDefault()").count(),
            1,
            "every other key keeps the browser's default: {js}"
        );
    }

    #[test]
    fn a_fallback_joins_under_every_screen_and_a_screen_on_top() {
        assert!(
            page_keys_js("true", Place::Bottom, Uuid::nil()).contains("__zwipePageKeys.unshift('")
        );
        assert!(page_keys_js("true", Place::Top, Uuid::nil()).contains("__zwipePageKeys.push('"));
    }
}
