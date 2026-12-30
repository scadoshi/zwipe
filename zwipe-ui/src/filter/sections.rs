//! The filter sheet's eight sections: their titles in order, the rows each one draws, when each shows as active, and what its clear button unsets.

use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;

use super::fields::{
    Exactness, Match, MatchGroup, RangeGroup, Side, SideGroup, Stat, TextField, Toggle,
    parse_number,
};
use super::picker::PickerField;
use crate::deck::form;

/// One accordion section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    /// Name, Oracle text and flavor text.
    Text,
    /// Types.
    Types,
    /// Commander eligibility and format legality, where the host shows it.
    Format,
    /// Mana, power and toughness.
    ManaStats,
    /// Card roles and Oracle tags.
    RolesTags,
    /// Set, rarity, artist and price.
    Printing,
    /// Sort.
    Sort,
    /// The tri-toggles: playable, digital and so on.
    Config,
}

impl Section {
    /// Every section in the drawer's order.
    pub const ALL: [Self; 8] = [
        Self::Text,
        Self::Types,
        Self::Format,
        Self::ManaStats,
        Self::RolesTags,
        Self::Printing,
        Self::Sort,
        Self::Config,
    ];

    /// The section's header.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Types => "Types",
            Self::Format => "Format",
            Self::ManaStats => "Mana and stats",
            Self::RolesTags => "Roles and tags",
            Self::Printing => "Printing",
            Self::Sort => "Sort",
            Self::Config => "Config",
        }
    }

    /// Whether the host draws the section at all: Format hides with `show_format` off, every other section always shows.
    #[must_use]
    pub fn is_shown(self, show_format: bool) -> bool {
        self != Self::Format || show_format
    }

    /// The groups the section holds, in the order it draws them. Format's section holds nothing without `show_format`, so a host that hides it never clears or counts a format it set itself.
    fn groups(self, show_format: bool) -> &'static [Group] {
        match self {
            Self::Text => &[Group::Name, Group::OracleText, Group::FlavorText],
            Self::Types => &[Group::Types],
            Self::Format if show_format => &[Group::Format],
            Self::Format => &[],
            Self::ManaStats => &[Group::Mana, Group::Combat],
            Self::RolesTags => &[Group::CardRoles, Group::OracleTags],
            Self::Printing => &[Group::Set, Group::Rarity, Group::Artist, Group::Price],
            Self::Sort => &[Group::Sort],
            Self::Config => &[Group::Config],
        }
    }

    /// Whether the section has anything set, which shows its clear button. Config is active when any toggle differs from the default.
    #[must_use]
    pub fn is_active(self, b: &CardQueryBuilder, show_format: bool) -> bool {
        if self == Self::Config {
            let default = CardQueryBuilder::default();
            return Toggle::ALL
                .into_iter()
                .any(|toggle| toggle.get(b) != toggle.get(&default));
        }
        let mut cleared = b.clone();
        self.clear(&mut cleared, show_format);
        cleared != *b
    }

    /// Unsets every field the section's clear button covers.
    pub fn clear(self, b: &mut CardQueryBuilder, show_format: bool) {
        for group in self.groups(show_format) {
            group.clear(b);
        }
    }
}

/// A run of rows inside a [`Section`] that covers one card attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    /// Name.
    Name,
    /// Oracle text.
    OracleText,
    /// Types.
    Types,
    /// Mana.
    Mana,
    /// Power and toughness.
    Combat,
    /// Flavor text.
    FlavorText,
    /// Artist.
    Artist,
    /// Rarity.
    Rarity,
    /// Card roles.
    CardRoles,
    /// Oracle tags.
    OracleTags,
    /// Set.
    Set,
    /// Format legality and commander eligibility.
    Format,
    /// Price.
    Price,
    /// Sort.
    Sort,
    /// The tri-toggles: playable, digital and so on.
    Config,
}

