//! The one-time feedback email Scotty sends to the accounts that swipe the most.

use crate::domain::email::layout::{self, Gap};
use crate::domain::email::models::SendEmail;
use crate::domain::outreach::models::campaign::Recipient;

/// The subject line.
pub const SUBJECT: &str = "A quick question from the person who makes Zwipe";

/// The sender's display name.
pub const FROM_NAME: &str = "Scotty";

/// The paragraph after the greeting; `{swipes}` and `{percent}` are filled in.
const INTRO: &str = "I'm Scotty. I build Zwipe on my own. You've swiped through more than {swipes} cards, which puts you in the top {percent}% of Zwipe users, so I'd like to hear from you directly.";

/// The three questions, numbered.
const QUESTIONS: [&str; 3] = [
    "1. What are your favorite things in Zwipe that you can't do in other deck builders?",
    "2. Was there a bug, a missing feature, or something about how Zwipe works that made you think about leaving your decks in one of the big deck builders and not coming back?",
    "3. I'm thinking about a paid tier. Would any of these be worth paying for, and which first? AI help with your decks (what to cut, what to add), price tracking with alerts, or a supporter tier with extra themes and early features. Anything else you'd pay for?",
];

/// The line before the unsubscribe link.
const UNSUBSCRIBE_LEAD: &str =
    "If you don't want emails about Zwipe again, the link below stops them:";

/// The sign-off, one line each.
const SIGN_OFF: [&str; 2] = ["Thanks for using it,", "Scotty"];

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
    let [sign_off, name] = SIGN_OFF;
    format!(
        "Hey {},\n\n{}\n\n{}\n\n{UNSUBSCRIBE_LEAD}\n{}\n\n{sign_off}\n{name}",
        &*recipient.username,
        intro(recipient),
        QUESTIONS.join("\n"),
        urls.page,
    )
}

/// The HTML twin of [`text_body`], in the layout the account emails use: each question its own
/// paragraph, and the unsubscribe line as the muted footer, its link reading "Unsubscribe".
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
fn escape_html(value: &str) -> String {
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
    fn the_text_body_is_the_approved_copy() {
        let body = text_body(&recipient("cardwizard", 1_437), &urls());
        assert!(body.starts_with("Hey cardwizard,\n\nI'm Scotty."), "{body}");
        assert!(
            body.contains("more than 1,400 cards, which puts you in the top 3% of Zwipe users, so"),
            "{body}"
        );
        assert!(
            body.contains("\n\n1. What are your favorite things in Zwipe that you can't do in other deck builders?\n2. Was there a bug,"),
            "{body}"
        );
        assert!(
            body.contains("\n3. I'm thinking about a paid tier. Would any of these be worth paying for, and which first? AI help with your decks (what to cut, what to add), price tracking with alerts, or a supporter tier with extra themes and early features. Anything else you'd pay for?\n\nIf you don't want"),
            "{body}"
        );
        assert!(!body.contains("PENDING"), "{body}");
        assert!(
            body.contains("\n\nIf you don't want emails about Zwipe again, the link below stops them:\nhttps://zwipe.net/unsubscribe?u=1&t=2\n\nThanks for using it,"),
            "{body}"
        );
        assert!(!body.contains("only time"), "{body}");
        assert!(body.ends_with("Thanks for using it,\nScotty"), "{body}");
        assert!(!body.contains('{'), "every placeholder filled: {body}");
    }

    #[test]
    fn the_text_body_is_exactly_the_approved_copy() {
        let body = text_body(&recipient("cardwizard", 1_437), &urls());
        let want = "Hey cardwizard,

I'm Scotty. I build Zwipe on my own. You've swiped through more than 1,400 cards, which puts you in the top 3% of Zwipe users, so I'd like to hear from you directly.

1. What are your favorite things in Zwipe that you can't do in other deck builders?
2. Was there a bug, a missing feature, or something about how Zwipe works that made you think about leaving your decks in one of the big deck builders and not coming back?
3. I'm thinking about a paid tier. Would any of these be worth paying for, and which first? AI help with your decks (what to cut, what to add), price tracking with alerts, or a supporter tier with extra themes and early features. Anything else you'd pay for?

If you don't want emails about Zwipe again, the link below stops them:
https://zwipe.net/unsubscribe?u=1&t=2

Thanks for using it,
Scotty";
        assert_eq!(body, want);
    }

    #[test]
    fn the_html_body_uses_the_account_email_layout() {
        let body = html_body(&recipient("<b>&co", 2_000), &urls());
        assert!(body.contains("max-width:480px;margin:0 auto;"), "{body}");
        assert!(body.contains(">Hey &lt;b&gt;&amp;co,</p>"), "{body}");
        for question in QUESTIONS {
            assert!(
                body.contains(&format!("margin:0 0 1rem 0;\">{question}</p>")),
                "{question} in its own paragraph: {body}"
            );
        }
        assert!(body.contains("top 3% of Zwipe users"), "{body}");
        assert!(
            body.contains(">Thanks for using it,<br>Scotty</p>"),
            "{body}"
        );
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
