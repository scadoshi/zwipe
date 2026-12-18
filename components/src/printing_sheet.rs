//! The printing sheet: every printing of a card, one at a time, to pick one or only to look.
//!
//! The printings are the cover flow: the selected one large in the middle and up to ten on each
//! side stacked behind it, moved by the step buttons, a sideways scroll, a drag or swipe, or a tap
//! on a side card. From the kit's modal width it fills a large modal, with Enter, a click on the
//! middle card or `Save` picking it. Below that width it is the shared side drawer, Enter saving.
//! Under the flow both forms show which printing it is as a card's details read
//! ([`PrintingInfo`]): its set, then its number and artist, then its prices. Either form takes
//! focus as it opens, so the arrow keys, `h`, `l` and Enter work at once, and hands focus back as
//! it closes. It closes from its title bar's ×, a backdrop tap, a drag toward its edge or Esc.
//!
//! The details are read-only; what a press does sits in the sheet's row of docks
//! ([`PrintingDock`]): the step buttons with the printing's place between them, then on a sheet
//! that picks a deck entry's copy ([`PickedCopy`]) the Foil and Etched toggles of the printing in
//! view, one choice with nonfoil as both off, each where the printing can switch to it. The chosen
//! finish carries across printings that are sold in it, the prices follow it, and the middle card
//! shines only when the copy is foil.
//!
//! Components never call the API. The host provides a [`PrintingsSource`]: the printings it has
//! fetched, by the card's Oracle id, and a callback that fetches them. Without a source the sheet
//! shows nothing.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::card::finish::Finish;
use zwipe_ui::card::info;
use zwipe_ui::screens::printing_sheet as model;
use zwipe_ui::shortcuts::{self, FlowKey};

use crate::badge_ease::use_badge_ease;
use crate::card_details::FactsChips;
use crate::dock_count::DockButtonGhost;
use crate::finish_toggle::FinishToggle;
use crate::icons::{ARROW_LEFT, ARROW_RIGHT, CHECK, DockIcon};
use crate::keys::{ShortcutsList, use_offer_shortcuts, use_sheet_focus_handing_back};
use crate::media::{KIT_MODAL_PX, use_min_width};
use crate::printing_face::{
    FaceTurn, PrintingFace, PrintingFaceButton, use_opening_face, use_printing_face,
};
use crate::{
    CoverFlow, DrawerSheet, FlowMelds, IMAGE_ICON, IMAGE_LABEL, LoadFailed, SetLabel, SheetFrame,
    SheetWide, use_overlay_back_action,
};

/// The copy a Printings sheet picks for a deck entry: a printing, and the finish of the copy.
#[derive(Debug, Clone, PartialEq)]
pub struct PickedCopy {
    /// The printing picked.
    pub card: Card,
    /// The copy's finish, one the printing is sold in.
    pub finish: CardFinish,
}

/// How far a card's printings have come.
#[derive(Debug, Clone, PartialEq)]
pub enum PrintingsFetch {
    /// On their way.
    Loading,
    /// Fetched, in the order the sheet shows them.
    Ready(Vec<Card>),
    /// The fetch failed; the sheet offers Retry.
    Failed,
}

/// The host's printings: each card's fetch by its Oracle id, and the callback that starts one,
/// which writes [`PrintingsFetch::Loading`] and then its outcome into `results`. The sheet asks
/// each time it opens and on Retry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintingsSource {
    /// Each card's printings asked for, by the card's Oracle id.
    pub results: Signal<HashMap<Uuid, PrintingsFetch>>,
    /// Fetches the printings of the card with this Oracle id.
    pub request: Callback<Uuid>,
}

/// The open drawer's body, which takes the keys below the kit's modal width.
/// Keeps the focus in the Printings sheet when the control holding it turns disabled (Foil on a
/// printing sold only nonfoil, an end's step arrow): the browser drops it to the page, so an
/// enabled button beside it in its dock takes it (the other step arrow), else the sheet's body,
/// and the arrow keys keep stepping. Installed once per page.
const KEEP_FOCUS_JS: &str = "(() => { if (window.__zwipePrintingFocus) return; window.__zwipePrintingFocus = true; new MutationObserver((records) => { const a = document.activeElement; if (a && a !== document.body && !a.disabled) return; for (const r of records) { const t = r.target; if (!(t instanceof Element) || !t.disabled) continue; const body = t.closest('.web-printing-body, .web-flow-body'); if (!body) continue; const dock = t.closest('.action-dock'); const next = dock && [...dock.querySelectorAll('button')].find((b) => b !== t && !b.disabled); (next || body).focus({ preventScroll: true }); return; } }).observe(document.body, { subtree: true, attributes: true, attributeFilter: ['disabled'] }); })();";

