//! The 1.11 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_11_6: Release = Release {
    version: Version::new(1, 11, 6),
    date: NaiveDate::from_ymd_opt(2026, 10, 18),
    entries: &[
        "Hint text no longer fades out at the edges when it all fits",
        "iOS: the app icon on Profile can be drawn in any theme's colors, dark or light",
    ],
};

pub(crate) const V1_11_5: Release = Release {
    version: Version::new(1, 11, 5),
    date: NaiveDate::from_ymd_opt(2026, 10, 16),
    entries: &[
        "Reset password shows its outcome in a panel",
        "Dialogs fade out when they close",
        "Disabled dialog buttons look disabled",
    ],
};

pub(crate) const V1_11_4: Release = Release {
    version: Version::new(1, 11, 4),
    date: NaiveDate::from_ymd_opt(2026, 10, 11),
    entries: &[
        "Switching dark mode sweeps the new theme across the screen again instead of cutting to it",
    ],
};

pub(crate) const V1_11_3: Release = Release {
    version: Version::new(1, 11, 3),
    date: NaiveDate::from_ymd_opt(2026, 10, 11),
    entries: &[
        "Home counters show the last numbers fetched when there is no connection",
        "Home no longer shows an error when its counters cannot be refreshed",
        "Messages show two lines until tapped, then the whole text",
        "Long messages wrap instead of running off the screen",
        "Requests give up after thirty seconds instead of waiting forever",
        "Changing your email no longer writes the new address to the device log",
        "Android: the sign-in session is left out of device backups",
        "Too many wrong passwords lock out only the device that sent them",
    ],
};

pub(crate) const V1_11_2: Release = Release {
    version: Version::new(1, 11, 2),
    date: NaiveDate::from_ymd_opt(2026, 10, 9),
    entries: &[
        "Sessions renew a couple of minutes before they expire",
        "Logging out ends every device's session within minutes",
    ],
};

pub(crate) const V1_11_1: Release = Release {
    version: Version::new(1, 11, 1),
    date: NaiveDate::from_ymd_opt(2026, 10, 9),
    entries: &["The light and dark switch moves into the Theme row on Profile"],
};

pub(crate) const V1_11_0: Release = Release {
    version: Version::new(1, 11, 0),
    date: NaiveDate::from_ymd_opt(2026, 10, 9),
    entries: &[
        "A ? beside the new password field lists the password rules",
        "Privacy policy says where data is stored and how to request a copy",
        "Numbers, names and links each have their own color in every theme",
        "Titles, selections and labels use the colors each theme's own editor scheme gives them",
        "Theme picker swatches show each theme's six palette colors",
        "Verification and password reset emails show their link as plain text",
        "The chip under the home counters says all users",
        "Screen titles use one capitalization style",
        "Panels sit the same distance apart on every screen",
    ],
};
