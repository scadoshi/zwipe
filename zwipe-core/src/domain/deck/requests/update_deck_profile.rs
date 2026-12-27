//! Update deck profile operation.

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

/// Errors that can occur while constructing an [`UpdateDeckProfile`] request.
#[derive(Debug, Error)]
pub enum InvalidUpdateDeckProfile {
    /// Deck name doesn't meet requirements.
    #[error(transparent)]
    DeckName(InvalidDeckname),
    /// Format string is not a recognized format.
    #[error(transparent)]
    Format(InvalidFormat),
    /// A tag string is not a recognized deck tag.
    #[error(transparent)]
    DeckTag(InvalidDeckTag),
    /// More than [`MAX_DECK_TAGS`] tags were supplied.
    #[error("a deck may have at most {MAX_DECK_TAGS} tags")]
    TooManyTags,
    /// Power level string is not a recognized power level.
    #[error(transparent)]
    PowerLevel(InvalidPowerLevel),
    /// An other-tag string is not a recognized other-tag.
    #[error(transparent)]
    DeckOtherTag(InvalidDeckOtherTag),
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
    /// No fields specified for update.
    #[error("must update at least one field")]
    NoUpdates,
}

impl From<InvalidDeckname> for InvalidUpdateDeckProfile {
    fn from(value: InvalidDeckname) -> Self {
        Self::DeckName(value)
    }
}

impl From<InvalidFormat> for InvalidUpdateDeckProfile {
    fn from(value: InvalidFormat) -> Self {
        Self::Format(value)
    }
}

impl From<InvalidDeckTag> for InvalidUpdateDeckProfile {
    fn from(value: InvalidDeckTag) -> Self {
        Self::DeckTag(value)
    }
}

impl From<InvalidPowerLevel> for InvalidUpdateDeckProfile {
    fn from(value: InvalidPowerLevel) -> Self {
        Self::PowerLevel(value)
    }
}

impl From<InvalidDeckOtherTag> for InvalidUpdateDeckProfile {
    fn from(value: InvalidDeckOtherTag) -> Self {
        Self::DeckOtherTag(value)
    }
}

/// Request to update deck profile metadata.
#[derive(Debug, Clone)]
pub struct UpdateDeckProfile {
    /// ID of deck to update.
    pub deck_id: Uuid,
    /// Optional new name.
    pub name: Option<DeckName>,
    /// Optional commander update.
    pub commander_id: Option<Option<Uuid>>,
    /// Optional partner commander update.
    pub partner_commander_id: Option<Option<Uuid>>,
    /// Optional background enchantment update.
    pub background_id: Option<Option<Uuid>>,
    /// Optional signature spell update.
    pub signature_spell_id: Option<Option<Uuid>>,
    /// Optional format update.
    pub format: Option<Option<Format>>,
    /// Optional tags update. `Some` replaces the deck's full tag set (an empty
    /// vec clears all tags); `None` leaves tags untouched.
    pub tags: Option<Vec<DeckTag>>,
    /// Optional power level update. `Some(None)` clears it; `None` leaves it
    /// untouched.
    pub power_level: Option<Option<PowerLevel>>,
    /// Optional other-tags update. `Some` replaces the full set (empty clears
    /// all); `None` leaves them untouched.
    pub other_tags: Option<Vec<DeckOtherTag>>,
    /// Optional oracle-tags update. `Some` replaces the full set (empty clears
    /// all); `None` leaves them untouched.
    pub oracle_tags: Option<Vec<String>>,
    /// Optional land target update. `Some(None)` clears the override (back to
    /// the format heuristic); `None` leaves it untouched.
    pub land_target: Option<Option<i32>>,
    /// Optional ramp target update. `Some(None)` clears it (back to the format's
    /// default); `None` leaves it untouched.
    pub ramp_target: Option<Option<i32>>,
    /// Optional card draw target update. `Some(None)` clears it (back to the format's
    /// default); `None` leaves it untouched.
    pub draw_target: Option<Option<i32>>,
    /// Optional removal target update. `Some(None)` clears it (back to the format's
    /// default); `None` leaves it untouched.
    pub removal_target: Option<Option<i32>>,
    /// Optional board wipe target update. `Some(None)` clears it (back to the format's
    /// default); `None` leaves it untouched.
    pub wipe_target: Option<Option<i32>>,
    /// The targets turned off, replacing the whole list. `None` leaves it as it is.
    pub targets_off: Option<TargetsOff>,
    /// Optional price target update. `Some(None)` clears the budget; `None`
    /// leaves it untouched.
    pub price_target: Option<Option<f64>>,
    /// Optional price target currency update.
    pub price_target_currency: Option<Option<PriceCurrency>>,
    /// Requesting user (for authorization).
    pub user_id: Uuid,
}

