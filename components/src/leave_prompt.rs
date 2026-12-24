//! The dialog that asks before a screen with unsaved changes is left, on web and in the app.

use dioxus::prelude::*;
use orangui::use_press_hold;

/// What closes the prompt at a press: its dim, Stay and Leave.
const CLOSERS: &str = ".leave-overlay, .leave-dialog .alert-dialog-actions > button";

/// What the dialog says, from the screen that armed its leave guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaveCopy {
    /// The dialog's heading, the question it asks.
    pub title: &'static str,
    /// The line under it: what leaving loses.
    pub body: &'static str,
    /// The label of the button that keeps the screen and its changes.
    pub stay: &'static str,
    /// The label of the button that drops the changes and makes the move.
    pub leave: &'static str,
}

/// The kit's alert dialog asking to stay or leave, a step above every other
/// layer, a hint's dialog included. Stay comes first and is the safe choice:
/// the dim and Escape both call `on_stay`, Escape through the kit's hidden
/// `.alert-dialog-escape` button. Leave is the danger action, so Enter never
/// presses it. The second press of a double tap on the dim or a button lands
/// on nothing, as with the kit's own dialogs.
#[component]
pub fn LeavePrompt(copy: LeaveCopy, on_stay: Callback<()>, on_leave: Callback<()>) -> Element {
    use_press_hold(CLOSERS);
    rsx! {
        div {
            class: "alert-dialog-overlay leave-overlay",
            "data-state": "open",
            onclick: move |_| on_stay.call(()),
        }
        div {
            class: "alert-dialog leave-dialog",
            role: "alertdialog",
            aria_modal: "true",
            "aria-labelledby": "leave-title",
            "aria-describedby": "leave-body",
            "data-state": "open",
            button {
                class: "alert-dialog-escape",
                r#type: "button",
                hidden: true,
                tabindex: "-1",
                onclick: move |_| on_stay.call(()),
            }
            h2 { id: "leave-title", class: "alert-dialog-title", "{copy.title}" }
            div { id: "leave-body", class: "alert-dialog-description", "{copy.body}" }
            div { class: "alert-dialog-actions",
                button {
                    class: "alert-dialog-cancel leave-stay",
                    r#type: "button",
                    onclick: move |_| on_stay.call(()),
                    "{copy.stay}"
                }
                button {
                    class: "alert-dialog-action-danger",
                    r#type: "button",
                    onclick: move |_| on_leave.call(()),
                    "{copy.leave}"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render() -> String {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                LeavePrompt {
                    copy: LeaveCopy {
                        title: "Leave without saving?",
                        body: "Your changes are lost.",
                        stay: "Stay",
                        leave: "Leave",
                    },
                    on_stay: |()| {},
                    on_leave: |()| {},
                }
            }
        });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn escape_has_the_kit_s_hidden_button_to_press() {
        let html = render();
        let escape = html
            .split("<button")
            .find(|b| b.contains("alert-dialog-escape"))
            .unwrap_or_default();
        assert!(
            escape.contains("hidden") && escape.contains(r#"tabindex="-1""#),
            "Escape's button is in the dialog but never shows or takes focus: {html}"
        );
    }

    #[test]
    fn stay_comes_first_and_leave_is_the_danger_action() {
        let html = render();
        let stay = html.find(r#"class="alert-dialog-cancel leave-stay""#);
        let leave = html.find(r#"class="alert-dialog-action-danger""#);
        assert!(
            stay.zip(leave).is_some_and(|(s, l)| s < l),
            "Stay, then Leave in red: {html}"
        );
        assert!(
            !html.contains(r#"class="alert-dialog-action""#),
            "no affirm button for Enter to press: {html}"
        );
    }

    #[test]
    fn the_dialog_is_named_and_described_by_its_copy() {
        let html = render();
        assert!(
            html.contains(r#"aria-labelledby="leave-title""#)
                && html.contains(
                    r#"<h2 id="leave-title" class="alert-dialog-title">Leave without saving?</h2>"#
                )
                && html.contains(r#"id="leave-body""#),
            "{html}"
        );
    }
}
