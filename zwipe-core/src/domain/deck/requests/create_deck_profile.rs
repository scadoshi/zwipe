//! Create deck profile operation.

use thiserror::Error;
use uuid::Uuid;

use crate::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use crate::domain::deck::deck_profile::{self, MAX_LAND_TARGET, MAX_ROLE_TARGET};
use crate::domain::deck::format::{Format, InvalidFormat};
use crate::domain::deck::{
    DeckName, DeckOtherTag, DeckTag, InvalidDeckOtherTag, InvalidDeckTag, InvalidDeckname,
    InvalidPowerLevel, MAX_DECK_ORACLE_TAGS, MAX_DECK_OTHER_TAGS, MAX_DECK_TAGS, PowerLevel,
    TargetsOff, deck_oracle_tags, deck_other_tag, deck_tag,
};

/// Errors that can occur while constructing a [`CreateDeckProfile`] request.
#[derive(Debug, Error)]
pub enum InvalidCreateDeckProfile {
    /// Deck name doesn't meet requirements (length, profanity).
    #[error(transparent)]
    DeckName(#[from] InvalidDeckname),
    /// Format string is not a recognized format.
    #[error(transparent)]
    Format(#[from] InvalidFormat),
    /// A tag string is not a recognized deck tag.
    #[error(transparent)]
    DeckTag(#[from] InvalidDeckTag),
    /// More than [`MAX_DECK_TAGS`] tags were supplied.
    #[error("a deck may have at most {MAX_DECK_TAGS} tags")]
    TooManyTags,
    /// Power level string is not a recognized power level.
    #[error(transparent)]
    PowerLevel(#[from] InvalidPowerLevel),
    /// An other-tag string is not a recognized other-tag.
    #[error(transparent)]
    DeckOtherTag(#[from] InvalidDeckOtherTag),
    /// More than [`MAX_DECK_OTHER_TAGS`] other-tags were supplied.
    #[error("a deck may have at most {MAX_DECK_OTHER_TAGS} other-tags")]
    TooManyOtherTags,
    /// More than [`MAX_DECK_ORACLE_TAGS`] oracle tags were supplied.
    #[error("a deck may have at most {MAX_DECK_ORACLE_TAGS} oracle tags")]
    TooManyOracleTags,
    /// The land target is outside 0 through [`MAX_LAND_TARGET`].
    #[error("land target must be between 0 and {MAX_LAND_TARGET}")]
    LandTarget,
    /// A card role target is outside 0 through [`MAX_ROLE_TARGET`].
    #[error("card role target must be between 0 and {MAX_ROLE_TARGET}")]
    RoleTarget,
    /// The price target is negative.
    #[error("price target can't be negative")]
    PriceTarget,
}

/// Request to create a new deck profile.
#[derive(Debug, Clone)]
pub struct CreateDeckProfile {
    /// Validated deck name (1-64 chars, no profanity).
    pub name: DeckName,
    /// Optional commander card ID for Commander format.
    pub commander_id: Option<Uuid>,
    /// Optional partner commander card ID.
    pub partner_commander_id: Option<Uuid>,
    /// Optional background enchantment card ID.
    pub background_id: Option<Uuid>,
    /// Optional signature spell card ID.
    pub signature_spell_id: Option<Uuid>,
    /// Optional deck format.
    pub format: Option<Format>,
    /// Deck archetype/strategy tags (validated, deduped, at most [`MAX_DECK_TAGS`]).
    pub tags: Vec<DeckTag>,
    /// Power level (official Commander Bracket). `None` = unset.
    pub power_level: Option<PowerLevel>,
    /// Secondary, non-gameplay labels (validated, deduped, at most [`MAX_DECK_OTHER_TAGS`]).
    pub other_tags: Vec<DeckOtherTag>,
    /// Granular oracle-tag slugs (deduped, at most [`MAX_DECK_ORACLE_TAGS`]).
    pub oracle_tags: Vec<String>,
    /// User-set land target. `None` falls back to the format heuristic.
    pub land_target: Option<i32>,
    /// User-set ramp target. `None` falls back to the format's default.
    pub ramp_target: Option<i32>,
    /// User-set card draw target. `None` falls back to the format's default.
    pub draw_target: Option<i32>,
    /// User-set removal target. `None` falls back to the format's default.
    pub removal_target: Option<i32>,
    /// User-set board wipe target. `None` falls back to the format's default.
    pub wipe_target: Option<i32>,
    /// The targets turned off.
    pub targets_off: TargetsOff,
    /// User-set price target (budget). `None` = no budget.
    pub price_target: Option<f64>,
    /// Currency for the price target. `None` = USD.
    pub price_target_currency: Option<PriceCurrency>,
    /// Owner of this deck.
    pub user_id: Uuid,
    /// Whether the requesting user's email is verified.
    pub email_verified: bool,
    /// The id the client picked for the new deck. A repeat sends the same one and answers the
    /// deck the first request made. `None` = the server picks one.
    pub id: Option<Uuid>,
}

impl CreateDeckProfile {
    /// Creates a builder with the required fields.
    pub fn builder(
        name: impl Into<String>,
        user_id: Uuid,
        email_verified: bool,
    ) -> CreateDeckProfileBuilder {
        CreateDeckProfileBuilder {
            name: name.into(),
            user_id,
            email_verified,
            commander_id: None,
            partner_commander_id: None,
            background_id: None,
            signature_spell_id: None,
            format: None,
            tags: Vec::new(),
            power_level: None,
            other_tags: Vec::new(),
            oracle_tags: Vec::new(),
            land_target: None,
            ramp_target: None,
            draw_target: None,
            removal_target: None,
            wipe_target: None,
            targets_off: TargetsOff::default(),
            price_target: None,
            price_target_currency: None,
            id: None,
        }
    }
}

/// Builder for [`CreateDeckProfile`].
#[derive(Debug)]
pub struct CreateDeckProfileBuilder {
    name: String,
    user_id: Uuid,
    email_verified: bool,
    commander_id: Option<Uuid>,
    partner_commander_id: Option<Uuid>,
    background_id: Option<Uuid>,
    signature_spell_id: Option<Uuid>,
    format: Option<String>,
    tags: Vec<String>,
    power_level: Option<String>,
    other_tags: Vec<String>,
    oracle_tags: Vec<String>,
    land_target: Option<i32>,
    ramp_target: Option<i32>,
    draw_target: Option<i32>,
    removal_target: Option<i32>,
    wipe_target: Option<i32>,
    targets_off: TargetsOff,
    price_target: Option<f64>,
    price_target_currency: Option<PriceCurrency>,
    id: Option<Uuid>,
}

impl CreateDeckProfileBuilder {
    /// Sets the id the client picked for the new deck.
    #[must_use]
    pub fn id(mut self, id: Option<Uuid>) -> Self {
        self.id = id;
        self
    }

    /// Sets the commander card ID.
    #[must_use]
    pub fn commander_id(mut self, id: Option<Uuid>) -> Self {
        self.commander_id = id;
        self
    }

    /// Sets the partner commander card ID.
    #[must_use]
    pub fn partner_commander_id(mut self, id: Option<Uuid>) -> Self {
        self.partner_commander_id = id;
        self
    }

    /// Sets the background enchantment card ID.
    #[must_use]
    pub fn background_id(mut self, id: Option<Uuid>) -> Self {
        self.background_id = id;
        self
    }

    /// Sets the signature spell card ID.
    #[must_use]
    pub fn signature_spell_id(mut self, id: Option<Uuid>) -> Self {
        self.signature_spell_id = id;
        self
    }

    /// Sets the deck format from a string.
    #[must_use]
    pub fn format(mut self, format: Option<&str>) -> Self {
        self.format = format.map(str::to_string);
        self
    }

    /// Sets the deck tags from raw strings (validated, deduped, and capped on build).
    #[must_use]
    pub fn tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }

    /// Sets the power level from a string.
    #[must_use]
    pub fn power_level(mut self, power_level: Option<&str>) -> Self {
        self.power_level = power_level.map(str::to_string);
        self
    }

    /// Sets the other-tags from raw strings (validated, deduped, and capped on build).
    #[must_use]
    pub fn other_tags(mut self, other_tags: Vec<String>) -> Self {
        self.other_tags = other_tags;
        self
    }

    /// Sets the oracle-tag slugs (deduped and capped on build).
    #[must_use]
    pub fn oracle_tags(mut self, oracle_tags: Vec<String>) -> Self {
        self.oracle_tags = oracle_tags;
        self
    }

    /// Sets the land target.
    #[must_use]
    pub fn land_target(mut self, land_target: Option<i32>) -> Self {
        self.land_target = land_target;
        self
    }

    /// Sets the ramp target.
    #[must_use]
    pub fn ramp_target(mut self, ramp_target: Option<i32>) -> Self {
        self.ramp_target = ramp_target;
        self
    }

    /// Sets the card draw target.
    #[must_use]
    pub fn draw_target(mut self, draw_target: Option<i32>) -> Self {
        self.draw_target = draw_target;
        self
    }

    /// Sets the removal target.
    #[must_use]
    pub fn removal_target(mut self, removal_target: Option<i32>) -> Self {
        self.removal_target = removal_target;
        self
    }

    /// Sets the board wipe target.
    #[must_use]
    pub fn wipe_target(mut self, wipe_target: Option<i32>) -> Self {
        self.wipe_target = wipe_target;
        self
    }

    /// Sets which targets are off.
    #[must_use]
    pub fn targets_off(mut self, targets_off: TargetsOff) -> Self {
        self.targets_off = targets_off;
        self
    }

    /// Sets the price target (budget).
    #[must_use]
    pub fn price_target(mut self, price_target: Option<f64>) -> Self {
        self.price_target = price_target;
        self
    }

    /// Sets the price target currency.
    #[must_use]
    pub fn price_target_currency(mut self, price_target_currency: Option<PriceCurrency>) -> Self {
        self.price_target_currency = price_target_currency;
        self
    }

    /// Validates and builds the request.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidCreateDeckProfile`] when the name, format, a tag, the power level or an
    /// other-tag is invalid, when the tags, other-tags or oracle tags exceed their caps, or when
    /// the land target is outside 0 through [`MAX_LAND_TARGET`], a card role target is outside 0
    /// through [`MAX_ROLE_TARGET`] or the price target is negative.
    pub fn build(self) -> Result<CreateDeckProfile, InvalidCreateDeckProfile> {
        let name = DeckName::new(self.name)?;
        let format = self
            .format
            .as_deref()
            .map(str::parse::<Format>)
            .transpose()?;
        let tags = deck_tag::parse_tags(&self.tags)?;
        if tags.len() > MAX_DECK_TAGS {
            return Err(InvalidCreateDeckProfile::TooManyTags);
        }
        let power_level = self
            .power_level
            .as_deref()
            .map(str::parse::<PowerLevel>)
            .transpose()?;
        let other_tags = deck_other_tag::parse_other_tags(&self.other_tags)?;
        if other_tags.len() > MAX_DECK_OTHER_TAGS {
            return Err(InvalidCreateDeckProfile::TooManyOtherTags);
        }
        let oracle_tags = deck_oracle_tags::dedupe_oracle_tags(&self.oracle_tags);
        if oracle_tags.len() > MAX_DECK_ORACLE_TAGS {
            return Err(InvalidCreateDeckProfile::TooManyOracleTags);
        }
        if self
            .land_target
            .is_some_and(|target| !deck_profile::is_valid_land_target(target))
        {
            return Err(InvalidCreateDeckProfile::LandTarget);
        }
        if [
            self.ramp_target,
            self.draw_target,
            self.removal_target,
            self.wipe_target,
        ]
        .into_iter()
        .flatten()
        .any(|target| !deck_profile::is_valid_role_target(target))
        {
            return Err(InvalidCreateDeckProfile::RoleTarget);
        }
        if self
            .price_target
            .is_some_and(|target| !deck_profile::is_valid_price_target(target))
        {
            return Err(InvalidCreateDeckProfile::PriceTarget);
        }
        Ok(CreateDeckProfile {
            name,
            commander_id: self.commander_id,
            partner_commander_id: self.partner_commander_id,
            background_id: self.background_id,
            signature_spell_id: self.signature_spell_id,
            format,
            tags,
            power_level,
            other_tags,
            oracle_tags,
            land_target: self.land_target,
            ramp_target: self.ramp_target,
            draw_target: self.draw_target,
            removal_target: self.removal_target,
            wipe_target: self.wipe_target,
            targets_off: self.targets_off,
            price_target: self.price_target,
            price_target_currency: self.price_target_currency,
            user_id: self.user_id,
            email_verified: self.email_verified,
            id: self.id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builder(tags: Vec<&str>) -> CreateDeckProfileBuilder {
        CreateDeckProfile::builder("My Deck", Uuid::new_v4(), /* email_verified */ true)
            .tags(tags.into_iter().map(str::to_string).collect())
    }

    #[test]
    fn parses_and_dedupes_tags() {
        let req = builder(vec!["aggro", "tokens", "aggro"]).build().unwrap();
        assert_eq!(req.tags, vec![DeckTag::Aggro, DeckTag::Tokens]);
    }

    #[test]
    fn rejects_unknown_tag() {
        assert!(matches!(
            builder(vec!["aggro", "not_a_tag"]).build(),
            Err(InvalidCreateDeckProfile::DeckTag(_))
        ));
    }

    #[test]
    fn rejects_whitespace_only_name() {
        let res =
            CreateDeckProfile::builder("   ", Uuid::new_v4(), /* email_verified */ true).build();
        assert!(matches!(res, Err(InvalidCreateDeckProfile::DeckName(_))));
    }

    #[test]
    fn rejects_too_many_tags() {
        let res = builder(vec!["aggro", "control", "tokens", "burn", "mill", "stax"]).build();
        assert!(matches!(res, Err(InvalidCreateDeckProfile::TooManyTags)));
    }

    #[test]
    fn land_target_must_be_between_0_and_100() {
        for ok in [0, 37, 100] {
            assert!(
                builder(vec![]).land_target(Some(ok)).build().is_ok(),
                "{ok}"
            );
        }
        for bad in [-1, 101, i32::MAX] {
            assert!(
                matches!(
                    builder(vec![]).land_target(Some(bad)).build(),
                    Err(InvalidCreateDeckProfile::LandTarget)
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn role_targets_must_be_between_0_and_100() {
        type Set = fn(CreateDeckProfileBuilder, Option<i32>) -> CreateDeckProfileBuilder;
        let setters: [Set; 4] = [
            CreateDeckProfileBuilder::ramp_target,
            CreateDeckProfileBuilder::draw_target,
            CreateDeckProfileBuilder::removal_target,
            CreateDeckProfileBuilder::wipe_target,
        ];
        for set in setters {
            for ok in [None, Some(0), Some(100)] {
                assert!(set(builder(vec![]), ok).build().is_ok(), "{ok:?}");
            }
            for bad in [-1, 101] {
                assert!(
                    matches!(
                        set(builder(vec![]), Some(bad)).build(),
                        Err(InvalidCreateDeckProfile::RoleTarget)
                    ),
                    "{bad}"
                );
            }
        }
    }

    #[test]
    fn price_target_must_not_be_negative() {
        for ok in [0.0, 12.5] {
            assert!(
                builder(vec![]).price_target(Some(ok)).build().is_ok(),
                "{ok}"
            );
        }
        for bad in [-0.01, f64::NAN, f64::INFINITY] {
            assert!(
                matches!(
                    builder(vec![]).price_target(Some(bad)).build(),
                    Err(InvalidCreateDeckProfile::PriceTarget)
                ),
                "{bad}"
            );
        }
    }
}