impl UpdateDeckProfile {
    /// Creates a builder with the required fields.
    #[must_use]
    pub fn builder(deck_id: Uuid, user_id: Uuid) -> UpdateDeckProfileBuilder {
        UpdateDeckProfileBuilder {
            deck_id,
            user_id,
            name: None,
            commander_id: None,
            partner_commander_id: None,
            background_id: None,
            signature_spell_id: None,
            format: None,
            tags: None,
            power_level: None,
            other_tags: None,
            oracle_tags: None,
            land_target: None,
            ramp_target: None,
            draw_target: None,
            removal_target: None,
            wipe_target: None,
            targets_off: None,
            price_target: None,
            price_target_currency: None,
        }
    }
}

/// Builder for [`UpdateDeckProfile`].
#[derive(Debug)]
#[expect(
    clippy::option_option,
    reason = "`None` leaves a field untouched and `Some(None)` clears it, as on UpdateDeckProfile"
)]
pub struct UpdateDeckProfileBuilder {
    deck_id: Uuid,
    user_id: Uuid,
    name: Option<String>,
    commander_id: Option<Option<Uuid>>,
    partner_commander_id: Option<Option<Uuid>>,
    background_id: Option<Option<Uuid>>,
    signature_spell_id: Option<Option<Uuid>>,
    format: Option<Option<String>>,
    tags: Option<Option<Vec<String>>>,
    power_level: Option<Option<String>>,
    other_tags: Option<Option<Vec<String>>>,
    oracle_tags: Option<Option<Vec<String>>>,
    land_target: Option<Option<i32>>,
    ramp_target: Option<Option<i32>>,
    draw_target: Option<Option<i32>>,
    removal_target: Option<Option<i32>>,
    wipe_target: Option<Option<i32>>,
    targets_off: Option<TargetsOff>,
    price_target: Option<Option<f64>>,
    price_target_currency: Option<Option<PriceCurrency>>,
}

impl UpdateDeckProfileBuilder {
    /// Sets the new deck name.
    #[must_use]
    pub fn name(mut self, name: Option<&str>) -> Self {
        self.name = name.map(str::to_string);
        self
    }

    /// Sets the commander update.
    #[must_use]
    pub fn commander_id(mut self, id: Option<Option<Uuid>>) -> Self {
        self.commander_id = id;
        self
    }

    /// Sets the partner commander update.
    #[must_use]
    pub fn partner_commander_id(mut self, id: Option<Option<Uuid>>) -> Self {
        self.partner_commander_id = id;
        self
    }

    /// Sets the background enchantment update.
    #[must_use]
    pub fn background_id(mut self, id: Option<Option<Uuid>>) -> Self {
        self.background_id = id;
        self
    }

    /// Sets the signature spell update.
    #[must_use]
    pub fn signature_spell_id(mut self, id: Option<Option<Uuid>>) -> Self {
        self.signature_spell_id = id;
        self
    }

    /// Sets the format update.
    #[must_use]
    pub fn format(mut self, format: Option<Option<&str>>) -> Self {
        self.format = format.map(|opt| opt.map(str::to_string));
        self
    }

    /// Sets the tags update. Outer `Some` means "update tags"; the inner value
    /// is the new full set (`None`/empty clears all tags). `None` leaves tags
    /// untouched.
    #[must_use]
    pub fn tags(mut self, tags: Option<Option<Vec<String>>>) -> Self {
        self.tags = tags;
        self
    }

    /// Sets the power level update. Outer `Some` means "update"; inner `None`
    /// clears it. `None` leaves it untouched.
    #[must_use]
    pub fn power_level(mut self, power_level: Option<Option<&str>>) -> Self {
        self.power_level = power_level.map(|opt| opt.map(str::to_string));
        self
    }

