//! Account's two lists, the same on the web and in the app: the account (username, email, the
//! pending change and verification while they apply, password) and the Danger zone's Delete,
//! laid out as Settings lays out its rows. Each client hands in the buttons that talk to the
//! server for a pending change and for verification.

use dioxus::prelude::*;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::account::{self as model, MoreItem, Pending, Row};

use crate::settings_lists::SettingRow;
use crate::{Button, ButtonVariant, IconButton, IconText, LongValue, icons};

/// The account as the lists show it.
#[derive(Debug, Clone, PartialEq)]
pub struct AccountShown {
    /// The username.
    pub username: String,
    /// The email address.
    pub email: String,
    /// Whether the address is verified.
    pub verified: bool,
    /// The address an email change waits on, with how long its link has left.
    pub pending: Option<Pending>,
}

/// Account and Danger zone over `shown`. `pending_actions` sit under the pending address and
/// `verification_actions` fill the Verification row; each pencil and Delete calls its handler.
#[component]
pub fn AccountLists(
    shown: AccountShown,
    pending_actions: Element,
    verification_actions: Element,
    on_username: EventHandler<()>,
    on_email: EventHandler<()>,
    on_password: EventHandler<()>,
    on_delete: EventHandler<()>,
) -> Element {
    let pencil = |label: &'static str, on: EventHandler<()>| {
        rsx! {
            IconButton { label, path: icons::PENCIL, onclick: move |_| on.call(()) }
        }
    };
    rsx! {
        div { class: "settings-feed",
            // Under the page's own "Account" title, the first list needs no heading.
            section {
                SettingRow { label: Row::Username.label(), topic: HintTopic::Username,
                    div { class: "settings-row-value",
                        span { {shown.username} }
                        {pencil(model::CHANGE_USERNAME, on_username)}
                    }
                }
                SettingRow { label: Row::Email.label(), topic: HintTopic::Email,
                    div { class: "settings-row-value account-email",
                        div { class: "account-address",
                            LongValue { text: shown.email }
                            span { class: if shown.verified { "badge-verified" } else { "badge-unverified" },
                                if shown.verified { {model::VERIFIED} } else { {model::UNVERIFIED} }
                            }
                        }
                        {pencil(model::CHANGE_EMAIL, on_email)}
                    }
                }
                if let Some(pending) = shown.pending {
                    PlainRow { label: Row::Pending.label(),
                        div { class: "account-pending",
                            span { {pending.email} }
                            if let Some(note) = pending.note {
                                span { class: "badge-expiry", IconText { text: note } }
                            }
                            div { class: "settings-row-value", {pending_actions} }
                        }
                    }
                }
                if !shown.verified {
                    SettingRow { label: Row::Verification.label(), topic: HintTopic::Verification,
                        div { class: "settings-row-value", {verification_actions} }
                    }
                }
                SettingRow { label: Row::Password.label(), topic: HintTopic::AccountPassword,
                    div { class: "settings-row-value",
                        span { {model::PASSWORD_MASK} }
                        {pencil(model::CHANGE_PASSWORD, on_password)}
                    }
                }
            }
            section {
                h2 { {model::DANGER_ZONE} }
                PlainRow { label: MoreItem::DeleteAccount.label(),
                    Button {
                        variant: ButtonVariant::Action,
                        onclick: move |_| on_delete.call(()),
                        {model::DELETE}
                    }
                }
            }
        }
    }
}

/// A row with no `?`: `label` on the left, `children` at the right.
#[component]
fn PlainRow(label: &'static str, children: Element) -> Element {
    rsx! {
        div { class: "settings-row",
            span { class: "settings-row-label", {label} }
            div { class: "settings-row-value", {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(shown: AccountShown) -> String {
        let mut dom = VirtualDom::new_with_props(
            |shown: AccountShown| {
                use_context_provider(|| Signal::new(None::<HintTopic>));
                rsx! {
                    AccountLists {
                        shown,
                        pending_actions: rsx! { button { "Resend link" } },
                        verification_actions: rsx! { button { "Resend" } },
                        on_username: |()| {},
                        on_email: |()| {},
                        on_password: |()| {},
                        on_delete: |()| {},
                    }
                }
            },
            shown,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn verified() -> AccountShown {
        AccountShown {
            username: "seed".to_owned(),
            email: "seed@zwipe.test".to_owned(),
            verified: true,
            pending: None,
        }
    }

    #[test]
    fn a_verified_account_shows_four_rows_and_no_log_out() {
        let html = render(verified());
        assert_eq!(html.matches(r#"class="settings-row""#).count(), 4, "{html}");
        assert!(
            html.contains(r#"class="badge-verified">Verified<"#),
            "{html}"
        );
        assert!(
            !html.contains("Log out"),
            "Log out lives in the nav: {html}"
        );
        assert!(!html.contains("Verification"), "{html}");
        assert!(html.contains("<h2>Danger zone</h2>"), "{html}");
    }

    #[test]
    fn a_pending_change_and_an_unverified_address_add_their_rows() {
        let html = render(AccountShown {
            verified: false,
            pending: Some(Pending {
                email: "new@zwipe.test".to_owned(),
                note: Some("Link expires in 2 h".to_owned()),
            }),
            ..verified()
        });
        assert!(html.contains("new@zwipe.test"), "{html}");
        assert!(html.contains("Link expires in 2 h"), "{html}");
        assert!(html.contains("Resend link"), "{html}");
        assert!(html.contains(">Resend<"), "{html}");
        assert!(
            html.contains(r#"class="badge-unverified">Unverified<"#),
            "{html}"
        );
        let order: Vec<usize> = ["Username", "Email", "Pending", "Verification", "Password"]
            .iter()
            .map(|label| {
                html.find(&format!(r#"class="settings-row-label">{label}"#))
                    .unwrap()
            })
            .collect();
        assert!(order.is_sorted(), "rows in order: {html}");
    }

    #[test]
    fn an_expired_link_s_note_draws_its_icon_not_the_marker() {
        let html = render(AccountShown {
            pending: Some(Pending {
                email: "new@zwipe.test".to_owned(),
                note: Some("That link expired. [[pencil]] sends a new one".to_owned()),
            }),
            ..verified()
        });
        assert!(!html.contains("[[pencil]]"), "{html}");
        assert!(html.contains("<svg"), "{html}");
    }
}
