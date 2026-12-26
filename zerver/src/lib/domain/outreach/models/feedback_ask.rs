//! The one-time feedback email Scotty sends to the accounts that swipe the most.

use crate::domain::email::layout::{self, Gap};
use crate::domain::email::models::SendEmail;
use crate::domain::outreach::models::campaign::Recipient;

/// The subject line.
pub const SUBJECT: &str = "A quick question from the person who makes Zwipe";

/// The sender's display name.
pub const FROM_NAME: &str = "Scotty";

/// The line after the greeting; `{swipes}` and `{percent}` are filled in.
const INTRO: &str =
    "You've swiped through more than {swipes} cards, top {percent}% of Zwipe users.";

/// The first two questions, numbered.
const QUESTIONS: [&str; 2] = [
    "1. What do you like most that other deck builders can't do? What could be improved?",
    "2. What has made you consider leaving Zwipe and not coming back?",
];

/// The line opening the third question.
const PAID_TIER_LEAD: &str = "3. I'm thinking about a paid tier:";

/// The paid-tier ideas, one bullet each.
const PAID_TIER_IDEAS: [&str; 3] = [
    "AI help with your decks (top 3 best/worst cards, deck playstyle tips, etc.)",
    "Price tracking with alerts",
    "Extra themes and early features for supporters",
];

/// The line closing the third question.
const PAID_TIER_ASK: &str = "Would you pay a few bucks a month for any of these? Any other ideas?";

/// The sign-off, one line each.
const SIGN_OFF: [&str; 2] = ["Thanks,", "Scotty"];

/// The line before the unsubscribe link.
const UNSUBSCRIBE_LEAD: &str =
    "If you don't want emails about Zwipe again, the link below stops them:";

/// The link text in the HTML footer.
const UNSUBSCRIBE_TEXT: &str = "Unsubscribe";

/// The top percent `rank` puts an account in among `total` accounts: `rank * 100 / total`
/// rounded up, at least 1 and at most 100. Rank 1 is the most swipes.
#[must_use]
pub fn top_percent(rank: u64, total: u64) -> u64 {
    if total == 0 {
        return 100;
    }
    rank.saturating_mul(100).div_ceil(total).clamp(1, 100)
}

/// The links one feedback email carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsubscribeUrls {
    /// The page the link in the body opens, which asks before it unsubscribes.
    pub page: String,
    /// The URL a mail client posts to for one-click unsubscribe (RFC 8058).
    pub one_click: String,
}

/// The swipe count the email quotes: `swipes` rounded down to the hundred below it, so "more
/// than" stays true and the number reads as a round figure.
#[must_use]
pub fn quoted_swipes(swipes: u64) -> u64 {
    (swipes.saturating_sub(1) / 100).saturating_mul(100)
}