impl Group {
    /// Unsets every field the group's rows set.
    fn clear(self, b: &mut CardQueryBuilder) {
        match self {
            Self::Name => {
                b.unset_name_contains().unset_name_not_contains();
            }
            Self::OracleText => {
                b.unset_oracle_text_contains()
                    .unset_oracle_text_contains_any()
                    .unset_oracle_text_contains_all()
                    .unset_keywords_contains_any()
                    .unset_keywords_contains_all()
                    .unset_oracle_text_not_contains()
                    .unset_oracle_text_excludes_any()
                    .unset_keywords_excludes();
            }
            Self::Types => {
                b.unset_type_line_contains()
                    .unset_type_line_contains_any()
                    .unset_type_line_contains_all()
                    .unset_card_type_contains_any()
                    .unset_card_type_contains_all()
                    .unset_type_line_not_contains()
                    .unset_type_line_excludes_any()
                    .unset_card_type_excludes_any();
            }
            Self::Mana => {
                b.unset_cmc_equals()
                    .unset_cmc_range()
                    .unset_color_identity_equals()
                    .unset_color_identity_within()
                    .unset_produced_mana_contains_any()
                    .unset_produced_mana_contains_all()
                    .unset_produced_mana_excludes();
            }
            Self::Combat => {
                b.unset_power_equals()
                    .unset_power_range()
                    .unset_toughness_equals()
                    .unset_toughness_range();
            }
            Self::FlavorText => {
                b.unset_flavor_text_contains()
                    .unset_has_flavor_text()
                    .unset_flavor_text_not_contains();
            }
            Self::Artist => {
                b.unset_artist_equals_any().unset_artist_excludes_any();
            }
            Self::Rarity => {
                b.unset_rarity_equals_any().unset_rarity_excludes_any();
            }
            Self::CardRoles => {
                b.unset_card_roles_contains_any()
                    .unset_card_roles_contains_all()
                    .unset_card_roles_excludes();
            }
            Self::OracleTags => {
                b.unset_oracle_tags_contains_any()
                    .unset_oracle_tags_contains_all()
                    .unset_oracle_tags_excludes();
            }
            Self::Set => {
                b.unset_set_equals_any().unset_set_excludes_any();
            }
            Self::Format => {
                b.unset_legalities_contains_any()
                    .unset_legalities_contains_all()
                    .unset_is_commander_in_format()
                    .unset_is_partner()
                    .unset_is_background()
                    .unset_is_signature_spell();
            }
            Self::Price => {
                b.unset_price_min().unset_price_max();
            }
            Self::Sort => {
                b.unset_sort();
            }
            // Every toggle back to its default, so the section reads as unset.
            Self::Config => {
                let default = CardQueryBuilder::default();
                for toggle in Toggle::ALL {
                    toggle.set(b, toggle.get(&default));
                }
            }
        }
    }
}

/// Mode chips the sheet keeps while their fields are empty, so a chosen mode sticks until values arrive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Modes {
    matches: Vec<(MatchGroup, Match)>,
    ranges: Vec<(RangeGroup, Exactness)>,
    sides: Vec<(SideGroup, Side)>,
}

impl Modes {
    /// The Any or All mode: the builder's when it holds values, else the one chosen here, else Any.
    #[must_use]
    pub fn match_of(&self, b: &CardQueryBuilder, group: MatchGroup) -> Match {
        group.held(b).unwrap_or_else(|| {
            self.matches
                .iter()
                .find(|(g, _)| *g == group)
                .map_or_else(Match::default, |(_, m)| *m)
        })
    }

    /// The Exact or Range mode: the builder's when it holds a value, else the one chosen here, else Exact.
    #[must_use]
    pub fn range_of(&self, b: &CardQueryBuilder, group: RangeGroup) -> Exactness {
        group.held(b).unwrap_or_else(|| {
            self.ranges
                .iter()
                .find(|(g, _)| *g == group)
                .map_or_else(Exactness::default, |(_, m)| *m)
        })
    }

    /// The Include or Exclude mode: the builder's when it holds values, else the one chosen here, else Include.
    #[must_use]
    pub fn side_of(&self, b: &CardQueryBuilder, group: SideGroup) -> Side {
        group.held(b).unwrap_or_else(|| {
            self.sides
                .iter()
                .find(|(g, _)| *g == group)
                .map_or_else(Side::default, |(_, m)| *m)
        })
    }