    /// Sets the other-tags update. Outer `Some` means "update"; the inner value
    /// is the new full set (`None`/empty clears all). `None` leaves them untouched.
    #[must_use]
    pub fn other_tags(mut self, other_tags: Option<Option<Vec<String>>>) -> Self {
        self.other_tags = other_tags;
        self
    }

    /// Sets the oracle-tags update. Outer `Some` means "update"; the inner value
    /// is the new full set (`None`/empty clears all). `None` leaves them untouched.
    #[must_use]
    pub fn oracle_tags(mut self, oracle_tags: Option<Option<Vec<String>>>) -> Self {
        self.oracle_tags = oracle_tags;
        self
    }

    /// Sets the land target update. Outer `Some` means "update"; inner `None`
    /// clears the override. `None` leaves it untouched.
    #[must_use]
    pub fn land_target(mut self, land_target: Option<Option<i32>>) -> Self {
        self.land_target = land_target;
        self
    }

    /// Sets the ramp target update. Outer `Some` means "update"; inner `None`
    /// clears it. `None` leaves it untouched.
    #[must_use]
    pub fn ramp_target(mut self, ramp_target: Option<Option<i32>>) -> Self {
        self.ramp_target = ramp_target;
        self
    }

    /// Sets the card draw target update. Outer `Some` means "update"; inner `None`
    /// clears it. `None` leaves it untouched.
    #[must_use]
    pub fn draw_target(mut self, draw_target: Option<Option<i32>>) -> Self {
        self.draw_target = draw_target;
        self
    }

    /// Sets the removal target update. Outer `Some` means "update"; inner `None`
    /// clears it. `None` leaves it untouched.
    #[must_use]
    pub fn removal_target(mut self, removal_target: Option<Option<i32>>) -> Self {
        self.removal_target = removal_target;
        self
    }

    /// Sets the board wipe target update. Outer `Some` means "update"; inner `None`
    /// clears it. `None` leaves it untouched.
    #[must_use]
    pub fn wipe_target(mut self, wipe_target: Option<Option<i32>>) -> Self {
        self.wipe_target = wipe_target;
        self
    }

    /// Sets which targets are off.
    #[must_use]
    pub fn targets_off(mut self, targets_off: Option<TargetsOff>) -> Self {
        self.targets_off = targets_off;
        self
    }

    /// Sets the price target update. Outer `Some` means "update"; inner `None`
    /// clears the budget. `None` leaves it untouched.
    #[must_use]
    pub fn price_target(mut self, price_target: Option<Option<f64>>) -> Self {
        self.price_target = price_target;
        self
    }

    /// Sets the price target currency update.
    #[must_use]
    pub fn price_target_currency(
        mut self,
        price_target_currency: Option<Option<PriceCurrency>>,
    ) -> Self {
        self.price_target_currency = price_target_currency;
        self
    }

