//! The root component: icons, scripts, theme, session upkeep, toasts,
//! dialogs and the router. The stylesheets are linked in `index.html`'s head
//! at build ([`sheets`](crate::inbound::sheets)).

use std::time::Duration;

use components::hint::HintHost;
use components::{
    DialogHostView, DiscardAsking, ThemeConfig, ToastStack, use_dialog_host, use_overlay_back_stack,
};
use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::models::settings::GameColors;
use zwipe_ui::deck_cards::cursor::MOVE_KEYS;
use zwipe_ui::hint::HintTopic;

use crate::inbound::chrome::fresh_build::{NewBuildNotice, use_new_build_watch};
use crate::inbound::chrome::leave_guard::{self, GuardedHistory, RouteOverlays};
use crate::inbound::chrome::one_time_hint;
use crate::inbound::chrome::overlay_steps::StepMove;
use crate::inbound::chrome::shortcuts_sheet::{ShortcutsSheet, use_shortcuts_root};
use crate::inbound::chrome::trail::TrailHistory;
use crate::inbound::router::Route;
use crate::inbound::screens::auth::login::LoginPrefill;
use crate::inbound::screens::update_required::UpdateRequired;
use crate::inbound::session::upkeep;
use crate::inbound::shell::{DeckOpener, MenuOpen, use_footer_lift};
use crate::inbound::{caches, card_stores, catalog, telemetry};
use crate::outbound::theme_store::FONT_KEY;
use crate::outbound::timer;

const FAVICON: Asset = asset!("/assets/favicon.ico");
const FAVICON_16: Asset = asset!("/assets/favicon-16x16.png");
const FAVICON_32: Asset = asset!("/assets/favicon-32x32.png");
const APPLE_TOUCH_ICON: Asset = asset!("/assets/icon-180.png");
/// How long the overlay stack holds still before the browser's history follows it.
const OVERLAY_SETTLE: Duration = Duration::from_millis(50);
/// The install manifest; its 192 and 512 icons sit unhashed in `public/icons`.
const MANIFEST: Asset = asset!("/assets/site.webmanifest");
/// The header's scroll follow at phone width: the web's own copy of the
/// app's `header_hide.js`, keyed to the shell's header and scroller.
const HEADER_HIDE_JS: &str = include_str!("../../../assets/header_hide.js");
/// Keeps `--scrollbar-w` on the root at the width a screen's scrollbar gutter
/// takes, measured on a hidden scroller in the body so it gets the screens'
/// scrollbar styles, and again on every resize (zoom changes it, and the
/// narrow layout has none). The nav sits outside the screens' scrollers and
/// is inset by it, so the header ends where the content and footer do.
const SCROLLBAR_WIDTH_JS: &str = r"
(() => {
    const set = () => {
        const probe = document.createElement('div');
        probe.setAttribute('aria-hidden', 'true');
        probe.style.cssText = 'position:fixed;top:0;left:0;width:100px;height:1px;overflow-y:scroll;scrollbar-gutter:stable;visibility:hidden;pointer-events:none';
        document.body.appendChild(probe);
        document.documentElement.style.setProperty('--scrollbar-w', (probe.offsetWidth - probe.clientWidth) + 'px');
        probe.remove();
    };
    window.addEventListener('resize', set);
    if (document.body) set(); else document.addEventListener('DOMContentLoaded', set);
})();
";
/// Keyboard mode: a card cursor key hides the pointer and lets it through the cards until the
/// mouse moves, with its key list and text fields filled in by [`keyboard_pointer_js`].
const KEYBOARD_POINTER_JS: &str = include_str!("../../../assets/keyboard_pointer.js");
/// The keys besides the cursor's moves that start keyboard mode: the first and last card.
const KEYBOARD_POINTER_JUMPS: [&str; 2] = ["Home", "End"];

/// Every element a screen scrolls in: the screen's column and any layer over it (a deck's
/// Cards). The page keys scroll the topmost one shown.
const PAGE_SCROLLERS: &str = ".web-scroll-screen";