    /// Flips a mode chip, moving any values to the other field.
    pub fn flip(&mut self, b: &mut CardQueryBuilder, chip: ModeChip) {
        match chip {
            ModeChip::Match(group) => {
                let to = self.match_of(b, group).flipped();
                let values = group.values(b);
                group.write(b, to, values);
                self.matches.retain(|(g, _)| *g != group);
                self.matches.push((group, to));
            }
            ModeChip::Range(group) => {
                let to = self.range_of(b, group).flipped();
                group.switch(b, to);
                self.ranges.retain(|(g, _)| *g != group);
                self.ranges.push((group, to));
            }
            ModeChip::Side(group) => {
                let to = self.side_of(b, group).flipped();
                let values = group.values(b);
                group.write(b, to, values);
                self.sides.retain(|(g, _)| *g != group);
                self.sides.push((group, to));
            }
        }
    }

    /// The chip's label as it reads now.
    #[must_use]
    pub fn label(&self, b: &CardQueryBuilder, chip: ModeChip) -> &'static str {
        match chip {
            ModeChip::Match(group) => self.match_of(b, group).label(),
            ModeChip::Range(group) => self.range_of(b, group).label(),
            ModeChip::Side(group) => self.side_of(b, group).label(),
        }
    }
}

/// A mode chip beside a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeChip {
    /// An Any or All chip.
    Match(MatchGroup),
    /// An Exact or Range chip.
    Range(RangeGroup),
    /// An Include or Exclude chip.
    Side(SideGroup),
}

impl ModeChip {
    /// Both of the chip's words, in the order they stand side by side: the
    /// default first, then the one a tap switches to.
    #[must_use]
    pub fn words(self) -> [&'static str; 2] {
        match self {
            Self::Match(_) => [Match::Any.label(), Match::All.label()],
            Self::Range(_) => [Exactness::Exact.label(), Exactness::Range.label()],
            Self::Side(_) => [Side::Include.label(), Side::Exclude.label()],
        }
    }
}

/// What a label's clear button unsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clear {
    /// A text field.
    Text(TextField),
    /// A list of includes.
    Includes(MatchGroup),
    /// A list of excludes.
    Excludes(MatchGroup),
    /// A value or range.
    Range(RangeGroup),
    /// An include or exclude list.
    Side(SideGroup),
    /// The commander-eligible format.
    CommanderIn,
    /// The legal formats.
    Legal,
    /// The price range.
    Price,
    /// The sort key and order.
    Sort,
}

impl Clear {
    /// Unsets what the button clears.
    pub fn apply(self, b: &mut CardQueryBuilder) {
        match self {
            Self::Text(field) => field.unset(b),
            Self::Includes(group) => group.write(b, Match::Any, Vec::new()),
            Self::Excludes(group) => group.write_excludes(b, Vec::new()),
            Self::Range(group) => group.unset(b),
            Self::Side(group) => group.write(b, Side::Include, Vec::new()),
            Self::CommanderIn => {
                b.unset_is_commander_in_format();
            }
            Self::Legal => MatchGroup::Legal.write(b, Match::Any, Vec::new()),
            Self::Price => {
                b.unset_price_min().unset_price_max();
            }
            Self::Sort => {
                b.unset_sort();
            }
        }
    }

    /// Whether there is anything to clear, which shows the button.
    #[must_use]
    pub fn applies(self, b: &CardQueryBuilder) -> bool {
        let mut cleared = b.clone();
        self.apply(&mut cleared);
        cleared != *b
    }
}

/// A chip row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChipSet {
    /// Basic types to include.
    BasicIncludes,
    /// Basic types to exclude.
    BasicExcludes,
    /// The color identity's colors.
    Colors,
    /// Mana produced, to include.
    ProducedIncludes,
    /// Mana produced, to exclude.
    ProducedExcludes,
    /// Rarities.
    Rarity,
    /// The format a commander must lead.
    CommanderIn,
    /// The formats a card must be legal in.
    LegalIn,
    /// The price's currency.
    Currency,
    /// The sort key.
    SortBy,
    /// The sort order.
    SortOrder,
    /// One config tri-toggle.
    Config(Toggle),
}

