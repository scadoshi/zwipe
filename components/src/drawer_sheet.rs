//! The drawer the card filter, the pickers, the forms and the card details
//! draw: the kit's drawer at every width, along the right edge or the left,
//! with a title bar (title, an optional `?`, the ×), the content and a dock
//! at its bottom right. It pulls toward its edge as the kit's
//! [`BottomSheet`](crate::BottomSheet) does ([`use_sheet_drag_toward`]), by
//! its title bar or handle, and with a touch from anywhere on it once a move
//! runs sideways ([`SheetDrag::arm`](orangui::SheetDrag::arm)).
//! A mouse pulls only from the title bar or the handle, so it selects and
//! clicks in the content as usual.

use dioxus::prelude::*;
use orangui::{OpenFocus, Pull, SheetHandle, use_sheet_drag_toward, use_sheet_entry};

use crate::media::{KIT_MODAL_PX, use_min_width};
use crate::{ActionDock, DockPlace, SheetDim, SheetFrame, SheetWide};

/// The edge a drawer at every width runs along and slides in from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DrawerEdge {
    /// The right edge.
    #[default]
    Right,
    /// The left edge (`drawer-left`), mirroring the right in both forms.
    Left,
}

impl DrawerEdge {
    /// The class a drawer along this edge carries, with its leading space.
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::Right => "",
            Self::Left => " drawer-left",
        }
    }

    /// The way a drawer along this edge is pulled to close: toward it.
    #[must_use]
    pub const fn pull(self) -> Pull {
        match self {
            Self::Right => Pull::Right,
            Self::Left => Pull::Left,
        }
    }
    /// Whether a drawer moving to this edge, last shown on `shown_on`, jumps there with no
    /// slide (`drawer-edge-jump`): only while it is closed (`open` false), so it waits off this
    /// edge and opens from it, rather than easing across the page from the other.
    #[must_use]
    pub fn jumps(self, shown_on: Self, open: bool) -> bool {
        !open && self != shown_on
    }
}

/// How long the sheet takes to slide out, in milliseconds: the kit's 180ms
/// sheet close.
const CLOSE_MS: u32 = 180;

