//! Scryfall API data models.

pub mod all_parts;
pub mod card_faces;
pub mod colors;
pub mod image_uris;
pub mod legalities;
pub mod prices;
pub mod rarity;
pub mod universe;

use std::borrow::Cow;

use all_parts::{AllParts, Meld};
use card_faces::CardFaces;
use colors::Colors;
pub use image_uris::ImageSize;
use image_uris::ImageUris;
use legalities::Legalities;
use prices::Prices;
use rarity::Rarity;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

// == main ==

/// Complete card data from Scryfall API.
///
/// This struct mirrors the Scryfall card object schema and is used for both
/// create and get operations. Fields are organized into three categories:
/// - **Core fields**: Card identification and URIs
/// - **Gameplay fields**: Rules-relevant properties (CMC, colors, oracle text)
/// - **Print fields**: Printing-specific properties (artist, set, rarity)
///
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the boolean fields of Scryfall's card object"
)]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ScryfallData {
    // == Core Card Fields ==
    // Basic card identification and platform-specific IDs
    /// This card's Arena ID, if any. A large percentage of cards are not available on Arena and do not have this ID.
    pub arena_id: Option<i32>,

    /// A unique ID for this card in Scryfall's database.
    pub id: uuid::Uuid,

    /// A language code for this printing.
    pub lang: String,

    /// This card's Magic Online ID (also known as the Catalog ID), if any.
    pub mtgo_id: Option<i32>,

    /// This card's foil Magic Online ID (also known as the Catalog ID), if any.
    pub mtgo_foil_id: Option<i32>,

    /// This card's multiverse IDs on Gatherer, if any, as an array of integers.
    pub multiverse_ids: Option<Vec<i32>>,

    /// This card's ID on `TCGplayer`'s API, also known as the productId.
    pub tcgplayer_id: Option<i32>,

    /// This card's ID on `TCGplayer`'s API, for its etched version if separate.
    pub tcgplayer_etched_id: Option<i32>,

    /// This card's ID on Cardmarket's API, also known as the idProduct.
    pub cardmarket_id: Option<i32>,

    /// A content type for this object, always "card".
    pub object: String,

    /// A code for this card's layout. Common values: `"normal"`, `"split"`, `"transform"`, `"modal_dfc"`, `"meld"`, `"leveler"`, `"adventure"`.
    pub layout: String,

    /// A unique ID for this card's oracle identity consistent across reprints.
    /// Shared by all printings of the same card.
    pub oracle_id: Option<Uuid>,

    /// A link to paginate all reprints for this card on Scryfall's API.
    pub prints_search_uri: String,

    /// A link to this card's rulings list on Scryfall's API.
    pub rulings_uri: String,

    /// A link to this card's permapage on Scryfall's website.
    pub scryfall_uri: String,

    /// A link to this card object on Scryfall's API.
    pub uri: String,

    // == Gameplay Fields ==
    // Properties relevant to game rules and deck building
    /// If this card relates to other cards, an array with Related Card Objects.
    pub all_parts: Option<AllParts>,

    /// An array of Card Face objects, if this card is multifaced.
    pub card_faces: Option<CardFaces>,

    /// The card's mana value (converted mana cost). Some funny cards have fractional mana costs.
    pub cmc: Option<f64>,

    /// This card's color identity.
    pub color_identity: Colors,

    /// The colors in this card's color indicator, if any.
    pub color_indicator: Option<Colors>,

    /// This card's colors, if the overall card has colors defined by rules.
    pub colors: Option<Colors>,

    /// This face's defense, if any.
    pub defense: Option<String>,

    /// This card's overall rank/popularity on EDHREC. Lower values indicate more popular.
    pub edhrec_rank: Option<i32>,

    /// True if this card is on the Commander Game Changer list.
    pub game_changer: Option<bool>,

    /// This card's hand modifier, if it is a Vanguard card.
    pub hand_modifier: Option<String>,

    /// An array of keywords that this card uses.
    pub keywords: Option<Vec<String>>,

    /// An object describing the legality of this card across play formats.
    pub legalities: Legalities,

    /// This card's life modifier, if it is a Vanguard card.
    pub life_modifier: Option<String>,

    /// This loyalty if any. Some cards have non-numeric loyalties.
    pub loyalty: Option<String>,

    /// The mana cost for this card in Scryfall notation (e.g., "{2}{R}{R}"). Empty string if absent.
    pub mana_cost: Option<String>,

    /// The name of this card. Multiple faces separated by ␣//␣.
    pub name: String,

    /// The Oracle text for this card, if any.
    pub oracle_text: Option<String>,

    /// This card's rank/popularity on Penny Dreadful.
    pub penny_rank: Option<i32>,

    /// This card's power, if any. Some powers are non-numeric.
    pub power: Option<String>,

    /// Colors of mana that this card could produce.
    pub produced_mana: Option<Vec<String>>,

    /// True if this card is on the Reserved List.
    pub reserved: bool,

    /// This card's toughness, if any. Some are non-numeric.
    pub toughness: Option<String>,

    /// The type line of this card.
    pub type_line: Option<String>,

    // == Print Fields ==
    // Properties unique to this specific printing
    /// The name of the illustrator of this card.
    pub artist: Option<String>,

    /// The IDs of the artists that illustrated this card.
    pub artist_ids: Option<Vec<Uuid>>,

    /// The lit Unfinity attractions lights on this card, if any (e.g., `["1", "3", "6"]`).
    #[serde(default, deserialize_with = "deserialize_int_or_string_array")]
    pub attraction_lights: Option<Vec<String>>,

    /// Whether this card is found in boosters.
    pub booster: bool,

    /// This card's border color: black, white, borderless, yellow, silver, or gold.
    pub border_color: String,

    /// The Scryfall ID for the card back design present.
    pub card_back_id: Option<uuid::Uuid>,

    /// This card's collector number. Can contain non-numeric characters.
    pub collector_number: String,

    /// True if you should avoid using this print downstream.
    pub content_warning: Option<bool>,

    /// True if this card was only released in a video game.
    pub digital: bool,

    /// Flags indicating if this card comes in foil, nonfoil, or etched finishes.
    pub finishes: Vec<String>,

    /// The just-for-fun name printed on the card.
    pub flavor_name: Option<String>,

    /// The flavor text, if any.
    pub flavor_text: Option<String>,

    /// This card's frame effects, if any.
    pub frame_effects: Option<Vec<String>>,

    /// This card's frame layout.
    pub frame: String,

    /// True if this card's artwork is larger than normal.
    pub full_art: bool,

    /// A list of games this card is available in.
    pub games: Option<Vec<String>>,

    /// True if this card's imagery is high resolution.
    pub highres_image: bool,

    /// A unique identifier for the card artwork.
    pub illustration_id: Option<Uuid>,

    /// A computer-readable indicator for image state.
    pub image_status: String,

    /// An object listing available imagery for this card.
    pub image_uris: Option<ImageUris>,

    /// True if this card is oversized.
    pub oversized: bool,

    /// An object containing daily price information for this card.
    pub prices: Prices,

    /// The localized name printed on this card, if any.
    pub printed_name: Option<String>,

    /// The localized text printed on this card, if any.
    pub printed_text: Option<String>,

    /// The localized type line printed on this card, if any.
    pub printed_type_line: Option<String>,

    /// True if this card is a promotional print.
    pub promo: bool,

    /// An array describing what categories of promo cards this falls into.
    pub promo_types: Option<Vec<String>>,

    /// An object providing URIs to this card's listings on marketplaces.
    pub purchase_uris: Option<serde_json::Value>,

    /// This card's rarity: common, uncommon, rare, special, mythic, or bonus.
    pub rarity: Rarity,

    /// An object providing URIs to this card on Magic resources.
    pub related_uris: serde_json::Value,

    /// The date this card was first released.
    pub released_at: chrono::NaiveDate,

    /// True if this card is a reprint.
    pub reprint: bool,

    /// A link to this card's set on Scryfall's website.
    pub scryfall_set_uri: String,

    /// This card's full set name.
    pub set_name: String,

    /// A link to paginate this card's set on the Scryfall API.
    pub set_search_uri: String,

    /// The type of set this printing is in.
    pub set_type: String,

    /// A link to this card's set object on Scryfall's API.
    pub set_uri: String,

    /// This card's set code.
    pub set: String,

    /// This card's Set object UUID.
    pub set_id: uuid::Uuid,

    /// True if this card is a Story Spotlight.
    pub story_spotlight: bool,

    /// True if the card is printed without text.
    pub textless: bool,

    /// Whether this card is a variation of another printing.
    pub variation: bool,

    /// The printing ID of the printing this card is a variation of.
    pub variation_of: Option<Uuid>,

    /// The security stamp on this card, if any.
    pub security_stamp: Option<String>,

    /// This card's watermark, if any.
    pub watermark: Option<String>,

    /// The date this card was previewed.
    pub preview_previewed_at: Option<chrono::NaiveDate>,

    /// A link to the preview for this card.
    pub preview_source_uri: Option<String>,

    /// The name of the source that previewed this card.
    pub preview_source: Option<String>,
}

