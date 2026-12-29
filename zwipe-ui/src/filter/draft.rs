//! The card filter sheet's draft, as the Add, deck cards and Remove screens
//! use it: the sheet edits a copy of the host's filter, Apply hands it back,
//! and closing any other way drops it.
//!
//! Opening copies the host's applied filter as the draft and as a snapshot.
//! Every action returns what the client should show instead of showing it:
//! a toast, and whether the sheet stays open or hands back a filter.

use std::mem;

use chrono::{DateTime, Utc};
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::deck::Format;
use zwipe_core::domain::user::hints::OneTimeHint;

use super::fields::{MatchGroup, RangeGroup, parse_number};
use super::picker::{PickerField, Sources};
use super::sections::{Clear, ModeChip, Modes, NumberField, Section};
use super::seeded::{drop_land_exclude, excludes_lands, includes_lands};
use super::{AddContext, Adopted, AlreadyDefault, ApplyAction, FilterState, ensure_lands_excluded};
use crate::stores::catalog::{Catalog, Kind};
use crate::toast::{Toast, ToastKind};

/// What Reset does on a host.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResetRule {
    /// Back to the blank filter, keeping the price currency: the deck cards view, Remove, the
    /// commander maybeboard and Swipe select.
    #[default]
    Plain,
    /// Add's search: back to the deck-context default, keeping synergy and the price currency.
    AddSearch(AddContext),
    /// Add's maybeboard: back to blank, keeping synergy and the price currency.
    AddMaybeboard,
}

/// How a host opens the sheet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetConfig {
    /// Whether the Types section shows Format's rows.
    pub show_format: bool,
    /// Whether Apply refuses an empty draft over an empty filter, as Add's
    /// search does, since an empty filter would serve every card.
    pub validate: bool,
    /// What Reset does.
    pub reset: ResetRule,
    /// Where the word pickers draw from.
    pub sources: Sources,
    /// The deck's format on a deck's swipe pile: "Is legal in" holding only
    /// it is the default, not a filter. `None` elsewhere.
    pub deck_format: Option<Format>,
    /// The Sort by key the host orders by while the filter holds none, which its chip shows as
    /// picked: Name on a deck's cards, popularity on Commanders. `None` where the order has no
    /// key of its own (synergy, the deck's order, a set's numbers).
    pub default_sort: Option<CardSortKey>,
}

/// What opening the sheet asks of the client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// The one-time hint to show the first time, [`OneTimeHint::Filter`].
    pub hint: OneTimeHint,
    /// A warning when a public list failed to load last time.
    pub toast: Option<Toast>,
    /// The lists to fetch, already marked in flight.
    pub fetch: Vec<Kind>,
}

/// What Apply did.
#[derive(Debug, Clone, PartialEq)]
pub enum ApplyOutcome {
    /// Nothing changed since the sheet opened, so Apply is disabled and does
    /// nothing, as in the app.
    Disabled,
    /// A number box holds text that is not a number; the sheet stays open and the box says so.
    BadNumber,
    /// Apply was refused; the sheet stays open with this toast.
    Refused(Toast),
    /// The draft is committed: the host takes the filter and shows the toast,
    /// and the sheet closes.
    Applied {
        /// The filter to apply.
        filter: Box<CardQueryBuilder>,
        /// "Filter applied" or "Filter cleared".
        toast: Toast,
    },
}

/// The open filter sheet's draft.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterDraft {
    /// The filter the sheet edits.
    pub draft: CardQueryBuilder,
    /// The filter that was applied when the sheet opened.
    snapshot: CardQueryBuilder,
    /// How the host opened the sheet.
    pub config: SheetConfig,
    /// The mode chips chosen while their fields are empty.
    pub modes: Modes,
    /// Whether picking Land as an included type took Add's Land exclude off.
    gave_lands: bool,
    /// The number boxes holding text that is not a number, which the draft can't hold.
    bad_numbers: Vec<BadNumber>,
}

/// A number box's text that is not a number.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BadNumber {
    /// The box.
    field: NumberField,
    /// What it holds.
    text: String,
    /// Whether the box shows its error. Text still being typed waits for it.
    marked: bool,
}

