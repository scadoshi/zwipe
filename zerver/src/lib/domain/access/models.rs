//! What a grant is made of: the feature, who gave it, and how it stands.

use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use uuid::Uuid;
use zwipe_core::domain::user::username::Username;

/// A feature handed out account by account. Its name is stored as text, so a new one needs no
/// migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    /// Tune: what a model says about a deck.
    Tune,
}

impl Feature {
    /// Every feature.
    pub const ALL: [Self; 1] = [Self::Tune];

    /// The name a grant is stored under. `zerver-admin` takes and prints [`Feature::name`].
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tune => "tune",
        }
    }

    /// The feature's name in the app, which a command takes and prints.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Tune => "workshop",
        }
    }

    /// The feature a stored grant names, or `None` for a name this build doesn't know.
    #[must_use]
    pub fn from_stored(stored: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|feature| feature.as_str() == stored)
    }
}

impl fmt::Display for Feature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A feature name no feature has.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("no feature named {name} (expected {})", known_features())]
pub struct UnknownFeatureError {
    /// The name as given.
    pub name: String,
}

/// Every feature's name, for an error.
fn known_features() -> String {
    let names: Vec<&str> = Feature::ALL.into_iter().map(Feature::name).collect();
    names.join(", ")
}

impl FromStr for Feature {
    type Err = UnknownFeatureError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|feature| feature.name() == raw)
            .ok_or_else(|| UnknownFeatureError {
                name: raw.to_owned(),
            })
    }
}

/// Who gave a grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The owner, with `zerver-admin`.
    Admin,
    /// A purchase.
    Payment,
}

impl Source {
    /// Every source.
    pub const ALL: [Self; 2] = [Self::Admin, Self::Payment];

    /// The name a grant's source is stored under.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Payment => "payment",
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One grant as it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    /// The grant's id.
    pub id: Uuid,
    /// The account that holds it.
    pub user_id: Uuid,
    /// The feature it gives. `None` for a stored name this build doesn't know, which no request
    /// asks about.
    pub feature: Option<Feature>,
    /// The feature's name as stored.
    pub feature_name: String,
    /// Who gave it. `None` for a stored source this build doesn't know.
    pub source: Option<Source>,
    /// When it was given.
    pub granted_at: DateTime<Utc>,
    /// When it runs out, if it does.
    pub expires_at: Option<DateTime<Utc>>,
    /// When it was taken back, or closed by a newer grant after it ran out.
    pub revoked_at: Option<DateTime<Utc>>,
    /// Fresh runs a day it gives, for a feature that counts runs. `None` means the server's free
    /// number.
    pub daily_runs: Option<NonZeroU32>,
    /// The giver's note.
    pub note: Option<String>,
    /// The id of what paid for it.
    pub external_ref: Option<String>,
}

/// How a grant stands at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Neither taken back nor run out: the account holds the feature.
    Live,
    /// Its time ran out.
    Expired,
    /// It was taken back.
    Revoked,
}

impl Standing {
    /// The word a list shows.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Expired => "expired",
            Self::Revoked => "revoked",
        }
    }
}

impl Grant {
    /// How the grant stands at `now`. A grant taken back reads as revoked even if it had run out.
    #[must_use]
    pub fn standing(&self, now: DateTime<Utc>) -> Standing {
        if self.revoked_at.is_some() {
            Standing::Revoked
        } else if self.expires_at.is_some_and(|at| at <= now) {
            Standing::Expired
        } else {
            Standing::Live
        }
    }
}

/// A grant to give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGrant {
    /// The account that gets it.
    pub user_id: Uuid,
    /// The feature it gives.
    pub feature: Feature,
    /// Who gives it.
    pub source: Source,
    /// When it runs out, if it does.
    pub expires_at: Option<DateTime<Utc>>,
    /// Fresh runs a day it gives. `None` means the server's free number.
    pub daily_runs: Option<NonZeroU32>,
    /// The giver's note.
    pub note: Option<String>,
    /// The id of what paid for it.
    pub external_ref: Option<String>,
}

/// What giving a grant did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrantOutcome {
    /// The grant was stored.
    Granted(Grant),
    /// The account already holds this live grant; nothing changed.
    AlreadyHeld(Grant),
}

/// Which grants a list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GrantFilter {
    /// Only this feature's.
    pub feature: Option<Feature>,
    /// Only this account's.
    pub user_id: Option<Uuid>,
}

/// A grant with the name of the account that holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldGrant {
    /// The account's username.
    pub username: Username,
    /// The grant.
    pub grant: Grant,
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone};

    use super::*;

    fn grant() -> Grant {
        Grant {
            id: Uuid::nil(),
            user_id: Uuid::nil(),
            feature: Some(Feature::Tune),
            feature_name: "tune".to_owned(),
            source: Some(Source::Admin),
            granted_at: Utc.with_ymd_and_hms(2026, 12, 29, 0, 0, 0).unwrap(),
            expires_at: None,
            revoked_at: None,
            daily_runs: None,
            note: None,
            external_ref: None,
        }
    }

    #[test]
    fn every_feature_reads_back_from_its_name_and_no_other_name_does() {
        for feature in Feature::ALL {
            assert_eq!(feature.name().parse::<Feature>(), Ok(feature));
        }
        for raw in ["Workshop", "tune", "cuts", "", " workshop"] {
            let err = raw.parse::<Feature>().unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("no feature named {raw} (expected workshop)")
            );
        }
    }

    #[test]
    fn a_stored_grant_keeps_its_stored_name_apart_from_the_command_s() {
        for feature in Feature::ALL {
            assert_eq!(Feature::from_stored(feature.as_str()), Some(feature));
        }
        assert_eq!(Feature::from_stored("tune"), Some(Feature::Tune));
        assert_eq!(Feature::from_stored("workshop"), None);
    }

    #[test]
    fn a_grant_is_live_until_it_runs_out_or_is_taken_back() {
        let now = Utc.with_ymd_and_hms(2026, 12, 30, 0, 0, 0).unwrap();
        let mut grant = grant();
        assert_eq!(grant.standing(now), Standing::Live);
        grant.expires_at = Some(now + Duration::seconds(1));
        assert_eq!(grant.standing(now), Standing::Live);
        grant.expires_at = Some(now);
        assert_eq!(
            grant.standing(now),
            Standing::Expired,
            "the instant it ends"
        );
        grant.revoked_at = Some(now);
        assert_eq!(grant.standing(now), Standing::Revoked);
    }
}
