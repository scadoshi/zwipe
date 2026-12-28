//! The card filter: the sheet's Apply decision, the Add screen's deck-context defaults, and the oracle tag dictionary's hand-off, ported from the app.

pub mod chips;
pub mod draft;
pub mod fields;
pub mod picker;
pub mod sections;
pub mod seeded;

use zwipe_core::domain::card::scryfall_data::colors::Colors;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::error::InvalidCardCriteria;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_core::domain::deck::Format;

/// What Apply does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyAction {
    /// Commit the draft. `cleared` means it empties a filter that was on, which only changes the toast.
    Commit {
        /// Whether the draft empties a filter that was on.
        cleared: bool,
    },
    /// Refuse: the draft narrows nothing and neither did the filter it replaces.
    RefuseEmpty,
    /// The draft is what was applied: close without refetching, keeping the user's place.
    NoChange,
}

/// Whether a filter narrows the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterState {
    /// Searches everything.
    Empty,
    /// Narrows the search.
    Set,
}

impl FilterState {
    /// `Set` when the filter has search intent. On a deck, `deck_format` is its
    /// format: "Is legal in" holding only that format is no filter.
    #[must_use]
    pub fn of(b: &CardQueryBuilder, deck_format: Option<Format>) -> Self {
        if b.has_search_intent(deck_format) {
            Self::Set
        } else {
            Self::Empty
        }
    }
}

/// Decides Apply from the filter that was on when the sheet opened (`from`) and the draft (`to`). Judging the transition, not `to` alone, lets a deliberate clear through.
#[must_use]
pub fn apply_action(
    validate_before_apply: bool,
    from: FilterState,
    to: FilterState,
    unchanged: bool,
) -> ApplyAction {
    if validate_before_apply && from == FilterState::Empty && to == FilterState::Empty {
        return ApplyAction::RefuseEmpty;
    }
    if unchanged {
        return ApplyAction::NoChange;
    }
    ApplyAction::Commit {
        cleared: from == FilterState::Set && to == FilterState::Empty,
    }
}

/// The toast for a draft that includes and excludes the same value, or `None` when it has no contradiction.
#[must_use]
pub fn contradiction(b: &CardQueryBuilder) -> Option<String> {
    match b.build() {
        Err(InvalidCardCriteria::Contradiction { field, .. }) => {
            Some(format!("Filter can't both include and exclude {field}"))
        }
        _ => None,
    }
}

/// What the Filter key's dot means on the deck cards view and Remove: a filter or a sort is on.
#[must_use]
pub fn shows_dot(b: &CardQueryBuilder) -> bool {
    !b.is_empty() || b.sort().is_some()
}

/// The deck facts Add's search filter is built from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AddContext {
    /// The deck's format, if set.
    pub format: Option<Format>,
    /// The commander's combined color identity, when the format checks it.
    pub colors: Option<Colors>,
    /// Whether the deck has a commander.
    pub has_commander: bool,
    /// Whether the main board has reached its land target.
    pub lands_at_target: bool,
}

impl AddContext {
    /// Whether Add's Filter key shows its dot: a user filter (a changed Config flag counts) or a sort, not counting deck legality, commander identity, synergy or the automatic land exclusion.
    #[must_use]
    pub fn shows_dot(&self, b: &CardQueryBuilder) -> bool {
        self.filter_on(b) || b.sort().is_some()
    }

    /// Whether the user has a filter on, which is when Add's dock shows its Reset filter x: what [`shows_dot`](Self::shows_dot) counts, less the sort. Color identity counts once it isn't the deck's own, and so does a deck default taken off: the colors, the legality or the land exclusion.
    #[must_use]
    pub fn filter_on(&self, b: &CardQueryBuilder) -> bool {
        let any_format =
            b.legalities_contains_any().is_none() && b.legalities_contains_all().is_none();
        self.narrows(b)
            || (self.format.is_some() && any_format)
            || (self.lands_at_target && !seeded::excludes_lands(b))
    }

    /// Whether `b` asks for something beyond the deck's defaults, which a default taken off doesn't.
    fn narrows(&self, b: &CardQueryBuilder) -> bool {
        !self.holds_own_colors(b)
            || !b.is_empty_ignoring_deck_context_and_auto_lands(self.format, self.lands_at_target)
    }