/// The app root. Launch it with a [`ZwipeClient`](zwipe_client::ZwipeClient)
/// in the root context.
#[component]
pub fn App() -> Element {
    let upgrade_required = upkeep::use_session_upkeep();
    telemetry::use_telemetry(use_context(), use_context());
    caches::use_root_caches();
    catalog::use_catalog_cache();
    card_stores::use_card_stores();
    // A page that stays put hears of a newer build.
    use_new_build_watch();
    // Dialogs and sheets register here, so Esc closes the top one.
    let mut overlay_back_stack = use_overlay_back_stack();
    use_context_provider(|| overlay_back_stack);
    leave_guard::watch_overlays(overlay_back_stack);
    // Each open overlay owns a browser history entry, so the browser's back closes it, but for
    // one its route already stands for. The history follows the stack once it settles, so an
    // overlay that leaves and comes straight back, as one does while it draws again, moves
    // nothing.
    let route_overlays = use_context_provider(|| RouteOverlays(Signal::new(0)));
    let asking = use_context_provider(|| DiscardAsking(Signal::new(false)));
    use_effect(move || leave_guard::follow_question(asking.0()));
    use_effect(move || {
        let _ = overlay_back_stack.depth();
        let _ = route_overlays.0();
        spawn(async move {
            timer::sleep(OVERLAY_SETTLE).await;
            let owning = overlay_back_stack
                .depth()
                .saturating_sub(*route_overlays.0.peek());
            match leave_guard::follow_overlays(owning) {
                Some(StepMove::Close(n)) => {
                    for _ in 0..n {
                        overlay_back_stack.close_top();
                    }
                }
                Some(step) => {
                    if let Some(script) = step.script() {
                        document::eval(&script);
                    }
                }
                None => {}
            }
        });
    });
    let esc_back = use_context_provider(|| EscBack(Signal::new(None)));
    let esc_keeps = use_context_provider(|| EscKeeps(Signal::new(None)));
    use_future(move || async move {
        document::eval(components::keys::HELD_ESCAPE_JS);
        let mut escapes = document::eval(&keys_js());
        while escapes.recv::<bool>().await.is_ok() {
            let closed = closes_on_escape(*esc_keeps.0.peek(), overlay_back_stack.depth())
                && overlay_back_stack.close_top();
            if let Some(back) = back_after_escape(closed, *esc_back.0.peek()) {
                back.call(());
            }
        }
    });
    use_hook(|| {
        document::eval(&hint_focus_js());
        document::eval(DIALOG_FOCUS_JS);
        document::eval(FIND_KEYS_JS);
        document::eval(&scroll_keys_js());
    });
    // The deck page's stat panels open the hints from their `?`.
    components::use_stat_hints();
    let dialogs = use_dialog_host();
    use_context_provider(|| dialogs);
    use_context_provider(|| LoginPrefill(Signal::new(None)));
    // The screen the toast stack is told about, moved as each route lands.
    let screen = use_signal(String::new);
    // The session's writes whose answer was lost, for every screen's run_write.
    use_context_provider(|| Signal::new(zwipe_ui::write_repeat::Unconfirmed::default()));
    // The `?` buttons post here and the HintHost draws the topic.
    use_context_provider(|| Signal::new(None::<HintTopic>));
    // The face the words are set in, kept in this browser and marked on the page's root, where
    // the shell's first-paint script marked it already.
    let font = components::use_persisted_font(FONT_KEY);
    use_context_provider(|| font);
    // No splash covers the first screen, so the entrances that wait on its gate start at once.
    use_context_provider(|| components::SplashGate(Signal::new(true)));
    // The main menu's open state, above the router so it carries across
    // screens.
    use_context_provider(|| MenuOpen(Signal::new(false)));
    // Which screen opened the deck on screen, for the deck's back arrow.
    DeckOpener::use_provider();
    use_footer_lift();
    // The router's history, with the leave guard in front of it, the
    // app's trail over both, and over all of it the note of whether a move
    // returned to a screen, which kept screens restore on.
    use_hook(GuardedHistory::provide);
    use_hook(TrailHistory::provide);
    use_hook(one_time_hint::follow_presses);
    use_hook(components::KeptHistory::provide);
    // A card drawn without its image shrinks its text to fit its box.
    components::use_card_proxy_fit();
    // Lists and groups marked to settle ease into place instead of snapping.
    components::use_settle();
    // The keyboard shortcuts sheet, over every route, the auth screens included, opened by
    // Shift+H, a hint's keyboard button or a swipe screen's dock button.
    // The screen scrolls in its own column under the nav, not the document; a layer over it
    // (a deck's Cards) scrolls on its own, and the topmost shown one takes the page keys.
    let shortcuts_open = use_shortcuts_root(Some(PAGE_SCROLLERS));

    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "icon", r#type: "image/png", sizes: "16x16", href: FAVICON_16 }
        document::Link { rel: "icon", r#type: "image/png", sizes: "32x32", href: FAVICON_32 }
        document::Link { rel: "apple-touch-icon", href: APPLE_TOUCH_ICON }
        document::Link { rel: "manifest", href: MANIFEST }
        document::Script { {components::SCROLL_FADE_JS} }
        document::Script { {HEADER_HIDE_JS} }
        document::Script { {SCROLLBAR_WIDTH_JS} }
        document::Script { {keyboard_pointer_js()} }
        document::Script { {components::KEYBOARD_JS} }
        // Enter runs the open sheet's main action.
        document::Script { {components::keys::SHEET_ENTER_JS} }
        // A guide's framed screenshot fades in once it can paint.
        document::Script { {components::MEDIA_FRAME_JS} }
        // A mouse drags a sideways chip row to scroll it.
        document::Script { {components::CHIP_DRAG_JS} }
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }

        ThemeShell {
            if upgrade_required.required() {
                UpdateRequired {}
            } else {
                ToastStack {
                    default_duration: components::TOAST_NORMAL,
                    screen: Some(ReadSignal::from(screen)),
                    Router::<Route> { config: move |()| components::moving_screen(screen) }
                    ShortcutsSheet { open: shortcuts_open }
                    HintHost {}
                    DialogHostView {}
                    NewBuildNotice {}
                }
            }
        }
    }
}

