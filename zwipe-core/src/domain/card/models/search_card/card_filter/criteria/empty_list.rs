//! Lists a [`CardCriteria`](super::CardCriteria) reads off the wire as no filter when they are
//! empty, as the builder's setters do.
//!
//! These are the lists the server's SQL writes one term per item for, inside parentheses that hold
//! nothing else, so an empty one is not valid SQL.

use serde::{Deserialize, Deserializer};

use super::text_cap;

/// Deserializes an optional list, `None` when it is empty.
pub(super) fn list<'de, D, T>(deserializer: D) -> Result<Option<Vec<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.filter(|items| !items.is_empty()))
}

/// Deserializes an optional string list, each item capped, `None` when it is empty.
pub(super) fn text_list<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(text_cap::text_list(deserializer)?.filter(|items| !items.is_empty()))
}
