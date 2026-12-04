//! Campaigns: a named one-time send, the accounts it goes to, and how each send ended.

use std::fmt;
use std::str::FromStr;

use uuid::Uuid;
use zwipe_core::domain::Email;
use zwipe_core::domain::user::username::Username;

/// Longest campaign name accepted.
const MAX_CAMPAIGN_LEN: usize = 64;

/// Why a campaign name was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidCampaign {
    /// Empty or longer than the maximum.
    #[error("a campaign name is 1 to {MAX_CAMPAIGN_LEN} characters")]
    Length,
    /// A character other than a lowercase letter, a digit or a hyphen.
    #[error("a campaign name uses only lowercase letters, digits and hyphens")]
    Character,
}

/// A campaign's name, the key that keeps it from reaching one account twice: lowercase letters,
/// digits and hyphens, such as `feedback-2026-12`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Campaign(String);

impl FromStr for Campaign {
    type Err = InvalidCampaign;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        if raw.is_empty() || raw.len() > MAX_CAMPAIGN_LEN {
            return Err(InvalidCampaign::Length);
        }
        if !raw
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(InvalidCampaign::Character);
        }
        Ok(Self(raw.to_owned()))
    }
}

impl AsRef<str> for Campaign {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Campaign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An account a campaign can go to: verified, not locked, not opted out, and with no pending or
/// sent row for the campaign.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipient {
    /// The account.
    pub user_id: Uuid,
    /// Its username, for the greeting.
    pub username: Username,
    /// Its verified address.
    pub email: Email,
    /// Its lifetime swipes in every direction.
    pub swipes: u64,
    /// The top percent its swipes put it in among every account, 1 to 100.
    pub percent: u64,
}

/// Where a campaign send stands, as the `email_campaign_send.status` column stores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendStatus {
    /// Claimed, and the email may or may not have gone. A rerun skips it.
    Pending,
    /// The provider took the email.
    Sent,
    /// The provider refused it, so nothing went. A rerun tries it again.
    Failed,
}

impl SendStatus {
    /// The column's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Sent => "sent",
            Self::Failed => "failed",
        }
    }
}

impl fmt::Display for SendStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_campaign_name_is_short_lowercase_and_hyphenated() {
        assert!("feedback-2026-12".parse::<Campaign>().is_ok());
        assert_eq!("".parse::<Campaign>(), Err(InvalidCampaign::Length));
        assert_eq!(
            "a".repeat(MAX_CAMPAIGN_LEN + 1).parse::<Campaign>(),
            Err(InvalidCampaign::Length)
        );
        for bad in ["Feedback", "feedback 1", "feedback_1", "café"] {
            assert_eq!(
                bad.parse::<Campaign>(),
                Err(InvalidCampaign::Character),
                "{bad}"
            );
        }
    }
}