/// Where focus goes around a hint (a dialog drawing hint lines), installed
/// once. As a hint opens it takes
/// focus on its first button, so Enter answers the hint rather than the `?`
/// under it. As it closes focus returns to where it was opened from: the
/// card the deck cursor held, else the open drawer, else the form or panel it
/// sits in, else the page's main column; never the nav, and never the `?`,
/// which Enter would open again.
/// A sheet that opened as the hint closed keeps focus for itself.
/// The opener is the focused element, or the last thing pressed where a
/// click does not focus a button (Safari).
const HINT_FOCUS_JS: &str = r#"
if (!window.__zwipeHintFocus) {
    window.__zwipeHintFocus = true;
    let pressed = null;
    let opener = null;
    document.addEventListener('pointerdown', (e) => { pressed = e.target; }, true);
    const place = (el) => {
        if (!el) return;
        if (!el.hasAttribute('tabindex')) el.setAttribute('tabindex', '-1');
        el.focus({ preventScroll: true });
    };
    new MutationObserver(() => {
        const open = document.querySelector('.alert-dialog[data-state="open"]');
        if (open && open.querySelector('.hint-body, .hint-line, .hint-bullets')) {
            if (opener) return;
            const active = document.activeElement;
            opener = active && active !== document.body ? active : (pressed || document.body);
            open.querySelector('.alert-dialog-actions > button')?.focus({ preventScroll: true });
        } else if (!open && opener) {
            const from = opener;
            opener = null;
            // A sheet the hint opened (the shortcuts sheet from its keyboard button) takes focus itself.
            const opened = [...document.querySelectorAll('.bottom-sheet.show, .bottom-sheet-premount')].some((s) => !s.contains(from));
            if (opened) return;
            const stop = from.isConnected && from.closest && from.closest('__STOPS__');
            if (stop) { stop.focus({ preventScroll: true }); return; }
            const inNav = from.closest('.web-app-nav, nav');
            const target = from.closest('.bottom-sheet.show')
                || (!inNav && from.closest('form, .web-form-panel, .panel-card, .settings-list'))
                || document.querySelector('.web-main');
            place(target);
        }
    }).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['data-state'] });
}
"#;

