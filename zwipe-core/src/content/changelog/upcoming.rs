//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest".
pub const UPCOMING: &[Release] = &[Release {
    version: Version::new(1, 36, 0),
    date: None,
    entries: &["Export lists each board A to Z"],
}];
