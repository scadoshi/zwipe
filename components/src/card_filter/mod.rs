//! The card filter: the shared side drawer at every width, opened from the
//! host's funnel.
//!
//! The panel edits a draft over the host's applied filter (zwipe-ui's
//! [`FilterDraft`]) and hands it back from the checkmark in its dock, where
//! the undo icon stages the default. The sheet closes from its title bar's
//! ×, a backdrop tap, Esc or a drag right, dropping the edits with `Filter
//! unchanged`; leaving the screen with edits drops them the same way, since
//! the host's filter never saw them.
//!
//! The host hands in what it owns: the catalog lists and a way to fetch the
//! ones a source needs, a way to raise toasts, and the optional chrome (the
//! title bar's `?`, the Oracle tags info button, a hint on the first section
//! opened, a hint dialog and the oracle tag dictionary). No fetch happens
//! here.
//!
//! ```ignore
//! CardFilterPanel {
//!     open: filter_open,
//!     filter,                        // the host's Signal<CardQueryBuilder>
//!     config: SheetConfig { show_format: true, ..SheetConfig::default() },
//!     on_apply: move |applied| { filter.set(applied); bump(); },
//!     catalog,                       // the host's Signal<Catalog>
//!     on_need: move |kinds| fetch(kinds),
//! }
//! ```

mod rows;

use dioxus::prelude::*;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::filter::draft::{ApplyOutcome, FilterDraft, SheetConfig};
use zwipe_ui::filter::picker::PickerField;
use zwipe_ui::filter::sections::Section;
use zwipe_ui::stores::catalog::{Catalog, Kind};
use zwipe_ui::toast::{Toast, ToastKind};

pub(crate) use self::rows::BOOK;
use self::rows::{PendingNumber, SectionRows, bump};

/// The sheet's header.
const TITLE: &str = "Filter";

/// The dock button that hands the draft to the host.
const APPLY: &str = "Apply";

/// The dock button that stages the host's default filter.
const RESET: &str = "Reset";
use crate::icons::{CHECK, ERASER};
use crate::keys::SHEET_ENTER_OR_CLOSE;
use crate::{DockAction, DrawerSheet, IconButton, SheetDim, use_overlay_back};

/// The attribute of the name field `/` focuses, the Text section's "Name contains" box.
const NAME_FIELD: &str = "data-filter-name";

/// How long `/` keeps trying to focus the name field, in milliseconds: past the sheet's entry,
/// which focuses its close button within its first second unless focus is already in the sheet.
const NAME_FOCUS_MS: u32 = 1500;

/// Focuses the open filter's name field ([`NAME_FIELD`]) with its text selected, trying each frame
/// until the field holds focus or [`NAME_FOCUS_MS`] pass. A focus call can land while the sheet is
/// still hidden and not take, so finding the field is not enough. Focus the user moves to anything
/// else in the sheet, past its close button, ends the tries.
fn focus_name_js() -> String {
    format!(
        "(() => {{ const until = Date.now() + {NAME_FOCUS_MS}; const step = () => {{ const sheet = document.querySelector('.bottom-sheet.show.card-filter-sheet'); const el = sheet && sheet.querySelector('input[{NAME_FIELD}]'); const a = document.activeElement; if (sheet && a && a !== sheet && sheet.contains(a) && a !== el && !a.classList.contains('sheet-close')) return; if (el) {{ el.focus({{ preventScroll: true }}); if (document.activeElement === el) {{ if (el.select) el.select(); return; }} }} if (Date.now() < until) requestAnimationFrame(step); }}; step(); }})()"
    )
}

/// Whether the next filter panel to open opens at its Text section with the name field focused
/// ([`open_at_name`]).
static NAME_ON_OPEN: GlobalSignal<bool> = Signal::global(|| false);

/// Opens the filter panel `open` drives at its Text section with the name field focused, for `/`.
/// A panel already open stays as it is.
pub fn open_at_name(mut open: Signal<bool>) {
    if *open.peek() {
        return;
    }
    *NAME_ON_OPEN.write() = true;
    open.set(true);
}

/// What the panel hands the host's dictionary, which stays mounted: whether
/// it is open, and where a tag the user picks in it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DictionarySlot {
    /// Open while the dictionary shows; the dictionary closes by setting it
    /// false.
    pub open: Signal<bool>,
    /// Takes the slug of the tag the user picks.
    pub on_use: Callback<String>,
}

