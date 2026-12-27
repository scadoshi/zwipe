//! The one-time email that gives an account a working verification link after its earlier ones
//! failed.
//!
//! It is account email, like every verification email, so the outreach opt-out does not stop it
//! and it carries no unsubscribe link.

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;
use zwipe_core::domain::Email;
use zwipe_core::domain::user::username::Username;

use crate::domain::email::layout::{self, Gap};
use crate::domain::email::models::SendEmail;
use crate::domain::outreach::models::feedback_ask::{FROM_NAME, escape_html};

/// The subject line.
pub const SUBJECT: &str = "Your Zwipe verification link works now";

/// How long this email's link stays valid, as its text tells the reader.
pub const LINK_LIFETIME: Duration = Duration::days(7);

/// The paragraph before the link.
const WHAT_HAPPENED: &str = "Links to verify your email were broken from December 18 to December 26. Sorry, that's my bad, but it's fixed now. Here's a new one that's good for 7 days.";

/// The paragraph after the link.
const WHAT_YOU_GET: &str =
    "Once you're verified, you can make more than one deck and go past 100 cards in a deck.";

/// The line before the sign-off.
const TROUBLE: &str = "If it gives you any trouble, reply to this email.";

/// The sign-off.
const SIGN_OFF: &str = "Scotty";

/// An account the email can go to: not verified, not locked, with no pending or sent row for the
/// campaign, and either signed up or sent a verification link in the time asked about, or left with
/// a failed send of the campaign.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipient {
    /// The account.
    pub user_id: Uuid,
    /// Its username.
    pub username: Username,
    /// Its unverified address.
    pub email: Email,
    /// When it signed up.
    pub signed_up_at: DateTime<Utc>,
}

/// Other emailed links made since an instant that no one has used, counted to report only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnusedLinks {
    /// Email changes still waiting on their link. A request past its 24 hours does not count: the
    /// nightly upkeep deletes those.
    pub email_changes: i64,
    /// Accounts with a password reset link never used, expired or not. A new link replaces an
    /// account's last, so each account counts once.
    pub password_resets: i64,
}

/// The plain-text body for `username` around `link`.
#[must_use]
pub fn text_body(username: &Username, link: &str) -> String {
    format!(
        "Hi {},\n\n{WHAT_HAPPENED}\n\n{link}\n\n{WHAT_YOU_GET}\n\n{TROUBLE}\n\n{SIGN_OFF}",
        &**username
    )
}

/// The HTML twin of [`text_body`], in the layout the account emails use.
#[must_use]
pub fn html_body(username: &Username, link: &str) -> String {
    layout::page(
        SUBJECT,
        &[
            layout::paragraph(&format!("Hi {},", escape_html(username)), Gap::Line),
            layout::paragraph(WHAT_HAPPENED, Gap::Paragraph),
            layout::link_line_above(&escape_html(link), Gap::Paragraph),
            layout::paragraph(WHAT_YOU_GET, Gap::Paragraph),
            layout::paragraph(TROUBLE, Gap::Paragraph),
            layout::paragraph(SIGN_OFF, Gap::None),
        ],
    )
}

/// The email to `to`, from Scotty, with replies going to `reply_to`.
#[must_use]
pub fn compose(username: &Username, to: &Email, link: &str, reply_to: &Email) -> SendEmail {
    SendEmail {
        to: to.to_string(),
        subject: SUBJECT.to_owned(),
        html_body: html_body(username, link),
        text_body: Some(text_body(username, link)),
        reply_to: Some(reply_to.to_string()),
        from_name: Some(FROM_NAME.to_owned()),
        headers: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_bodies_carry_the_name_the_link_and_the_lifetime() {
        let username = Username::new("zatest1").unwrap();
        let link = "https://zwipe.net/verify/abc";
        let days = format!("good for {} days", LINK_LIFETIME.num_days());
        for body in [text_body(&username, link), html_body(&username, link)] {
            for part in ["Hi zatest1", link, days.as_str()] {
                assert!(body.contains(part), "{part:?} in {body}");
            }
        }
    }

    #[test]
    fn the_greeting_ends_in_a_comma_in_both_bodies() {
        let username = Username::new("zatest1").unwrap();
        assert!(text_body(&username, "link").starts_with("Hi zatest1,\n\n"));
        assert!(html_body(&username, "link").contains(">Hi zatest1,</p>"));
    }
}