/// A typed number that is parsed when the box loses focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumberField {
    /// Exact mana value.
    ManaValue,
    /// The mana value range's low end.
    ManaMin,
    /// The mana value range's high end.
    ManaMax,
    /// The lowest price.
    PriceMin,
    /// The highest price.
    PriceMax,
}

impl NumberField {
    /// The section that draws the box.
    #[must_use]
    pub fn section(self) -> Section {
        match self {
            Self::ManaValue | Self::ManaMin | Self::ManaMax => Section::ManaStats,
            Self::PriceMin | Self::PriceMax => Section::Printing,
        }
    }

    /// The label's clear button that empties the box.
    #[must_use]
    pub fn cleared_by(self) -> Clear {
        match self {
            Self::ManaValue | Self::ManaMin | Self::ManaMax => Clear::Range(RangeGroup::ManaValue),
            Self::PriceMin | Self::PriceMax => Clear::Price,
        }
    }

    /// The empty box's placeholder.
    #[must_use]
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::ManaValue => "Mana value",
            Self::ManaMin | Self::PriceMin => "Min",
            Self::ManaMax | Self::PriceMax => "Max",
        }
    }

    /// The line under the box while its text is not a number.
    #[must_use]
    pub fn hint(self) -> &'static str {
        match self {
            Self::ManaValue | Self::ManaMin | Self::ManaMax => "Enter a number like 3",
            Self::PriceMin | Self::PriceMax => form::BAD_PRICE,
        }
    }

    /// What is wrong with `text` typed in the box: [`hint`](Self::hint) when it is not a number,
    /// `None` when it is one or the box is empty.
    #[must_use]
    pub fn error(self, text: &str) -> Option<&'static str> {
        parse_number(text).is_err().then(|| self.hint())
    }

    /// The value the builder holds, as the box shows it.
    #[must_use]
    pub fn text(self, b: &CardQueryBuilder) -> String {
        let value = match self {
            Self::ManaValue => b.cmc_equals(),
            Self::ManaMin => b.cmc_range().map(|r| r.0),
            Self::ManaMax => b.cmc_range().map(|r| r.1),
            Self::PriceMin => b.price_min(),
            Self::PriceMax => b.price_max(),
        };
        value.map_or_default(|v| v.to_string())
    }
}

/// A stepper row: one value, or a range's two ends on one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepRow {
    /// One value.
    Exact(Stat),
    /// A min and a max on one line.
    Range(Stat),
}

/// One row of an open section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// A small label with an optional mode chip and clear button. `controls` marks a label that can show either, which keeps the focus on it steady as they come and go.
    Label {
        /// The label's words.
        text: &'static str,
        /// Its mode chip, if any.
        mode: Option<ModeChip>,
        /// A mode chip that comes with a pick, set whether or not anything is picked. A client keeps it in the row, folded while `mode` is `None`, so the label eases as it comes and goes.
        pick_chip: Option<ModeChip>,
        /// Its clear button, if any.
        clear: Option<Clear>,
        /// Whether it can show a chip or a clear button.
        controls: bool,
    },
    /// A text box.
    Text(TextField),
    /// A number box.
    Number(NumberField),
    /// A row of chips.
    Chips(ChipSet),
    /// A stepper.
    Stepper(StepRow),
    /// A search picker.
    Picker(PickerField),
}

impl Row {
    /// Whether the row takes focus: every control, and a label that can show a chip or a clear button.
    #[must_use]
    pub fn focusable(self) -> bool {
        match self {
            Self::Label { controls, .. } => controls,
            Self::Text(_)
            | Self::Number(_)
            | Self::Chips(_)
            | Self::Stepper(_)
            | Self::Picker(_) => true,
        }
    }
}

/// A label that shows its clear button only while there is something to clear.
fn label(b: &CardQueryBuilder, text: &'static str, mode: Option<ModeChip>, clear: Clear) -> Row {
    Row::Label {
        text,
        mode,
        pick_chip: None,
        clear: clear.applies(b).then_some(clear),
        controls: true,
    }
}

