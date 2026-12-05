//! The set catalog: the Magic sets a card search can show, as the Sets page lists them.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// One set in the catalog, from Scryfall's set list with a card count from Zwipe's own printings.
///
/// The catalog leaves out sets a card search never shows (token and memorabilia sets, Art Series
/// included) and released sets with no cards. A set still to be released stays in with however
/// many cards have been previewed so far, and says so in [`CatalogSet::previewing`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogSet {
    /// Scryfall's set code, lowercase (`"dsk"`): what a printing's `set` holds.
    pub code: String,
    /// The set's name, as a printing's `set_name` holds it and the card search's set filter
    /// matches it.
    pub name: String,
    /// Scryfall's set type (`"expansion"`, `"commander"`, `"masters"`, ...).
    pub set_type: String,
    /// The release date, when Scryfall knows it.
    #[serde(default)]
    pub released_at: Option<NaiveDate>,
    /// Distinct cards with a printing in the set: the number of results a card search filtered
    /// to this set returns.
    pub card_count: u32,
    /// The set symbol as an SVG on Scryfall's image host. It draws in one color, so a client can
    /// tint it.
    pub icon_svg_uri: String,
    /// The set this one belongs to (a commander or promo set's main set), when it has one.
    #[serde(default)]
    pub parent_set_code: Option<String>,
    /// Whether the set exists only on a digital platform (Arena, Magic Online).
    pub digital: bool,
    /// Whether the set's release date is still ahead, so its cards are previews.
    pub previewing: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duskmourn() -> CatalogSet {
        CatalogSet {
            code: "dsk".to_string(),
            name: "Duskmourn: House of Horror".to_string(),
            set_type: "expansion".to_string(),
            released_at: NaiveDate::from_ymd_opt(2024, 9, 27),
            card_count: 286,
            icon_svg_uri: "https://svgs.scryfall.io/sets/dsk.svg".to_string(),
            parent_set_code: None,
            digital: false,
            previewing: false,
        }
    }

    #[test]
    fn it_round_trips_through_json() {
        let set = duskmourn();
        let json = serde_json::to_string(&set).unwrap();
        let back: CatalogSet = serde_json::from_str(&json).unwrap();
        assert_eq!(back, set, "json {json}");
    }

    #[test]
    fn it_writes_the_wire_names() {
        let value = serde_json::to_value(duskmourn()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "code": "dsk",
                "name": "Duskmourn: House of Horror",
                "set_type": "expansion",
                "released_at": "2024-09-27",
                "card_count": 286,
                "icon_svg_uri": "https://svgs.scryfall.io/sets/dsk.svg",
                "parent_set_code": null,
                "digital": false,
                "previewing": false,
            })
        );
    }

    #[test]
    fn it_reads_a_set_with_no_date_or_parent() {
        let json = r#"{"code":"x","name":"X","set_type":"expansion","card_count":0,
            "icon_svg_uri":"u","digital":false,"previewing":true}"#;
        let set: CatalogSet = serde_json::from_str(json).unwrap();
        assert_eq!(set.released_at, None);
        assert_eq!(set.parent_set_code, None);
        assert!(set.previewing);
    }
}