/// How many copies of itself a card's own rules text lets a deck hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyLimit {
    /// Any number: Relentless Rats.
    Any,
    /// Up to this many: nine for Nazgûl, seven for Seven Dwarves.
    UpTo(i32),
}

/// The numbers a card's rules text spells out, from one.
const NUMBER_WORDS: [&str; 20] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];

/// Whether a type line is a basic land's: `Basic Land — Forest`, a snow
/// basic's `Basic Snow Land — Plains`, or Wastes' bare `Basic Land`. Only the
/// supertypes and types before the subtype dash are read, so an intervening
/// supertype like `Snow` still matches.
#[must_use]
pub fn is_basic_land_type_line(type_line: &str) -> bool {
    let types = type_line
        .split('—')
        .next()
        .unwrap_or(type_line)
        .to_lowercase();
    types.contains("basic") && types.contains("land")
}

/// Sets `top` to a copy of `face` when it has no value of its own.
fn fill(top: &mut Option<String>, face: Option<&String>) {
    if top.is_none() {
        *top = face.cloned();
    }
}

impl ScryfallData {
    /// What this card melds into, when it is one half of a meld pair: the
    /// melded card and the other half. `None` for the melded card itself,
    /// for any other layout, and when `all_parts` is missing or names no
    /// result.
    #[must_use]
    pub fn meld(&self) -> Option<Meld> {
        if self.layout != "meld" {
            return None;
        }
        let parts = self.all_parts.as_deref()?;
        let result = parts.iter().find(|p| p.component == "meld_result")?;
        if result.id == self.id {
            return None;
        }
        let partner_name = parts
            .iter()
            .find(|p| p.component == "meld_part" && p.id != self.id)
            .map(|p| p.name.clone());
        Some(Meld {
            result_id: result.id,
            result_name: result.name.clone(),
            partner_name,
        })
    }