/// [`KEYBOARD_POINTER_JS`] with the card cursor's keys and the tags a key types into.
fn keyboard_pointer_js() -> String {
    let quoted = |items: &[&str]| {
        let list = items
            .iter()
            .map(|item| format!("'{item}'"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("[{list}]")
    };
    let keys: Vec<&str> = MOVE_KEYS
        .iter()
        .chain(KEYBOARD_POINTER_JUMPS.iter())
        .copied()
        .collect();
    KEYBOARD_POINTER_JS
        .replace("__KEYS__", &quoted(&keys))
        .replace("__TYPING__", &quoted(&components::keys::TYPING_TAGS))
}

/// [`HINT_FOCUS_JS`] with the deck cursor's stops filled in.
fn hint_focus_js() -> String {
    HINT_FOCUS_JS.replace("__STOPS__", components::deck_cursor::STOP_SELECTOR)
}

/// Where focus goes around every other dialog (a hint has its own,
/// [`HINT_FOCUS_JS`], and the leave guard's its own Stay), installed once. As one opens it takes focus on its
/// first field (Clone's name, its text selected), else its primary action (a non-danger
/// confirm, such as Share's Create link), else its Cancel or Close, else its first link, so a
/// danger dialog never starts on its danger button and a dialog of outbound links (Buy's
/// stores) never starts on one. As it closes, once it has faded out of the page, focus returns
/// to the element it was opened from, while that is still in the page and
/// nothing else took focus.
const DIALOG_FOCUS_JS: &str = r#"
if (!window.__zwipeDialogFocus) {
    window.__zwipeDialogFocus = true;
    let pressed = null;
    let opener = null;
    document.addEventListener('pointerdown', (e) => { pressed = e.target; }, true);
    const TEXT = 'input:not([type]), input[type="text"], input[type="search"], textarea';
    const FIRST = ['input:not([type="hidden"]):not([disabled]), textarea:not([disabled]), select:not([disabled])', '.alert-dialog-actions .alert-dialog-action:not([disabled])', '.alert-dialog-actions button.alert-dialog-cancel:not([disabled])', '.alert-dialog-actions a[href]'];
    new MutationObserver(() => {
        const open = document.querySelector('.alert-dialog[data-state="open"]');
        if (open && !open.matches('.leave-dialog') && !open.querySelector('.hint-body, .hint-line, .hint-bullets')) {
            if (opener) return;
            const active = document.activeElement;
            opener = active && active !== document.body ? active : (pressed || document.body);
            if (open.contains(active)) return;
            const target = FIRST.map((sel) => open.querySelector(sel)).find(Boolean);
            if (target) {
                target.focus({ preventScroll: true });
                // A prefilled text field (Clone's name) selects its text, so typing replaces it.
                if (target.matches(TEXT) && target.select) target.select();
            }
        } else if (!open && opener) {
            const from = opener;
            opener = null;
            // The closed dialog stays in the page, hidden, with focus on its button: that, or the
            // page, hands focus back. Another dialog open by now keeps it.
            if (!from.isConnected || from === document.body) return;
            const now = document.activeElement;
            const left = !now || now === document.body || !now.isConnected
                || !!(now.closest && now.closest('.alert-dialog:not([data-state="open"])'));
            if (left) from.focus({ preventScroll: true });
        }
    }).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['data-state'] });
}
"#;

/// What the screen's Back button does, which Esc does with nothing open: the
/// nav's back arrow sets it on a deck's Add, Remove and Edit, and leaves it
/// empty everywhere else.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EscBack(pub Signal<Option<Callback<()>>>);

/// The back-stack layer Esc leaves open, by its z-index while it is open: the
/// deck's Cards on a phone, a screen of its own rather than a sheet over one.
/// The Cards layer sets it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EscKeeps(pub Signal<Option<u32>>);

/// Whether Esc closes the top of a back stack `depth` layers deep: always,
/// unless that top is the layer [`EscKeeps`] holds at z-index `kept`.
fn closes_on_escape(kept: Option<u32>, depth: usize) -> bool {
    let Some(top) = depth.checked_sub(1) else {
        return false;
    };
    kept != Some(components::overlay_z(top))
}

/// The Back Esc runs after closing what it could: `back` when `closed` is
/// false, so Esc closes one layer at a time and goes back only from a bare
/// screen.
fn back_after_escape<T>(closed: bool, back: Option<T>) -> Option<T> {
    if closed { None } else { back }
}