impl FilterDraft {
    /// The draft over `filter`.
    #[must_use]
    pub fn new(filter: &CardQueryBuilder, config: SheetConfig) -> Self {
        Self {
            draft: filter.clone(),
            snapshot: filter.clone(),
            config,
            modes: Modes::default(),
            gave_lands: false,
            bad_numbers: Vec::new(),
        }
    }

    /// Opens the sheet over `filter` at `now`: the draft, plus the filter
    /// hint, a warning when a list failed to load, and the lists this host
    /// needs fetched.
    pub fn open(
        filter: &CardQueryBuilder,
        config: SheetConfig,
        catalog: &mut Catalog,
        now: DateTime<Utc>,
    ) -> (Self, Opened) {
        let toast = catalog.any_public_failed().then(|| {
            Toast::normal(ToastKind::Warning, "Filter lists didn't load, trying again").carried()
        });
        let fetch = catalog.claim(config.sources.needs(), now);
        let opened = Opened {
            hint: OneTimeHint::Filter,
            toast,
            fetch,
        };
        (Self::new(filter, config), opened)
    }

    /// The filter that was applied when the sheet opened.
    #[must_use]
    pub fn snapshot(&self) -> &CardQueryBuilder {
        &self.snapshot
    }

    /// Whether the draft still matches what was applied, which disables
    /// Apply.
    #[must_use]
    pub fn unchanged(&self) -> bool {
        self.draft == self.snapshot
    }

    /// Apply: held back while a number box holds text that is not a number, disabled while nothing
    /// changed, refused for a contradiction or
    /// an empty search, otherwise the draft to commit.
    #[must_use]
    pub fn apply(&self) -> ApplyOutcome {
        if self.has_bad_number() {
            return ApplyOutcome::BadNumber;
        }
        if self.unchanged() {
            return ApplyOutcome::Disabled;
        }
        if let Some(message) = super::contradiction(&self.draft) {
            return ApplyOutcome::Refused(Toast::normal(ToastKind::Warning, message));
        }
        let state = |b: &CardQueryBuilder| match &self.config.reset {
            ResetRule::AddSearch(deck) if deck.filter_on(b) => FilterState::Set,
            ResetRule::Plain | ResetRule::AddSearch(_) | ResetRule::AddMaybeboard => {
                FilterState::of(b, self.config.deck_format)
            }
        };
        let action = super::apply_action(
            self.config.validate,
            state(&self.snapshot),
            state(&self.draft),
            false,
        );
        match action {
            ApplyAction::RefuseEmpty => {
                ApplyOutcome::Refused(Toast::quick(ToastKind::Warning, "Filter is already empty"))
            }
            ApplyAction::NoChange | ApplyAction::Commit { .. } => {
                if self.draft == self.reset_from(&self.snapshot) {
                    self.applied("Filter cleared")
                } else {
                    self.applied("Filter applied")
                }
            }
        }
    }

    /// What Reset would stage on this host over `filter`: `filter` itself when it already is
    /// the host's default.
    fn reset_from(&self, filter: &CardQueryBuilder) -> CardQueryBuilder {
        let mut staged = filter.clone();
        // A filter already at the default stays as it is.
        let _ = reset_rule(&self.config.reset, &mut staged);
        staged
    }

    /// The draft committed with a success toast.
    fn applied(&self, message: &str) -> ApplyOutcome {
        ApplyOutcome::Applied {
            filter: Box::new(self.draft.clone()),
            toast: Toast::quick(ToastKind::Success, message),
        }
    }

    /// Back, the backdrop or the OS back gesture: the sheet closes and the
    /// host's filter stays as it was, with a toast when edits were dropped.
    #[must_use]
    pub fn back(&self) -> Option<Toast> {
        (!self.unchanged()).then(|| Toast::quick(ToastKind::Info, "Filter unchanged"))
    }

    /// Reset: stages the host's default in the draft for Apply to commit. It raises no toast: the
    /// sheet's fields show the reset, and a draft already at the default has Reset off.
    pub fn reset(&mut self) {
        let _ = reset_rule(&self.config.reset, &mut self.draft);
        self.gave_lands = false;
        self.bad_numbers.clear();
    }

