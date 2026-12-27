//! Resend email adapter: implements [`EmailSender`]
//! via the [Resend](https://resend.com) HTTP API.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::domain::email::models::{SendEmail, SendEmailError};
use crate::domain::email::ports::{EmailSender, SendEmailFuture};

/// How long one send may take before it counts as broken off.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

/// The body `POST /emails` takes; the plain text, reply-to and headers go only when set.
#[derive(Debug, serde::Serialize)]
struct ResendEmail<'email> {
    /// The sending address.
    from: String,
    /// The one recipient.
    to: [&'email str; 1],
    /// The subject line.
    subject: &'email str,
    /// The HTML body.
    html: &'email str,
    /// The plain-text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'email str>,
    /// Where a reply goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<&'email str>,
    /// Extra headers, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    headers: BTreeMap<&'email str, &'email str>,
}

/// `from`, with its display name replaced by `name` when one is given: `"Zwipe <a@b>"` or
/// `"a@b"` under `Some("Scotty")` both become `"Scotty <a@b>"`.
fn sender(from: &str, name: Option<&str>) -> String {
    let Some(name) = name else {
        return from.to_owned();
    };
    let address = from
        .rsplit_once('<')
        .and_then(|(_, rest)| rest.split_once('>'))
        .map_or(from, |(address, _)| address)
        .trim();
    format!("{name} <{address}>")
}

/// Resend HTTP API adapter.
///
/// Calls `POST https://api.resend.com/emails` using `reqwest` (already a workspace dep).
/// Construct once and clone into services: the inner [`reqwest::Client`] is a connection pool.
#[derive(Debug, Clone)]
pub struct Resend {
    client: reqwest::Client,
    api_key: String,
    from_email: String,
}

impl Resend {
    /// Creates a new Resend adapter.
    ///
    /// # Arguments
    ///
    /// * `api_key` - Resend API key (from `RESEND_API_KEY` env var)
    /// * `from_email` - Sender address (e.g. `"noreply@zwipe.net"`)
    pub fn new(api_key: String, from_email: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key,
            from_email,
        }
    }
}

impl EmailSender for Resend {
    fn send_email(&self, email: SendEmail) -> SendEmailFuture<'_> {
        Box::pin(self.send(email))
    }
}

impl Resend {
    /// Posts one email to the Resend API.
    async fn send(&self, email: SendEmail) -> Result<(), SendEmailError> {
        let body = ResendEmail {
            from: sender(&self.from_email, email.from_name.as_deref()),
            to: [email.to.as_str()],
            subject: &email.subject,
            html: &email.html_body,
            text: email.text_body.as_deref(),
            reply_to: email.reply_to.as_deref(),
            headers: email
                .headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect(),
        };

        let response = self
            .client
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.api_key)
            .json(&body)
            .timeout(SEND_TIMEOUT)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    SendEmailError::Unreachable(e.into())
                } else {
                    SendEmailError::Network(e.into())
                }
            })?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            tracing::error!(event = "email_send_failure", status = status, body = %body);
            return Err(SendEmailError::ApiError(status, body));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_sends_text_and_reply_to_only_when_set() {
        let plain = serde_json::to_value(ResendEmail {
            from: "Zwipe <noreply@zwipe.net>".to_owned(),
            to: ["a@test.local"],
            subject: "Hi",
            html: "<p>Hi</p>",
            text: None,
            reply_to: None,
            headers: BTreeMap::new(),
        })
        .unwrap();
        assert_eq!(
            plain,
            serde_json::json!({
                "from": "Zwipe <noreply@zwipe.net>",
                "to": ["a@test.local"],
                "subject": "Hi",
                "html": "<p>Hi</p>",
            })
        );
        let full = serde_json::to_value(ResendEmail {
            from: "Zwipe <support@zwipe.net>".to_owned(),
            to: ["a@test.local"],
            subject: "Hi",
            html: "<p>Hi</p>",
            text: Some("Hi"),
            reply_to: Some("scotty@zwipe.net"),
            headers: BTreeMap::from([("List-Unsubscribe-Post", "List-Unsubscribe=One-Click")]),
        })
        .unwrap();
        assert_eq!(full["text"], "Hi");
        assert_eq!(full["reply_to"], "scotty@zwipe.net");
        assert_eq!(
            full["headers"],
            serde_json::json!({"List-Unsubscribe-Post": "List-Unsubscribe=One-Click"})
        );
    }

    #[test]
    fn a_from_name_replaces_the_display_name_and_keeps_the_address() {
        assert_eq!(
            sender("Zwipe <support@zwipe.net>", None),
            "Zwipe <support@zwipe.net>"
        );
        assert_eq!(
            sender("Zwipe <support@zwipe.net>", Some("Scotty")),
            "Scotty <support@zwipe.net>"
        );
        assert_eq!(
            sender("support@zwipe.net", Some("Scotty")),
            "Scotty <support@zwipe.net>"
        );
    }
}
