//! The searchable pickers: where their options come from, how a query finds them, and how a pick or a removal lands in the builder.
//!
//! On the deck cards view and Remove, keywords, oracle words, type-line words, artists and sets come from the deck's own cards, so a picker only offers what the deck has. On Add they come from the public catalogs. Oracle tags always come from the catalog.

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_role::CardRoleView;
use zwipe_core::domain::card::oracle_tag::{self, OracleTag, search_oracle_tags};
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::stop_words::{ORACLE_STOP_WORDS, TYPE_STOP_WORDS};

use super::fields::{MatchGroup, SideGroup};
use super::sections::Modes;
use crate::stores::catalog::{Catalog, Kind};

/// Results shown for keywords, oracle words, type-line words and oracle tags.
const WIDE_CAP: usize = 8;

/// Results shown for artists and sets.
const NARROW_CAP: usize = 5;

/// The note under a picker's matches when its cap left more out.
pub const MORE_MATCHES: &str = "Keep typing for more";

/// A searchable picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PickerField {
    /// A group's includes, under its Any or All chip.
    Include(MatchGroup),
    /// A group's excludes.
    Exclude(MatchGroup),
    /// A list under an Include or Exclude chip.
    Side(SideGroup),
}

impl PickerField {
    /// The empty search box's placeholder.
    #[must_use]
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Include(MatchGroup::Tags) | Self::Exclude(MatchGroup::Tags) => {
                "Search all Oracle tags"
            }
            Self::Include(MatchGroup::Roles) | Self::Exclude(MatchGroup::Roles) => {
                "Search card roles"
            }
            Self::Include(_) | Self::Exclude(_) | Self::Side(_) => "Type to search",
        }
    }

    /// Whether the focused box lists every option before anything is typed. The card roles do: a short list nobody should have to know by name.
    #[must_use]
    pub fn lists_on_focus(self) -> bool {
        matches!(
            self,
            Self::Include(MatchGroup::Roles) | Self::Exclude(MatchGroup::Roles)
        )
    }

    /// The words shown for `value`: a card role's name for its slug, an oracle tag's display name for its slug, else the value itself.
    #[must_use]
    pub fn label(self, catalog: &Catalog, value: &str) -> String {
        if matches!(
            self,
            Self::Include(MatchGroup::Tags) | Self::Exclude(MatchGroup::Tags)
        ) {
            return oracle_tag::display_name(value);
        }
        roles(catalog)
            .iter()
            .find(|r| self.lists_on_focus() && r.slug == value)
            .map_or_else(|| value.to_owned(), |r| r.display_name.clone())
    }

    fn cap(self) -> usize {
        if self.lists_on_focus() {
            return usize::MAX;
        }
        match self {
            Self::Side(_) => NARROW_CAP,
            Self::Include(_) | Self::Exclude(_) => WIDE_CAP,
        }
    }

    /// The catalog list behind the picker, or `None` for oracle tags, which search their own way.
    fn kind(self) -> Option<Kind> {
        let group = match self {
            Self::Include(group) | Self::Exclude(group) => group,
            Self::Side(SideGroup::Artist) => return Some(Kind::Artists),
            Self::Side(SideGroup::Set | SideGroup::Rarity) => return Some(Kind::Sets),
        };
        match group {
            MatchGroup::OracleWords => Some(Kind::OracleWords),
            MatchGroup::Keywords => Some(Kind::Keywords),
            MatchGroup::TypeLine => Some(Kind::CardTypes),
            MatchGroup::Produced
            | MatchGroup::Roles
            | MatchGroup::Tags
            | MatchGroup::BasicTypes
            | MatchGroup::Legal => None,
        }
    }

    /// The values picked, shown as removable pills.
    #[must_use]
    pub fn picked(self, b: &CardQueryBuilder) -> Vec<String> {
        match self {
            Self::Include(group) => group.values(b),
            Self::Exclude(group) => group.excluded(b),
            Self::Side(group) => group.values(b),
        }
    }

    /// Values the results leave out: the other side's picks of an include and exclude pair. The picker's own picks stay listed, where a client shows them as picked. A card role may sit on both sides.
    fn taken(self, b: &CardQueryBuilder) -> Vec<String> {
        match self {
            Self::Include(MatchGroup::Tags | MatchGroup::Roles)
            | Self::Exclude(MatchGroup::Roles)
            | Self::Side(_) => Vec::new(),
            Self::Include(group) => group.excluded(b),
            Self::Exclude(group) => group.values(b),
        }
    }

    /// Writes `values` as the picker's picks, keeping the mode chip's choice.
    pub fn write(self, b: &mut CardQueryBuilder, modes: &Modes, values: Vec<String>) {
        match self {
            Self::Include(group) => {
                let mode = modes.match_of(b, group);
                group.write(b, mode, values);
            }
            Self::Exclude(group) => group.write_excludes(b, values),
            Self::Side(group) => {
                let side = modes.side_of(b, group);
                group.write(b, side, values);
            }
        }
    }

    /// Adds `value` to the picks.
    pub fn pick(self, b: &mut CardQueryBuilder, modes: &Modes, value: &str) {
        let mut values = self.picked(b);
        if !values.iter().any(|v| v == value) {
            values.push(value.to_owned());
        }
        self.write(b, modes, values);
    }

    /// Drops `value` from the picks.
    pub fn unpick(self, b: &mut CardQueryBuilder, modes: &Modes, value: &str) {
        let values = self.picked(b).into_iter().filter(|v| v != value).collect();
        self.write(b, modes, values);
    }

    /// Picks `value`, or drops it when it is already picked.
    pub fn toggle(self, b: &mut CardQueryBuilder, modes: &Modes, value: &str) {
        if self.picked(b).iter().any(|v| v == value) {
            self.unpick(b, modes, value);
        } else {
            self.pick(b, modes, value);
        }
    }

    /// The results for `query`: nothing for an empty query, else matches from the source minus taken values, capped. The card roles answer an empty query with every role, and match on a role's name while giving its slug.
    #[must_use]
    pub fn results(
        self,
        b: &CardQueryBuilder,
        query: &str,
        sources: &Sources,
        catalog: &Catalog,
    ) -> Vec<String> {
        self.matches(b, query, sources, catalog, self.cap())
    }

    /// [`Self::results`], and whether the cap left more matches out.
    #[must_use]
    pub fn results_and_more(
        self,
        b: &CardQueryBuilder,
        query: &str,
        sources: &Sources,
        catalog: &Catalog,
    ) -> (Vec<String>, bool) {
        let cap = self.cap();
        let mut found = self.matches(b, query, sources, catalog, cap.saturating_add(1));
        let more = found.len() > cap;
        found.truncate(cap);
        (found, more)
    }

    /// Up to `cap` matches for `query`, as [`Self::results`] finds them.
    fn matches(
        self,
        b: &CardQueryBuilder,
        query: &str,
        sources: &Sources,
        catalog: &Catalog,
        cap: usize,
    ) -> Vec<String> {
        let taken = self.taken(b);
        if self.lists_on_focus() {
            let query = query.to_lowercase();
            return roles(catalog)
                .iter()
                .filter(|r| r.display_name.to_lowercase().contains(&query))
                .map(|r| r.slug.clone())
                .filter(|slug| !taken.contains(slug))
                .collect();
        }
        if query.is_empty() {
            return Vec::new();
        }
        let Some(kind) = self.kind() else {
            let tags: &[OracleTag] = catalog.oracle_tags.ready().map_or(&[], Vec::as_slice);
            return search_oracle_tags(tags, query)
                .into_iter()
                .map(|t| t.slug)
                .filter(|slug| !taken.contains(slug))
                .take(cap)
                .collect();
        };
        let source = sources.list(kind).or_else(|| catalog.words(kind));
        let query = query.to_lowercase();
        source
            .unwrap_or_default()
            .iter()
            .filter(|v| is_pickable(kind, v) && v.to_lowercase().contains(&query) && !taken.contains(v))
            .take(cap)
            .cloned()
            .collect()
    }
}