/// The sheet, shown while `open`. Its title bar holds `title` unless it is
/// empty (a sheet whose content titles itself), followed by `title_trailing`
/// when given, such as a card's mana cost, then the `?` that `on_hint` puts
/// right after the title when given, and the × alone at the bar's right end.
/// The × and a backdrop tap call `on_close`. `class` joins the sheet's own classes. `children` mount while
/// open and stay through the slide out after it closes, as the theme sheet
/// keeps its rows, so the sheet never slides away empty. Opening mounts them
/// into the closed sheet, which takes the `drawer-priming` class, and slides
/// it in once the page has painted a frame with them, so the slide starts
/// laid out and drawn. `dock`, when given, holds the dock's actions.
///
/// `layer` is the z-index its host's overlay registration hands back
/// (`use_overlay_back`), which the sheet draws at, holding it through the
/// slide out, so the sheet opened last is on top. `dim` says whether its
/// backdrop dims the page ([`SheetDim`]). The sheet is a `dialog` named by
/// `title`, and `aria-modal` while it dims the page. `data_card` is the id of
/// the card it shows, for the keys that act on that card. `edge` is the edge the drawer
/// runs along, the right unless given; it is pulled toward that edge. As it opens its ×
/// takes focus, which goes back as it closes, unless `focus` is [`OpenFocus::Kept`]; while focus is
/// in it, Tab stays inside and Esc closes it.
#[component]
pub fn DrawerSheet(
    open: ReadSignal<bool>,
    #[props(into, default)] title: String,
    #[props(default)] title_trailing: Option<Element>,
    on_close: EventHandler<()>,
    #[props(default)] on_hint: Option<EventHandler<()>>,
    #[props(default)] class: &'static str,
    #[props(default)] dock: Option<Element>,
    #[props(default)] layer: Option<u32>,
    #[props(default)] dim: SheetDim,
    #[props(default)] data_card: Option<String>,
    #[props(default)] edge: DrawerEdge,
    #[props(default)] focus: OpenFocus,
    children: Element,
) -> Element {
    use_sheet_entry(open, &title, focus);
    let content_up = use_content_held(open);
    // Whether it shows open. Opening mounts the content into the closed sheet first and shows it
    // once the page has painted a frame with it, so the slide starts with its content laid out
    // and drawn; closing shows it closed at once.
    let mut showing = use_signal(move || *open.peek());
    use_effect(move || {
        if open() {
            if !*showing.peek() {
                spawn(async move {
                    let _ = document::eval(PAINTED_JS).join::<bool>().await;
                    if *open.peek() {
                        showing.set(true);
                    }
                });
            }
        } else {
            showing.set(false);
        }
    });
    let shown = showing();
    let priming = if open() && !shown {
        " drawer-priming"
    } else {
        ""
    };
    let reach = "drawer-every-width";
    let side = edge.class();
    // The edge it last showed on: moved to another while closed, it jumps there unseen.
    let mut shown_on = use_signal(|| edge);
    use_effect(use_reactive!(|edge, shown| {
        if shown && *shown_on.peek() != edge {
            shown_on.set(edge);
        }
    }));
    let jump = if edge.jumps(*shown_on.peek(), shown) {
        " drawer-edge-jump"
    } else {
        ""
    };
    let mut held = use_signal(|| None::<u32>);
    use_effect(use_reactive!(|layer| {
        if layer.is_some() {
            held.set(layer);
        }
    }));
    let layer_style = held()
        .filter(|_| shown || content_up())
        .map(|z| format!("--overlay-z: {z};"));
    let wide = use_min_width(KIT_MODAL_PX);
    let toward = edge.pull();
    // A sheet that dims the page at this width is modal; an undimmed drawer leaves the page in use.
    let modal = match dim {
        SheetDim::Always => true,
        SheetDim::Phone => !wide(),
        SheetDim::Never => false,
    }
    .then_some("true");
    let close = use_callback(move |()| on_close.call(()));
    let drag = use_sheet_drag_toward(open, close, toward);
    let pulled = drag.class();
    let sheet_style = match (layer_style.clone(), drag.style()) {
        (Some(layer), Some(drag)) => Some(format!("{layer} {drag}")),
        (layer, drag) => layer.or(drag),
    };
    let dim_class = match dim {
        SheetDim::Always => "",
        SheetDim::Phone => " sheet-dim-phone",
        SheetDim::Never => " sheet-dim-never",
    };
    rsx! {
        SheetFrame { wide: SheetWide::Drawer,
            div {
                class: if shown { "sheet-backdrop show {reach}{dim_class}" } else { "sheet-backdrop {reach}{dim_class}" },
                style: layer_style,
                onclick: move |_| on_close.call(()),
                onpointermove: move |evt| drag.follow(&evt),
                onpointerup: move |evt| drag.release(&evt),
                onpointercancel: move |evt| drag.cancel(&evt),
            }
            div {
                class: if shown { "bottom-sheet show sheet-pulls {reach}{side} {class}{pulled}" } else { "bottom-sheet {reach}{side}{jump}{priming} {class}" },
                style: sheet_style,
                "data-card": data_card,
                role: "dialog",
                "aria-label": (!title.is_empty()).then(|| title.clone()),
                "aria-modal": modal,
                onmounted: move |evt| drag.mounted(evt),
                // A touch pulls a drawer toward its edge from anywhere on it: its content
                // scrolls only vertically (`touch-action: pan-y`), and the pull starts only once
                // a move runs sideways, so a vertical swipe scrolls the content with the sheet
                // left untouched. A mouse pulls from the title bar or the handle only, so it
                // selects and clicks in the content as usual.
                onpointerdown: move |evt| {
                    if evt.pointer_type() == "touch" {
                        drag.arm(&evt);
                    }
                },
                onpointermove: move |evt| drag.follow(&evt),
                onpointerup: move |evt| drag.release(&evt),
                onpointercancel: move |evt| drag.cancel(&evt),
                onlostpointercapture: move |evt| drag.cancel(&evt),
                SheetHandle { toward, drag }
                div {
                    class: "sheet-header",
                    style: "position: relative;",
                    // The title bar has nothing to scroll (`touch-action: none` on a drawer), so
                    // it pulls at once, whichever way; the sheet's arm below then stands aside.
                    onpointerdown: move |evt| drag.start(&evt),
                    if !title.is_empty() || title_trailing.is_some() {
                        span { class: "sheet-title", "{title}" {title_trailing} }
                    }
                    if let Some(on_hint) = on_hint {
                        // The kit's Button takes no label, and a lone "?" needs one.
                        button {
                            class: "btn-action page-header-corner",
                            r#type: "button",
                            "aria-label": "What is this?",
                            onclick: move |_| on_hint.call(()),
                            "?"
                        }
                    }
                    // Last in the markup as on the line, so Tab reaches the ? first; CSS keeps it
                    // at the bar's right end.
                    button {
                        class: "sheet-close",
                        "aria-label": "Close",
                        onpointerdown: move |evt| evt.stop_propagation(),
                        onclick: move |_| on_close.call(()),
                        "\u{00d7}"
                    }
                }
                div { class: "sheet-content",
                    if shown || content_up() {
                        {children}
                    }
                }
                if let Some(dock) = dock {
                    ActionDock { place: DockPlace::Sheet, {dock} }
                }
            }
        }
    }
}