    /// A clear button in the draft: unsets what it clears.
    pub fn clear(&mut self, what: Clear) {
        what.apply(&mut self.draft);
        self.bad_numbers.retain(|b| b.field.cleared_by() != what);
        if what == Clear::Includes(MatchGroup::BasicTypes) {
            self.settle_lands();
        }
    }

    /// A section's clear button: unsets every field it covers.
    pub fn clear_section(&mut self, section: Section) {
        section.clear(&mut self.draft, self.config.show_format);
        self.bad_numbers.retain(|b| b.field.section() != section);
    }

    /// Flips a mode chip. The mana value's swaps its boxes for others, so what they held that is
    /// not a number goes with them.
    pub fn flip(&mut self, chip: ModeChip) {
        self.modes.flip(&mut self.draft, chip);
        if chip == ModeChip::Range(RangeGroup::ManaValue) {
            self.bad_numbers
                .retain(|b| b.field.section() != Section::ManaStats);
        }
    }

    /// Follows a change to the included types with the Land exclude Add puts in at the land target:
    /// it goes when Land is included, which it would contradict, and comes back when that include
    /// goes. A Land exclude on any other host is the user's own and stays.
    pub(super) fn settle_lands(&mut self) {
        let automatic =
            matches!(&self.config.reset, ResetRule::AddSearch(deck) if deck.lands_at_target);
        if !automatic {
            return;
        }
        if includes_lands(&self.draft) {
            if excludes_lands(&self.draft) {
                drop_land_exclude(&mut self.draft);
                self.gave_lands = true;
            }
        } else if mem::take(&mut self.gave_lands) {
            ensure_lands_excluded(&mut self.draft);
        }
    }

    /// Whether Reset has nothing to do: the draft already is the host's default, which disables
    /// Reset.
    #[must_use]
    pub fn at_default(&self) -> bool {
        let mut probe = self.draft.clone();
        !self.has_bad_number() && reset_rule(&self.config.reset, &mut probe).is_err()
    }

    /// Takes a tag the oracle tag dictionary's Use picked for `field`'s
    /// list into the draft.
    pub fn adopt_oracle_tag(&mut self, field: PickerField, slug: &str) -> Toast {
        let exclude = matches!(field, PickerField::Exclude(_));
        match super::adopt_oracle_tag(&mut self.draft, slug, exclude) {
            Adopted::Already => Toast::quick(ToastKind::Info, "Already in filter"),
            Adopted::Added => Toast::quick(ToastKind::Success, "Added to filter"),
        }
    }

    /// Whether a number box holds text that is not a number, which holds Apply back.
    #[must_use]
    pub fn has_bad_number(&self) -> bool {
        !self.bad_numbers.is_empty()
    }

    /// Whether one of `section`'s boxes holds text that is not a number.
    #[must_use]
    pub fn has_bad_number_in(&self, section: Section) -> bool {
        self.bad_numbers
            .iter()
            .any(|b| b.field.section() == section)
    }

    /// What `field`'s box shows as it is drawn: its text that is not a number, or the draft's
    /// value.
    #[must_use]
    pub fn number_text(&self, field: NumberField) -> String {
        self.bad_numbers
            .iter()
            .find(|b| b.field == field)
            .map_or_else(|| field.text(&self.draft), |b| b.text.clone())
    }

    /// Whether `field`'s box shows its error.
    #[must_use]
    pub fn is_marked(&self, field: NumberField) -> bool {
        self.bad_numbers
            .iter()
            .any(|b| b.field == field && b.marked)
    }

    /// Shows `field`'s error if its text is not a number, as the box loses focus or takes Enter.
    pub fn mark_number(&mut self, field: NumberField) {
        for bad in self.bad_numbers.iter_mut().filter(|b| b.field == field) {
            bad.marked = true;
        }
    }

    /// Shows the error of every box whose text is not a number, as Apply is held back.
    pub fn mark_numbers(&mut self) {
        for bad in &mut self.bad_numbers {
            bad.marked = true;
        }
    }

    /// Takes over the texts in `old`'s boxes that are not numbers, for a draft that replaces it
    /// while the sheet is open.
    pub fn keep_bad_numbers(&mut self, old: &Self) {
        self.bad_numbers.clone_from(&old.bad_numbers);
    }