    /// Fills a missing top-level `oracle_id` from the card's faces.
    ///
    /// Scryfall omits `oracle_id` at the top level on `reversible_card`
    /// layouts and puts one on each face instead. A reversible card is one
    /// card printed on both sides, so the faces carry the same id and either
    /// serves. Without this the card reaches clients with no oracle id, and
    /// adding it to a deck fails a uuid parse server-side.
    ///
    /// No-op when the top-level id is already present.
    pub fn backfill_oracle_id_from_faces(&mut self) {
        if self.oracle_id.is_some() {
            return;
        }
        self.oracle_id = self
            .card_faces
            .as_ref()
            .and_then(|faces| faces.first())
            .and_then(|face| face.oracle_id);
    }

    /// Fills a reversible card's missing rules from its first face: type line, mana cost, mana
    /// value, text, colors, power, toughness, loyalty and defense.
    ///
    /// Scryfall puts them on each face of a `reversible_card` layout and none at the top level,
    /// where deck groups, filters and the commander check read them.
    ///
    /// Leaves a field that already has a value, and every other layout: a transforming card's
    /// faces each have rules of their own.
    pub fn backfill_rules_from_faces(&mut self) {
        if self.layout != "reversible_card" {
            return;
        }
        let Some(face) = self.card_faces.as_ref().and_then(|faces| faces.first()) else {
            return;
        };
        fill(&mut self.type_line, face.type_line.as_ref());
        fill(&mut self.mana_cost, Some(&face.mana_cost));
        fill(&mut self.oracle_text, face.oracle_text.as_ref());
        fill(&mut self.power, face.power.as_ref());
        fill(&mut self.toughness, face.toughness.as_ref());
        fill(&mut self.loyalty, face.loyalty.as_ref());
        fill(&mut self.defense, face.defense.as_ref());
        self.cmc = self.cmc.or_else(|| face.cmc.map(f64::from));
        if self.colors.is_none() {
            self.colors = face
                .colors
                .clone()
                .and_then(|names| Colors::from_short_names(names).ok());
        }
    }