/// The filter panel. `filter` is the host's applied filter; `on_apply` takes
/// the committed draft. `catalog` holds the lists the pickers search, and
/// `on_need` fetches the kinds the source needs each time the panel opens.
/// Reset stages the host's default without a toast: the sheet's fields show it.
///
/// The rest is optional chrome: `on_toast` raises the panel's toasts (none
/// show without it), `on_hint` puts a `?` in the title bar,
/// `on_first_open` runs the first time a section opens, `oracle_tags_info`
/// sits in the Roles and tags trigger, `hint` is drawn after the sheet, and
/// `dictionary` draws the oracle tag dictionary the `Browse` chips open
/// (no chip shows without it).
#[component]
pub fn CardFilterPanel(
    open: Signal<bool>,
    filter: ReadSignal<CardQueryBuilder>,
    config: SheetConfig,
    on_apply: EventHandler<CardQueryBuilder>,
    catalog: ReadSignal<Catalog>,
    on_need: EventHandler<&'static [Kind]>,
    #[props(default)] on_toast: Option<EventHandler<Toast>>,
    #[props(default)] on_hint: Option<EventHandler<()>>,
    #[props(default)] on_first_open: Option<EventHandler<()>>,
    #[props(default)] oracle_tags_info: Option<Element>,
    #[props(default)] hint: Option<Element>,
    #[props(default)] dictionary: Option<Callback<DictionarySlot, Element>>,
) -> Element {
    let layer = use_overlay_back(open);
    let pending = PendingNumber::provide();

    // The host's config as it stands: props reach the effects below only
    // through a signal, so a host that changes it (Add's source, its deck
    // loading) opens the next draft with the new one.
    let mut current_config = use_signal(|| config.clone());
    use_effect(use_reactive!(|config| {
        if *current_config.peek() != config {
            current_config.set(config);
        }
    }));
    let mut draft = use_signal(|| FilterDraft::new(&filter.peek(), current_config.peek().clone()));
    // Whether `draft` belongs to an opening.
    let mut armed = use_signal(|| false);
    let epoch = use_signal(|| 0u32);
    let mut open_section: Signal<Option<Section>> = use_signal(|| None);
    // The section whose rows stay mounted while it eases shut.
    let closing: Signal<Option<Section>> = use_signal(|| None);
    // Opens `next` (or none), keeping the section it replaces drawn while it
    // closes, so the collapse eases its rows away instead of dropping them.
    let mut set_open = move |next: Option<Section>| {
        let before = *open_section.peek();
        if let Some(prev) = before.filter(|prev| Some(*prev) != next) {
            keep_while_closing(closing, prev);
        }
        open_section.set(next);
    };
    let mut first_fired = use_signal(|| false);
    let mut dict_open = use_signal(|| false);
    let mut dict_field: Signal<Option<PickerField>> = use_signal(|| None);

    let mut reseed_for_open = move |applied: &CardQueryBuilder| {
        draft.set(FilterDraft::new(applied, current_config.peek().clone()));
        bump(epoch);
    };

    // Opening and closing. A close that was not Apply drops the edits with
    // `Filter unchanged`.
    use_effect(move || {
        let live = open();
        if live && !*armed.peek() {
            armed.set(true);
            reseed_for_open(&filter.peek());
            if catalog.peek().any_public_failed() {
                raise(
                    on_toast,
                    Toast::normal(ToastKind::Warning, "Filter lists didn't load, trying again"),
                );
            }
            on_need.call(current_config.peek().sources.needs());
            if *NAME_ON_OPEN.peek() {
                *NAME_ON_OPEN.write() = false;
                set_open(Some(Section::Text));
                document::eval(&focus_name_js());
            }
        } else if !live && *armed.peek() {
            armed.set(false);
            pending.discard();
            let dropped = draft.peek().back();
            if let Some(t) = dropped {
                raise(on_toast, t);
            }
            set_open(None);
        }
    });

    // The host changed its filter while the sheet is open (Synergy, a
    // source switch): an untouched draft follows it; an edited one keeps
    // its edits over the new filter, with the host's synergy.
    use_effect(move || {
        let applied = filter();
        if !*armed.peek() {
            return;
        }
        let old = draft.peek().clone();
        if old.unchanged() {
            let mut next = FilterDraft::new(&applied, current_config.peek().clone());
            next.keep_bad_numbers(&old);
            draft.set(next);
            bump(epoch);
            return;
        }
        let mut next = FilterDraft::new(&applied, current_config.peek().clone());
        next.keep_bad_numbers(&old);
        next.draft = old.draft;
        next.draft.set_synergy(applied.synergy());
        next.modes = old.modes;
        draft.set(next);
    });

    let mut apply_outcome = move |outcome: ApplyOutcome| match outcome {
        ApplyOutcome::Disabled => {}
        ApplyOutcome::BadNumber => {
            draft.write().mark_numbers();
            let shown = *open_section.peek();
            let has_bad = |section: &Section| draft.peek().has_bad_number_in(*section);
            if !shown.as_ref().is_some_and(has_bad) {
                set_open(Section::ALL.into_iter().find(has_bad));
                document::eval(OPEN_SECTION_SCROLL_JS);
            }
            document::eval(SHOW_BAD_NUMBER_JS);
        }
        ApplyOutcome::Refused(t) => raise(on_toast, t),
        // The screen shows the filtered result and the filter button's badge, so no toast does.
        ApplyOutcome::Applied {
            filter: applied, ..
        } => {
            let applied = *applied;
            let config = draft.peek().config.clone();
            draft.set(FilterDraft::new(&applied, config));
            bump(epoch);
            on_apply.call(applied);
            armed.set(false);
            set_open(None);
            open.set(false);
        }
    };

    let mut apply = move || {
        pending.flush();
        let outcome = draft.peek().apply();
        apply_outcome(outcome);
    };

    let mut reset = move || {
        pending.discard();
        draft.write().reset();
        bump(epoch);
    };

    let mut toggle_section = move |section: Section| {
        if open_section.peek().as_ref() == Some(&section) {
            set_open(None);
            document::eval(OPEN_SECTION_SCROLL_JS);
            return;
        }
        set_open(Some(section));
        if !*first_fired.peek() {
            first_fired.set(true);
            if let Some(handler) = on_first_open {
                handler.call(());
            }
        }
        document::eval(OPEN_SECTION_SCROLL_JS);
    };

    let on_use = use_callback(move |slug: String| {
        let Some(field) = *dict_field.peek() else {
            return;
        };
        let t = draft.write().adopt_oracle_tag(field, &slug);
        bump(epoch);
        raise(on_toast, t);
    });
    let on_dictionary = dictionary.map(|_| {
        EventHandler::new(move |field: PickerField| {
            dict_field.set(Some(field));
            dict_open.set(true);
        })
    });

    // A number still settling counts as an edit, so Apply is live to flush it.
    // So does text that isn't a number, for Apply to point at it.
    let unchanged =
        draft.read().unchanged() && !draft.read().has_bad_number() && !pending.is_waiting();
    // Reset is off while it has nothing to undo, so it never looks dead to a press.
    let at_default = draft.read().at_default() && !pending.is_waiting();
    let show_format = config.show_format;
    let sources = config.sources;
    let body = rsx! {
        div { class: "accordion card-filter-accordion", id: "filter-accordion",
            for section in Section::ALL.into_iter().filter(|section| section.is_shown(show_format)) {
                {
                    let is_open = open_section() == Some(section);
                    let active = section.is_active(&draft.read().draft, show_format);
                    let clear_class: &'static str = if active { "section-clear" } else { "section-clear section-clear-held" };
                    let info = if section == Section::RolesTags { oracle_tags_info.clone() } else { None };
                    let has_key = info.is_some();
                    rsx! {
                        div {
                            key: "{section:?}",
                            class: "accordion-item",
                            id: section_id(section),
                            "data-open": "{is_open}",
                            div {
                                class: "accordion-trigger",
                                role: "button",
                                tabindex: "0",
                                "aria-expanded": "{is_open}",
                                onclick: move |e: Event<MouseData>| {
                                    if !has_key && !active {
                                        toggle_section(section);
                                        return;
                                    }
                                    // A tap on the row's ? or eraser that WebKit hands to the row
                                    // itself presses that button and leaves the section as it is.
                                    let at = e.client_coordinates();
                                    let js = ROW_BUTTON_HIT_JS
                                        .replace("__ID__", &section_id(section))
                                        .replace("__X__", &at.x.to_string())
                                        .replace("__Y__", &at.y.to_string());
                                    spawn(async move {
                                        let on_key = document::eval(&js).join::<bool>().await.unwrap_or(false);
                                        if !on_key {
                                            toggle_section(section);
                                        }
                                    });
                                },
                                onkeydown: move |e: Event<KeyboardData>| {
                                    if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                                        e.prevent_default();
                                        toggle_section(section);
                                    }
                                },
                                // The caret leads as the fold's mark; the name follows.
                                svg {
                                    class: "accordion-expand-icon",
                                    view_box: "0 0 24 24",
                                    xmlns: "http://www.w3.org/2000/svg",
                                    "aria-hidden": "true",
                                    polyline { points: "6 9 12 15 18 9" }
                                }
                                span { class: "accordion-trigger-name", "{section.title()}" }
                                // The host's key opens its own hint; its press and keys
                                // stay with it, so it never folds the section.
                                if let Some(info) = info {
                                    span {
                                        class: "accordion-trigger-key",
                                        onclick: move |e| e.stop_propagation(),
                                        onkeydown: move |e| stop_press_keys(&e),
                                        {info}
                                    }
                                }
                                // The eraser clears the section. Its press and keys stay
                                // with it, so it never folds the section. It stays in place,
                                // hidden while the section holds nothing, so it fades both
                                // in and out.
                                span {
                                    class: clear_class,
                                    onclick: move |e| e.stop_propagation(),
                                    onkeydown: move |e| stop_press_keys(&e),
                                    IconButton {
                                        label: format!("Clear {}", section.title().to_lowercase()),
                                        path: ERASER,
                                        onclick: move |_| {
                                            if active {
                                                draft.write().clear_section(section);
                                                bump(epoch);
                                                // The eraser hides once the section is empty, so
                                                // focus moves to the section's row.
                                                document::eval(&FOCUS_ROW_JS.replace("__ID__", &section_id(section)));
                                            }
                                        },
                                    }
                                }
                            }
                            div { class: "accordion-content", "data-open": "{is_open}",
                                div {
                                    if is_open || closing() == Some(section) {
                                        SectionRows {
                                            section,
                                            show_format,
                                            draft,
                                            epoch,
                                            sources: sources.clone(),
                                            catalog,
                                            on_toast,
                                            on_dictionary,
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    // Reset and Apply float at the panel's bottom right, as in the app.
    let dock = rsx! {
        DockAction { label: RESET, icon: ERASER, disabled: at_default, onclick: move |()| reset() }
        DockAction {
            label: APPLY,
            icon: CHECK,
            disabled: unchanged,
            class: SHEET_ENTER_OR_CLOSE.to_owned(),
            onclick: move |()| apply(),
        }
    };

    rsx! {
        DrawerSheet {
            layer: layer(),
            dim: SheetDim::Always,
            open,
            title: TITLE,
            on_close: move |()| open.set(false),
            on_hint,
            class: "card-filter-sheet",
            dock,
            {body}
        }
        if let Some(hint) = hint {
            {hint}
        }
        // Mounted for good, so it slides in and out on `dict_open`.
        if let Some(dictionary) = dictionary {
            {
                dictionary.call(DictionarySlot { open: dict_open, on_use })
            }
        }
    }
}

/// Hands `t` to the host's toasts, if it has any.
fn raise(on_toast: Option<EventHandler<Toast>>, t: Toast) {
    if let Some(handler) = on_toast {
        handler.call(t);
    }
}

/// Keeps Enter and Space on a button inside a section's header, so pressing it never folds the
/// section; every other key goes on to the page.
fn stop_press_keys(e: &Event<KeyboardData>) {
    if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
        e.stop_propagation();
    }
}

/// Clicks the `?` or the shown eraser in section `__ID__`'s row when the point (`__X__`, `__Y__`)
/// falls in its hit area (44px tall, 4px past each side), and says whether it did.
const ROW_BUTTON_HIT_JS: &str = "const x = __X__, y = __Y__; const bs = document.querySelectorAll('#__ID__ .accordion-trigger-key button, #__ID__ .accordion-trigger > .section-clear:not(.section-clear-held) button'); for (const b of bs) { const r = b.getBoundingClientRect(); const cy = (r.top + r.bottom) / 2; if (x >= r.left - 4 && x <= r.right + 4 && y >= cy - 22 && y <= cy + 22) { b.click(); return true; } } return false;";

/// Focuses section `__ID__`'s row without scrolling the drawer.
const FOCUS_ROW_JS: &str =
    "document.querySelector('#__ID__ .accordion-trigger')?.focus({ preventScroll: true });";

/// The element id of a section's accordion item.
fn section_id(section: Section) -> String {
    format!("filter-section-{section:?}")
}

/// Brings the filter's open section to the top of its sheet, as the app does, where the first
/// section sits unscrolled, so it keeps the gap under the sheet's header; the frame after the
/// tap draws it and before its rows show (they fade in from 80 ms, `filter.css`), so nothing ever
/// moves under the pointer. One section opens at a time, and the one that closes for it shuts at
/// once, so this is the tap's only layout change. The scroll is instant and runs once. A section
/// near the sheet's end could not reach the top until its height had eased open, so the accordion
/// takes a bottom pad of one sheet's height for the jump, trimmed once the ease ends (220 ms) to
/// exactly the room the position still needs. With no section open the pad goes, and the scroll
/// is held inside what is left for the close's 300 ms, because `WebKit` leaves a scroller where it
/// was when its content shrinks, which draws the rows above the sheet's header.
pub const OPEN_SECTION_SCROLL_JS: &str = "(() => { const acc = document.getElementById('filter-accordion'); if (!acc) return; const box = (n) => { for (let p = n.parentElement; p; p = p.parentElement) { const o = getComputedStyle(p).overflowY; if (o === 'auto' || o === 'scroll') return p; } return document.scrollingElement; }; requestAnimationFrame(() => { const el = acc.querySelector('.accordion-item[data-open=\"true\"]'); const sc = box(acc); if (!el) { acc.style.paddingBottom = ''; const clamp = () => { const max = Math.max(0, sc.scrollHeight - sc.clientHeight); if (sc.scrollTop > max) sc.scrollTop = max; }; const end = performance.now() + 360; const tick = () => { clamp(); if (performance.now() < end) requestAnimationFrame(tick); }; tick(); return; } const first = acc.querySelector('.accordion-item'); const top = sc === document.scrollingElement ? 0 : sc.getBoundingClientRect().top; el.style.scrollMarginTop = Math.max(0, first.getBoundingClientRect().top - top + sc.scrollTop) + 'px'; acc.style.paddingBottom = sc.clientHeight + 'px'; el.scrollIntoView({ behavior: 'instant', block: 'start' }); setTimeout(() => { const pad = parseFloat(acc.style.paddingBottom) || 0; const slack = sc.scrollHeight - sc.scrollTop - sc.clientHeight; acc.style.paddingBottom = Math.max(0, pad - slack) + 'px'; }, 220); }); })()";

/// Scrolls the first red number line into view once its section has eased open, clear of the
/// buttons over the sheet's bottom. A line already in view stays put.
const SHOW_BAD_NUMBER_JS: &str = "setTimeout(() => { const line = document.querySelector('#filter-accordion .accordion-item[data-open=\"true\"] .message-error'); if (!line) return; line.style.scrollMarginBlock = '96px'; line.scrollIntoView({ behavior: 'smooth', block: 'nearest' }); }, 340);";

/// How long a section takes to ease shut, in milliseconds: the accordion's
/// 300ms collapse.
const SECTION_CLOSE_MS: u32 = 300;

/// Keeps `section`'s rows drawn for its collapse, unless another section
/// starts closing meanwhile.
fn keep_while_closing(mut closing: Signal<Option<Section>>, section: Section) {
    closing.set(Some(section));
    spawn(async move {
        crate::sleep::sleep_ms(SECTION_CLOSE_MS).await;
        if *closing.peek() == Some(section) {
            closing.set(None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards the shipped bug where `/` left focus on the sheet's close button: the script must
    /// confirm `document.activeElement` is the name field before it stops retrying.
    #[test]
    fn slash_focuses_the_name_field_of_the_open_filter_alone() {
        let js = focus_name_js();
        assert!(
            js.contains(".bottom-sheet.show.card-filter-sheet")
                && js.contains(&format!("input[{NAME_FIELD}]")),
            "{js}"
        );
        assert!(js.contains("if (document.activeElement === el)"), "{js}");
    }
}