/// A label whose mode chip and clear button show only once something is picked.
fn label_when_set(b: &CardQueryBuilder, text: &'static str, mode: ModeChip, clear: Clear) -> Row {
    let set = clear.applies(b);
    Row::Label {
        text,
        mode: set.then_some(mode),
        pick_chip: Some(mode),
        clear: set.then_some(clear),
        controls: true,
    }
}

/// A contains row and a doesn't-contain row, each under its label.
fn text_pair(b: &CardQueryBuilder, contains: TextField, not: TextField) -> Vec<Row> {
    vec![
        label(b, contains.placeholder(), None, Clear::Text(contains)),
        Row::Text(contains),
        label(b, not.placeholder(), None, Clear::Text(not)),
        Row::Text(not),
    ]
}

/// An include row and an exclude row for `group`, each under its label: the
/// one shape every include and exclude pair takes, chips or pickers. The
/// include label's Any or All and its clear show once something is picked.
fn match_pair(
    b: &CardQueryBuilder,
    group: MatchGroup,
    (include, exclude): (&'static str, &'static str),
    (include_row, exclude_row): (Row, Row),
) -> [Row; 4] {
    [
        label_when_set(b, include, ModeChip::Match(group), Clear::Includes(group)),
        include_row,
        label(b, exclude, None, Clear::Excludes(group)),
        exclude_row,
    ]
}

/// An include picker and an exclude picker for `group`, each under its label.
fn include_exclude(
    b: &CardQueryBuilder,
    group: MatchGroup,
    include: &'static str,
    exclude: &'static str,
) -> [Row; 4] {
    match_pair(
        b,
        group,
        (include, exclude),
        (
            Row::Picker(PickerField::Include(group)),
            Row::Picker(PickerField::Exclude(group)),
        ),
    )
}

/// The Oracle text rows: the text pair, then Oracle word and keyword pickers.
fn oracle_text_rows(b: &CardQueryBuilder) -> Vec<Row> {
    let mut rows = text_pair(b, TextField::OracleContains, TextField::OracleNotContains);
    rows.extend(include_exclude(
        b,
        MatchGroup::OracleWords,
        "Oracle words include",
        "Oracle words exclude",
    ));
    rows.extend(include_exclude(
        b,
        MatchGroup::Keywords,
        "Keywords include",
        "Keywords exclude",
    ));
    rows
}

/// The Types rows: basic type chips, then type line pickers.
fn types_rows(b: &CardQueryBuilder) -> Vec<Row> {
    let mut rows = Vec::from(match_pair(
        b,
        MatchGroup::BasicTypes,
        ("Basic types include", "Basic types exclude"),
        (
            Row::Chips(ChipSet::BasicIncludes),
            Row::Chips(ChipSet::BasicExcludes),
        ),
    ));
    rows.extend(include_exclude(
        b,
        MatchGroup::TypeLine,
        "Type line include",
        "Type line exclude",
    ));
    rows
}

/// The Mana rows: mana value inputs, color identity, then produced colors.
fn mana_rows(b: &CardQueryBuilder, modes: &Modes) -> Vec<Row> {
    let mut rows = vec![label(
        b,
        "Mana value",
        Some(ModeChip::Range(RangeGroup::ManaValue)),
        Clear::Range(RangeGroup::ManaValue),
    )];
    match modes.range_of(b, RangeGroup::ManaValue) {
        Exactness::Exact => rows.push(Row::Number(NumberField::ManaValue)),
        Exactness::Range => {
            rows.push(Row::Number(NumberField::ManaMin));
            rows.push(Row::Number(NumberField::ManaMax));
        }
    }
    rows.extend([
        label(
            b,
            "Color identity",
            Some(ModeChip::Range(RangeGroup::ColorIdentity)),
            Clear::Range(RangeGroup::ColorIdentity),
        ),
        Row::Chips(ChipSet::Colors),
    ]);
    rows.extend(match_pair(
        b,
        MatchGroup::Produced,
        ("Produces include", "Produces exclude"),
        (
            Row::Chips(ChipSet::ProducedIncludes),
            Row::Chips(ChipSet::ProducedExcludes),
        ),
    ));
    rows
}