/// Words the type-line catalog carries from odd printed type lines: not card types.
const TYPE_NOISE: [&str; 2] = ["a", "in"];

/// Whether `value` is a real pick for the `kind` list: one that starts on a letter or digit, and for card types is no stop word or stray article the catalog picked up from a type line.
fn is_pickable(kind: Kind, value: &str) -> bool {
    if !value.chars().next().is_some_and(char::is_alphanumeric) {
        return false;
    }
    if kind != Kind::CardTypes {
        return true;
    }
    let lower = value.to_lowercase();
    !TYPE_NOISE.contains(&lower.as_str()) && !TYPE_STOP_WORDS.contains(&lower.as_str())
}

/// The card roles, none until the catalog loads.
fn roles(catalog: &Catalog) -> &[CardRoleView] {
    catalog.card_roles.ready().map_or(&[], Vec::as_slice)
}

/// Where the word pickers draw from: the deck's own cards, or the catalogs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Sources {
    /// The public catalogs, on Add.
    #[default]
    Catalog,
    /// The deck's own cards.
    Deck(DeckLists),
}

impl Sources {
    /// Lists drawn from `cards`.
    #[must_use]
    pub fn deck(cards: &[Card]) -> Self {
        Self::Deck(DeckLists {
            keywords: extract_keywords(cards),
            oracle_words: extract_oracle_words(cards),
            type_words: extract_type_words(cards),
            artists: extract_artists(cards),
            sets: extract_sets(cards),
        })
    }

