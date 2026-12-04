//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// changelog with an "Upcoming" badge instead of "Latest".
pub const UPCOMING: &[Release] = &[Release {
    version: Version::new(1, 27, 1),
    date: None,
    entries: &[
        "Card search results are titled Search results, with what you searched over the results",
        "The privacy policy covers occasional product and feedback emails, each with a link that stops them",
    ],
}];