/// The Combat rows: a labeled stepper each for power and toughness.
fn combat_rows(b: &CardQueryBuilder, modes: &Modes) -> Vec<Row> {
    [(Stat::Power, "Power"), (Stat::Toughness, "Toughness")]
        .into_iter()
        .flat_map(|(stat, text)| {
            let group = stat.group();
            let stepper = match modes.range_of(b, group) {
                Exactness::Exact => StepRow::Exact(stat),
                Exactness::Range => StepRow::Range(stat),
            };
            [
                label(b, text, Some(ModeChip::Range(group)), Clear::Range(group)),
                Row::Stepper(stepper),
            ]
        })
        .collect()
}

/// The Card roles rows: include and exclude pickers.
fn card_roles_rows(b: &CardQueryBuilder) -> Vec<Row> {
    include_exclude(
        b,
        MatchGroup::Roles,
        "Card roles include",
        "Card roles exclude",
    )
    .into()
}

/// The Oracle tags include label.
const TAGS_INCLUDE: &str = "Oracle tags include";

/// The Oracle tags exclude label.
const TAGS_EXCLUDE: &str = "Oracle tags exclude";

/// The tag list a row's Dictionary chip adopts into: the Oracle tags include or exclude label, or the picker under it.
#[must_use]
pub fn dictionary_for(row: Row) -> Option<PickerField> {
    let include = PickerField::Include(MatchGroup::Tags);
    let exclude = PickerField::Exclude(MatchGroup::Tags);
    match row {
        Row::Label { text, .. } if text == TAGS_INCLUDE => Some(include),
        Row::Label { text, .. } if text == TAGS_EXCLUDE => Some(exclude),
        Row::Picker(field) if field == include || field == exclude => Some(field),
        Row::Label { .. }
        | Row::Text(_)
        | Row::Number(_)
        | Row::Chips(_)
        | Row::Stepper(_)
        | Row::Picker(_) => None,
    }
}

/// The Oracle tags rows: include and exclude pickers, each label with its Dictionary chip.
fn oracle_tags_rows(b: &CardQueryBuilder) -> Vec<Row> {
    include_exclude(b, MatchGroup::Tags, TAGS_INCLUDE, TAGS_EXCLUDE).into()
}

/// The Config rows: a labeled yes, no or any chip row per toggle.
fn config_rows() -> Vec<Row> {
    Toggle::ALL
        .into_iter()
        .flat_map(|toggle| {
            [
                Row::Label {
                    text: toggle.label(),
                    mode: None,
                    pick_chip: None,
                    clear: None,
                    controls: false,
                },
                Row::Chips(ChipSet::Config(toggle)),
            ]
        })
        .collect()
}

/// The rows of `section` as the builder and modes stand, Format's among them only with `show_format`.
#[must_use]
pub fn rows(section: Section, b: &CardQueryBuilder, modes: &Modes, show_format: bool) -> Vec<Row> {
    section
        .groups(show_format)
        .iter()
        .flat_map(|group| group_rows(*group, b, modes))
        .collect()
}