/// `n` with a comma between each group of three digits: `1,400`.
#[must_use]
pub fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut grouped = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && digits.len().saturating_sub(i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// [`INTRO`] for `recipient`.
fn intro(recipient: &Recipient) -> String {
    INTRO
        .replace(
            "{swipes}",
            &group_thousands(quoted_swipes(recipient.swipes)),
        )
        .replace("{percent}", &recipient.percent.to_string())
}

/// The plain-text body for `recipient`.
#[must_use]
pub fn text_body(recipient: &Recipient, urls: &UnsubscribeUrls) -> String {
    let [first, second] = QUESTIONS;
    let ideas: Vec<String> = PAID_TIER_IDEAS
        .iter()
        .map(|idea| format!("- {idea}"))
        .collect();
    format!(
        "Hey {},\n\n{}\n\n{first}\n\n{second}\n\n{PAID_TIER_LEAD}\n{}\n{PAID_TIER_ASK}\n\n{}\n\n{UNSUBSCRIBE_LEAD}\n{}",
        &*recipient.username,
        intro(recipient),
        ideas.join("\n"),
        SIGN_OFF.join("\n"),
        urls.page,
    )
}

/// The HTML twin of [`text_body`], in the layout the account emails use: the paid-tier ideas as
/// a bulleted list, and the unsubscribe line as the muted footer, its link reading "Unsubscribe".
#[must_use]
pub fn html_body(recipient: &Recipient, urls: &UnsubscribeUrls) -> String {
    let mut blocks = vec![
        layout::paragraph(
            &format!("Hey {},", escape_html(&recipient.username)),
            Gap::Line,
        ),
        layout::paragraph(&escape_html(&intro(recipient)), Gap::Paragraph),
    ];
    blocks.extend(
        QUESTIONS
            .iter()
            .map(|question| layout::paragraph(&escape_html(question), Gap::Paragraph)),
    );
    blocks.push(layout::paragraph(&escape_html(PAID_TIER_LEAD), Gap::None));
    let ideas: Vec<String> = PAID_TIER_IDEAS
        .iter()
        .map(|idea| escape_html(idea))
        .collect();
    blocks.push(layout::list(&ideas, Gap::None));
    blocks.push(layout::paragraph(
        &escape_html(PAID_TIER_ASK),
        Gap::Paragraph,
    ));
    blocks.push(layout::paragraph(&SIGN_OFF.join("<br>"), Gap::None));
    blocks.push(layout::footer(&format!(
        "{}<br>{}",
        escape_html(UNSUBSCRIBE_LEAD),
        layout::link(&escape_html(&urls.page), UNSUBSCRIBE_TEXT)
    )));
    layout::page(SUBJECT, &blocks)
}

/// The email for `recipient`, from Scotty, with replies going to `reply_to` and the one-click
/// unsubscribe headers set.
#[must_use]
pub fn compose(recipient: &Recipient, urls: &UnsubscribeUrls, reply_to: &str) -> SendEmail {
    SendEmail {
        to: recipient.email.to_string(),
        subject: SUBJECT.to_owned(),
        html_body: html_body(recipient, urls),
        text_body: Some(text_body(recipient, urls)),
        reply_to: Some(reply_to.to_owned()),
        from_name: Some(FROM_NAME.to_owned()),
        headers: vec![
            (
                "List-Unsubscribe".to_owned(),
                format!("<{}>", urls.one_click),
            ),
            (
                "List-Unsubscribe-Post".to_owned(),
                "List-Unsubscribe=One-Click".to_owned(),
            ),
        ],
    }
}

/// Escapes the characters HTML gives meaning to. Usernames have no character whitelist.
pub(super) fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    use zwipe_core::domain::Email;
    use zwipe_core::domain::user::username::Username;

    use super::*;

    fn recipient(username: &str, swipes: u64) -> Recipient {
        Recipient {
            user_id: Uuid::nil(),
            username: Username::new(username).unwrap(),
            email: Email::new("swiper@test.local").unwrap(),
            swipes,
            percent: 3,
        }
    }

    fn urls() -> UnsubscribeUrls {
        UnsubscribeUrls {
            page: "https://zwipe.net/unsubscribe?u=1&t=2".to_owned(),
            one_click: "https://api.zwipe.net/api/email/unsubscribe?u=1&t=2".to_owned(),
        }
    }

    #[test]
    fn the_quoted_count_is_the_hundred_below() {
        for (swipes, quoted) in [
            (1_000, 900),
            (1_001, 1_000),
            (1_437, 1_400),
            (1_500, 1_400),
            (12_345, 12_300),
            (0, 0),
        ] {
            assert_eq!(quoted_swipes(swipes), quoted, "{swipes}");
        }
    }

    #[test]
    fn thousands_are_grouped() {
        for (n, text) in [
            (0, "0"),
            (900, "900"),
            (1_000, "1,000"),
            (12_300, "12,300"),
            (1_234_567, "1,234,567"),
        ] {
            assert_eq!(group_thousands(n), text);
        }
    }

    #[test]
    fn the_text_body_is_exactly_the_approved_copy() {
        let body = text_body(&recipient("cardwizard", 1_437), &urls());
        let want = "Hey cardwizard,

You've swiped through more than 1,400 cards, top 3% of Zwipe users.

1. What do you like most that other deck builders can't do? What could be improved?

2. What has made you consider leaving Zwipe and not coming back?

3. I'm thinking about a paid tier:
- AI help with your decks (top 3 best/worst cards, deck playstyle tips, etc.)
- Price tracking with alerts
- Extra themes and early features for supporters
Would you pay a few bucks a month for any of these? Any other ideas?

Thanks,
Scotty

If you don't want emails about Zwipe again, the link below stops them:
https://zwipe.net/unsubscribe?u=1&t=2";
        assert_eq!(body, want);
    }

    #[test]
    fn the_html_body_uses_the_account_email_layout() {
        let body = html_body(&recipient("<b>&co", 2_000), &urls());
        assert!(body.contains("max-width:480px;margin:0 auto;"), "{body}");
        assert!(body.contains(">Hey &lt;b&gt;&amp;co,</p>"), "{body}");
        assert!(body.contains("top 3% of Zwipe users.</p>"), "{body}");
        for question in QUESTIONS {
            assert!(
                body.contains(&format!("margin:0 0 1rem 0;\">{question}</p>")),
                "{question} in its own paragraph: {body}"
            );
        }
        assert!(
            body.contains(&format!("margin:0 0 0 0;\">{PAID_TIER_LEAD}</p>")),
            "{body}"
        );
        assert_eq!(body.matches("<ul ").count(), 1, "{body}");
        for idea in PAID_TIER_IDEAS {
            assert!(body.contains(&format!(">{idea}</li>")), "{idea}: {body}");
        }
        assert!(
            body.contains(&format!("margin:0 0 1rem 0;\">{PAID_TIER_ASK}</p>")),
            "{body}"
        );
        assert!(body.contains(">Thanks,<br>Scotty</p>"), "{body}");
        assert!(
            body.contains(&format!(
                "opacity:0.5;\">{UNSUBSCRIBE_LEAD}<br><a href=\"https://zwipe.net/unsubscribe?u=1&amp;t=2\""
            )),
            "{body}"
        );
        assert!(body.contains(">Unsubscribe</a></p>"), "{body}");
        assert!(
            !body.contains(">https://zwipe.net/unsubscribe"),
            "no raw address: {body}"
        );
        for placeholder in ["{username}", "{swipes}", "{percent}", "{unsubscribe_link}"] {
            assert!(!body.contains(placeholder), "{placeholder}: {body}");
        }
    }

    #[test]
    fn the_email_is_from_scotty_with_one_click_unsubscribe() {
        let email = compose(&recipient("cardwizard", 1_437), &urls(), "me@test.local");
        assert_eq!(email.subject, SUBJECT);
        assert_eq!(email.from_name.as_deref(), Some("Scotty"));
        assert_eq!(email.reply_to.as_deref(), Some("me@test.local"));
        assert_eq!(
            email.headers,
            vec![
                (
                    "List-Unsubscribe".to_owned(),
                    "<https://api.zwipe.net/api/email/unsubscribe?u=1&t=2>".to_owned()
                ),
                (
                    "List-Unsubscribe-Post".to_owned(),
                    "List-Unsubscribe=One-Click".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn the_top_percent_rounds_up_and_stays_between_1_and_100() {
        for (rank, total, percent) in [
            (1, 1_000, 1),
            (10, 1_000, 1),
            (11, 1_000, 2),
            (30, 1_000, 3),
            (31, 1_000, 4),
            (1, 3, 34),
            (3, 3, 100),
            (1, 1, 100),
            (5, 0, 100),
        ] {
            assert_eq!(top_percent(rank, total), percent, "{rank} of {total}");
        }
    }
}
