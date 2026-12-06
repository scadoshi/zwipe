//! The 1.30 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_30_0: Release = Release {
    version: Version::new(1, 30, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 5),
    entries: &[
        "Foil, etched and foil-treatment cards shine wherever their image shows",
        "Each deck card keeps its finish, picked in Printings, and its sheen and prices follow it",
        "Printings shows foil prices and has an Image button to see a printing up close",
        "Send to, import and export keep a card's finish",
        "A lifted foil or etched printing shows its foil, and so does a surge, galaxy or other foil treatment",
        "A Foil effect setting shows every lifted card as a nonfoil when turned off",
    ],
};