/// The rows of one group.
fn group_rows(group: Group, b: &CardQueryBuilder, modes: &Modes) -> Vec<Row> {
    use Group::{
        Artist, CardRoles, Combat, Config, FlavorText, Format, Mana, Name, OracleTags, OracleText,
        Price, Rarity, Set, Sort, Types,
    };
    match group {
        Name => text_pair(b, TextField::NameContains, TextField::NameNotContains),
        OracleText => oracle_text_rows(b),
        Types => types_rows(b),
        Mana => mana_rows(b, modes),
        Combat => combat_rows(b, modes),
        FlavorText => text_pair(b, TextField::FlavorContains, TextField::FlavorNotContains),
        Artist => vec![
            label_when_set(
                b,
                "Artist",
                ModeChip::Side(SideGroup::Artist),
                Clear::Side(SideGroup::Artist),
            ),
            Row::Picker(PickerField::Side(SideGroup::Artist)),
        ],
        Rarity => vec![
            label_when_set(
                b,
                "Rarity",
                ModeChip::Side(SideGroup::Rarity),
                Clear::Side(SideGroup::Rarity),
            ),
            Row::Chips(ChipSet::Rarity),
        ],
        CardRoles => card_roles_rows(b),
        OracleTags => oracle_tags_rows(b),
        Set => vec![
            label_when_set(
                b,
                "Set",
                ModeChip::Side(SideGroup::Set),
                Clear::Side(SideGroup::Set),
            ),
            Row::Picker(PickerField::Side(SideGroup::Set)),
        ],
        Format => vec![
            label(b, "Is commander in", None, Clear::CommanderIn),
            Row::Chips(ChipSet::CommanderIn),
            label(
                b,
                "Is legal in",
                Some(ModeChip::Match(MatchGroup::Legal)),
                Clear::Legal,
            ),
            Row::Chips(ChipSet::LegalIn),
        ],
        Price => vec![
            label(b, "Price", None, Clear::Price),
            Row::Number(NumberField::PriceMin),
            Row::Number(NumberField::PriceMax),
            Row::Chips(ChipSet::Currency),
        ],
        Sort => vec![
            label(b, "Sort by", None, Clear::Sort),
            Row::Chips(ChipSet::SortBy),
            Row::Label {
                text: "Sort order",
                mode: None,
                pick_chip: None,
                clear: None,
                controls: false,
            },
            Row::Chips(ChipSet::SortOrder),
        ],
        Config => config_rows(),
    }
}

