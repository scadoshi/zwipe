//! Full-screen format picker.
//!
//! Mirrors the tag picker's layout and behavior, but single-select: tapping a
//! format selects it (replacing any prior pick) and reveals its details in the
//! bar pinned at the top; tapping the selected format again clears it. Selecting
//! and clearing are reported through callbacks so the form can run its
//! command-zone cascade (clearing commander and signature spell on a change).

use components::hint::ContentHintDialog;
use components::{
    Chip, DockAction, PickerChoice, PickerSearch, ScreenTitle, icons, use_overlay_back_action,
    use_picker_search,
};
use dioxus::prelude::*;
use zwipe_core::domain::deck::format::Format;
use zwipe_ui::deck::form;
use zwipe_ui::deck::pickers::{self, Picker};

use crate::inbound::components::held_open;
use crate::inbound::components::screen_header::ScreenHeader;

/// In-place format picker, up while `open`. A chip tap goes to `on_tap`, which picks the format or clears it when it is the one picked, with the command-zone knock-on clears. The dock's checkmark (`on_save`) stays off while `unchanged`; the header's back arrow and the OS back gesture go to `on_back`: the form puts the format and command zone back as they were when the picker opened, asking first (`asking`) when that throws a pick away.
#[component]
pub(crate) fn FormatSelect(
    open: ReadSignal<bool>,
    /// Whether the form is asking before this picker's Back throws its picks away.
    asking: ReadSignal<bool>,
    selected_format: Option<Format>,
    unchanged: bool,
    on_tap: EventHandler<Format>,
    on_save: EventHandler<()>,
    on_back: EventHandler<()>,
) -> Element {
    // OS back gesture closes this overlay before touching the router. It maps
    // to Back, not Save: leaving a picker abandons the pick.
    let back = use_callback(move |(): ()| on_back.call(()));
    // Off the stack while the form asks about discarding, so Keep puts it back on top.
    let listening = use_memo(move || open() && !asking());
    let layer = use_overlay_back_action(listening.into(), back);

    let query = use_picker_search(open);
    let mut focused = use_signal(|| Option::<Format>::None);
    // Each opening starts the bar on its hint, not the last chip tapped.
    use_effect(move || {
        if open() {
            focused.set(None);
        }
    });
    let mut hint_open = use_signal(|| false);

    let backdrop = held_open::use_held_open(open);
    let screen_class = if open() {
        "screen swipe-select-screen show"
    } else {
        "screen swipe-select-screen"
    };

    let results: Vec<Format> = if open() {
        pickers::formats_matching(&query())
    } else {
        Vec::new()
    };
    let target = pickers::format_on_enter(&query());
    // Enter picks the top match and saves, as a format is a single choice.
    let pick_target = move |typed: String| {
        if let Some(format) = pickers::format_on_enter(&typed) {
            focused.set(Some(format));
            if pickers::enter_picks_format(selected_format, format) {
                on_tap.call(format);
            }
            on_save.call(());
        }
    };

    rsx! {
        div { class: "{screen_class}", style: layer().map(|z| format!("--overlay-z: {z};")),
            // A screen over another paints its own backdrop, since .screen is
            // clear and the one beneath would show through.
            if backdrop {
                ::components::GridCells { still: true }
            }
            if open() {
                ScreenHeader { back: move |()| back.call(()), search: false }

                div { class: "screen-content content-enter tag-screen",
                    ScreenTitle { title: Picker::Format.title(), on_hint: move |()| hint_open.set(true) }
                    div { class: "tag-controls",
                        PickerSearch {
                            id: "format-search",
                            placeholder: "Search formats",
                            query,
                            on_enter: pick_target,
                        }

                        div { class: "tag-def-bar format-def-bar",
                            div { class: "format-def-scroll",
                                if let Some(fmt) = focused() {
                                    div { class: "tag-def-name", "{fmt.display_name()}" }
                                    ul { class: "tag-def-list",
                                        for line in form::format_details(fmt) {
                                            li { "{line}" }
                                        }
                                    }
                                } else {
                                    div { class: "tag-def-name", "{pickers::PICKER_BAR_HINT}" }
                                    div { class: "tag-def-text", "{Picker::Format.bar_empty()}" }
                                }
                            }
                        }
                    }

                    div { class: "tag-grid",
                        if results.is_empty() {
                            div { class: "chip-unselected", "No results" }
                        } else {
                            for fmt in results {
                                PickerChoice { key: "{fmt.display_name()}", target: target == Some(fmt),
                                    Chip {
                                        selected: selected_format == Some(fmt),
                                        onclick: move |_| {
                                            focused.set(Some(fmt));
                                            on_tap.call(fmt);
                                        },
                                        "{fmt.display_name()}"
                                    }
                                }
                            }
                        }
                    }
                }

                // Save as the action dock's checkmark, pinned bottom right.
                div { class: "action-dock action-dock-right",
                    DockAction {
                        label: "Save",
                        icon: icons::CHECK,
                        disabled: unchanged,
                        onclick: move |()| on_save.call(()),
                    }
                }

                ContentHintDialog {
                    open: hint_open,
                    content: Picker::Format.hint(),
                    actions: components::hint::guide_for_screen(zwipe_ui::hint::HintTopic::Format),
                }
            }
        }
    }
}