    /// The card's Oracle text, or its faces' texts joined with `" // "` when it has none of its
    /// own, as a transforming, split or adventure card doesn't.
    #[must_use]
    pub fn rules_text(&self) -> Option<Cow<'_, str>> {
        if let Some(text) = self.oracle_text.as_deref().filter(|text| !text.is_empty()) {
            return Some(Cow::Borrowed(text));
        }
        let faces: Vec<&str> = self
            .card_faces
            .iter()
            .flat_map(|faces| faces.iter())
            .filter_map(|face| face.oracle_text.as_deref())
            .collect();
        let joined = faces.join(" // ");
        if joined.is_empty() {
            self.oracle_text.as_deref().map(Cow::Borrowed)
        } else {
            Some(Cow::Owned(joined))
        }
    }

    /// The card's power as printed, or its front face's when it has none of its own.
    #[must_use]
    pub fn front_power(&self) -> Option<&str> {
        self.power
            .as_deref()
            .filter(|power| !power.is_empty())
            .or_else(|| self.card_faces.as_ref()?.first()?.power.as_deref())
    }

    /// The card's toughness as printed, or its front face's when it has none of its own.
    #[must_use]
    pub fn front_toughness(&self) -> Option<&str> {
        self.toughness
            .as_deref()
            .filter(|toughness| !toughness.is_empty())
            .or_else(|| self.card_faces.as_ref()?.first()?.toughness.as_deref())
    }

    /// Returns `true` if this card is a basic land (e.g. Forest, Island, Mountain,
    /// or a snow basic like Snow-Covered Plains, whose type line is "Basic Snow Land — Plains").
    pub fn is_basic_land(&self) -> bool {
        self.type_line
            .as_deref()
            .is_some_and(is_basic_land_type_line)
    }

    /// How many copies of itself this card's own rules text lets a deck hold, in place of the
    /// format's limit: "A deck can have any number of cards named Relentless Rats." `None` for a
    /// card whose text says nothing of it, or says it in a number this doesn't know.
    #[must_use]
    pub fn own_copy_limit(&self) -> Option<CopyLimit> {
        self.oracle_text.as_deref()?.lines().find_map(|line| {
            let (count, named) = line
                .strip_prefix("A deck can have ")?
                .split_once(" cards named ")?;
            if named.trim_end_matches('.') != self.name {
                return None;
            }
            if count == "any number of" {
                return Some(CopyLimit::Any);
            }
            let word = count.strip_prefix("up to ")?;
            let at = NUMBER_WORDS.iter().position(|number| *number == word)?;
            i32::try_from(at).ok()?.checked_add(1).map(CopyLimit::UpTo)
        })
    }

    /// Returns `true` if this card is any kind of land (basic, nonbasic, fetch, etc.).
    #[must_use]
    pub fn is_land(&self) -> bool {
        self.type_line
            .as_deref()
            .is_some_and(|tl| tl.to_lowercase().contains("land"))
    }

    /// Returns `true` if this printing is out of universe (Universes Beyond):
    /// triangle security stamp, or a wholly-UB set. See [`universe`].
    #[must_use]
    pub fn is_out_of_universe(&self) -> bool {
        universe::is_out_of_universe(self.security_stamp.as_deref(), &self.set)
    }

    /// Returns the URL for the card's primary (front) face image at the given size,
    /// falling back from top-level `image_uris` to `card_faces[0].image_uris`.
    ///
    /// Single-faced layouts (`normal`, `split`, `adventure`, `meld` pieces, etc.) populate
    /// top-level `image_uris`. Double-faced layouts (`transform`, `modal_dfc`,
    /// `double_faced_token`, `reversible_card`, `art_series`) leave top-level `image_uris`
    /// as `None` and store per-face images in `card_faces[].image_uris` instead. Per
    /// Scryfall's API contract, `card_faces[0]` is the canonical front face.
    #[must_use]
    pub fn primary_image_url(&self, size: ImageSize) -> Option<&str> {
        self.face_image_url(0, size)
    }

    /// Returns the front face's art-crop URL (the artwork band only); the
    /// source for row thumbnails. Same front-face fallback as
    /// [`Self::face_image_url`]: top-level `image_uris` first, then
    /// `card_faces[0]` (DFCs carry images per face).
    #[must_use]
    pub fn art_crop_url(&self) -> Option<&str> {
        if let Some(url) = self
            .image_uris
            .as_ref()
            .and_then(|iu| iu.art_crop.as_deref())
        {
            return Some(url);
        }
        self.card_faces
            .as_ref()
            .and_then(|faces| faces.first())
            .and_then(|face| face.image_uris.as_ref())
            .and_then(|iu| iu.art_crop.as_deref())
    }

    /// Returns the art-crop URL of face `face_index` (`0` is the front), falling back to the
    /// front's [`Self::art_crop_url`] where that face has no art of its own: a single-faced
    /// card, or a split card whose halves share one image.
    #[must_use]
    pub fn face_art_crop_url(&self, face_index: usize) -> Option<&str> {
        self.card_faces
            .as_ref()
            .filter(|_| face_index > 0)
            .and_then(|faces| faces.get(face_index))
            .and_then(|face| face.image_uris.as_ref())
            .and_then(|iu| iu.art_crop.as_deref())
            .or_else(|| self.art_crop_url())
    }

    /// Returns the URL for a specific face at the given size.
    ///
    /// `face_index == 0` returns the front face, falling back from top-level `image_uris`
    /// to `card_faces[0].image_uris`. Higher indices read only from `card_faces[idx]`
    /// (there is no top-level image for back faces).
    #[must_use]
    pub fn face_image_url(&self, face_index: usize, size: ImageSize) -> Option<&str> {
        if face_index == 0
            && let Some(url) = self.image_uris.as_ref().and_then(|iu| iu.at_size(size))
        {
            return Some(url);
        }
        self.card_faces
            .as_ref()
            .and_then(|faces| faces.get(face_index))
            .and_then(|face| face.image_uris.as_ref())
            .and_then(|iu| iu.at_size(size))
    }

    /// Returns the image of face `face_index` at `size`, or the front's where that face has no
    /// image of its own (a split card's halves share one): the image of the face a host shows.
    #[must_use]
    pub fn shown_face_image_url(&self, face_index: usize, size: ImageSize) -> Option<&str> {
        self.face_image_url(face_index, size)
            .or_else(|| self.primary_image_url(size))
    }

    /// Returns the number of distinct faces this card has for flippable display.
    ///
    /// Returns `card_faces.len()` for a card with a face on each side: a
    /// [`DOUBLE_SIDED_LAYOUTS`] layout, or faces that each have their own image.
    /// Otherwise `1`: layouts like `split` and `adventure` have one physical image
    /// with both halves baked in, and their faces have no images of their own.
    #[must_use]
    pub fn face_count(&self) -> usize {
        let double_sided = DOUBLE_SIDED_LAYOUTS.contains(&self.layout.as_str());
        match self.card_faces.as_ref() {
            Some(faces)
                if faces.len() > 1
                    && (double_sided || faces.iter().all(|f| f.image_uris.is_some())) =>
            {
                faces.len()
            }
            _ => 1,
        }
    }
}