    /// Records whether `text` in `field`'s box is a number. Text that goes from one bad number to
    /// another keeps its mark.
    fn note_number(&mut self, field: NumberField, text: &str) {
        if parse_number(text).is_ok() {
            self.bad_numbers.retain(|b| b.field != field);
        } else if let Some(bad) = self.bad_numbers.iter_mut().find(|b| b.field == field) {
            text.clone_into(&mut bad.text);
        } else {
            self.bad_numbers.push(BadNumber {
                field,
                text: text.to_owned(),
                marked: false,
            });
        }
    }

    /// Writes what was typed in a number box into the draft as typing rests or the box loses
    /// focus. `min` and `max` are both range boxes' text when `field` is one of them; a range
    /// needs both ends or neither. Text that is not a number is kept beside the draft and holds
    /// Apply back.
    ///
    /// # Errors
    ///
    /// Returns the line to show under the box for text that is not a number.
    pub fn set_number(
        &mut self,
        field: NumberField,
        text: &str,
        other: &str,
    ) -> Result<(), NumberError> {
        self.note_number(field, text);
        let invalid = || NumberError {
            text: field.hint().to_owned(),
        };
        match field {
            NumberField::ManaValue => match parse_number(text) {
                Ok(None) => {
                    self.draft.unset_cmc_equals();
                }
                Ok(Some(n)) => {
                    self.draft.set_cmc_equals(n);
                }
                Err(_) => return Err(invalid()),
            },
            NumberField::ManaMin | NumberField::ManaMax => {
                let (min, max) = if field == NumberField::ManaMin {
                    (text, other)
                } else {
                    (other, text)
                };
                match (parse_number(min), parse_number(max)) {
                    (Ok(None), Ok(None)) => {
                        self.draft.unset_cmc_range();
                    }
                    (Ok(Some(min)), Ok(Some(max))) => {
                        self.draft.set_cmc_range((min, max));
                    }
                    (Ok(_), Ok(_)) => {}
                    _ => return Err(invalid()),
                }
            }
            NumberField::PriceMin | NumberField::PriceMax => {
                let Ok(value) = parse_number(text) else {
                    return Err(invalid());
                };
                match (field == NumberField::PriceMin, value) {
                    (true, None) => self.draft.unset_price_min(),
                    (true, Some(n)) => self.draft.set_price_min(n),
                    (false, None) => self.draft.unset_price_max(),
                    (false, Some(n)) => self.draft.set_price_max(n),
                };
            }
        }
        Ok(())
    }
}

/// A number box's text that is not a number, from [`FilterDraft::set_number`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberError {
    /// The line to show under the box.
    pub text: String,
}

impl std::fmt::Display for NumberError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for NumberError {}

/// What [`ResetRule::Plain`] leaves of `filter`: a blank filter with its price currency.
#[must_use]
pub fn plain_reset(filter: &CardQueryBuilder) -> CardQueryBuilder {
    let mut blank = CardQueryBuilder::default();
    if let Some(currency) = filter.price_currency() {
        blank.set_price_currency(currency);
    }
    blank
}

/// The filter Reset would leave over `filter` under `rule`: what a Clear filters button applies
/// where a filter emptied a pile. `None` when `filter` already is the default.
#[must_use]
pub fn cleared(rule: &ResetRule, filter: &CardQueryBuilder) -> Option<CardQueryBuilder> {
    let mut reset = filter.clone();
    reset_rule(rule, &mut reset).ok().map(|()| reset)
}

