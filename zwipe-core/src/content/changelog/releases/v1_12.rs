//! The 1.12 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_12_2: Release = Release {
    version: Version::new(1, 12, 2),
    date: NaiveDate::from_ymd_opt(2026, 10, 21),
    entries: &[
        "Flexoki theme replaces Visual Studio, whose users move to VS Code",
        "Synthwave '84's colors match the original theme",
    ],
};

pub(crate) const V1_12_1: Release = Release {
    version: Version::new(1, 12, 1),
    date: NaiveDate::from_ymd_opt(2026, 10, 20),
    entries: &[
        "Decks shows the Tags chip while loading instead of a row of placeholder tags",
        "iOS: the app icon can match your theme, switching with it in dark and light",
        "The Zwipe logo builds left to right, its shape arriving as noise and then decoding, on the splash and the home screen",
        "The splash's logo leaves the way it arrived, turning back to noise and clearing left to right before the home screen shows",
        "The Z's second row reaches one column further left, in the logo and on the app icons",
    ],
};

pub(crate) const V1_12_0: Release = Release {
    version: Version::new(1, 12, 0),
    date: NaiveDate::from_ymd_opt(2026, 10, 19),
    entries: &[
        "Four Monokai Pro themes: Pro, Machine, Octagon and Spectrum, in dark and light",
        "Editor defaults as themes: Darcula, Xcode, Visual Studio, Eclipse and Neovim, in dark and light",
        "Ten more themes: Bluloco, GitHub High Contrast, Kanagawa Dragon, Material, Melange, Modus, Nightfox, Oxocarbon, Poimandres and Terafox, in dark and light",
        "The theme and App icon pickers group themes under headings by look, with high contrast and color blind last",
        "Ristretto is now called Monokai Pro Ristretto",
        "iOS: the app icon on Profile comes in the new themes too",
        "The backdrop is a field of shaded squares instead of grid lines, on screens and sheets",
        "The app opens on a short splash: the backdrop rains in and the mark resolves over it before the first screen, whose figures roll as it leaves",
        "Chip row labels are tags with no colon",
        "The deck list's tags fold behind a Tags chip",
        "The Oracle tags dictionary's letter rail fades only at the edge with more letters past it",
        "The filter sheet's sections sit closer together",
    ],
};