    /// Whether `b` stays within the commander's colors, in any order, or within none when the deck sets none.
    fn holds_own_colors(&self, b: &CardQueryBuilder) -> bool {
        match (b.color_identity_within(), &self.colors) {
            (Some(held), Some(own)) => {
                held.len() == own.len() && held.iter().all(|color| own.contains(color))
            }
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }

    /// Whether Add serves cards for this filter: a commander deck with a commander always, else only with a filter of the user's own (a changed Config flag counts), a sort or synergy. The automatic land exclusion is none of these, nor is a deck default taken off, which alone would serve every card.
    #[must_use]
    pub fn serves(&self, b: &CardQueryBuilder) -> bool {
        let commander_format = self.format.is_some_and(|f| f.has_commander());
        (commander_format && self.has_commander)
            || self.narrows(b)
            || b.sort().is_some()
            || b.synergy()
    }

    /// Puts the deck's legality, commander identity and land exclusion back on `b`.
    pub fn apply_deck_context(&self, b: &mut CardQueryBuilder) {
        if let Some(format) = self.format {
            b.set_legalities_contains_any(vec![format.to_legality_key().to_owned()]);
        }
        if let Some(colors) = &self.colors {
            b.set_color_identity_within(colors.clone());
        }
        if self.lands_at_target {
            ensure_lands_excluded(b);
        }
    }

    /// The fresh Search filter: deck context, and synergy on with a commander.
    #[must_use]
    pub fn fresh_search(&self) -> CardQueryBuilder {
        let mut b = CardQueryBuilder::default();
        self.apply_deck_context(&mut b);
        b.set_synergy(self.has_commander);
        b
    }

    /// Reset on Search: back to the deck-context default, keeping synergy and the price currency. `Err` when it already is there.
    ///
    /// # Errors
    ///
    /// Returns [`AlreadyDefault`] when nothing but deck context is set and there is no sort.
    pub fn reset_search(&self, b: &mut CardQueryBuilder) -> Result<(), AlreadyDefault> {
        if !self.shows_dot(b) {
            return Err(AlreadyDefault);
        }
        let kept = Kept::of(b);
        b.clear();
        self.apply_deck_context(b);
        kept.restore(b);
        Ok(())
    }
}

/// Reset on Add's maybeboard: back to blank, keeping synergy and the price currency. `Err` when it already is blank.
///
/// # Errors
///
/// Returns [`AlreadyDefault`] when the filter is empty and there is no sort.
pub fn reset_maybeboard(b: &mut CardQueryBuilder) -> Result<(), AlreadyDefault> {
    if b.is_empty() && b.sort().is_none() {
        return Err(AlreadyDefault);
    }
    let kept = Kept::of(b);
    b.clear();
    kept.restore(b);
    Ok(())
}

/// What Add's resets carry over: synergy, a mode, and the price currency, a display preference.
struct Kept {
    synergy: bool,
    currency: Option<PriceCurrency>,
}

impl Kept {
    /// What `b` holds that a reset keeps.
    fn of(b: &CardQueryBuilder) -> Self {
        Self {
            synergy: b.synergy(),
            currency: b.price_currency(),
        }
    }

    /// Puts it back on the reset `b`.
    fn restore(self, b: &mut CardQueryBuilder) {
        b.set_synergy(self.synergy);
        if let Some(currency) = self.currency {
            b.set_price_currency(currency);
        }
    }
}

/// The filter already is at its default, so Reset has nothing to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyDefault;

/// Drops Land from the type includes and adds it to the type excludes, so an include never clashes with the automatic exclusion.
pub fn ensure_lands_excluded(b: &mut CardQueryBuilder) {
    let without_land = |types: Option<&[CardType]>| -> Option<Vec<CardType>> {
        types.map(|t| t.iter().copied().filter(|t| *t != CardType::Land).collect())
    };
    if let Some(types) = without_land(b.card_type_contains_any()) {
        b.set_card_type_contains_any(types);
    }
    if let Some(types) = without_land(b.card_type_contains_all()) {
        b.set_card_type_contains_all(types);
    }
    let mut excludes = b.card_type_excludes_any().map_or_default(<[_]>::to_vec);
    if !excludes.contains(&CardType::Land) {
        excludes.push(CardType::Land);
    }
    b.set_card_type_excludes_any(excludes);
}

/// What the oracle tag dictionary's Use did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adopted {
    /// The tag was already in the list: "Already in filter".
    Already,
    /// The tag was added: "Added to filter".
    Added,
}