/// The layouts with a face on each side of the card, which flip whether or not their faces have
/// images.
pub const DOUBLE_SIDED_LAYOUTS: &[&str] = &[
    "transform",
    "modal_dfc",
    "double_faced_token",
    "reversible_card",
    "art_series",
    "battle",
];

/// for deserializing `INT[]`, `TEXT[]` or `VARCHAR[]` into `Vec<String>`
///
/// used on a single field in `ScryfallData`
fn deserialize_int_or_string_array<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value: Option<Value> = Option::deserialize(deserializer)?;
    match value {
        Some(Value::Array(arr)) => Ok(Some(arr.into_iter().map(plain_text).collect())),
        _ => Ok(None),
    }
}

/// The text of one array entry: a string's own, without the quotes a value can hold as JSON
/// inside its text, and anything else as its JSON.
fn plain_text(value: Value) -> String {
    let Value::String(mut text) = value else {
        return value.to_string();
    };
    while let Ok(inner) = serde_json::from_str::<String>(&text) {
        text = inner;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Colors, ScryfallData};
    use crate::test_utils::make_card;

    #[test]
    fn attraction_lights_read_the_same_after_every_round_trip() {
        let mut card = serde_json::to_value(make_card("Bounce Chamber").scryfall_data).unwrap();
        let mut lights_of = |lights: serde_json::Value| {
            card.as_object_mut()
                .unwrap()
                .insert("attraction_lights".to_owned(), lights);
            serde_json::from_value::<super::ScryfallData>(card.clone())
                .unwrap()
                .attraction_lights
        };
        let want = Some(vec!["2".to_owned(), "6".to_owned()]);
        assert_eq!(
            lights_of(serde_json::json!([2, 6])),
            want,
            "as Scryfall sends them"
        );
        let mut held = want.clone();
        for trip in 1..=3 {
            held = lights_of(serde_json::to_value(&held).unwrap());
            assert_eq!(held, want, "round trip {trip}");
        }
        assert_eq!(
            lights_of(serde_json::json!(["\"2\"", "\"\\\"6\\\"\""])),
            want,
            "values that gained quotes before"
        );
    }

    /// Gisela as Scryfall sends her: a checklist card, Brisela as the result,
    /// and both halves as meld parts, herself among them.
    fn gisela() -> super::ScryfallData {
        let mut card = make_card("Gisela, the Broken Blade").scryfall_data;
        card.id = uuid::Uuid::from_u128(1);
        card.layout = "meld".to_string();
        card.all_parts = Some(
            serde_json::from_value(serde_json::json!([
                { "id": uuid::Uuid::from_u128(9), "object": "related_card", "component": "combo_piece",
                  "name": "Eldritch Moon Checklist", "type_line": "Card", "uri": "u" },
                { "id": uuid::Uuid::from_u128(3), "object": "related_card", "component": "meld_result",
                  "name": "Brisela, Voice of Nightmares", "type_line": "Legendary Creature", "uri": "u" },
                { "id": uuid::Uuid::from_u128(2), "object": "related_card", "component": "meld_part",
                  "name": "Bruna, the Fading Light", "type_line": "Legendary Creature", "uri": "u" },
                { "id": uuid::Uuid::from_u128(1), "object": "related_card", "component": "meld_part",
                  "name": "Gisela, the Broken Blade", "type_line": "Legendary Creature", "uri": "u" },
            ]))
            .expect("parts parse"),
        );
        card
    }

    /// A transform card as Scryfall sends it: no top-level images, each face with its own.
    fn delver() -> super::ScryfallData {
        let mut card = make_card("Delver of Secrets").scryfall_data;
        card.layout = "transform".to_string();
        card.image_uris = None;
        let face = |name: &str, art: &str| {
            serde_json::json!({
                "name": name, "object": "card_face", "mana_cost": "",
                "image_uris": { "art_crop": art, "normal": format!("{art}-normal") },
            })
        };
        card.card_faces = Some(
            serde_json::from_value(serde_json::json!([
                face("Delver of Secrets", "front-art"),
                face("Insectile Aberration", "back-art"),
            ]))
            .expect("faces parse"),
        );
        card
    }

    #[test]
    fn a_double_sided_card_keeps_its_faces_without_images_and_a_split_card_has_one() {
        let mut card = delver();
        assert_eq!(card.face_count(), 2);
        let face = |name: &str| serde_json::json!({ "name": name, "object": "card_face", "mana_cost": "" });
        card.card_faces = Some(
            serde_json::from_value(serde_json::json!([
                face("Delver of Secrets"),
                face("Insectile Aberration")
            ]))
            .expect("faces parse"),
        );
        assert_eq!(
            card.face_count(),
            2,
            "an image-less transform card still flips"
        );
        card.layout = "split".to_string();
        assert_eq!(card.face_count(), 1, "a split card's halves share one side");
    }

    #[test]
    fn each_face_has_its_own_art_crop() {
        let card = delver();
        assert_eq!(card.face_art_crop_url(0), Some("front-art"));
        assert_eq!(card.face_art_crop_url(1), Some("back-art"));
        assert_eq!(
            card.face_art_crop_url(2),
            Some("front-art"),
            "a face with no art of its own shows the front's"
        );
        let single = make_card("Sol Ring").scryfall_data;
        assert_eq!(single.face_art_crop_url(1), single.art_crop_url());
    }

    #[test]
    fn a_shown_face_s_image_falls_back_to_the_front() {
        use super::ImageSize;
        let card = delver();
        assert_eq!(
            card.shown_face_image_url(1, ImageSize::Normal),
            Some("back-art-normal")
        );
        assert_eq!(
            card.shown_face_image_url(0, ImageSize::Normal),
            Some("front-art-normal")
        );
        let single = make_card("Sol Ring").scryfall_data;
        assert_eq!(
            single.shown_face_image_url(1, ImageSize::Normal),
            single.primary_image_url(ImageSize::Normal),
            "a face with no image of its own shows the front"
        );
    }

    #[test]
    fn a_meld_half_names_its_result_and_its_other_half() {
        let meld = gisela().meld().expect("a meld half");
        assert_eq!(meld.result_id, uuid::Uuid::from_u128(3));
        assert_eq!(meld.result_name, "Brisela, Voice of Nightmares");
        assert_eq!(
            meld.partner_name.as_deref(),
            Some("Bruna, the Fading Light")
        );
    }

    #[test]
    fn the_meld_result_and_other_cards_have_no_meld_toggle() {
        let mut result = gisela();
        result.id = uuid::Uuid::from_u128(3);
        assert_eq!(result.meld(), None, "the result itself does not toggle");

        let mut plain = gisela();
        plain.layout = "normal".to_string();
        assert_eq!(plain.meld(), None, "not a meld layout");

        let mut bare = gisela();
        bare.all_parts = None;
        assert_eq!(bare.meld(), None, "no parts to read");
    }

    /// Reversible cards (Secret Lair double-sided printings) arrive from
    /// Scryfall with no top-level `oracle_id` and one on each face. A card
    /// without it fails a uuid parse server-side when added to a deck.
    #[test]
    fn reversible_cards_take_their_oracle_id_from_a_face() {
        use crate::domain::card::scryfall_data::card_faces::CardFaces;
        let oracle_id = uuid::Uuid::from_u128(0xabcd);

        // Shaped like the real feed: both faces carry the same id.
        let faces: CardFaces = serde_json::from_value(serde_json::json!([
            { "name": "Hallowed Fountain", "mana_cost": "", "object": "card_face", "oracle_id": oracle_id },
            { "name": "Hallowed Fountain", "mana_cost": "", "object": "card_face", "oracle_id": oracle_id },
        ]))
        .expect("faces parse");

        let mut card = make_card("Hallowed Fountain // Hallowed Fountain").scryfall_data;
        card.layout = "reversible_card".to_string();
        card.oracle_id = None;
        card.card_faces = Some(faces);

        card.backfill_oracle_id_from_faces();
        assert_eq!(card.oracle_id, Some(oracle_id));
    }

    /// Ghalta's reversible printing as Scryfall sends it: the rules on each face, none at the top.
    fn reversible_ghalta() -> ScryfallData {
        let face = serde_json::json!({
            "name": "Ghalta, Primal Hunger",
            "object": "card_face",
            "type_line": "Legendary Creature — Elder Dinosaur",
            "mana_cost": "{10}{G}{G}",
            "cmc": 12.0,
            "oracle_text": "Trample",
            "colors": ["G"],
            "power": "12",
            "toughness": "12",
            "loyalty": "3",
            "defense": "4",
        });
        let mut card = make_card("Ghalta, Primal Hunger // Ghalta, Primal Hunger").scryfall_data;
        card.layout = "reversible_card".to_string();
        card.card_faces =
            Some(serde_json::from_value(serde_json::json!([face, face])).expect("faces parse"));
        card.type_line = None;
        card.mana_cost = None;
        card.cmc = None;
        card.oracle_text = None;
        card.colors = None;
        card.power = None;
        card.toughness = None;
        card.loyalty = None;
        card.defense = None;
        card
    }

    #[test]
    fn a_reversible_card_takes_its_rules_from_a_face() {
        use crate::domain::card::scryfall_data::colors::Color;
        use crate::domain::card::search_card::commander_eligibility::is_valid_commander;
        use crate::domain::deck::Format;
        let stored = reversible_ghalta();
        let mut card = stored.clone();
        card.backfill_rules_from_faces();
        assert_eq!(
            card.type_line.as_deref(),
            Some("Legendary Creature — Elder Dinosaur")
        );
        assert_eq!(card.mana_cost.as_deref(), Some("{10}{G}{G}"));
        assert_eq!(card.cmc, Some(12.0));
        assert_eq!(card.oracle_text.as_deref(), Some("Trample"));
        assert_eq!(card.colors, Some(Colors::from([Color::Green])));
        assert_eq!(card.power.as_deref(), Some("12"));
        assert_eq!(card.toughness.as_deref(), Some("12"));
        assert_eq!(card.loyalty.as_deref(), Some("3"));
        assert_eq!(card.defense.as_deref(), Some("4"));
        let mut ghalta = make_card("Ghalta");
        ghalta.scryfall_data = card.clone();
        assert!(is_valid_commander(&ghalta, &Format::Commander));
        assert_ne!(stored, card, "the sync writes the row it already stored");
    }

    #[test]
    fn a_reversible_card_keeps_the_rules_it_has() {
        let mut card = reversible_ghalta();
        card.type_line = Some("Artifact".to_string());
        card.cmc = Some(1.0);
        card.backfill_rules_from_faces();
        assert_eq!(card.type_line.as_deref(), Some("Artifact"));
        assert_eq!(card.cmc, Some(1.0));
        assert_eq!(card.power.as_deref(), Some("12"), "only the missing fill");
    }

    #[test]
    fn another_layout_keeps_its_rules_on_its_faces() {
        let mut card = reversible_ghalta();
        card.layout = "transform".to_string();
        let before = card.clone();
        card.backfill_rules_from_faces();
        assert_eq!(card, before);

        let mut faceless = reversible_ghalta();
        faceless.card_faces = None;
        let before = faceless.clone();
        faceless.backfill_rules_from_faces();
        assert_eq!(faceless, before, "no faces, nothing to take");
    }

    /// The nightly sync decides what to write with `!existing.contains(x)`, a
    /// whole-struct equality check against the stored row. Backfilling must
    /// therefore make the card compare unequal to its stored form, or the
    /// delta skips it and the rows already in the database stay broken.
    #[test]
    fn a_backfilled_card_differs_from_its_stored_form() {
        use crate::domain::card::scryfall_data::card_faces::CardFaces;
        let oracle_id = uuid::Uuid::from_u128(0xabcd);
        let faces: CardFaces = serde_json::from_value(serde_json::json!([
            { "name": "Blood Crypt", "mana_cost": "", "object": "card_face", "oracle_id": oracle_id },
        ]))
        .expect("faces parse");

        let mut stored = make_card("Blood Crypt // Blood Crypt").scryfall_data;
        stored.oracle_id = None;
        stored.card_faces = Some(faces);

        let mut incoming = stored.clone();
        incoming.backfill_oracle_id_from_faces();

        assert_ne!(
            stored, incoming,
            "delta would skip the row and never heal it"
        );
    }

    /// A card that already has one keeps it; the faces never override.
    #[test]
    fn backfill_leaves_an_existing_oracle_id_alone() {
        let real = uuid::Uuid::from_u128(1);
        let mut card = make_card("normal").scryfall_data;
        card.oracle_id = Some(real);
        card.backfill_oracle_id_from_faces();
        assert_eq!(card.oracle_id, Some(real));
    }

    /// No faces and no id stays None rather than panicking.
    #[test]
    fn backfill_tolerates_a_card_with_no_faces() {
        let mut card = make_card("faceless").scryfall_data;
        card.oracle_id = None;
        card.card_faces = None;
        card.backfill_oracle_id_from_faces();
        assert_eq!(card.oracle_id, None);
    }

    fn is_basic_land(type_line: Option<&str>) -> bool {
        let mut card = make_card("test");
        card.scryfall_data.type_line = type_line.map(String::from);
        card.scryfall_data.is_basic_land()
    }

    #[test]
    fn plain_basic_lands_are_basic() {
        assert!(is_basic_land(Some("Basic Land — Forest")));
        assert!(is_basic_land(Some("Basic Land — Island")));
    }

    #[test]
    fn snow_basic_lands_are_basic() {
        // Snow basics slot a "Snow" supertype between "Basic" and "Land",
        // so a contiguous "basic land" substring check would miss them.
        assert!(is_basic_land(Some("Basic Snow Land — Plains")));
        assert!(is_basic_land(Some("Basic Snow Land — Mountain")));
    }

    #[test]
    fn wastes_is_basic() {
        assert!(is_basic_land(Some("Basic Land")));
    }

    #[test]
    fn nonbasic_lands_are_not_basic() {
        assert!(!is_basic_land(Some("Land — Forest"))); // e.g. dual land subtypes without the Basic supertype
        assert!(!is_basic_land(Some("Artifact Land")));
        assert!(!is_basic_land(Some("Legendary Land — Urza's Tower")));
        assert!(!is_basic_land(Some("Snow Land — Forest"))); // nonbasic snow land: has Snow + Land but no Basic
    }

    #[test]
    fn non_lands_are_not_basic() {
        assert!(!is_basic_land(Some("Creature — Human Wizard")));
        assert!(!is_basic_land(Some("Legendary Creature — God")));
        assert!(!is_basic_land(None));
    }
}