    /// Validates and builds the request.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidUpdateDeckProfile`] when nothing is set, when the name, format, a tag, the
    /// power level or an other-tag is invalid, when the tags, other-tags or oracle tags exceed
    /// their caps, or when the land target is outside 0 through [`MAX_LAND_TARGET`], a card role
    /// target is outside 0 through [`MAX_ROLE_TARGET`] or the price target is negative.
    pub fn build(self) -> Result<UpdateDeckProfile, InvalidUpdateDeckProfile> {
        if self.name.is_none()
            && self.commander_id.is_none()
            && self.partner_commander_id.is_none()
            && self.background_id.is_none()
            && self.signature_spell_id.is_none()
            && self.format.is_none()
            && self.tags.is_none()
            && self.power_level.is_none()
            && self.other_tags.is_none()
            && self.oracle_tags.is_none()
            && self.land_target.is_none()
            && self.ramp_target.is_none()
            && self.draw_target.is_none()
            && self.removal_target.is_none()
            && self.wipe_target.is_none()
            && self.targets_off.is_none()
            && self.price_target.is_none()
            && self.price_target_currency.is_none()
        {
            return Err(InvalidUpdateDeckProfile::NoUpdates);
        }
        let name = self.name.as_deref().map(DeckName::new).transpose()?;
        let format = self
            .format
            .map(|update| update.as_deref().map(str::parse::<Format>).transpose())
            .transpose()?;
        let tags = match self.tags {
            None => None,
            Some(raw) => {
                let parsed = deck_tag::parse_tags(&raw.unwrap_or_default())?;
                if parsed.len() > MAX_DECK_TAGS {
                    return Err(InvalidUpdateDeckProfile::TooManyTags);
                }
                Some(parsed)
            }
        };
        let power_level = self
            .power_level
            .map(|update| update.as_deref().map(str::parse::<PowerLevel>).transpose())
            .transpose()?;
        let other_tags = match self.other_tags {
            None => None,
            Some(raw) => {
                let parsed = deck_other_tag::parse_other_tags(&raw.unwrap_or_default())?;
                if parsed.len() > MAX_DECK_OTHER_TAGS {
                    return Err(InvalidUpdateDeckProfile::TooManyOtherTags);
                }
                Some(parsed)
            }
        };
        let oracle_tags = match self.oracle_tags {
            None => None,
            Some(raw) => {
                let deduped = deck_oracle_tags::dedupe_oracle_tags(&raw.unwrap_or_default());
                if deduped.len() > MAX_DECK_ORACLE_TAGS {
                    return Err(InvalidUpdateDeckProfile::TooManyOracleTags);
                }
                Some(deduped)
            }
        };
        let role_targets = [
            self.ramp_target,
            self.draw_target,
            self.removal_target,
            self.wipe_target,
        ]
        .map(Option::flatten);
        check_targets(
            self.land_target.flatten(),
            role_targets,
            self.price_target.flatten(),
        )?;

        Ok(UpdateDeckProfile {
            deck_id: self.deck_id,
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
        })
    }
}

/// Checks that every target an update sets is one a deck may have. `None` sets nothing.
fn check_targets(
    land: Option<i32>,
    roles: [Option<i32>; 4],
    price: Option<f64>,
) -> Result<(), InvalidUpdateDeckProfile> {
    if land.is_some_and(|target| !deck_profile::is_valid_land_target(target)) {
        return Err(InvalidUpdateDeckProfile::LandTarget);
    }
    if roles
        .into_iter()
        .flatten()
        .any(|target| !deck_profile::is_valid_role_target(target))
    {
        return Err(InvalidUpdateDeckProfile::RoleTarget);
    }
    if price.is_some_and(|target| !deck_profile::is_valid_price_target(target)) {
        return Err(InvalidUpdateDeckProfile::PriceTarget);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builder() -> UpdateDeckProfileBuilder {
        UpdateDeckProfile::builder(Uuid::nil(), Uuid::nil())
    }

    #[test]
    fn land_target_must_be_between_0_and_100() {
        for ok in [0, 37, 100] {
            assert!(
                builder().land_target(Some(Some(ok))).build().is_ok(),
                "{ok}"
            );
        }
        assert!(builder().land_target(Some(None)).build().is_ok());
        for bad in [-1, 101, i32::MAX] {
            assert!(
                matches!(
                    builder().land_target(Some(Some(bad))).build(),
                    Err(InvalidUpdateDeckProfile::LandTarget)
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn role_targets_must_be_between_0_and_100() {
        type Set = fn(UpdateDeckProfileBuilder, Option<Option<i32>>) -> UpdateDeckProfileBuilder;
        let setters: [Set; 4] = [
            UpdateDeckProfileBuilder::ramp_target,
            UpdateDeckProfileBuilder::draw_target,
            UpdateDeckProfileBuilder::removal_target,
            UpdateDeckProfileBuilder::wipe_target,
        ];
        for set in setters {
            for ok in [None, Some(0), Some(100)] {
                assert!(set(builder(), Some(ok)).build().is_ok(), "{ok:?}");
            }
            for bad in [-1, 101] {
                assert!(
                    matches!(
                        set(builder(), Some(Some(bad))).build(),
                        Err(InvalidUpdateDeckProfile::RoleTarget)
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
                builder().price_target(Some(Some(ok))).build().is_ok(),
                "{ok}"
            );
        }
        assert!(builder().price_target(Some(None)).build().is_ok());
        for bad in [-0.01, f64::NAN, f64::INFINITY] {
            assert!(
                matches!(
                    builder().price_target(Some(Some(bad))).build(),
                    Err(InvalidUpdateDeckProfile::PriceTarget)
                ),
                "{bad}"
            );
        }
    }
}
