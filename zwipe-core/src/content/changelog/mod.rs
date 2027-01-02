//! Shared changelog data.
//!
//! The release history, compiled into every surface: the website (`zite`) and
//! the app (`zwiper`) render it, and the server (`zerver`) serves it at
//! `/api/changelog` so new clients can fetch fresh entries without an app
//! resubmit. This is the single source of truth; the wire types in
//! [`crate::http::contracts::changelog`] project it into an owned, serializable
//! response.
//!
//! Data lives here (pure, no UI deps) rather than in `components` so the
//! server can serve it without depending on a UI crate.

use chrono::NaiveDate;

use crate::version::Version;

/// How a release date reads on every surface, e.g. `"Oct 9, 2026"`. Also the
/// format of the wire's `date` string, which apps up to 1.13.0 show as is.
pub const DISPLAY_DATE_FORMAT: &str = "%b %-d, %Y";

/// One version and its notes, dated the day its build was cut and submitted
/// to the stores; newest first. Each entry is a phrase saying what changed,
/// with no period and no examples. The tests hold the parts of that a
/// machine can check, in `tests.rs`.
#[derive(Debug)]
pub struct Release {
    /// The release number.
    pub version: Version,
    /// The day its build was cut and submitted, not the day it went live.
    /// `None` only for [`UPCOMING`], which has not been cut.
    /// `NaiveDate::from_ymd_opt` keeps this const; a test checks every
    /// shipped release got a valid date.
    pub date: Option<NaiveDate>,
    /// User-facing release notes, one phrase per entry.
    pub entries: &'static [&'static str],
}

/// The version last submitted to the App Store and Play: the changelog
/// marks it Mobile, and a newer shipped release Web, since the web deploys
/// ahead of the stores. Bump it when the mobile build is submitted, on
/// submission day, not when review clears; until Apple and Google release
/// it, a phone may still offer the version before. Compiled in, not
/// served: each client reads its own copy.
pub const MOBILE_STORE_VERSION: Version = Version::new(1, 37, 0);

/// Versions in progress for the next release. Rendered at the top of the
mod releases;
mod upcoming;

#[cfg(test)]
mod tests;

pub use upcoming::UPCOMING;

