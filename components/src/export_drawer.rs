//! Export as a drawer over the deck page, the same on the web and in the app: the Include row of
//! boards over the read-only decklist, with Copy at the drawer's bottom. Copy shows a check for a
//! moment instead of a toast. While the deck loads the row and the box are their shapes alone.
//!
//! The model is [`zwipe_ui::screens::deck_export`] for an owner's deck; a shared deck's page
//! hands in its own list and boards the same way.

use dioxus::prelude::*;
use orangui::FieldLabel;
use zwipe_ui::screens::deck_cards::LOAD_FAILED;
use zwipe_ui::screens::deck_export::{
    BOARDS, Board, COPIED, COPIED_MS, COPY, DECKLIST, Status, TITLE,
};

use crate::icons::{CHECK, COPY as COPY_ICON};
use crate::{Chip, ChipGhost, DockAction, DrawerSheet, LoadFailed, use_overlay_back};

/// The decklist box's id.
const EXPORT_TEXT_ID: &str = "export-text";

/// Export's drawer, shown while `open`: the boards `on` as chips (several may be on, so they keep
/// normal spacing) over `text`, the decklist, which `status` says is still loading or failed.
/// A chip tap calls `on_toggle`; Copy calls `on_copy` and shows a check for [`COPIED_MS`], or none
/// once `copy_refused` says the last copy failed. The `?` calls `on_hint`. A deck that failed to load shows [`LOAD_FAILED`] with a Retry, which calls
/// `on_retry`.
#[component]
pub fn ExportDrawer(
    open: Signal<bool>,
    status: Status,
    text: Option<String>,
    on: [(Board, bool); 3],
    on_toggle: EventHandler<Board>,
    on_copy: EventHandler<()>,
    #[props(default)] copy_refused: bool,
    on_hint: EventHandler<()>,
    #[props(default)] on_retry: Option<EventHandler<()>>,
) -> Element {
    let layer = use_overlay_back(open);
    let mut copied = use_signal(|| 0u32);
    let showing_copied = copied() > 0 && !copy_refused;
    let dock = rsx! {
        DockAction {
            label: if showing_copied { COPIED } else { COPY },
            icon: if showing_copied { CHECK } else { COPY_ICON },
            disabled: text.is_none(),
            onclick: move |()| {
                on_copy.call(());
                let run = copied.peek().wrapping_add(1);
                copied.set(run);
                spawn(async move {
                    crate::sleep::sleep_ms(COPIED_MS).await;
                    if *copied.peek() == run {
                        copied.set(0);
                    }
                });
            },
        }
    };
    rsx! {
        DrawerSheet {
            open,
            layer: layer(),
            title: TITLE,
            on_close: move |()| open.set(false),
            on_hint,
            class: "export-drawer",
            dock,
            div { class: "export-body",
                if status == Status::Loading {
                    div { class: "chip-row", "aria-hidden": "true",
                        span { class: "chip-row-label ghost-box", {BOARDS} }
                        for (board, selected) in on {
                            ChipGhost { key: "{board.label()}", label: board.label(), selected }
                        }
                    }
                    div { class: "label ghost-box", "aria-hidden": "true", {DECKLIST} }
                    div { class: "skeleton-export-textarea" }
                } else {
                    div { class: "chip-row",
                        span { class: "chip-row-label", {BOARDS} }
                        for (board, selected) in on {
                            Chip {
                                key: "{board.label()}",
                                selected,
                                onclick: move |_| on_toggle.call(board),
                                {board.label()}
                            }
                        }
                    }
                    if let Some(list) = text {
                        FieldLabel { label: DECKLIST, for_id: EXPORT_TEXT_ID.to_owned() }
                        textarea {
                            id: EXPORT_TEXT_ID,
                            class: "input export-text",
                            readonly: true,
                            value: "{list}",
                        }
                    } else {
                        LoadFailed {
                            message: LOAD_FAILED,
                            on_retry: move |()| {
                                if let Some(on_retry) = on_retry {
                                    on_retry.call(());
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(status: Status, text: Option<&str>) -> String {
        let mut dom = VirtualDom::new_with_props(
            |props: (Status, Option<String>)| {
                let open = use_signal(|| true);
                rsx! {
                    ExportDrawer {
                        open,
                        status: props.0,
                        text: props.1,
                        on: [(Board::Deck, true), (Board::Maybe, false), (Board::Side, false)],
                        on_toggle: |_| {},
                        on_copy: |()| {},
                        on_hint: |()| {},
                    }
                }
            },
            (status, text.map(str::to_owned)),
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_loaded_deck_shows_include_over_the_list() {
        let html = render(Status::Loaded, Some("1 Sol Ring"));
        assert!(
            html.contains(r#"<span class="chip-row-label">Include</span>"#),
            "{html}"
        );
        assert!(html.contains("1 Sol Ring"), "{html}");
        assert_eq!(html.matches("chip selected").count(), 1, "{html}");
    }

    #[test]
    fn a_deck_that_cant_load_offers_retry_under_the_boards() {
        let html = render(Status::Failed, None);
        assert!(
            html.contains("Couldn't load this deck")
                || html.contains("Couldn&#39;t load this deck"),
            "{html}"
        );
        assert!(html.contains("load-failed-retry"), "{html}");
        assert!(html.contains(">Include<"), "{html}");
    }

    #[test]
    fn a_loading_deck_shows_shapes_alone() {
        let html = render(Status::Loading, None);
        assert!(html.contains("skeleton-export-textarea"), "{html}");
        assert!(!html.contains("<textarea"), "{html}");
        assert!(html.contains("chip selected ghost-box"), "{html}");
    }
}