    /// The deck's list for `kind`; `None` when drawing from the catalogs.
    fn list(&self, kind: Kind) -> Option<&[String]> {
        let Self::Deck(lists) = self else {
            return None;
        };
        let list = match kind {
            Kind::Keywords => &lists.keywords,
            Kind::OracleWords => &lists.oracle_words,
            Kind::CardTypes => &lists.type_words,
            Kind::Artists => &lists.artists,
            Kind::Sets => &lists.sets,
            Kind::KeywordReminders
            | Kind::SetCatalog
            | Kind::CardRoles
            | Kind::OracleTags
            | Kind::UbFranchises
            | Kind::DeckTags => return None,
        };
        Some(list)
    }

    /// The catalogs this host needs fetched: all of them on Add, only roles and tags for a deck.
    #[must_use]
    pub fn needs(&self) -> &'static [Kind] {
        match self {
            Self::Catalog => &Kind::FILTER,
            Self::Deck(_) => &[Kind::CardRoles, Kind::OracleTags],
        }
    }
}

/// Picker lists drawn from one deck's cards.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeckLists {
    keywords: Vec<String>,
    oracle_words: Vec<String>,
    type_words: Vec<String>,
    artists: Vec<String>,
    sets: Vec<String>,
}

/// Distinct type-line words: split on whitespace, stray punctuation trimmed, lowercased, stop words dropped.
pub fn extract_type_words(cards: &[Card]) -> Vec<String> {
    let mut words: Vec<String> = cards
        .iter()
        .filter_map(|c| c.scryfall_data.type_line.as_deref())
        .flat_map(str::split_whitespace)
        .map(|w| w.trim_matches(|c: char| matches!(c, ':' | '-' | '?' | ',' | ' ')))
        .map(str::to_lowercase)
        .filter(|w| is_pickable(Kind::CardTypes, w))
        .collect();
    words.sort();
    words.dedup();
    words
}

