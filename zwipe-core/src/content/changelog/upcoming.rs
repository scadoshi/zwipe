//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest". The minor
/// version holds the big features; each patch over it groups the smaller
/// changes that belong together.
pub const UPCOMING: &[Release] = &[
    // The drawn logo and faster loading.
    Release {
        version: Version::new(1, 40, 1),
        date: None,
        entries: &[
            "Cards to swipe and your Activity load faster",
            "The Zwipe logo is drawn as a picture, so no seams show between its rows",
        ],
    },
];