/// Puts a tag picked in the oracle tag dictionary into the filter: the excludes, or the includes in whichever of All or Any is in use.
pub fn adopt_oracle_tag(b: &mut CardQueryBuilder, slug: &str, exclude: bool) -> Adopted {
    let list = if exclude {
        fields::StrList::TagsExclude
    } else if b.oracle_tags_contains_all().is_some() {
        fields::StrList::TagsAll
    } else {
        fields::StrList::TagsAny
    };
    let mut values = list.get(b);
    if values.iter().any(|v| v == slug) {
        return Adopted::Already;
    }
    values.push(slug.to_owned());
    list.set(b, values);
    Adopted::Added
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::scryfall_data::colors::Color;
    use zwipe_core::domain::card::search_card::card_filter::CardSortKey;

    use super::*;

    #[test]
    fn apply_refuses_empty_to_empty_only_when_validating() {
        use FilterState::{Empty, Set};
        assert_eq!(
            apply_action(true, Empty, Empty, false),
            ApplyAction::RefuseEmpty
        );
        assert_eq!(
            apply_action(true, Empty, Empty, true),
            ApplyAction::RefuseEmpty
        );
        assert_eq!(
            apply_action(false, Empty, Empty, true),
            ApplyAction::NoChange
        );
        assert_eq!(
            apply_action(true, Set, Empty, false),
            ApplyAction::Commit { cleared: true }
        );
        assert_eq!(
            apply_action(false, Empty, Set, false),
            ApplyAction::Commit { cleared: false }
        );
        assert_eq!(apply_action(true, Set, Set, true), ApplyAction::NoChange);
    }

    #[test]
    fn a_contradiction_names_its_field() {
        let mut b = CardQueryBuilder::default();
        b.set_card_type_contains_any(vec![CardType::Land]);
        assert_eq!(contradiction(&b), None);
        b.set_card_type_excludes_any(vec![CardType::Land]);
        assert_eq!(
            contradiction(&b).as_deref(),
            Some("Filter can't both include and exclude card types")
        );
    }

    fn commander_deck() -> AddContext {
        AddContext {
            format: Some(Format::Commander),
            colors: Some(Colors::from(vec![Color::Green])),
            has_commander: true,
            lands_at_target: true,
        }
    }

    /// Add's resets keep the price currency, a display preference, as the plain Reset does.
    #[test]
    fn adds_resets_keep_the_currency() {
        use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;

        let mut narrowed = commander_deck().fresh_search();
        narrowed.set_name_contains("elf".to_owned());
        narrowed.set_price_currency(PriceCurrency::Eur);

        let mut search = narrowed.clone();
        assert_eq!(commander_deck().reset_search(&mut search), Ok(()));
        assert_eq!(search.price_currency(), Some(PriceCurrency::Eur));
        assert_eq!(search.name_contains(), None);

        let mut maybeboard = narrowed;
        assert_eq!(reset_maybeboard(&mut maybeboard), Ok(()));
        assert_eq!(maybeboard.price_currency(), Some(PriceCurrency::Eur));
        assert_eq!(maybeboard.name_contains(), None);
    }

    #[test]
    fn the_fresh_search_carries_deck_context_and_synergy() {
        let b = commander_deck().fresh_search();
        assert!(b.synergy());
        assert_eq!(
            b.legalities_contains_any(),
            Some(&["commander".to_owned()][..])
        );
        assert_eq!(b.card_type_excludes_any(), Some(&[CardType::Land][..]));
        assert!(
            !commander_deck().shows_dot(&b),
            "deck context is not a user filter"
        );
    }

    #[test]
    fn the_gate_serves_a_commander_deck_and_refuses_a_blank_query() {
        let blank = CardQueryBuilder::default();
        assert!(commander_deck().serves(&blank));
        let pile = AddContext::default();
        assert!(!pile.serves(&blank));
        let mut legal_only = blank.clone();
        legal_only.set_legalities_contains_any(vec!["modern".to_owned()]);
        let modern_deck = AddContext {
            format: Some(Format::Modern),
            ..AddContext::default()
        };
        assert!(
            !modern_deck.serves(&legal_only),
            "the deck's own format alone is deck context"
        );
        assert!(
            pile.serves(&legal_only),
            "a format picked on a deck with none is a filter"
        );
        let mut sorted = blank.clone();
        sorted.set_sort(CardSortKey::Name);
        assert!(pile.serves(&sorted));
        let mut promo = blank;
        promo.set_promo(true);
        assert!(pile.serves(&promo), "a Config flag is a filter on Add");
        assert!(pile.shows_dot(&promo));
    }

    #[test]
    fn the_automatic_land_exclude_alone_serves_nothing_without_a_commander() {
        for format in [None, Some(Format::Modern), Some(Format::Commander)] {
            let at_target = AddContext {
                format,
                lands_at_target: true,
                ..AddContext::default()
            };
            let auto = at_target.fresh_search();
            assert_eq!(auto.card_type_excludes_any(), Some(&[CardType::Land][..]));
            assert!(!at_target.serves(&auto), "{format:?}");
            let mut sorted = auto.clone();
            sorted.set_sort(CardSortKey::Name);
            let mut promo = auto.clone();
            promo.set_promo(true);
            let mut typed = auto.clone();
            typed.set_card_type_excludes_any(vec![CardType::Land, CardType::Creature]);
            let mut synergy = auto;
            synergy.set_synergy(true);
            for own in [sorted, promo, typed, synergy] {
                assert!(at_target.serves(&own), "{format:?} {own:?}");
            }
        }
        assert!(commander_deck().serves(&commander_deck().fresh_search()));
    }

    #[test]
    fn reset_keeps_synergy_and_deck_context_or_says_it_is_at_default() {
        let context = commander_deck();
        let mut b = context.fresh_search();
        assert_eq!(context.reset_search(&mut b), Err(AlreadyDefault));
        b.set_name_contains("elf").set_synergy(false);
        assert_eq!(context.reset_search(&mut b), Ok(()));
        assert_eq!(b.name_contains(), None);
        assert!(!b.synergy(), "synergy is a mode, kept as the user left it");
        assert!(b.color_identity_within().is_some());

        let mut maybe = CardQueryBuilder::default();
        maybe.set_synergy(true);
        assert_eq!(reset_maybeboard(&mut maybe), Err(AlreadyDefault));
        maybe.set_sort(CardSortKey::Name);
        assert_eq!(reset_maybeboard(&mut maybe), Ok(()));
        assert!(maybe.synergy() && maybe.sort().is_none());
    }

    #[test]
    fn lands_leave_the_includes_when_excluded() {
        let mut b = CardQueryBuilder::default();
        b.set_card_type_contains_any(vec![CardType::Land]);
        b.set_card_type_contains_all(vec![CardType::Land, CardType::Creature]);
        ensure_lands_excluded(&mut b);
        assert_eq!(b.card_type_contains_any(), None);
        assert_eq!(b.card_type_contains_all(), Some(&[CardType::Creature][..]));
        ensure_lands_excluded(&mut b);
        assert_eq!(b.card_type_excludes_any(), Some(&[CardType::Land][..]));
    }

    #[test]
    fn the_dictionary_adds_a_tag_once_into_the_mode_in_use() {
        let mut b = CardQueryBuilder::default();
        assert_eq!(adopt_oracle_tag(&mut b, "ramp", false), Adopted::Added);
        assert_eq!(adopt_oracle_tag(&mut b, "ramp", false), Adopted::Already);
        b.set_oracle_tags_contains_all(vec!["draw".to_owned()]);
        adopt_oracle_tag(&mut b, "tutor", false);
        assert_eq!(b.oracle_tags_contains_all().map(<[String]>::len), Some(2));
        adopt_oracle_tag(&mut b, "ramp", true);
        assert_eq!(b.oracle_tags_excludes(), Some(&["ramp".to_owned()][..]));
        assert!(shows_dot(&b));
    }
}