/// The price currency the sheet shows: the builder's, else USD.
#[must_use]
pub fn currency(b: &CardQueryBuilder) -> PriceCurrency {
    b.price_currency().unwrap_or(PriceCurrency::Usd)
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::search_card::card_filter::CardSortKey;

    use super::*;

    #[test]
    fn the_eight_sections_run_in_the_drawers_order() {
        let titles: Vec<&str> = Section::ALL.into_iter().map(Section::title).collect();
        assert_eq!(
            titles,
            [
                "Text",
                "Types",
                "Format",
                "Mana and stats",
                "Roles and tags",
                "Printing",
                "Sort",
                "Config",
            ]
        );
    }

    #[test]
    fn a_default_builder_has_no_active_section() {
        let b = CardQueryBuilder::default();
        for section in Section::ALL {
            assert!(
                !section.is_active(&b, /* show_format */ true),
                "{section:?}"
            );
        }
    }

    #[test]
    fn each_section_clears_what_it_shows() {
        let mut b = CardQueryBuilder::default();
        b.set_name_contains("bolt")
            .set_cmc_equals(1.0)
            .set_sort(CardSortKey::Name)
            .set_is_playable(false)
            .set_price_min(1.0);
        b.set_type_line_contains("goblin");
        for section in [
            Section::Text,
            Section::ManaStats,
            Section::Sort,
            Section::Printing,
            Section::Types,
        ] {
            assert!(section.is_active(&b, /* show_format */ true), "{section:?}");
            section.clear(&mut b, /* show_format */ true);
            assert!(
                !section.is_active(&b, /* show_format */ true),
                "{section:?}"
            );
        }
        assert!(Section::Config.is_active(&b, /* show_format */ true));
        Section::Config.clear(&mut b, /* show_format */ true);
        assert_eq!(
            b.promo(),
            CardQueryBuilder::default().promo(),
            "the config clear restores the default"
        );
        assert!(
            !Section::Config.is_active(&b, /* show_format */ true),
            "so Config reads as unset"
        );
    }

    #[test]
    fn currency_alone_is_not_active() {
        let mut b = CardQueryBuilder::default();
        b.set_price_currency(PriceCurrency::Eur);
        assert!(!Section::Printing.is_active(&b, /* show_format */ true));
        assert_eq!(currency(&b), PriceCurrency::Eur);
    }

    #[test]
    fn every_group_sits_in_one_section() {
        let modes = Modes::default();
        let b = CardQueryBuilder::default();
        let groups: usize = Section::ALL
            .into_iter()
            .map(|section| section.groups(/* show_format */ true).len())
            .sum();
        assert_eq!(groups, 15);
        let text = rows(Section::Text, &b, &modes, /* show_format */ true);
        assert_eq!(text[1], Row::Text(TextField::NameContains), "{text:?}");
    }

    #[test]
    fn formats_rows_show_and_clear_only_when_asked() {
        let modes = Modes::default();
        let mut b = CardQueryBuilder::default();
        b.set_legalities_contains_any(["commander"]);
        let legal = Row::Chips(ChipSet::LegalIn);
        assert!(rows(Section::Format, &b, &modes, /* show_format */ true).contains(&legal));
        assert!(!rows(Section::Types, &b, &modes, /* show_format */ true).contains(&legal));
        assert_eq!(
            rows(Section::Format, &b, &modes, /* show_format */ false),
            []
        );
        assert!(Section::Format.is_shown(true));
        assert!(!Section::Format.is_shown(false));
        assert!(!Section::Format.is_active(&b, /* show_format */ false));
        assert!(
            !Section::Types.is_active(&b, /* show_format */ true),
            "Types never counts a format"
        );
        Section::Format.clear(&mut b, /* show_format */ false);
        assert!(
            Section::Format.is_active(&b, /* show_format */ true),
            "a hidden format outlives the clear"
        );
        Section::Format.clear(&mut b, /* show_format */ true);
        assert!(!Section::Format.is_active(&b, /* show_format */ true));
    }

    #[test]
    fn a_label_shows_its_clear_only_when_set_and_its_chip_by_rule() {
        let mut b = CardQueryBuilder::default();
        let modes = Modes::default();
        let rows = rows(Section::Types, &b, &modes, /* show_format */ true);
        assert_eq!(
            rows[0],
            Row::Label {
                text: "Basic types include",
                mode: None,
                pick_chip: Some(ModeChip::Match(MatchGroup::BasicTypes)),
                clear: None,
                controls: true,
            },
            "no chip until something is picked"
        );
        assert!(rows[0].focusable());
        assert_eq!(
            rows[4],
            Row::Label {
                text: "Type line include",
                mode: None,
                pick_chip: Some(ModeChip::Match(MatchGroup::TypeLine)),
                clear: None,
                controls: true,
            },
            "type line, like every include row, shows Any and All once something is picked"
        );
        b.set_card_type_contains_any(vec![
            zwipe_core::domain::card::search_card::card_type::CardType::Land,
        ]);
        let rows = super::rows(Section::Types, &b, &modes, /* show_format */ true);
        assert!(matches!(
            rows[0],
            Row::Label {
                mode: Some(ModeChip::Match(MatchGroup::BasicTypes)),
                pick_chip: Some(ModeChip::Match(MatchGroup::BasicTypes)),
                clear: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn mode_chips_stick_while_empty_and_move_values_once_set() {
        let mut b = CardQueryBuilder::default();
        let mut modes = Modes::default();
        modes.flip(&mut b, ModeChip::Range(RangeGroup::ManaValue));
        assert_eq!(
            rows(Section::ManaStats, &b, &modes, /* show_format */ true)[1..3],
            [
                Row::Number(NumberField::ManaMin),
                Row::Number(NumberField::ManaMax)
            ]
        );
        b.set_keywords_contains_any(vec!["flying".to_owned()]);
        modes.flip(&mut b, ModeChip::Match(MatchGroup::Keywords));
        assert_eq!(b.keywords_contains_all(), Some(&["flying".to_owned()][..]));
        assert_eq!(
            modes.label(&b, ModeChip::Match(MatchGroup::Keywords)),
            "All"
        );
        modes.flip(&mut b, ModeChip::Side(SideGroup::Set));
        assert_eq!(modes.label(&b, ModeChip::Side(SideGroup::Set)), "Exclude");
    }

    #[test]
    fn combat_rows_follow_each_stats_mode() {
        let mut b = CardQueryBuilder::default();
        b.set_toughness_range((1, 2));
        let rows = group_rows(Group::Combat, &b, &Modes::default());
        assert_eq!(rows[1], Row::Stepper(StepRow::Exact(Stat::Power)));
        assert_eq!(rows[3], Row::Stepper(StepRow::Range(Stat::Toughness)));
        let stats = super::rows(
            Section::ManaStats,
            &b,
            &Modes::default(),
            /* show_format */ true,
        );
        assert!(stats.ends_with(&rows), "combat follows mana: {stats:?}");
    }
}