/// Shipped releases, newest first.
pub const RELEASES: &[Release] = &[
    releases::v1_40::V1_40_0,
    releases::v1_39::V1_39_3,
    releases::v1_39::V1_39_2,
    releases::v1_39::V1_39_1,
    releases::v1_39::V1_39_0,
    releases::v1_38::V1_38_12,
    releases::v1_38::V1_38_11,
    releases::v1_38::V1_38_10,
    releases::v1_38::V1_38_9,
    releases::v1_38::V1_38_8,
    releases::v1_38::V1_38_7,
    releases::v1_38::V1_38_6,
    releases::v1_38::V1_38_5,
    releases::v1_38::V1_38_4,
    releases::v1_38::V1_38_3,
    releases::v1_38::V1_38_2,
    releases::v1_38::V1_38_1,
    releases::v1_38::V1_38_0,
    releases::v1_37::V1_37_0,
    releases::v1_36::V1_36_4,
    releases::v1_36::V1_36_3,
    releases::v1_36::V1_36_2,
    releases::v1_36::V1_36_1,
    releases::v1_36::V1_36_0,
    releases::v1_35::V1_35_0,
    releases::v1_34::V1_34_0,
    releases::v1_33::V1_33_0,
    releases::v1_32::V1_32_0,
    releases::v1_31::V1_31_2,
    releases::v1_31::V1_31_1,
    releases::v1_31::V1_31_0,
    releases::v1_30::V1_30_0,
    releases::v1_29::V1_29_0,
    releases::v1_28::V1_28_0,
    releases::v1_27::V1_27_2,
    releases::v1_27::V1_27_1,
    releases::v1_27::V1_27_0,
    releases::v1_26::V1_26_5,
    releases::v1_26::V1_26_4,
    releases::v1_26::V1_26_3,
    releases::v1_26::V1_26_2,
    releases::v1_26::V1_26_1,
    releases::v1_26::V1_26_0,
    releases::v1_25::V1_25_0,
    releases::v1_24::V1_24_0,
    releases::v1_23::V1_23_2,
    releases::v1_23::V1_23_1,
    releases::v1_23::V1_23_0,
    releases::v1_22::V1_22_0,
    releases::v1_21::V1_21_10,
    releases::v1_21::V1_21_9,
    releases::v1_21::V1_21_8,
    releases::v1_21::V1_21_7,
    releases::v1_21::V1_21_4,
    releases::v1_21::V1_21_3,
    releases::v1_21::V1_21_2,
    releases::v1_21::V1_21_1,
    releases::v1_21::V1_21_0,
    releases::v1_20::V1_20_5,
    releases::v1_20::V1_20_4,
    releases::v1_20::V1_20_3,
    releases::v1_20::V1_20_2,
    releases::v1_20::V1_20_1,
    releases::v1_20::V1_20_0,
    releases::v1_19::V1_19_12,
    releases::v1_19::V1_19_11,
    releases::v1_19::V1_19_10,
    releases::v1_19::V1_19_9,
    releases::v1_19::V1_19_8,
    releases::v1_19::V1_19_7,
    releases::v1_19::V1_19_6,
    releases::v1_19::V1_19_5,
    releases::v1_19::V1_19_4,
    releases::v1_19::V1_19_3,
    releases::v1_19::V1_19_2,
    releases::v1_19::V1_19_1,
    releases::v1_19::V1_19_0,
    releases::v1_18::V1_18_17,
    releases::v1_18::V1_18_16,
    releases::v1_18::V1_18_15,
    releases::v1_18::V1_18_14,
    releases::v1_18::V1_18_13,
    releases::v1_18::V1_18_12,
    releases::v1_18::V1_18_11,
    releases::v1_18::V1_18_10,
    releases::v1_18::V1_18_9,
    releases::v1_18::V1_18_8,
    releases::v1_18::V1_18_7,
    releases::v1_18::V1_18_6,
    releases::v1_18::V1_18_5,
    releases::v1_18::V1_18_4,
    releases::v1_18::V1_18_3,
    releases::v1_18::V1_18_2,
    releases::v1_18::V1_18_1,
    releases::v1_18::V1_18_0,
    releases::v1_17::V1_17_0,
    releases::v1_16::V1_16_2,
    releases::v1_16::V1_16_1,
    releases::v1_16::V1_16_0,
    releases::v1_15::V1_15_0,
    releases::v1_14::V1_14_0,
    releases::v1_13::V1_13_0,
    releases::v1_12::V1_12_2,
    releases::v1_12::V1_12_1,
    releases::v1_12::V1_12_0,
    releases::v1_11::V1_11_6,
    releases::v1_11::V1_11_5,
    releases::v1_11::V1_11_4,
    releases::v1_11::V1_11_3,
    releases::v1_11::V1_11_2,
    releases::v1_11::V1_11_1,
    releases::v1_11::V1_11_0,
    releases::v1_10::V1_10_7,
    releases::v1_10::V1_10_6,
    releases::v1_10::V1_10_5,
    releases::v1_10::V1_10_4,
    releases::v1_10::V1_10_3,
    releases::v1_10::V1_10_2,
    releases::v1_10::V1_10_1,
    releases::v1_10::V1_10_0,
    releases::v1_9::V1_9_3,
    releases::v1_9::V1_9_2,
    releases::v1_9::V1_9_1,
    releases::v1_9::V1_9_0,
    releases::v1_8::V1_8_1,
    releases::v1_8::V1_8_0,
    releases::v1_7::V1_7_6,
    releases::v1_7::V1_7_5,
    releases::v1_7::V1_7_4,
    releases::v1_7::V1_7_3,
    releases::v1_7::V1_7_2,
    releases::v1_7::V1_7_1,
    releases::v1_7::V1_7_0,
    releases::v1_6::V1_6_0,
    releases::v1_5::V1_5_0,
    releases::v1_4::V1_4_0,
    releases::v1_3::V1_3_1,
    releases::v1_3::V1_3_0,
    releases::v1_2::V1_2_1,
    releases::v1_2::V1_2_0,
    releases::v1_1::V1_1_4,
    releases::v1_1::V1_1_3,
    releases::v1_1::V1_1_2,
    releases::v1_1::V1_1_1,
    releases::v1_1::V1_1_0,
    releases::v1_0::V1_0_10,
    releases::v1_0::V1_0_9,
    releases::v1_0::V1_0_7,
    releases::v1_0::V1_0_6,
    releases::v1_0::V1_0_2,
    releases::v1_0::V1_0_1,
    releases::v1_0::V1_0_0,
];