/// Applies `rule`'s Reset to `filter`.
///
/// # Errors
///
/// Returns [`AlreadyDefault`] when `filter` already is the rule's default.
fn reset_rule(rule: &ResetRule, filter: &mut CardQueryBuilder) -> Result<(), AlreadyDefault> {
    match rule {
        ResetRule::Plain => {
            let blank = plain_reset(filter);
            if *filter == blank {
                return Err(AlreadyDefault);
            }
            *filter = blank;
            Ok(())
        }
        ResetRule::AddSearch(context) => context.reset_search(filter),
        ResetRule::AddMaybeboard => super::reset_maybeboard(filter),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No filter reset toast anywhere: the drawer's Reset, the dock's clear and the keyboard all
    /// leave the screen to show it. The screens' sources never name one.
    #[test]
    fn no_source_raises_a_filter_reset_toast() {
        fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, hits);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && !path.ends_with("draft.rs")
                    && !path.components().any(|c| c.as_os_str() == "tests")
                    && std::fs::read_to_string(&path)
                        .unwrap()
                        .contains(&["Filter", " reset\""].concat())
                {
                    hits.push(path.display().to_string());
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut hits = Vec::new();
        for krate in ["zwipe-ui", "components", "zwiper", "zwiper-web"] {
            walk(&root.join(krate).join("src"), &mut hits);
        }
        assert!(
            hits.is_empty(),
            "a filter reset toast came back in {hits:?}"
        );
    }

    #[test]
    fn cleared_gives_the_reset_filter_and_nothing_at_the_default() {
        let mut narrowed = CardQueryBuilder::default();
        narrowed.set_cmc_equals(3.0);
        assert_eq!(
            cleared(&ResetRule::Plain, &narrowed),
            Some(CardQueryBuilder::default())
        );
        assert_eq!(
            cleared(&ResetRule::Plain, &CardQueryBuilder::default()),
            None
        );
    }

    fn search(validate: bool) -> SheetConfig {
        SheetConfig {
            validate,
            ..SheetConfig::default()
        }
    }

    #[test]
    fn apply_is_disabled_until_the_draft_changes_as_in_the_app() {
        let draft = FilterDraft::new(&CardQueryBuilder::default(), search(true));
        assert_eq!(
            draft.apply(),
            ApplyOutcome::Disabled,
            "no 'Filter is already empty' toast for an untouched empty search"
        );
        assert_eq!(draft.back(), None);
    }

    #[test]
    fn apply_commits_a_change_and_names_a_clear() {
        let mut draft = FilterDraft::new(&CardQueryBuilder::default(), search(false));
        draft.draft.set_name_contains("bolt".to_owned());
        let ApplyOutcome::Applied { filter, toast } = draft.apply() else {
            panic!("applies");
        };
        assert_eq!(filter.name_contains(), Some("bolt"));
        assert_eq!(toast.text, "Filter applied");

        let mut draft = FilterDraft::new(&filter, search(false));
        draft.reset();
        let ApplyOutcome::Applied { toast, .. } = draft.apply() else {
            panic!("applies");
        };
        assert_eq!(toast.text, "Filter cleared");
    }

    /// Add's Reset goes back to the deck's default, which still narrows the search, and Apply
    /// names that a clear as every other host does.
    #[test]
    fn apply_after_reset_on_add_says_cleared() {
        use zwipe_core::domain::card::scryfall_data::colors::{Color, Colors};

        let context = AddContext {
            format: Some(Format::Commander),
            colors: Some(Colors::from(vec![Color::Red])),
            has_commander: true,
            lands_at_target: false,
        };
        let mut narrowed = context.fresh_search();
        narrowed.set_name_contains("goblin".to_owned());
        let add = SheetConfig {
            validate: true,
            reset: ResetRule::AddSearch(context.clone()),
            deck_format: Some(Format::Commander),
            ..SheetConfig::default()
        };
        let maybeboard = SheetConfig {
            reset: ResetRule::AddMaybeboard,
            ..SheetConfig::default()
        };
        for config in [add, maybeboard] {
            let mut draft = FilterDraft::new(&narrowed, config.clone());
            draft.reset();
            let ApplyOutcome::Applied { toast, .. } = draft.apply() else {
                panic!("applies on {:?}", config.reset);
            };
            assert_eq!(toast.text, "Filter cleared", "{:?}", config.reset);
        }

        let config = SheetConfig {
            reset: ResetRule::AddSearch(context.clone()),
            ..SheetConfig::default()
        };
        let mut draft = FilterDraft::new(&context.fresh_search(), config);
        draft.draft.set_name_contains("goblin".to_owned());
        let ApplyOutcome::Applied { toast, .. } = draft.apply() else {
            panic!("applies");
        };
        assert_eq!(toast.text, "Filter applied", "a narrowing isn't a clear");
    }

    /// A change Reset ignores, Synergy on Add or the price currency on a plain host, is an edit
    /// like any other: Apply says applied, since the filter didn't go back to what Reset gives.
    #[test]
    fn a_synergy_or_currency_change_alone_says_applied() {
        use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;

        for reset in [
            ResetRule::AddSearch(AddContext::default()),
            ResetRule::AddMaybeboard,
        ] {
            let config = SheetConfig {
                reset: reset.clone(),
                ..SheetConfig::default()
            };
            let mut draft = FilterDraft::new(&CardQueryBuilder::default(), config);
            draft.draft.set_synergy(true);
            let ApplyOutcome::Applied { toast, .. } = draft.apply() else {
                panic!("applies on {reset:?}");
            };
            assert_eq!(toast.text, "Filter applied", "{reset:?}");
        }

        let mut draft = FilterDraft::new(&CardQueryBuilder::default(), SheetConfig::default());
        draft.draft.set_price_currency(PriceCurrency::Eur);
        let ApplyOutcome::Applied { toast, .. } = draft.apply() else {
            panic!("applies");
        };
        assert_eq!(toast.text, "Filter applied");
    }

    /// Reset on a plain host keeps the price currency, a display preference, and says so when
    /// it has nothing to do, as Add's resets do.
    #[test]
    fn a_plain_reset_keeps_the_currency_and_names_a_reset_with_nothing_to_do() {
        use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;

        let mut filter = CardQueryBuilder::default();
        filter.set_name_contains("bolt".to_owned());
        filter.set_price_currency(PriceCurrency::Eur);
        let mut draft = FilterDraft::new(&filter, SheetConfig::default());
        assert!(!draft.at_default(), "a name to clear leaves Reset on");
        draft.reset();
        let mut want = CardQueryBuilder::default();
        want.set_price_currency(PriceCurrency::Eur);
        assert_eq!(draft.draft, want, "the currency stays");

        assert!(draft.at_default(), "Reset is off once it has nothing to do");
        draft.reset();
        assert_eq!(draft.draft, want, "a second reset changes nothing");
        let ApplyOutcome::Applied { toast, .. } = draft.apply() else {
            panic!("applies");
        };
        assert_eq!(toast.text, "Filter cleared");

        let mut blank = FilterDraft::new(&CardQueryBuilder::default(), SheetConfig::default());
        blank.reset();
        assert!(
            blank.unchanged(),
            "a reset with nothing to do stages nothing"
        );
    }

    #[test]
    fn a_format_picked_beside_the_deck_format_applies_rather_than_clears() {
        let config = SheetConfig {
            validate: true,
            deck_format: Some(Format::Commander),
            ..SheetConfig::default()
        };
        let mut seeded = CardQueryBuilder::default();
        seeded.set_legalities_contains_any(["commander"]);
        let mut draft = FilterDraft::new(&seeded, config);
        draft
            .draft
            .set_legalities_contains_any(["commander", "pauper"]);
        let ApplyOutcome::Applied { toast, .. } = draft.apply() else {
            panic!("Commander + Pauper applies");
        };
        assert_eq!(toast.text, "Filter applied");
    }

    #[test]
    fn back_says_when_edits_drop() {
        let mut draft = FilterDraft::new(&CardQueryBuilder::default(), search(false));
        draft.draft.set_name_contains("x".to_owned());
        assert_eq!(
            draft.back().map(|t| t.text),
            Some("Filter unchanged".to_owned())
        );
    }

    #[test]
    fn number_boxes_parse_or_say_why_not() {
        let mut draft = FilterDraft::new(&CardQueryBuilder::default(), search(false));
        assert!(draft.set_number(NumberField::ManaValue, "3", "").is_ok());
        assert_eq!(draft.draft.cmc_equals(), Some(3.0));
        assert_eq!(
            draft
                .set_number(NumberField::PriceMin, "abc", "")
                .map_err(|t| t.text),
            Err("Enter a price like 2.50".to_owned())
        );
        assert!(draft.set_number(NumberField::ManaMin, "2", "").is_ok());
        assert_eq!(draft.draft.cmc_range(), None, "a range needs both ends");
        assert!(draft.set_number(NumberField::ManaMax, "5", "2").is_ok());
        assert_eq!(draft.draft.cmc_range(), Some((2.0, 5.0)));
    }

    #[test]
    fn a_number_box_names_what_to_type_until_its_text_is_a_number() {
        for (field, line) in [
            (NumberField::ManaValue, "Enter a number like 3"),
            (NumberField::ManaMin, "Enter a number like 3"),
            (NumberField::ManaMax, "Enter a number like 3"),
            (NumberField::PriceMin, "Enter a price like 2.50"),
            (NumberField::PriceMax, "Enter a price like 2.50"),
        ] {
            assert_eq!(field.error("1.2.3"), Some(line), "{field:?}");
            for fine in ["", " ", "1.2", "3"] {
                assert_eq!(field.error(fine), None, "{field:?} {fine:?}");
            }
        }
    }

    #[test]
    fn opening_warns_after_a_failed_list_and_claims_what_it_needs() {
        let mut catalog = Catalog::default();
        let now = Utc::now();
        let (_, opened) = FilterDraft::open(
            &CardQueryBuilder::default(),
            SheetConfig::default(),
            &mut catalog,
            now,
        );
        assert_eq!(opened.hint, OneTimeHint::Filter);
        assert_eq!(opened.toast, None);
        assert_eq!(opened.fetch.len(), Kind::FILTER.len());
        catalog.keywords.settle(None, now);
        let (_, opened) = FilterDraft::open(
            &CardQueryBuilder::default(),
            SheetConfig::default(),
            &mut catalog,
            now,
        );
        assert_eq!(
            opened.toast.map(|t| t.text),
            Some("Filter lists didn't load, trying again".to_owned())
        );
        assert_eq!(opened.fetch, [Kind::Keywords]);
    }

    #[test]
    fn land_picked_as_an_include_takes_adds_own_exclude_off_and_puts_it_back() {
        use zwipe_core::domain::card::search_card::card_type::CardType;

        use crate::filter::chips::tap_draft;
        use crate::filter::sections::ChipSet;
        use crate::filter::seeded::{excludes_lands, includes_lands};

        let deck = |lands_at_target| AddContext {
            format: Some(Format::Modern),
            lands_at_target,
            ..AddContext::default()
        };
        let on = |reset| SheetConfig {
            reset,
            ..SheetConfig::default()
        };
        let at_target = deck(true);
        let mut draft = FilterDraft::new(
            &at_target.fresh_search(),
            on(ResetRule::AddSearch(at_target)),
        );
        tap_draft(ChipSet::BasicIncludes, &mut draft, "Creature");
        assert!(excludes_lands(&draft.draft), "only Land clashes with it");
        tap_draft(ChipSet::BasicIncludes, &mut draft, "Land");
        assert!(includes_lands(&draft.draft) && !excludes_lands(&draft.draft));
        assert!(matches!(draft.apply(), ApplyOutcome::Applied { .. }));
        tap_draft(ChipSet::BasicIncludes, &mut draft, "Land");
        assert!(excludes_lands(&draft.draft), "back as Add had it");

        tap_draft(ChipSet::BasicIncludes, &mut draft, "Land");
        draft.clear(Clear::Includes(MatchGroup::BasicTypes));
        assert!(excludes_lands(&draft.draft), "clearing the row does too");

        tap_draft(ChipSet::BasicExcludes, &mut draft, "Land");
        tap_draft(ChipSet::BasicIncludes, &mut draft, "Land");
        tap_draft(ChipSet::BasicIncludes, &mut draft, "Land");
        assert!(!excludes_lands(&draft.draft), "taken out by hand stays out");

        for reset in [ResetRule::Plain, ResetRule::AddSearch(deck(false))] {
            let mut own = CardQueryBuilder::default();
            own.set_card_type_excludes_any(vec![CardType::Land]);
            let mut draft = FilterDraft::new(&own, on(reset));
            tap_draft(ChipSet::BasicIncludes, &mut draft, "Land");
            assert!(
                matches!(draft.apply(), ApplyOutcome::Refused(_)),
                "the user's own exclude is theirs to take off"
            );
        }
    }
}