const NARROW_BODY: &str = ".bottom-sheet.web-printing-sheet.show .web-printing-body";

/// The open modal's body, which takes the keys from the kit's modal width on.
const WIDE_BODY: &str = ".web-flow-sheet.show .web-flow-body";

/// Focuses the open sheet's body after the next frame when focus has fallen to the page.
fn refocus_body_js() -> String {
    format!(
        "requestAnimationFrame(() => {{ const a = document.activeElement; if (a && a !== document.body && !a.disabled) return; document.querySelector('{NARROW_BODY}, {WIDE_BODY}')?.focus({{ preventScroll: true }}); }});"
    )
}

/// Either open form's body, whichever shows: a host whose lift opened from the sheet focuses it
/// again as the lift sets down, so the sheet's keys work at once.
pub const PRINTING_SHEET_BODY: &str =
    ".bottom-sheet.web-printing-sheet.show .web-printing-body, .web-flow-sheet.show .web-flow-body";

/// Where the sheet was opened from, which decides where focus goes back after a save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opener {
    /// A featured card in the deck head, a stop of the keyboard cursor.
    FeaturedCard,
    /// Anywhere else: a row, a stack card, a drawer's Printings button.
    Elsewhere,
}

/// Answers whether the sheet's opener is a featured card in the deck head: the element in focus
/// is one, or the keyboard cursor sits on one (`head:`) while a key moved last, for a sheet whose
/// own × took focus first.
const OPENER_IS_FEATURED_JS: &str = "const a = document.activeElement; const featured = !!(a && a.matches && a.matches('__HEAD__')) || (window.__zwipeDeckInput === 'key' && String(window.__zwipeDeckCursor || '').startsWith('head:')); dioxus.send(featured);";

/// [`OPENER_IS_FEATURED_JS`] with the featured cards' selector filled in.
fn opener_is_featured_js() -> String {
    OPENER_IS_FEATURED_JS.replace("__HEAD__", crate::deck_cursor::HEAD_SELECTOR)
}

/// Where focus goes after a save draws the card with Scryfall id `id` anew, in order: the
/// featured card in its new printing when the sheet opened from a featured card, then its
/// Printings button in its row or in a details drawer showing it, else the card itself, a List
/// row's line or a stack card, where its row is shut or it is in Stacks.
fn handback_selectors(id: Uuid, opener: Opener) -> Vec<String> {
    let action = crate::data_action::PRINTINGS;
    let featured = match opener {
        Opener::FeaturedCard => Some(format!(
            ".deck-head-card-image[data-row=\"{id}\"], .deck-featured-card[data-row=\"{id}\"]"
        )),
        Opener::Elsewhere => None,
    };
    featured
        .into_iter()
        .chain([
            format!(
                "[data-row=\"{id}\"] [data-action=\"{action}\"], [data-card=\"{id}\"] [data-action=\"{action}\"]"
            ),
            format!(
                ".web-deck-row[data-row=\"{id}\"] .card-row-compact, .card-stack-slot[data-row=\"{id}\"] .card-stack-card"
            ),
        ])
        .collect()
}

/// Which way a step through the printings goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// To the printing before.
    Back,
    /// To the printing after.
    Forward,
}