/// The page-wide keys. While a dialog is open the kit's own listener runs
/// Escape and Enter, and the kit's theme sheet handles its arrows and
/// Enter, so this one steps aside. Otherwise Escape in a text field only
/// leaves the field, except a name field (`.match-field`: the card search's box, Quick add, a
/// filter picker) with its matches open, whose Escape closes them and keeps the text and the
/// cursor there; a second Escape leaves it with its text kept,
/// and in an open sheet any field with no matches open (the theme search, the Filter drawer's
/// Name contains, filled or not), whose Escape the kit's sheet takes to close; anywhere else it sends `true` to the root, which closes
/// the top overlay unless it is the deck's Cards layer ([`EscKeeps`]), or,
/// with nothing to close on a deck's Add, Remove or Edit, goes back as the
/// screen's Back button does. Enter with nothing focused submits the page's form when it has exactly
/// one, a form in a panel or the deck form around its panels, and no picker, sheet or modal is
/// open over it, as Enter in one of its fields does.
///
/// Escape is marked taken, so no later listener closes the same overlay
/// again. An open hint takes Escape for itself: the kit's listener closes it,
/// and the overlay under it stays. With a dialog open it is taken too: a help closing over a sheet
/// hands focus back to the sheet within the same key, and the kit's sheet
/// Esc would close the sheet as well. The root's send waits until the key's
/// dispatch is over, so a dialog the close opens (a picker asking before it
/// discards) draws after the kit's listener has passed on this same key and
/// doesn't take it as a dismiss. [`keys_js`] fills in the forms and modals.
const KEYS_JS: &str = r#"
document.addEventListener('keydown', (e) => {
    if (document.querySelector('.alert-dialog[data-state="open"]')) {
        if (e.key === 'Escape') e.preventDefault();
        return;
    }
    if (e.key === 'Escape' && document.querySelector('.hint-popover[data-state="open"]')) {
        e.preventDefault();
        return;
    }
    // An open hint sits at the end of the page, so Tab from the ? that opened it goes into the hint,
    // and Tab past the hint's last control comes back to the page after the ?.
    const hint = e.key === 'Tab' && document.querySelector('.hint-popover[data-state="open"]');
    if (hint) {
        const shown = (el) => el.getClientRects().length > 0;
        const stops = (root) => Array.from(root.querySelectorAll('a[href], button:not([disabled]), input:not([disabled]), select, textarea, [tabindex]:not([tabindex="-1"])')).filter(shown);
        const inHint = stops(hint);
        const at = document.activeElement;
        if (at && !hint.contains(at) && !e.shiftKey && at.matches('[aria-label="What is this?"]') && inHint.length) {
            e.preventDefault();
            window.__hintFrom = at;
            inHint[0].focus();
            return;
        }
        const from = window.__hintFrom;
        if (at && hint.contains(at) && from && from.isConnected) {
            const leaving = e.shiftKey ? at === inHint[0] : at === inHint[inHint.length - 1];
            if (leaving) {
                e.preventDefault();
                if (e.shiftKey) { from.focus(); return; }
                const page = stops(document).filter((el) => !hint.contains(el));
                const next = page[page.indexOf(from) + 1];
                (next || from).focus();
                return;
            }
        }
    }
    const focus = document.activeElement;
    const inField = focus && focus.closest('input, textarea, select, [contenteditable="true"]');
    if (e.key === 'Escape') {
        // A name field's first Escape closes its matches and keeps the cursor. Once they are shut,
        // Escape leaves the field with its text, or in a sheet goes on to the sheet.
        const nameField = inField && focus.matches('.match-field');
        let matches = inField && focus.parentElement && focus.parentElement.querySelector(':scope > .match-pane');
        for (let up = focus && focus.parentElement, depth = 0; nameField && !matches && up && depth < 4; up = up.parentElement, depth += 1) {
            if (up.querySelector('.match-pane, .card-search-results')) matches = up.querySelectorAll('input, textarea').length === 1;
        }
        if (inField && focus.closest('.bottom-sheet.show') && !matches) return;
        e.preventDefault();
        if (inField) {
            if (!focus.closest('.card-search') && !matches) focus.blur();
            return;
        }
        setTimeout(() => dioxus.send(true), 0);
        return;
    }
    const onControl = focus && (focus.tagName === 'BUTTON' || focus.tagName === 'A');
    if (e.key === 'Enter' && !e.isComposing && !onControl && !inField) {
        const forms = Array.from(document.querySelectorAll('__SUBMIT_FORMS__'))
            .filter((form) => form.offsetParent !== null);
        if (forms.length === 1 && !document.querySelector('__MODALS__')) {
            e.preventDefault();
            forms[0].requestSubmit();
        }
    }
}, true);
"#;