/// Distinct oracle-text words: ASCII letters only, lowercased, stop words dropped.
pub fn extract_oracle_words(cards: &[Card]) -> Vec<String> {
    let mut words: Vec<String> = cards
        .iter()
        .filter_map(|c| c.scryfall_data.oracle_text.as_deref())
        .flat_map(str::split_whitespace)
        .map(|w| {
            w.chars()
                .filter(char::is_ascii_alphabetic)
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|w| !w.is_empty() && !ORACLE_STOP_WORDS.contains(&w.as_str()))
        .collect();
    words.sort();
    words.dedup();
    words
}

/// Distinct keywords, trimmed and lowercased.
#[must_use]
pub fn extract_keywords(cards: &[Card]) -> Vec<String> {
    let mut keywords: Vec<String> = cards
        .iter()
        .filter_map(|c| c.scryfall_data.keywords.as_ref())
        .flatten()
        .map(|k| k.trim().to_lowercase())
        .filter(|k| !k.is_empty())
        .collect();
    keywords.sort();
    keywords.dedup();
    keywords
}

/// Distinct artist names.
#[must_use]
pub fn extract_artists(cards: &[Card]) -> Vec<String> {
    let mut artists: Vec<String> = cards
        .iter()
        .filter_map(|c| c.scryfall_data.artist.clone())
        .filter(|a| !a.is_empty())
        .collect();
    artists.sort();
    artists.dedup();
    artists
}

/// Distinct set names.
#[must_use]
pub fn extract_sets(cards: &[Card]) -> Vec<String> {
    let mut sets: Vec<String> = cards
        .iter()
        .map(|c| c.scryfall_data.set_name.clone())
        .collect();
    sets.sort();
    sets.dedup();
    sets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::fields::Match;
    use crate::test_support::card;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|&v| v.to_owned()).collect()
    }

    fn deck_cards() -> Vec<Card> {
        let mut bolt = card("Bolt");
        bolt.scryfall_data.type_line = Some("Instant — Lesson".to_owned());
        bolt.scryfall_data.oracle_text = Some("Deal 3 damage to any target.".to_owned());
        bolt.scryfall_data.keywords = Some(strings(&[" Flying ", "Haste"]));
        bolt.scryfall_data.artist = Some("Christopher Rush".to_owned());
        let mut elf = card("Elf");
        elf.scryfall_data.type_line = Some("Creature - Elf Druid".to_owned());
        elf.scryfall_data.artist = Some(String::new());
        vec![bolt, elf]
    }

    #[test]
    fn deck_lists_extract_like_the_app() {
        let cards = deck_cards();
        assert_eq!(extract_keywords(&cards), strings(&["flying", "haste"]));
        assert!(extract_type_words(&cards).contains(&"druid".to_owned()));
        assert!(!extract_type_words(&cards).contains(&"-".to_owned()));
        assert!(extract_oracle_words(&cards).contains(&"damage".to_owned()));
        assert!(!extract_oracle_words(&cards).contains(&"3".to_owned()));
        assert_eq!(extract_artists(&cards), strings(&["Christopher Rush"]));
        assert_eq!(extract_sets(&cards).len(), 1, "both share a set");
    }

    #[test]
    fn results_search_the_deck_minus_taken_values_and_cap() {
        let sources = Sources::deck(&deck_cards());
        let catalog = Catalog::default();
        let mut b = CardQueryBuilder::default();
        let keywords = PickerField::Include(MatchGroup::Keywords);
        assert_eq!(keywords.results(&b, "", &sources, &catalog).len(), 0);
        assert_eq!(
            keywords.results(&b, "A", &sources, &catalog),
            strings(&["haste"])
        );
        let modes = Modes::default();
        keywords.toggle(&mut b, &modes, "haste");
        assert_eq!(
            keywords.results(&b, "a", &sources, &catalog),
            strings(&["haste"]),
            "a pick stays listed"
        );
        assert!(
            PickerField::Exclude(MatchGroup::Keywords)
                .results(&b, "a", &sources, &catalog)
                .is_empty(),
            "an include is not offered as an exclude"
        );
        keywords.toggle(&mut b, &modes, "haste");
        assert!(b.is_empty(), "a second toggle unpicks");
    }

    #[test]
    fn catalog_noise_is_never_offered_as_a_pick() {
        let mut catalog = Catalog::default();
        catalog.card_types.settle(
            Some(strings(&["\u{2014}", "a", "Abian", "in", "You'll", "Ox"])),
            chrono::Utc::now(),
        );
        catalog
            .artists
            .settle(Some(strings(&["", "Ann Artist"])), chrono::Utc::now());
        let b = CardQueryBuilder::default();
        let types = PickerField::Include(MatchGroup::TypeLine);
        assert_eq!(
            types.results(&b, "a", &Sources::Catalog, &catalog),
            strings(&["Abian"])
        );
        assert_eq!(
            types.results(&b, "o", &Sources::Catalog, &catalog),
            strings(&["Ox"])
        );
        let artist = PickerField::Side(SideGroup::Artist);
        assert_eq!(
            artist.results(&b, "a", &Sources::Catalog, &catalog),
            strings(&["Ann Artist"])
        );
    }

    #[test]
    fn results_fall_back_to_the_catalog_and_cap_at_five_for_artists() {
        let mut catalog = Catalog::default();
        catalog.artists.settle(
            Some((0..9).map(|i| format!("Artist {i}")).collect()),
            chrono::Utc::now(),
        );
        let b = CardQueryBuilder::default();
        let artist = PickerField::Side(SideGroup::Artist);
        assert_eq!(
            artist
                .results(&b, "artist", &Sources::Catalog, &catalog)
                .len(),
            5
        );
        let (shown, more) =
            artist.results_and_more(&b, "artist", &Sources::Catalog, &catalog);
        assert_eq!(shown.len(), 5);
        assert!(more, "nine artists match, five show");
        let (_, more) = artist.results_and_more(&b, "artist 8", &Sources::Catalog, &catalog);
        assert!(!more, "one match leaves nothing out");
        assert_eq!(Sources::Catalog.needs().len(), 7);
        assert_eq!(Sources::deck(&[]).needs().len(), 2);
    }

    #[test]
    fn tags_search_by_rank_and_picks_follow_the_mode() {
        let mut catalog = Catalog::default();
        let tag = |slug: &str, description: &str| OracleTag {
            slug: slug.to_owned(),
            label: slug.to_owned(),
            description: Some(description.to_owned()),
            parent_slugs: Vec::new(),
            curated: false,
        };
        catalog.oracle_tags.settle(
            Some(vec![
                tag("removal", "kills things"),
                tag("ramp", "more mana"),
            ]),
            chrono::Utc::now(),
        );
        let mut b = CardQueryBuilder::default();
        let include = PickerField::Include(MatchGroup::Tags);
        assert_eq!(
            include.results(&b, "mana", &Sources::Catalog, &catalog),
            strings(&["ramp"])
        );
        let mut modes = Modes::default();
        modes.flip(
            &mut b,
            crate::filter::sections::ModeChip::Match(MatchGroup::Tags),
        );
        include.pick(&mut b, &modes, "ramp");
        assert_eq!(b.oracle_tags_contains_all(), Some(&strings(&["ramp"])[..]));
        assert_eq!(modes.match_of(&b, MatchGroup::Tags), Match::All);
        assert_eq!(include.placeholder(), "Search all Oracle tags");
    }

    #[test]
    fn roles_list_on_an_empty_query_and_narrow_by_name() {
        let mut catalog = Catalog::default();
        let include = PickerField::Include(MatchGroup::Roles);
        let exclude = PickerField::Exclude(MatchGroup::Roles);
        let mut b = CardQueryBuilder::default();
        assert!(include.lists_on_focus() && exclude.lists_on_focus());
        assert!(!PickerField::Include(MatchGroup::Tags).lists_on_focus());
        assert!(
            include
                .results(&b, "", &Sources::Catalog, &catalog)
                .is_empty(),
            "nothing until the roles load"
        );
        let role = |slug: &str, name: &str| CardRoleView {
            slug: slug.to_owned(),
            display_name: name.to_owned(),
            short_name: name.to_owned(),
        };
        catalog.card_roles.settle(
            Some(vec![role("ramp", "Ramp"), role("draw", "Card draw")]),
            chrono::Utc::now(),
        );
        assert_eq!(
            include.results(&b, "", &Sources::deck(&[]), &catalog),
            strings(&["ramp", "draw"])
        );
        assert_eq!(
            include.results(&b, "CARD", &Sources::Catalog, &catalog),
            strings(&["draw"])
        );
        assert_eq!(include.label(&catalog, "draw"), "Card draw");
        assert_eq!(include.label(&catalog, "gone"), "gone");
        assert_eq!(
            PickerField::Include(MatchGroup::Tags).label(&catalog, "draw"),
            "Draw"
        );
        assert_eq!(
            PickerField::Exclude(MatchGroup::Tags).label(&catalog, "spot-removal"),
            "Spot removal"
        );

        let modes = Modes::default();
        include.pick(&mut b, &modes, "draw");
        assert_eq!(b.card_roles_contains_any(), Some(&strings(&["draw"])[..]));
        assert_eq!(
            include.results(&b, "", &Sources::Catalog, &catalog),
            strings(&["ramp", "draw"]),
            "a picked role stays listed"
        );
        assert_eq!(
            exclude.results(&b, "", &Sources::Catalog, &catalog),
            strings(&["ramp", "draw"]),
            "an included role can be excluded too"
        );
        exclude.pick(&mut b, &modes, "ramp");
        assert_eq!(b.card_roles_excludes(), Some(&strings(&["ramp"])[..]));
        exclude.unpick(&mut b, &modes, "ramp");
        assert_eq!(b.card_roles_excludes(), None, "the last one out unsets");
    }
}