/// The printings of `card` from the [`PrintingsSource`] in context, opening on the one shown. With
/// an `on_save`, the sheet picks: Save (✓) hands it the showing printing and closes, and
/// leaving with a different printing showing calls `on_unchanged`. Without one it only browses: no
/// Save, and Enter does nothing.
///
/// Every printing shows `face`, the face `card`'s row is on, or where the host gives none the face
/// its details drawer handed over ([`PrintingsFace`](crate::PrintingsFace)), and its melded card
/// where the half is melded. The Flip or Meld button in Save's dock and `v` turn them all together
/// ([`PrintingFace`]); a pick is still the printing itself.
///
/// With an `on_image`, the dock has an Image button and `i` does the same: it hands the host the
/// printing in view, the face shown and, picking a copy, the finish it shines in, for the host to
/// lift up close ([`crate::CardLift`]) over the sheet, which stays on that printing.
///
/// With an `on_save_copy` in place of `on_save`, the sheet picks a deck entry's copy: `finish` is
/// the entry's, and the finish chips change it. A different finish on the printing it opened on
/// counts as a change, and the pick hands over the printing with the finish shown.
#[component]
pub fn PrintingSheet(
    card: Card,
    mut open: Signal<bool>,
    #[props(default)] on_save: Option<EventHandler<Card>>,
    #[props(default)] on_save_copy: Option<EventHandler<PickedCopy>>,
    #[props(default)] finish: Option<CardFinish>,
    #[props(default)] on_unchanged: Option<EventHandler<()>>,
    #[props(default)] face: Option<usize>,
    #[props(default)] on_image: Option<EventHandler<(ScryfallData, usize, Option<Finish>)>>,
) -> Element {
    let face = use_opening_face(face, open);
    let picks_copy = on_save_copy.is_some();
    let read_only = on_save.is_none() && !picks_copy;
    // The finish a chip picked since the sheet opened, else the copy's; each printing shows it
    // where it is sold in it.
    let mut picked = use_signal(|| None::<CardFinish>);
    let opened_finish = CardFinish::or_default_for(finish, &card.scryfall_data);
    let source = try_use_context::<PrintingsSource>();
    // From the kit's modal width on, the picker is the cover flow.
    let flow = use_min_width(KIT_MODAL_PX);
    // Retry bumps `attempt`, which asks again.
    let mut attempt = use_signal(|| 0u32);
    let mut index = use_signal(|| 0usize);
    let mut initial = use_signal(|| 0usize);
    // Whether `index` and `initial` sit on the shown printing of the latest fetch.
    let mut seeded = use_signal(|| false);
    let shown_id = card.scryfall_data.id;
    let oracle_id = card.scryfall_data.oracle_id;

    use_effect(move || {
        let _ = attempt();
        if !open() {
            return;
        }
        picked.set(None);
        let (Some(source), Some(oracle_id)) = (source, oracle_id) else {
            return;
        };
        seeded.set(false);
        source.request.call(oracle_id);
    });

    // The fetched printings open on the one shown.
    use_effect(move || {
        let (Some(source), Some(oracle_id)) = (source, oracle_id) else {
            return;
        };
        let results = source.results.read();
        let Some(PrintingsFetch::Ready(fetched)) = results.get(&oracle_id) else {
            return;
        };
        if *seeded.peek() {
            return;
        }
        let at = model::shown_printings(fetched, shown_id)
            .iter()
            .position(|p| p.scryfall_data.id == shown_id)
            .unwrap_or(0);
        index.set(at);
        initial.set(at);
        seeded.set(true);
    });

    let fetch = source
        .zip(oracle_id)
        .and_then(|(source, oracle_id)| source.results.read().get(&oracle_id).cloned());
    // Until the first fetch starts, the sheet ghosts as it does while one runs.
    let loading = source.is_some()
        && oracle_id.is_some()
        && matches!(fetch, None | Some(PrintingsFetch::Loading));
    let failed = matches!(fetch, Some(PrintingsFetch::Failed));
    let all = match fetch {
        Some(PrintingsFetch::Ready(fetched)) => model::shown_printings(&fetched, shown_id),
        _ => Vec::new(),
    };
    let count = all.len();
    let at = index();
    let visible = all.get(at).cloned();
    // The copy's finish carries only where the printing it is on offered a choice.
    let carried = picked().or_else(|| model::carried_finish(finish, &card.scryfall_data));
    let in_view = (visible.as_ref()).map(|c| model::CopyView::of(&c.scryfall_data, carried));
    let shown_finish = in_view.map(|c| c.finish);
    let copy = in_view.filter(|_| picks_copy);
    let changed = count > 0 && (at != initial() || copy.is_some_and(|c| c.finish != opened_finish));
    // The middle card shines as the copy is: a foil printing picked nonfoil stays matte.
    let flow_finish = copy.map(|c| c.shine);
    // Every printing in the flow shines as a copy in the chosen finish where it is sold in it.
    let flow_chosen = carried.filter(|_| picks_copy);
    let choose = use_callback(move |f: CardFinish| picked.set(Some(f)));
    let printing_face = use_printing_face(&card, face, open, &all);
    let turns = printing_face.turn != FaceTurn::None;
    let melds = printing_face.melds(&all);
    let shown_face = (printing_face.face)();
    // The printing in view lifted up close, on the face the sheet shows, without picking it.
    let liftable = visible
        .clone()
        .filter(|_| !loading && on_image.is_some())
        .filter(|c| {
            c.scryfall_data
                .primary_image_url(ImageSize::Large)
                .is_some()
        });
    let can_lift = liftable.is_some();
    let lift = use_callback(move |()| {
        if let (Some(on_image), Some(card)) = (on_image, liftable.clone()) {
            on_image.call((card.scryfall_data, shown_face, flow_finish));
        }
    });

    let leave = use_callback(move |(): ()| {
        if !read_only
            && changed
            && let Some(on_unchanged) = on_unchanged
        {
            on_unchanged.call(());
        }
        open.set(false);
    });

    let mut step = move |way: Step| {
        if count < 2 {
            return;
        }
        let next = if way == Step::Forward {
            at.saturating_add(1).min(count.saturating_sub(1))
        } else {
            at.saturating_sub(1)
        };
        index.set(next);
    };
    // Where the sheet opened from, read as it opens, before its body takes focus.
    let mut opener = use_signal(|| Opener::Elsewhere);
    use_effect(move || {
        if !open() {
            return;
        }
        spawn(async move {
            let mut asked = document::eval(&opener_is_featured_js());
            let featured = asked.recv::<bool>().await.unwrap_or(false);
            opener.set(if featured {
                Opener::FeaturedCard
            } else {
                Opener::Elsewhere
            });
        });
    });
    // Each form's body takes the keys as soon as it opens.
    let narrow_open = use_memo(move || open() && !flow());
    let narrow_focus = use_sheet_focus_handing_back(narrow_open.into(), NARROW_BODY);
    let narrow_layer = use_overlay_back_action(narrow_open.into(), leave);
    let wide_open = use_memo(move || open() && flow());
    let wide_focus = use_sheet_focus_handing_back(wide_open.into(), WIDE_BODY);
    // A finish toggle focused on one printing goes when the next can't switch finish, dropping
    // focus to the page; the open body takes it back, so the keys keep stepping.
    use_effect(move || {
        let _ = index();
        if *open.peek() {
            document::eval(&refocus_body_js());
        }
    });
    let visible_for_save = visible.clone();
    let save = use_callback(move |(): ()| {
        if read_only || !changed {
            return;
        }
        if let Some(picked) = visible_for_save.clone() {
            // The save draws the card again as the new printing, with a Printings button of its
            // own, which takes the focus.
            let reopen = handback_selectors(picked.scryfall_data.id, *opener.peek());
            narrow_focus.hand_back_to(reopen.clone());
            wide_focus.hand_back_to(reopen);
            if let (Some(on_save_copy), Some(copy)) = (on_save_copy, copy) {
                on_save_copy.call(PickedCopy {
                    card: picked,
                    finish: copy.finish,
                });
            } else if let Some(on_save) = on_save {
                on_save.call(picked);
            }
            open.set(false);
        }
    });

    let retry = use_callback(move |()| {
        let next = attempt.peek().wrapping_add(1);
        attempt.set(next);
    });

    let name = card.scryfall_data.name;
    let shortcuts = rsx! {
        if open() {
            PrintingsShortcuts { confirms: !read_only }
        }
    };
    if flow() {
        return rsx! {
            {shortcuts}
            CoverFlowSheet {
                name,
                open,
                printings: all,
                melds,
                printing_face,
                index,
                loading,
                failed,
                on_retry: retry,
                changed,
                read_only,
                on_leave: leave,
                on_select: save,
                can_lift,
                on_lift: lift,
                picks_copy,
                finish: shown_finish,
                flow_chosen,
                on_choose: choose,
            }
        };
    }

    use_hook(|| {
        document::eval(KEEP_FOCUS_JS);
    });
    rsx! {
        {shortcuts}
        // The drawer draws at its own layer, above a details drawer already open under it. The
        // body takes the arrow keys and Enter.
        DrawerSheet {
            layer: narrow_layer(),
            open,
            title: model::TITLE,
            on_close: move |()| leave.call(()),
            class: "web-printing-sheet",
            div {
                class: "web-printing-body",
                tabindex: "-1",
                onkeydown: move |e: Event<KeyboardData>| match flow_press(&e) {
                    Some(FlowKey::Back) => {
                        e.prevent_default();
                        step(Step::Back);
                    }
                    Some(FlowKey::Forward) => {
                        e.prevent_default();
                        step(Step::Forward);
                    }
                    // Enter saves as the ✓ button does. A held Enter that lands here after a
                    // step button it was pressing disables only repeats, and never picks.
                    Some(FlowKey::Select) => {
                        e.prevent_default();
                        if !e.data().is_auto_repeating() {
                            save.call(());
                        }
                    }
                    Some(FlowKey::Flip) => {
                        e.prevent_default();
                        printing_face.turn();
                    }
                    Some(FlowKey::Image) => {
                        e.prevent_default();
                        lift.call(());
                    }
                    None => {}
                },
                if failed {
                    LoadFailed { message: model::LOAD_FAILED, on_retry: retry }
                } else if loading || visible.is_some() {
                    CoverFlow { printings: all.clone(), index, loading, face: shown_face, finish: flow_chosen, melds }
                    // The printing's details, then the row of docks, both centered under the
                    // card. Save is grayed until a different printing shows.
                    div { class: "web-printing-foot",
                        if let Some(card) = visible.as_ref().filter(|_| !loading) {
                            PrintingInfo { card: card.clone(), finish: shown_finish }
                        } else {
                            PrintingInfoGhost {}
                        }
                        div { class: "web-printing-foot-row",
                            if loading {
                                PrintingDockGhost { class: "web-printing-actions", pick: !read_only }
                            } else {
                                PrintingDock {
                                    class: "web-printing-actions",
                                    steps: PrintingSteps { index, count },
                                    printing: visible,
                                    finish: FinishChoice::offered(picks_copy, shown_finish, choose),
                                    offered: model::sheet_toggles(&all),
                                    printing_face,
                                    turns,
                                    lift: can_lift.then_some(lift),
                                    pick: (!read_only).then_some(save),
                                    pick_label: model::SAVE,
                                    changed,
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The printings as a cover flow in the kit's modal: the one at `index`
/// large and centered, up to ten on each side behind it, every card gliding
/// to its new place as the selection moves, and the step buttons at the
/// bottom left step one printing. `on_select` picks the centered
/// printing; it does nothing while it is the one the sheet opened on, as
/// the `Save` button shows. `read_only` leaves out `Save`. The flow
/// draws `printings` as `printing_face` turns them, a meld half's onto its
/// melded card in `melds`, and its Flip or Meld button sits left of `Save`.
#[component]
fn CoverFlowSheet(
    // The card's name, which the screen reader label carries.
    name: String,
    open: Signal<bool>,
    printings: Vec<Card>,
    melds: FlowMelds,
    printing_face: PrintingFace,
    mut index: Signal<usize>,
    loading: bool,
    failed: bool,
    on_retry: Callback<()>,
    changed: bool,
    read_only: bool,
    on_leave: Callback<()>,
    on_select: Callback<()>,
    // Whether the centered printing can be lifted up close, which `on_lift` does.
    can_lift: bool,
    on_lift: Callback<()>,
    // Whether the sheet picks a copy, offering the finishes; `finish` is the centered printing's
    // copy, `flow_chosen` the finish every printing in the flow shines in where it is sold in it,
    // and `on_choose` takes a finish chip's press.
    picks_copy: bool,
    finish: Option<CardFinish>,
    flow_chosen: Option<CardFinish>,
    on_choose: Callback<CardFinish>,
) -> Element {
    let layer = use_overlay_back_action(open.into(), on_leave);
    // The wide flow is drawn here, not by the kit's sheet, so it installs the kit's sheet keys
    // itself: Tab goes round the flow's controls, never out to the page behind it.
    orangui::use_sheet_keys();
    let count = printings.len();
    let at = index().min(count.saturating_sub(1));
    let selected = printings.get(at).cloned();

    // The arrow keys step as the flow's buttons do.
    let mut step = move |way: Step| {
        let current = *index.peek();
        let next = if way == Step::Forward {
            current.saturating_add(1)
        } else {
            current.saturating_sub(1)
        };
        index.set(next.min(count.saturating_sub(1)));
    };
    use_hook(|| {
        document::eval(KEEP_FOCUS_JS);
    });
    rsx! {
        div { class: "web-flow",
            SheetFrame { wide: SheetWide::Modal,
                div {
                    class: if open() { "sheet-backdrop show" } else { "sheet-backdrop" },
                    style: layer().map(|z| format!("--overlay-z: {z};")),
                    onclick: move |_| on_leave.call(()),
                }
                div {
                    class: if open() { "bottom-sheet show web-flow-sheet" } else { "bottom-sheet web-flow-sheet" },
                    style: layer().map(|z| format!("--overlay-z: {z};")),
                    role: "dialog",
                    "aria-label": model::label(&name),
                    "aria-modal": "true",
                    div { class: "sheet-header", style: "position: relative;",
                        button {
                            class: "sheet-close",
                            "aria-label": "Close",
                            onclick: move |_| on_leave.call(()),
                            "\u{00d7}"
                        }
                        span { class: "sheet-title", {model::TITLE} }
                    }
                    div {
                        class: "sheet-content web-flow-body",
                        tabindex: "-1",
                        onkeydown: move |e: Event<KeyboardData>| match flow_press(&e) {
                            Some(FlowKey::Back) => {
                                e.prevent_default();
                                step(Step::Back);
                            }
                            Some(FlowKey::Forward) => {
                                e.prevent_default();
                                step(Step::Forward);
                            }
                            // Enter saves as the ✓ button does, as in the drawer.
                            Some(FlowKey::Select) => {
                                e.prevent_default();
                                if !e.data().is_auto_repeating() {
                                    on_select.call(());
                                }
                            }
                            Some(FlowKey::Flip) => {
                                e.prevent_default();
                                printing_face.turn();
                            }
                            Some(FlowKey::Image) => {
                                e.prevent_default();
                                on_lift.call(());
                            }
                            None => {}
                        },
                        if failed {
                            LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| on_retry.call(()) }
                        } else {
                            CoverFlow {
                                printings: printings.clone(),
                                melds,
                                index,
                                loading,
                                face: (printing_face.face)(),
                                finish: flow_chosen,
                                on_pick: (!read_only).then(|| EventHandler::new(move |()| on_select.call(()))),
                            }
                            if loading {
                                div { class: "web-flow-info",
                                    PrintingInfoGhost {}
                                    PrintingDockGhost { class: "web-printing-actions", pick: !read_only }
                                }
                            } else if let Some(card) = selected {
                                div { class: "web-flow-info",
                                    PrintingInfo { card: card.clone(), finish }
                                    PrintingDock {
                                        class: "web-printing-actions",
                                        steps: PrintingSteps { index, count },
                                        printing: card,
                                        finish: FinishChoice::offered(picks_copy, finish, on_choose),
                                        offered: model::sheet_toggles(&printings),
                                        printing_face,
                                        turns: printing_face.turn != FaceTurn::None,
                                        lift: can_lift.then_some(on_lift),
                                        pick: (!read_only).then_some(on_select),
                                        pick_label: model::SAVE,
                                        changed,
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Offers the Printings sheet's own keys to the shortcuts sheet while it is mounted, so Shift+H
/// over an open Printings lists them rather than the page's: Enter only where it saves
/// (`confirms`).
#[component]
fn PrintingsShortcuts(confirms: bool) -> Element {
    use_offer_shortcuts(ShortcutsList {
        groups: shortcuts::printings_groups(confirms),
        note: None,
        claims_steps: false,
    });
    rsx! {}
}

/// Which printing `card` is and what it costs, laid out as a card's details: its set's symbol,
/// name and code as its name ([`SetLabel`]); then its collector number and its artist as quiet
/// text; then its prices as the card details' price chips, in their order. Every Printings sheet
/// draws it under its cover flow. The prices are a copy's in `finish` where the sheet has one and
/// the printing is sold in it, else in the printing's default copy ([`CardFinish::default_for`]):
/// a foil-only printing shows its foil prices.
#[component]
pub fn PrintingInfo(card: Card, #[props(default)] finish: Option<CardFinish>) -> Element {
    let finish = CardFinish::or_default_for(finish, &card.scryfall_data);
    let prices = info::prices_for(&card.scryfall_data, finish);
    let artist = info::artist(&card.scryfall_data).map(str::to_owned);
    let sd = card.scryfall_data;
    rsx! {
        div { class: "printing-info",
            SetLabel { code: sd.set, name: sd.set_name }
            div { class: "printing-meta",
                span { class: "printing-number", "#{sd.collector_number}" }
                if let Some(artist) = artist {
                    span { class: "printing-artist",
                        DockIcon { path: IMAGE_ICON }
                        span { class: "printing-artist-name", "{artist}" }
                    }
                }
            }
            if !prices.is_empty() {
                FactsChips { set_name: None, prices, stats: None }
            }
        }
    }
}

/// Where a Printings sheet's step buttons move: the selection among `count` printings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintingSteps {
    /// The selected printing, from 0.
    pub index: Signal<usize>,
    /// How many printings there are.
    pub count: usize,
}

/// The finish a sheet that picks a copy has chosen, and where a finish toggle's press goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FinishChoice {
    /// The copy's finish, one the printing in view is sold in.
    pub finish: CardFinish,
    /// Takes the finish a press leaves ([`model::toggle_finish`]).
    pub on_choose: Callback<CardFinish>,
}

impl FinishChoice {
    /// The choice a sheet offers: one where it `picks_copy` and has a copy's `finish`, none
    /// where it only looks.
    #[must_use]
    pub fn offered(
        picks_copy: bool,
        finish: Option<CardFinish>,
        on_choose: Callback<CardFinish>,
    ) -> Option<Self> {
        finish
            .filter(|_| picks_copy)
            .map(|finish| Self { finish, on_choose })
    }
}

/// A Printings sheet's actions, as one row of docks side by side: at the left the step buttons
/// with the place of the printing in view between them (`7 of 9`), where `steps` has more than
/// one printing; then at the right a dock with the Foil and Etched toggles
/// ([`model::finish_toggles`]) of `printing`, the printing in view, where the sheet picks a copy
/// (`finish`), one choice with nonfoil as both off, along with any of `offered`
/// ([`model::sheet_toggles`]) it lacks, disabled so the dock holds still as the sheet steps, before
/// Image where `lift` is given and Flip
/// or Meld where the printings `turns`; then the pick alone in its dock, named `pick_label` and
/// grayed until `changed`, where the sheet picks (`pick`). `class` places the row. A dock with
/// nothing in it is left out, and the row draws nothing when every one would be.
#[component]
pub fn PrintingDock(
    class: &'static str,
    #[props(default)] steps: Option<PrintingSteps>,
    #[props(default)] printing: Option<Card>,
    #[props(default)] finish: Option<FinishChoice>,
    #[props(default)] offered: Vec<CardFinish>,
    printing_face: PrintingFace,
    turns: bool,
    lift: Option<Callback<()>>,
    pick: Option<Callback<()>>,
    pick_label: &'static str,
    #[props(default)] changed: bool,
) -> Element {
    use_badge_ease();
    let sold = printing
        .as_ref()
        .map_or_default(|p| CardFinish::sold(&p.scryfall_data));
    let toggles = model::finish_toggles(&sold);
    let kept: Vec<CardFinish> = [CardFinish::Foil, CardFinish::Etched]
        .into_iter()
        .filter(|f| toggles.contains(f) || offered.contains(f))
        .collect();
    let finish = finish.filter(|_| !kept.is_empty());
    let looks = lift.is_some() || turns;
    let steps = steps.filter(|s| s.count > 1);
    if steps.is_none() && finish.is_none() && !looks && pick.is_none() {
        return rsx! {};
    }
    rsx! {
        div { class: "printing-actions {class}",
            if let Some(steps) = steps {
                StepDock { steps }
            }
            if finish.is_some() || looks {
                div { class: "action-dock",
                    if let Some(choice) = finish {
                        for f in kept {
                            FinishToggle {
                                key: "{f}",
                                finish: f,
                                on: f == choice.finish,
                                next: model::toggle_finish(choice.finish, f, &sold),
                                on_choose: choice.on_choose,
                                disabled: !toggles.contains(&f),
                            }
                        }
                        if looks {
                            span { class: "action-dock-divider" }
                        }
                    }
                    if let Some(lift) = lift {
                        PrintingImageButton { on_click: lift }
                    }
                    if turns {
                        PrintingFaceButton { printing_face }
                    }
                }
            }
            if let Some(pick) = pick {
                div { class: "action-dock",
                    button {
                        r#type: "button",
                        class: "action-dock-btn",
                        "aria-label": pick_label,
                        title: pick_label,
                        disabled: !changed,
                        onclick: move |_| pick.call(()),
                        onkeydown: keep_enter_here,
                        DockIcon { path: CHECK }
                    }
                }
            }
        }
    }
}

/// The step buttons of a Printings sheet's row in one dock, the place of the printing in view
/// between them (`7 of 9`). Each button is grayed at its end of the printings.
#[component]
fn StepDock(steps: PrintingSteps) -> Element {
    let PrintingSteps { mut index, count } = steps;
    let last = count.saturating_sub(1);
    let at = index().min(last);
    let widest = format!("{count} of {count}").len();
    rsx! {
        div { class: "action-dock printing-steps",
            button {
                r#type: "button",
                class: "action-dock-btn",
                "aria-label": "Previous printing",
                title: "Previous printing",
                disabled: at == 0,
                onclick: move |_| index.set(at.saturating_sub(1)),
                onkeydown: keep_enter_here,
                DockIcon { path: ARROW_LEFT }
            }
            // As wide as the widest place, so stepping never moves the buttons beside it.
            span {
                class: "dock-count printing-place",
                style: "min-width: {widest}ch;",
                "{at.saturating_add(1)} of {count}"
            }
            button {
                r#type: "button",
                class: "action-dock-btn",
                "aria-label": "Next printing",
                title: "Next printing",
                disabled: at >= last,
                onclick: move |_| index.set(at.saturating_add(1).min(last)),
                onkeydown: keep_enter_here,
                DockIcon { path: ARROW_RIGHT }
            }
        }
    }
}

/// The ghost of a [`PrintingDock`] while the printings load, `class` placing it as the row: the
/// step dock with its place as a bar, then the pick's dock where the sheet will pick (`pick`).
#[component]
pub fn PrintingDockGhost(class: &'static str, pick: bool) -> Element {
    rsx! {
        div { class: "printing-actions {class}", "aria-hidden": "true",
            div { class: "action-dock printing-steps",
                DockButtonGhost {}
                span { class: "dock-count dock-count-ghost",
                    span { class: "skeleton-bar" }
                }
                DockButtonGhost {}
            }
            if pick {
                div { class: "action-dock",
                    DockButtonGhost {}
                }
            }
        }
    }
}

/// Keeps an Enter on a control in the sheet to that control: the button presses, and the
/// sheet's own Enter, its pick, doesn't run.
#[expect(
    clippy::needless_pass_by_value,
    reason = "an onkeydown handler, which Dioxus hands the event by value"
)]
pub(crate) fn keep_enter_here(e: Event<KeyboardData>) {
    if e.key() == Key::Enter {
        e.stop_propagation();
    }
}

/// The Printings sheet's Image button, a button of its action dock: lifts the printing in view up
/// close without picking it, as a card's Image button does ([`IMAGE_LABEL`], `data-action`
/// image, so the lift grows out of it).
#[component]
fn PrintingImageButton(on_click: Callback<()>) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "action-dock-btn",
            "data-action": crate::data_action::IMAGE,
            "aria-label": IMAGE_LABEL,
            title: IMAGE_LABEL,
            onclick: move |_| on_click.call(()),
            onkeydown: keep_enter_here,
            DockIcon { path: IMAGE_ICON }
        }
    }
}

/// The ghost of [`PrintingInfo`] while the printings load, in its lines and shapes: a bar for the
/// set, bars for the number and the artist, then the card details' price chips, empty.
#[component]
pub fn PrintingInfoGhost() -> Element {
    rsx! {
        div { class: "printing-info printing-info-ghost", "aria-hidden": "true",
            span { class: "skeleton-bar printing-info-ghost-set" }
            div { class: "printing-meta",
                span { class: "skeleton-bar printing-info-ghost-number" }
                span { class: "skeleton-bar printing-info-ghost-artist" }
            }
            div { class: "card-details-facts",
                for price in ["$0.10", "\u{20ac}0.10", "0.02 TIX"] {
                    span { key: "{price}", class: "card-row-price card-price-chip skeleton-tinted",
                        span { "{price}" }
                    }
                }
            }
        }
    }
}

/// The cover-flow action a keydown stands for ([`shortcuts::flow_key`]); a combo with Ctrl, Alt
/// or Meta is the browser's, and Shift+H the shortcuts sheet's.
fn flow_press(e: &Event<KeyboardData>) -> Option<FlowKey> {
    let combo = e
        .modifiers()
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META);
    let key = e.key().to_string();
    // Shift+H lists the sheet's keys ([`shortcuts::global_key`]); a Caps Lock `H` still steps.
    if combo || (key == shortcuts::SHORTCUTS_KEY && e.modifiers().contains(Modifiers::SHIFT)) {
        return None;
    }
    shortcuts::flow_key(&key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_opened_from_a_featured_card_hands_focus_back_to_that_featured_card() {
        let id = Uuid::nil();
        let selectors = handback_selectors(id, Opener::FeaturedCard);
        assert_eq!(
            selectors.first().map(String::as_str),
            Some(
                format!(
                    ".deck-head-card-image[data-row=\"{id}\"], .deck-featured-card[data-row=\"{id}\"]"
                )
                .as_str()
            ),
            "the featured card in its new printing first: {selectors:?}"
        );
        assert_eq!(
            selectors.get(1..),
            Some(&handback_selectors(id, Opener::Elsewhere)[..]),
            "then where any other opener's focus goes"
        );
        assert!(
            OPENER_IS_FEATURED_JS.contains("__HEAD__")
                && opener_is_featured_js().contains(crate::deck_cursor::HEAD_SELECTOR),
            "the sheet asks whether its opener is a featured card: {}",
            opener_is_featured_js()
        );
    }

    #[test]
    fn focus_goes_back_to_the_saved_printings_button_else_the_card_itself() {
        let id = Uuid::nil();
        let selectors = handback_selectors(id, Opener::Elsewhere);
        assert_eq!(selectors.len(), 2, "{selectors:?}");
        assert_eq!(
            selectors.first().map(String::as_str),
            Some(format!("[data-row=\"{id}\"] [data-action=\"printings\"], [data-card=\"{id}\"] [data-action=\"printings\"]").as_str())
        );
        assert!(
            selectors.get(1).is_some_and(|s| s.contains(&format!(
                ".card-stack-slot[data-row=\"{id}\"] .card-stack-card"
            ))),
            "{selectors:?}"
        );
    }
}