/// [`KEYS_JS`] with the forms Enter submits and the modals it waits behind, as the shortcuts
/// sheet lists them.
fn keys_js() -> String {
    KEYS_JS
        .replace("__SUBMIT_FORMS__", components::keys::SUBMIT_FORMS)
        .replace("__MODALS__", &components::keys::MODAL_SELECTORS.join(", "))
}

/// Holds back the browser's default for its quick find keys, `/` and Firefox's links-only `'`,
/// while focus sits outside a text field and no modifier is held, so the find bar never opens over
/// the app. The key still travels on to the app's own listeners, so `/` opens the filter wherever
/// it does.
const FIND_KEYS_JS: &str = r#"window.addEventListener('keydown', (e) => {
    if (e.key !== '/' && e.key !== "'") return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const focus = document.activeElement;
    if (focus && focus.closest && focus.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])')) return;
    e.preventDefault();
}, true);
"#;

/// Page Down, Page Up, Space, Shift+Space, End and Home for the screen's own scroll box, which the
/// browser scrolls only with the focus inside it. With the focus there the key stays the
/// browser's; from the bare page, the content or the nav this scrolls the topmost box shown.
///
/// It hears a key last, on the window as it bubbles, so a list that takes Home and End keeps them.
/// Space scrolls only with nothing focused but the page or its content, so it presses any control.
/// A press soon after another adds to where that one was headed. The scroll glides unless motion
/// is reduced or the key is held. [`scroll_keys_js`] fills in the boxes and what holds them back.
const SCROLL_KEYS_JS: &str = r#"let sent = { at: -1000 };
window.addEventListener('keydown', (e) => {
    const pages = { PageDown: 0.9, PageUp: -0.9, ' ': e.shiftKey ? -0.9 : 0.9, End: Infinity, Home: -Infinity }[e.key];
    if (!pages || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || (e.shiftKey && e.key !== ' ')) return;
    const focus = document.activeElement;
    const bare = !focus || focus === document.body || focus.id === 'content';
    if (!bare && (e.key === ' ' || focus.closest('__BOXES__, input, textarea, select, [contenteditable]:not([contenteditable="false"])'))) return;
    if (document.querySelector('__HELD_BY__')) return;
    const box = [...document.querySelectorAll('__BOXES__')]
        .filter((el) => el.getClientRects().length > 0 && !el.closest('[inert]') && el.scrollHeight > el.clientHeight).pop();
    if (!box) return;
    e.preventDefault();
    const from = sent.box === box && e.timeStamp - sent.at < 500 ? sent.top : box.scrollTop;
    const top = Math.max(0, Math.min(box.scrollHeight - box.clientHeight, from + pages * box.clientHeight));
    sent = { box, top, at: e.timeStamp };
    const still = e.repeat || matchMedia('(prefers-reduced-motion: reduce)').matches;
    box.scrollTo({ top, behavior: still ? 'instant' : 'smooth' });
});
"#;

/// [`SCROLL_KEYS_JS`] with the boxes a screen scrolls in and every open layer that keeps the keys
/// from the page: the modals, the popouts, a hint and a lifted card.
fn scroll_keys_js() -> String {
    let held_by = components::keys::MODAL_SELECTORS
        .iter()
        .chain(components::keys::OVERLAY_SELECTORS.iter())
        .copied()
        .chain([
            ".hint-popover[data-state=\"open\"]",
            ".image-preview-container",
        ])
        .collect::<Vec<_>>()
        .join(", ");
    SCROLL_KEYS_JS
        .replace("__BOXES__", PAGE_SCROLLERS)
        .replace("__HELD_BY__", &held_by)
}

