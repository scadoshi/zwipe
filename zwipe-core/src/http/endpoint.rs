//! One description per API call: method, path, auth, body and response type.
//!
//! An endpoint is a value, so paths that interpolate an id carry it
//! (`GetDeck(deck_id)`). Clients drive every call from this, which is what
//! keeps method and path from drifting apart: `/api/deck` is a POST to create
//! and a GET to list, and only this trait can say which.
//!
//! Transport lives in the client, not here; core stays free of reqwest.

use std::borrow::Cow;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// HTTP methods the API uses. Defined here so core needs no `http` dependency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Reads a resource; never carries a body.
    Get,
    /// Creates a resource or runs an action.
    Post,
    /// Replaces a resource in full.
    Put,
    /// Updates part of a resource.
    Patch,
    /// Removes a resource.
    Delete,
}

impl Method {
    /// The wire spelling, e.g. `"GET"`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

/// The request header naming the device's IANA time zone, such as `America/Los_Angeles`.
/// Without it, or with a name that is no zone, days are UTC days.
pub const TIME_ZONE_HEADER: &str = "x-time-zone";

/// A single API call.
///
/// Both halves of the contract are typed. `Request` is the body this call
/// accepts and `Response` is what it answers, so a mismatched body is a
/// compile error rather than a 422 discovered on a device.
///
/// `Response` is `()` for endpoints that answer 204: an empty body decodes as
/// `null`, which is exactly what `()` deserializes from. `Request` is `()` for
/// the bodyless ones, which never send it. Associated-type defaults are
/// unstable, so those spell it out.
pub trait Endpoint {
    /// HTTP method.
    const METHOD: Method;
    /// Whether the call carries a bearer token.
    const AUTH: bool = true;
    /// Whether a call that doesn't need a token sends one when the caller holds a session, for a
    /// route open to signed-out callers that answers a signed-in one with their settings. Only
    /// read when [`AUTH`](Self::AUTH) is off.
    const AUTH_OPTIONAL: bool = false;
    /// Whether the call names the device's time zone in [`TIME_ZONE_HEADER`], for an answer
    /// that depends on where the user's day starts.
    const TIME_ZONE: bool = false;
    /// Whether a browser sends and stores cookies on the call. Only the web
    /// session endpoints set it; every other call stays cookie-free.
    const CREDENTIALS: bool = false;
    /// Whether a browser revalidates its cached copy with the server before
    /// using it, for an answer that changes on a deploy. Off by default, so
    /// other calls keep whatever caching their headers allow.
    const REVALIDATE: bool = false;
    /// Whether sending the call a second time leaves the server as one send does: it sets a
    /// value, upserts a row, or imports a list whose quantities it sets. A client sends such a
    /// call once more when the reply to the first is lost. Off by default, so a call that adds
    /// or makes something goes once; a delete stays off too, since its second send answers 404.
    const IDEMPOTENT: bool = false;
    /// Body this call accepts. `()` when it sends none.
    type Request: Serialize;
    /// Decoded success body.
    type Response: DeserializeOwned;

    /// Absolute path, ids interpolated.
    ///
    /// `Cow` so a fixed path borrows its const instead of allocating a copy
    /// of it; only the id-carrying paths build a `String`.
    fn path(&self) -> Cow<'static, str>;

    /// Query string without the leading `?`, or `None` for no query.
    ///
    /// Kept apart from [`path`](Self::path) because `Url::set_path`
    /// percent-encodes a `?`, so a query folded into the path never reaches
    /// the server as one.
    fn query(&self) -> Option<String> {
        None
    }

    /// JSON request body, or `None` to send none.
    ///
    /// Bodyless calls must return `None`: sending `null` on a GET would put a
    /// body on the wire where shipped clients send none.
    fn body(&self) -> Option<&Self::Request> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 204 contract: an empty body is read as `null`, and `()`
    /// deserializes from `null`. Endpoints returning no content depend on it.
    #[test]
    fn unit_decodes_from_null() {
        let decoded: () = serde_json::from_str("null").unwrap();
        assert_eq!(decoded, ());
    }

    /// A typed body serializes its keys in declaration order, while one sent
    /// through `serde_json::Value`, whose map is a `BTreeMap` here, sorts them
    /// alphabetically.
    ///
    /// The bytes differ, so this pins what matters: the two are the same
    /// document. JSON object order carries no meaning and serde ignores it
    /// when decoding.
    #[test]
    fn typing_the_body_changes_key_order_but_not_the_document() {
        #[derive(serde::Serialize)]
        struct Body {
            zeta: u8,
            alpha: u8,
        }
        let body = Body { zeta: 1, alpha: 2 };

        let typed = serde_json::to_string(&body).unwrap();
        let via_value = serde_json::to_string(&serde_json::to_value(&body).unwrap()).unwrap();

        assert_ne!(typed, via_value, "if these match, the premise changed");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&typed).unwrap(),
            serde_json::from_str::<serde_json::Value>(&via_value).unwrap(),
            "same document, different key order"
        );
    }

    #[test]
    fn methods_spell_themselves() {
        assert_eq!(Method::Get.as_str(), "GET");
        assert_eq!(Method::Delete.as_str(), "DELETE");
    }
}