/// Answers once the page has painted a frame after this runs: two animation frames.
const PAINTED_JS: &str = "await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))); return true;";

/// Whether a sheet's content is mounted: from `open` turning on until the sheet's slide out
/// has run after it turns off, unless it opened again meanwhile, so the sheet leaves whole at the
/// height it showed. A host whose content resets on each open mounts it on this instead of on
/// `open`.
#[must_use]
pub fn use_content_held(open: ReadSignal<bool>) -> ReadSignal<bool> {
    let mut held = use_signal(move || *open.peek());
    use_effect(move || {
        if open() {
            held.set(true);
        } else if *held.peek() {
            close_after_slide(open, held);
        }
    });
    held.into()
}

/// Answers once the sheet's slide out has run, on the page's own clock: [`CLOSE_MS`].
const SLID_OUT_JS: &str = "await new Promise((done) => setTimeout(done, __MS__)); return true;";

/// Unmounts the content once the slide out has run, unless the sheet opened
/// again meanwhile, so the sheet leaves whole at the height it showed.
fn close_after_slide(open: ReadSignal<bool>, mut content_up: Signal<bool>) {
    spawn(async move {
        let wait = SLID_OUT_JS.replace("__MS__", &CLOSE_MS.to_string());
        let _ = document::eval(&wait).join::<bool>().await;
        if !*open.peek() {
            content_up.set(false);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sheet's rules.
    const FILTER_CSS: &str = include_str!("../assets/filter.css");

    #[test]
    fn the_slide_out_wait_runs_the_slide_s_length() {
        assert!(
            SLID_OUT_JS.contains("setTimeout(done, __MS__)"),
            "{SLID_OUT_JS}"
        );
    }

    #[test]
    fn a_sheet_slides_in_a_painted_frame_on_its_own_layer() {
        assert!(
            PAINTED_JS.contains("requestAnimationFrame(() => requestAnimationFrame(done))"),
            "{PAINTED_JS}"
        );
        assert!(
            FILTER_CSS.contains(".sheet-form-drawer > .bottom-sheet.drawer-priming {\n    will-change: transform;\n}"),
            "a primed sheet is drawn on its own layer"
        );
    }
}