/// The themed element every screen sits in. A picked theme eases over it.
#[component]
fn ThemeShell(children: Element) -> Element {
    components::use_theme_ease(".app-shell");
    let class = use_context::<Signal<ThemeConfig>>().read().css_class();
    let game_colors = components::game_colors_class(use_context::<Signal<GameColors>>()());
    let session = try_use_context::<Signal<Option<Session>>>();
    let foil = components::foil_effect_class(
        session
            .and_then(|s| s.read().as_ref().map(|s| s.settings.foil_effect))
            .unwrap_or_default(),
    );
    rsx! {
        div { class: "app-shell {class} {game_colors} {foil}",
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One Esc closes the help and leaves the sheet under it open.
    #[test]
    fn esc_that_closes_a_help_over_a_sheet_leaves_the_sheet_open() {
        // The help closes and hands focus back to the sheet within the same key, so the kit's
        // sheet Esc, which skips a taken key, would otherwise close the sheet too.
        let guard = KEYS_JS
            .split("if (document.querySelector('.alert-dialog[data-state=\"open\"]')) {")
            .nth(1)
            .and_then(|rest| rest.split("return;").next())
            .unwrap_or_default();
        assert!(
            guard.contains("if (e.key === 'Escape') e.preventDefault();"),
            "with a dialog open, Escape is marked taken before the root steps aside: {KEYS_JS}"
        );
    }

    /// Unfocused Enter reaches Create and Edit deck, whose form holds its panels.
    #[test]
    fn enter_with_nothing_focused_finds_the_deck_form_around_its_panels() {
        let js = keys_js();
        assert!(
            js.contains(
                "document.querySelectorAll('.web-form-panel form, form:has(.web-form-panel)')"
            ),
            "a form in a panel and a form around panels: {js}"
        );
    }

    /// Unfocused Enter never submits the deck form under a phone-width picker.
    #[test]
    fn enter_with_nothing_focused_waits_while_any_picker_or_sheet_is_open() {
        // A phone-width picker is a screen over the deck form, which stays laid out behind it.
        let js = keys_js();
        let guard = js
            .split("if (forms.length === 1 && !document.querySelector('")
            .nth(1)
            .and_then(|rest| rest.split("')) {").next())
            .unwrap_or_default();
        for modal in [
            ".alert-dialog[data-state=\"open\"]",
            ".bottom-sheet.show",
            ".screen.web-large-modal",
            ".swipe-select-screen.show",
        ] {
            assert!(guard.contains(modal), "{modal}: {js}");
        }
    }

    #[test]
    fn esc_closes_the_menu_and_the_image_preview_but_leaves_the_cards_layer() {
        let cards = Some(components::overlay_z(0));
        assert!(
            !closes_on_escape(cards, 1),
            "the Cards layer alone on the stack stays"
        );
        assert!(
            closes_on_escape(cards, 2),
            "the phone menu or a card's image preview over the Cards layer closes"
        );
        assert!(
            closes_on_escape(None, 1),
            "the phone menu or the image preview with no Cards layer closes"
        );
        assert!(
            closes_on_escape(Some(components::overlay_z(1)), 3),
            "a layer over the Cards layer, which sits second, closes"
        );
        assert!(!closes_on_escape(None, 0), "nothing to close");
    }

    #[test]
    fn esc_goes_back_only_when_nothing_closed() {
        assert_eq!(
            back_after_escape(/* closed */ true, Some(1)),
            None,
            "an overlay closed"
        );
        assert_eq!(
            back_after_escape(false, Some(1)),
            Some(1),
            "nothing was open"
        );
        assert_eq!(
            back_after_escape::<u8>(false, None),
            None,
            "a screen with no Back"
        );
    }

    /// / and ' never open Firefox's find bar over the app.
    #[test]
    fn the_browser_s_quick_find_keys_never_open_its_find_bar_outside_a_text_field() {
        assert!(
            FIND_KEYS_JS.starts_with("window.addEventListener('keydown',"),
            "on window, ahead of every document listener: {FIND_KEYS_JS}"
        );
        assert!(
            FIND_KEYS_JS.trim_end().ends_with("}, true);"),
            "in the capture phase: {FIND_KEYS_JS}"
        );
        for key in ["'/'", "\"'\""] {
            assert!(FIND_KEYS_JS.contains(key), "{key}: {FIND_KEYS_JS}");
        }
        assert!(
            FIND_KEYS_JS.contains("e.ctrlKey || e.metaKey || e.altKey"),
            "a combo keeps the browser's default: {FIND_KEYS_JS}"
        );
        assert!(
            FIND_KEYS_JS.contains(
                "input, textarea, select, [contenteditable]:not([contenteditable=\"false\"])"
            ),
            "a text field still types the key: {FIND_KEYS_JS}"
        );
        assert!(
            !FIND_KEYS_JS.contains("stopPropagation")
                && !FIND_KEYS_JS.contains("stopImmediatePropagation"),
            "the app's own listeners still hear the key: {FIND_KEYS_JS}"
        );
    }

    /// Page Down, Space, End and their opposites scroll a screen whose box has no focus in it.
    #[test]
    fn the_scrolling_keys_reach_the_screen_s_box_after_every_other_listener_passed() {
        let js = scroll_keys_js();
        assert!(!js.contains("__"), "every blank is filled in: {js}");
        for key in ["PageDown", "PageUp", "' '", "End", "Home"] {
            assert!(js.contains(&format!("{key}: ")), "{key}: {js}");
        }
        assert!(
            js.contains("window.addEventListener('keydown',") && js.trim_end().ends_with("\n});"),
            "on window as the key bubbles, behind every document listener: {js}"
        );
        for passed in [
            "e.defaultPrevented",
            "e.ctrlKey || e.altKey || e.metaKey",
            "!bare && (e.key === ' ' ||",
            "input, textarea, select, [contenteditable]:not([contenteditable=\"false\"])",
            "(prefers-reduced-motion: reduce)",
        ] {
            assert!(js.contains(passed), "{passed}: {js}");
        }
        let held_by = js
            .split("if (document.querySelector('")
            .nth(1)
            .and_then(|rest| rest.split("')) return;").next())
            .unwrap_or_default();
        for layer in [
            ".alert-dialog[data-state=\"open\"]",
            ".bottom-sheet.show",
            ".popout.popout-placed:not(.popout-closing)",
            ".hint-popover[data-state=\"open\"]",
            ".image-preview-container",
            ".screen.web-large-modal",
            ".swipe-select-screen.show",
        ] {
            assert!(held_by.contains(layer), "{layer}: {js}");
        }
    }

    /// A closed dialog left in the page hands focus back instead of keeping it.
    #[test]
    fn a_closed_dialog_hands_focus_back_to_its_opener_though_it_stays_in_the_page() {
        assert!(
            DIALOG_FOCUS_JS.contains("now.closest('.alert-dialog:not([data-state=\"open\"])')"),
            "focus left in the closed dialog goes back to the opener: {DIALOG_FOCUS_JS}"
        );
    }

    /// A page scrolling under a still mouse never lifts, reveals or previews cards.
    #[test]
    fn every_card_cursor_key_starts_keyboard_mode_and_only_a_real_mouse_move_ends_it() {
        let script = keyboard_pointer_js();
        for key in MOVE_KEYS.iter().chain(KEYBOARD_POINTER_JUMPS.iter()) {
            assert!(script.contains(&format!("'{key}'")), "{key}: {script}");
        }
        assert!(
            !script.contains("__KEYS__") && !script.contains("__TYPING__"),
            "{script}"
        );
        // The move Chrome sends a still mouse when the page scrolls under it has no distance.
        assert!(
            script.contains("if (e.movementX || e.movementY) mouse();"),
            "{script}"
        );
        assert!(
            script.contains("root.classList.add('keyboard-nav');"),
            "{script}"
        );
    }

    /// A hint closed with Esc keeps the deck cursor's focus.
    #[test]
    fn a_closing_hint_hands_focus_back_to_the_card_the_cursor_held() {
        let script = hint_focus_js();
        assert!(
            script.contains(components::deck_cursor::STOP_SELECTOR),
            "{script}"
        );
        assert!(
            script.contains("const stop = from.isConnected && from.closest && from.closest("),
            "{script}"
        );
        assert!(!script.contains("__STOPS__"), "{script}");
    }
}
