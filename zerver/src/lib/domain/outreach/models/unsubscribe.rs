//! Signed unsubscribe links: an account id and an HMAC-SHA256 tag over it, keyed by a server
//! secret, so a link stops emails for its own account and no other.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use uuid::Uuid;

/// HMAC-SHA256, the unsubscribe tag's algorithm.
type HmacSha256 = Hmac<Sha256>;

/// Shortest secret accepted, in bytes: the length of the tag it keys.
const MIN_SECRET_LEN: usize = 32;

/// Domain separation for the tag, so it never matches a MAC made with the same key for another
/// purpose. A new version string invalidates every link sent under the old one.
const TAG_CONTEXT: &[u8] = b"zwipe-unsubscribe-v1:";

/// Why an unsubscribe secret was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnsubscribeSecretError {
    /// Shorter than the minimum.
    #[error("the unsubscribe secret must be at least {MIN_SECRET_LEN} characters")]
    TooShort,
    /// HMAC refused it as a key, which it never does for a key of any length.
    #[error("the unsubscribe secret is not a usable key")]
    Unusable,
}

/// The server secret that keys every unsubscribe link. Changing it breaks every link already
/// sent, so it is set once per server and kept.
#[derive(Clone)]
pub struct UnsubscribeSecret {
    /// The MAC keyed with the secret, cloned for each tag.
    keyed: HmacSha256,
}

/// Redacted: a leaked secret lets anyone unsubscribe any account.
impl std::fmt::Debug for UnsubscribeSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UnsubscribeSecret(REDACTED)")
    }
}

impl UnsubscribeSecret {
    /// Takes `raw` as the secret.
    ///
    /// # Errors
    ///
    /// [`UnsubscribeSecretError::TooShort`] when `raw` is shorter than 32 bytes.
    pub fn new(raw: &str) -> Result<Self, UnsubscribeSecretError> {
        if raw.len() < MIN_SECRET_LEN {
            return Err(UnsubscribeSecretError::TooShort);
        }
        let keyed = HmacSha256::new_from_slice(raw.as_bytes())
            .map_err(|_| UnsubscribeSecretError::Unusable)?;
        Ok(Self { keyed })
    }

    /// The MAC over `user_id`, ready for its final step.
    fn mac(&self, user_id: Uuid) -> HmacSha256 {
        let mut mac = self.keyed.clone();
        mac.update(TAG_CONTEXT);
        mac.update(user_id.as_bytes());
        mac
    }

    /// The link's tag for `user_id`, as lowercase hex.
    #[must_use]
    pub fn tag(&self, user_id: Uuid) -> String {
        hex::encode(self.mac(user_id).finalize().into_bytes())
    }

    /// Whether `tag` is `user_id`'s tag, compared in constant time.
    #[must_use]
    pub fn verifies(&self, user_id: Uuid, tag: &str) -> bool {
        let Ok(bytes) = hex::decode(tag) else {
            return false;
        };
        self.mac(user_id).verify_slice(&bytes).is_ok()
    }
}

/// The two query parameters an unsubscribe link carries, as they arrived: `u`, the account id,
/// and `t`, its tag. Either may be missing or malformed until [`UnsubscribeLink::account`] checks
/// them.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
pub struct UnsubscribeLink {
    /// The account id.
    #[serde(default)]
    pub u: Option<String>,
    /// The tag over it.
    #[serde(default)]
    pub t: Option<String>,
}

impl UnsubscribeLink {
    /// The link for `user_id` under `secret`.
    #[must_use]
    pub fn new(secret: &UnsubscribeSecret, user_id: Uuid) -> Self {
        Self {
            u: Some(user_id.to_string()),
            t: Some(secret.tag(user_id)),
        }
    }

    /// The account this link stops emails for, when its tag verifies under `secret`.
    #[must_use]
    pub fn account(&self, secret: &UnsubscribeSecret) -> Option<Uuid> {
        let user_id: Uuid = self.u.as_deref()?.parse().ok()?;
        secret
            .verifies(user_id, self.t.as_deref()?)
            .then_some(user_id)
    }

    /// The query string, `u=..&t=..`, for a link that came from [`UnsubscribeLink::new`]: both
    /// parts are a uuid and hex, so neither needs escaping.
    #[must_use]
    pub fn query(&self) -> String {
        format!(
            "u={}&t={}",
            self.u.as_deref().unwrap_or_default(),
            self.t.as_deref().unwrap_or_default()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(fill: char) -> UnsubscribeSecret {
        UnsubscribeSecret::new(&fill.to_string().repeat(MIN_SECRET_LEN)).unwrap()
    }

    #[test]
    fn a_short_secret_is_refused() {
        assert_eq!(
            UnsubscribeSecret::new(&"x".repeat(MIN_SECRET_LEN - 1)).unwrap_err(),
            UnsubscribeSecretError::TooShort
        );
    }

    #[test]
    fn a_link_names_its_own_account_and_no_other() {
        let key = secret('k');
        let id = Uuid::new_v4();
        let link = UnsubscribeLink::new(&key, id);
        assert_eq!(link.account(&key), Some(id));

        let other = UnsubscribeLink {
            u: Some(Uuid::new_v4().to_string()),
            t: link.t.clone(),
        };
        assert_eq!(other.account(&key), None, "a tag is bound to its account");
        assert_eq!(
            link.account(&secret('j')),
            None,
            "a tag is bound to its key"
        );
    }

    #[test]
    fn a_tag_is_stable_and_64_hex_characters() {
        let key = secret('k');
        let id = Uuid::nil();
        assert_eq!(key.tag(id), key.tag(id));
        assert_eq!(key.tag(id).len(), 64);
        assert!(key.tag(id).chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn a_malformed_link_names_no_account() {
        let key = secret('k');
        let id = Uuid::new_v4();
        let tag = key.tag(id);
        for link in [
            UnsubscribeLink::default(),
            UnsubscribeLink {
                u: Some(id.to_string()),
                t: None,
            },
            UnsubscribeLink {
                u: None,
                t: Some(tag.clone()),
            },
            UnsubscribeLink {
                u: Some("not-a-uuid".to_owned()),
                t: Some(tag.clone()),
            },
            UnsubscribeLink {
                u: Some(id.to_string()),
                t: Some("zz".to_owned()),
            },
            UnsubscribeLink {
                u: Some(id.to_string()),
                t: tag.get(..62).map(str::to_owned),
            },
        ] {
            assert_eq!(link.account(&key), None, "{link:?}");
        }
    }

    #[test]
    fn the_query_carries_both_parts() {
        let key = secret('k');
        let id = Uuid::nil();
        let query = UnsubscribeLink::new(&key, id).query();
        assert_eq!(query, format!("u={id}&t={}", key.tag(id)));
    }

    #[test]
    fn the_debug_output_hides_the_secret() {
        let debug = format!("{:?}", secret('q'));
        assert!(!debug.contains("qqqq"), "{debug}");
    }
}
