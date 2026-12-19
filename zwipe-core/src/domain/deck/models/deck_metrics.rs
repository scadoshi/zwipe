//! Deck-level aggregate metrics computed from a collection of cards.
//!
//! Single-pass computation producing mana curve histogram, type distribution,
//! color distribution, and summary stats. Supports both `Vec<Card>` (each card
//! counted once) and `Vec<DeckEntry>` (each card counted by its quantity).

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::card::Card;
use crate::domain::card::card_finish::CardFinish;
use crate::domain::card::card_role::{self, CardRole};
use crate::domain::card::scryfall_data::ScryfallData;
use crate::domain::card::scryfall_data::colors::{self, Color};
use crate::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use crate::domain::card::search_card::group_cards::classify_cmc;
use crate::domain::deck::deck::DeckEntry;

/// One chart-ready per-color mana cost fulfillment row (see
/// [`DeckMetrics::mana_balance_rows`]).
///
/// Both shares are taken over only the deck's colors (see [`mana_shares`]),
/// so a land that makes every color counts toward those colors alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManaBalanceRow {
    /// The color of this row.
    pub color: Color,
    /// This color's share of the deck's colored sources, as a whole percent.
    pub sources_pct: u32,
    /// This color's share of the deck's colored pips, as a whole percent.
    pub spells_pct: u32,
    /// Bar fill percentage: `sources_pct`, with the 4% sliver floor for any
    /// nonzero share.
    pub fill_pct: u32,
    /// Whether the sources share keeps up with the pips share, within
    /// [`KEEPS_UP_TOLERANCE_PCT`].
    pub keeps_up: bool,
}

/// One color's unrounded shares of the deck's colored pips and sources, in
/// percent (see [`mana_shares`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManaShare {
    /// The color these shares are for.
    pub color: Color,
    /// This color's consumed pips over all consumed pips, from 0 to 100.
    pub spells_pct: f64,
    /// This color's produced count over the produced count of every
    /// consumed color, from 0 to 100; 0 when nothing produces them.
    pub sources_pct: f64,
}

/// How many percentage points a color's share of sources may trail its
/// share of pips and still keep up. A mana base never splits exactly like
/// the costs, so 34% of the pips against a third of the sources passes.
pub const KEEPS_UP_TOLERANCE_PCT: f64 = 5.0;

/// The shares of pips and sources for each of the deck's colors, in WUBRG
/// order, from `(consumed_pips, produced)` pairs in WUBRG order.
///
/// The deck's colors are those its spells consume, narrowed to `identity`,
/// the commander's color identity, when the deck has one. Every other color
/// is left out of both totals, since lands such as Command Tower list every
/// color they could make and one off-color spell would otherwise claim them.
/// A deck that consumes none of its colors gets no shares.
#[must_use]
pub fn mana_shares(balance: &[(usize, usize); 5], identity: Option<&[Color]>) -> Vec<ManaShare> {
    let counted: Vec<(Color, f64, f64)> = Color::all()
        .into_iter()
        .zip(balance.iter())
        .filter(|(color, (consumed, _))| {
            *consumed > 0 && identity.is_none_or(|identity| identity.contains(color))
        })
        .map(|(color, (consumed, produced))| (color, as_f64(*consumed), as_f64(*produced)))
        .collect();
    let consumed_total: f64 = counted.iter().map(|(_, consumed, _)| consumed).sum();
    let produced_total: f64 = counted.iter().map(|(_, _, produced)| produced).sum();
    counted
        .into_iter()
        .map(|(color, consumed, produced)| ManaShare {
            color,
            spells_pct: share_pct(consumed, consumed_total),
            sources_pct: share_pct(produced, produced_total),
        })
        .collect()
}

/// Whether a sources share keeps up with a pips share, both unrounded
/// percents, allowing [`KEEPS_UP_TOLERANCE_PCT`].
#[must_use]
pub fn keeps_up(sources_pct: f64, spells_pct: f64) -> bool {
    sources_pct >= spells_pct - KEEPS_UP_TOLERANCE_PCT
}

/// `part` over `total` as a percent; 0 when `total` is 0.
fn share_pct(part: f64, total: f64) -> f64 {
    if total > 0.0 {
        part / total * 100.0
    } else {
        0.0
    }
}

/// A count as `f64`. Past `u32::MAX` it saturates, which no deck reaches.
fn as_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// A percent from 0 to 100 rounded half away from zero to a whole number.
/// NaN and anything below 0 read 0; anything above 100 reads 100.
fn whole_percent(pct: f64) -> u32 {
    let rounded = pct.round();
    (0..=100)
        .rev()
        .find(|&whole| f64::from(whole) <= rounded)
        .unwrap_or(0)
}

/// The cards priced in both USD and EUR, which give a deck its own rate between
/// the two: the copies' USD and EUR prices summed over the same cards, so a
/// price target can be shown in the other currency.
///
/// Each card is priced in the finish its row shows (a command-zone card in its
/// default finish) and counts by quantity. TIX never enters: it is the MTGO
/// market, whose rate against paper prices swings from deck to deck.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UsdEurOverlap {
    /// Deck rows (each command-zone card one) priced in both currencies.
    pub cards: usize,
    /// The USD prices of those rows' copies, summed.
    pub usd: f64,
    /// The EUR prices of the same copies, summed.
    pub eur: f64,
}

impl UsdEurOverlap {
    /// The fewest cards priced in both currencies that make a rate; with fewer,
    /// one odd printing would swing it.
    pub const MIN_CARDS: usize = 5;

    /// What one unit of `from` is worth in `to` for this deck: the summed `to`
    /// prices over the summed `from` prices. `None` when the two are the same
    /// currency, either is TIX, fewer than [`Self::MIN_CARDS`] cards are priced
    /// in both, or a sum is not above zero.
    #[must_use]
    pub fn rate(&self, from: PriceCurrency, to: PriceCurrency) -> Option<f64> {
        if self.cards < Self::MIN_CARDS || self.usd <= 0.0 || self.eur <= 0.0 {
            return None;
        }
        match (from, to) {
            (PriceCurrency::Usd, PriceCurrency::Eur) => Some(self.eur / self.usd),
            (PriceCurrency::Eur, PriceCurrency::Usd) => Some(self.usd / self.eur),
            (PriceCurrency::Usd, PriceCurrency::Usd | PriceCurrency::Tix)
            | (PriceCurrency::Eur, PriceCurrency::Eur | PriceCurrency::Tix)
            | (PriceCurrency::Tix, PriceCurrency::Usd | PriceCurrency::Eur | PriceCurrency::Tix) => {
                None
            }
        }
    }

    /// Adds a row of `copies` priced `usd` and `eur` a copy, when it has both.
    fn add(&mut self, usd: Option<f64>, eur: Option<f64>, copies: f64) {
        if let (Some(usd), Some(eur)) = (usd, eur) {
            self.cards = self.cards.saturating_add(1);
            self.usd += usd * copies;
            self.eur += eur * copies;
        }
    }
}

/// Aggregate statistics for a collection of cards.
///
/// The counts are display tallies, so they saturate at `usize::MAX` rather
/// than overflow; only a corrupt quantity gets near it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckMetrics {
    /// Total unique card count.
    pub total_cards: usize,
    /// Average CMC of nonland cards (0.0 if all lands or empty).
    pub avg_cmc: f64,
    /// Number of land cards.
    pub land_count: usize,
    /// Number of nonland cards.
    pub nonland_count: usize,
    /// CMC histogram buckets: 0, 1, 2, 3, 4, 5, 6+.
    pub cmc_histogram: [usize; 7],
    /// Non-empty type counts in fixed order.
    pub type_counts: Vec<(&'static str, usize)>,
    /// Non-empty color counts in fixed order.
    pub color_counts: Vec<(&'static str, usize)>,
    /// Per-color (WUBRG) mana balance: `(consumed_pips, produced)`, the
    /// colored pips the deck's costs need and the copies of sources that can
    /// make the color. Index 0=White 1=Blue 2=Black 3=Red 4=Green.
    pub mana_balance: [(usize, usize); 5],
    /// The command zone's combined color identity in WUBRG order, `None`
    /// when the deck has no command zone. Empty is colorless.
    pub commander_identity: Option<Vec<Color>>,
    /// Total deck price in USD (nonfoil preferred, foil/etched fallback). `None` if no cards priced.
    pub total_price_usd: Option<f64>,
    /// Average card price in USD. `None` if no cards priced.
    pub avg_price_usd: Option<f64>,
    /// Total deck price in EUR. `None` if no cards priced.
    pub total_price_eur: Option<f64>,
    /// Average card price in EUR. `None` if no cards priced.
    pub avg_price_eur: Option<f64>,
    /// Total deck price in MTGO Event Tickets. `None` if no cards priced.
    pub total_price_tix: Option<f64>,
    /// Average card price in MTGO Event Tickets. `None` if no cards priced.
    pub avg_price_tix: Option<f64>,
    /// Copies with no USD price, which the USD total and average leave out.
    pub unpriced_usd: usize,
    /// Copies with no EUR price, which the EUR total and average leave out.
    pub unpriced_eur: usize,
    /// Copies with no MTGO Event Tickets price, which the tix total and average leave out.
    pub unpriced_tix: usize,
    /// The cards priced in both USD and EUR, for converting a price target
    /// between the two.
    pub usd_eur: UsdEurOverlap,
    /// Non-empty mechanical category counts, sorted by count descending.
    pub card_role_counts: Vec<(&'static str, usize)>,
    /// Each charted role's oracle tags across the mainboard, keyed by the
    /// role's short label as in `card_role_counts`. Tags rank by the copies
    /// carrying them under that role, most first, ties by slug. A role whose
    /// cards carry no tags under it is absent.
    pub card_role_tags: BTreeMap<&'static str, Vec<String>>,
    /// Every oracle tag filed under a card role across the mainboard with
    /// the copies carrying it, most first, ties by slug. A tag under two of a
    /// card's roles counts once; tags outside every role are left out.
    pub oracle_tag_counts: Vec<(String, usize)>,
    /// Average numeric power over cards that have one (front face for
    /// multi-face cards; `*`/`X` sides skipped). `None` if no card qualified.
    pub avg_power: Option<f64>,
    /// Average numeric toughness, same rules as `avg_power`.
    pub avg_toughness: Option<f64>,
}

impl DeckMetrics {
    /// Copies with no price in `currency`, which its total and average
    /// leave out.
    #[must_use]
    pub fn unpriced(&self, currency: PriceCurrency) -> usize {
        match currency {
            PriceCurrency::Usd => self.unpriced_usd,
            PriceCurrency::Eur => self.unpriced_eur,
            PriceCurrency::Tix => self.unpriced_tix,
        }
    }

    /// The type chart's word for a type: the type's singular.
    #[must_use]
    pub fn type_label(label: &str) -> &str {
        match label {
            "lands" => "Land",
            "creatures" => "Creature",
            "planeswalkers" => "Planeswalker",
            "artifacts" => "Artifact",
            "enchantments" => "Enchantment",
            "instants" => "Instant",
            "sorceries" => "Sorcery",
            "other" => "Other",
            _ => label,
        }
    }

    /// Max-normalized bar height for chart rendering: the tallest bar reads
    /// 100, any nonzero count reads at least 4 (a visible sliver), zero is 0.
    #[must_use]
    pub fn bar_pct(count: usize, max: usize) -> u32 {
        if max > 0 && count > 0 {
            // Widened to u128 so `count * 100` can't overflow. At most 100
            // while count <= max, as every chart passes it; a count past max
            // is outside the contract and saturates.
            let pct = u128::try_from(count)
                .ok()
                .and_then(|count| count.checked_mul(100))
                .zip(u128::try_from(max).ok())
                .and_then(|(scaled, max)| scaled.checked_div(max))
                .map_or(u32::MAX, |pct| u32::try_from(pct).unwrap_or(u32::MAX));
            pct.max(BAR_SLIVER_PCT)
        } else {
            0
        }
    }

    /// Chart-ready mana curve: `(count, height pct)` per CMC bucket (0–5, 6+).
    #[must_use]
    pub fn mana_curve_bars(&self) -> [(usize, u32); 7] {
        let max = self.cmc_histogram.iter().copied().max().unwrap_or(0);
        std::array::from_fn(|i| {
            let count = self.cmc_histogram.get(i).copied().unwrap_or(0);
            (count, Self::bar_pct(count, max))
        })
    }

    /// Chart-ready type distribution: `(label, count, bar pct)`, each label
    /// the type's singular ([`Self::type_label`]).
    #[must_use]
    pub fn type_bars(&self) -> Vec<(&'static str, usize, u32)> {
        let max = self.type_counts.iter().map(|(_, c)| *c).max().unwrap_or(0);
        self.type_counts
            .iter()
            .map(|(label, count)| (Self::type_label(label), *count, Self::bar_pct(*count, max)))
            .collect()
    }

    /// The cards per color in WUBRG order, then the colorless cards, zero
    /// counts included. A card counts once per color of its color identity,
    /// so a two-color card counts in both.
    #[must_use]
    pub fn color_buckets(&self) -> ([usize; 5], usize) {
        let count_at = |slot: usize| {
            COLOR_LABELS.get(slot).map_or(0, |wanted| {
                self.color_counts
                    .iter()
                    .find(|(label, _)| label == wanted)
                    .map_or(0, |(_, count)| *count)
            })
        };
        (
            Color::all().map(|color| count_at(color_slot(color))),
            count_at(COLORLESS_SLOT),
        )
    }

    /// Chart-ready card-role distribution: `(label, count, width pct)`, `None`
    /// when the deck has no role-tagged cards.
    #[must_use]
    pub fn card_role_bars(&self) -> Option<Vec<(&'static str, usize, u32)>> {
        if self.card_role_counts.is_empty() {
            return None;
        }
        let max = self
            .card_role_counts
            .iter()
            .map(|(_, c)| *c)
            .max()
            .unwrap_or(0);
        Some(
            self.card_role_counts
                .iter()
                .map(|(label, count)| (*label, *count, Self::bar_pct(*count, max)))
                .collect(),
        )
    }

    /// Chart-ready per-color mana cost fulfillment, one row per color the
    /// deck's spells consume within the commander's color identity (see
    /// [`mana_shares`]). The bar fills to the color's share of sources with
    /// the same 4% nonzero sliver floor as the other charts.
    #[must_use]
    pub fn mana_balance_rows(&self) -> Vec<ManaBalanceRow> {
        mana_shares(&self.mana_balance, self.commander_identity.as_deref())
            .into_iter()
            .map(|share| {
                let sources_pct = whole_percent(share.sources_pct);
                let fill_pct = if share.sources_pct > 0.0 {
                    sources_pct.max(BAR_SLIVER_PCT)
                } else {
                    0
                };
                ManaBalanceRow {
                    color: share.color,
                    sources_pct,
                    spells_pct: whole_percent(share.spells_pct),
                    fill_pct,
                    keeps_up: keeps_up(share.sources_pct, share.spells_pct),
                }
            })
            .collect()
    }

    /// Chart-ready oracle tag distribution: `(slug, count, width pct)`,
    /// `None` when no mainboard card carries a tag.
    #[must_use]
    pub fn oracle_tag_bars(&self) -> Option<Vec<(String, usize, u32)>> {
        let max = self.oracle_tag_counts.iter().map(|(_, c)| *c).max()?;
        Some(
            self.oracle_tag_counts
                .iter()
                .map(|(slug, count)| (slug.clone(), *count, Self::bar_pct(*count, max)))
                .collect(),
        )
    }

    /// Draw-odds inputs: `(library size, [(bucket label, count)])`, lands
    /// plus each card role by its display name, the largest bucket first and Land ahead of a role
    /// it ties. Library size is the mainboard (the commander sits in the
    /// command zone, not the library).
    #[must_use]
    pub fn draw_odds_buckets(&self) -> (u32, Vec<(&'static str, u32)>) {
        let deck_size = display_count(self.land_count.saturating_add(self.nonland_count));
        let mut buckets: Vec<(&'static str, u32)> = vec![("Land", display_count(self.land_count))];
        buckets.extend(
            self.card_role_counts
                .iter()
                .map(|(key, count)| (card_role::label_for_short_name(key), display_count(*count))),
        );
        buckets.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        (deck_size, buckets)
    }

    /// Computes metrics from deck entries, counting each card by its quantity.
    ///
    /// Maybeboard and sideboard cards are excluded; metrics reflect the active deck only.
    #[must_use]
    pub fn from_entries(entries: &[DeckEntry]) -> Self {
        Self::from_entries_and_command_zone(entries, &[])
    }

    /// Like [`from_entries`](Self::from_entries), but also folds the command-zone
    /// cards (commander, partner, background, signature spell) into the card count
    /// and price totals. Command-zone cards contribute one copy each and are
    /// *not* mixed into the type/color/mana/category distributions (those reflect
    /// the mainboard). Cards already present as active entries are skipped so a
    /// commander that also sits in the deck list is not double-counted.
    #[expect(
        clippy::too_many_lines,
        reason = "one pass over the entries that fills every metric at once"
    )]
    #[must_use]
    pub fn from_entries_and_command_zone(entries: &[DeckEntry], command_zone: &[Card]) -> Self {
        let active_entries: Vec<DeckEntry> = entries
            .iter()
            .filter(|e| e.deck_card.board.is_active())
            .cloned()
            .collect();
        let entries = &active_entries;
        let mut cmc_histogram = [0usize; 7];
        let mut type_buckets = [0usize; TYPE_LABELS.len()];
        let mut color_buckets = [0usize; COLOR_LABELS.len()];
        let mut land_count = 0usize;
        let mut cmc_sum = 0.0f64;
        // Copy counts behind the averages, kept as f64 so dividing needs no
        // cast; sums of whole numbers are exact in f64 below 2^53.
        let mut nonland_copies = 0.0f64;
        let mut total_cards = 0usize;
        let mut pip_consumed = [0usize; 5];
        let mut pip_produced = [0usize; 5];
        let all_cats = CardRole::all();
        let mut cat_buckets = vec![0usize; all_cats.len()];
        let mut cat_tag_counts: Vec<BTreeMap<String, usize>> =
            vec![BTreeMap::new(); all_cats.len()];
        let mut oracle_tag_tally: BTreeMap<String, usize> = BTreeMap::new();
        let mut usd_sum = 0.0f64;
        let mut usd_copies = 0.0f64;
        let mut eur_sum = 0.0f64;
        let mut eur_copies = 0.0f64;
        let mut tix_sum = 0.0f64;
        let mut tix_copies = 0.0f64;
        let mut unpriced = [0usize; 3];
        let mut usd_eur = UsdEurOverlap::default();
        let mut power_sum = 0.0f64;
        let mut power_copies = 0.0f64;
        let mut toughness_sum = 0.0f64;
        let mut toughness_copies = 0.0f64;

        for entry in entries {
            let copies = (*entry.deck_card.quantity).max(1);
            // At least 1, so this fits usize on every target zwipe builds for.
            let qty = usize::try_from(copies).unwrap_or(1);
            let qty_f = f64::from(copies);
            let card = &entry.card;
            total_cards = total_cards.saturating_add(qty);

            let type_idx = classify_type(card);
            if let Some(slot) = type_buckets.get_mut(type_idx) {
                *slot = slot.saturating_add(qty);
            }
            let is_land = type_idx == 0;
            if is_land {
                land_count = land_count.saturating_add(qty);
            }

            if !is_land {
                let cmc_idx = classify_cmc(card);
                if let Some(slot) = cmc_histogram.get_mut(cmc_idx) {
                    *slot = slot.saturating_add(qty);
                }
                cmc_sum += card.scryfall_data.cmc.unwrap_or(0.0) * qty_f;
                nonland_copies += qty_f;
            }

            for color_idx in color_slots(card) {
                if let Some(slot) = color_buckets.get_mut(color_idx) {
                    *slot = slot.saturating_add(qty);
                }
            }

            // Card roles. `card_roles` are server slugs; this compact chart keys off
            // the known CardRole set (fixed short-label axes), so a server-added role
            // slug isn't charted here; it still shows in grouped lists + on the card.
            for slug in &card.card_profile.card_roles {
                if let Some(idx) = all_cats
                    .iter()
                    .position(|c| c.to_string().as_str() == slug.as_str())
                    && let Some(slot) = cat_buckets.get_mut(idx)
                {
                    *slot = slot.saturating_add(qty);
                }
            }
            let role_filed_tags: BTreeSet<&String> = card
                .card_profile
                .oracle_tags_by_role
                .values()
                .flatten()
                .collect();
            for tag in role_filed_tags {
                let count = oracle_tag_tally.entry(tag.clone()).or_insert(0);
                *count = count.saturating_add(qty);
            }
            for (slug, tags) in &card.card_profile.oracle_tags_by_role {
                if let Some(idx) = all_cats
                    .iter()
                    .position(|c| c.to_string().as_str() == slug.as_str())
                    && let Some(counts) = cat_tag_counts.get_mut(idx)
                {
                    for tag in tags {
                        let count = counts.entry(tag.clone()).or_insert(0);
                        *count = count.saturating_add(qty);
                    }
                }
            }

            // Pip consumed: parse mana_cost for colored symbols
            if let Some(mc) = &card.scryfall_data.mana_cost {
                let pips = count_color_pips(mc);
                for (slot, &pip) in pip_consumed.iter_mut().zip(pips.iter()) {
                    *slot = slot.saturating_add(pip.saturating_mul(qty));
                }
            }

            // Pip produced: walk produced_mana (covers lands, rocks, dorks, all mana producers)
            if let Some(produced) = &card.scryfall_data.produced_mana {
                for s in produced {
                    if let Some(idx) = produced_color_index(s)
                        && let Some(slot) = pip_produced.get_mut(idx)
                    {
                        *slot = slot.saturating_add(qty);
                    }
                }
            }

            // Power/toughness: any card with a numeric stat counts (creatures,
            // Vehicles, ...). Each side accumulates independently so `*/4`
            // still contributes toughness.
            let front_face = card
                .scryfall_data
                .card_faces
                .as_ref()
                .and_then(|f| f.first());
            if let Some(p) = numeric_stat(
                card.scryfall_data.power.as_deref(),
                front_face.and_then(|f| f.power.as_deref()),
            ) {
                power_sum += p * qty_f;
                power_copies += qty_f;
            }
            if let Some(t) = numeric_stat(
                card.scryfall_data.toughness.as_deref(),
                front_face.and_then(|f| f.toughness.as_deref()),
            ) {
                toughness_sum += t * qty_f;
                toughness_copies += qty_f;
            }

            let finish = entry.deck_card.shown_finish(&card.scryfall_data);
            let usd = copy_price(&card.scryfall_data, PriceCurrency::Usd, finish);
            let eur = copy_price(&card.scryfall_data, PriceCurrency::Eur, finish);
            if let Some(p) = usd {
                usd_sum += p * qty_f;
                usd_copies += qty_f;
            }
            if let Some(p) = eur {
                eur_sum += p * qty_f;
                eur_copies += qty_f;
            }
            usd_eur.add(usd, eur, qty_f);
            if let Some(p) = copy_price(&card.scryfall_data, PriceCurrency::Tix, finish) {
                tix_sum += p * qty_f;
                tix_copies += qty_f;
            }
            count_unpriced(&mut unpriced, &card.scryfall_data, finish, qty);
        }

        let mana_balance: [(usize, usize); 5] = std::array::from_fn(|i| {
            (
                pip_consumed.get(i).copied().unwrap_or(0),
                pip_produced.get(i).copied().unwrap_or(0),
            )
        });
        // Every land's copies also went into total_cards, so this never saturates.
        let nonland_count = total_cards.saturating_sub(land_count);
        let avg_cmc = if nonland_count > 0 {
            cmc_sum / nonland_copies
        } else {
            0.0
        };

        // Fold the command zone into card count + price totals only (one copy
        // each), after mainboard-only stats (nonland_count, avg_cmc) are fixed.
        // Command-zone cards do not enter the type/color/mana/category
        // distributions. Cards already present as active entries are skipped so a
        // commander that also sits in the deck list is not double-counted.
        for card in command_zone {
            let already_active = entries
                .iter()
                .any(|e| e.card.scryfall_data.id == card.scryfall_data.id);
            if already_active {
                continue;
            }
            total_cards = total_cards.saturating_add(1);
            let usd = card_price(&card.scryfall_data, PriceCurrency::Usd);
            let eur = card_price(&card.scryfall_data, PriceCurrency::Eur);
            if let Some(p) = usd {
                usd_sum += p;
                usd_copies += 1.0;
            }
            if let Some(p) = eur {
                eur_sum += p;
                eur_copies += 1.0;
            }
            usd_eur.add(usd, eur, 1.0);
            if let Some(p) = card_price(&card.scryfall_data, PriceCurrency::Tix) {
                tix_sum += p;
                tix_copies += 1.0;
            }
            count_unpriced(
                &mut unpriced,
                &card.scryfall_data,
                CardFinish::default_for(&card.scryfall_data),
                1,
            );
        }
        let [unpriced_usd, unpriced_eur, unpriced_tix] = unpriced;
        let commander_identity = (!command_zone.is_empty()).then(|| {
            let zone_colors: Vec<Color> = command_zone
                .iter()
                .flat_map(|card| card.scryfall_data.color_identity.iter().copied())
                .collect();
            colors::identity_of(&zone_colors)
        });

        let type_counts: Vec<(&'static str, usize)> = TYPE_LABELS
            .iter()
            .zip(type_buckets.iter())
            .filter(|&(_, count)| *count > 0)
            .map(|(&label, &count)| (label, count))
            .collect();

        let color_counts: Vec<(&'static str, usize)> = COLOR_LABELS
            .iter()
            .zip(color_buckets.iter())
            .filter(|&(_, count)| *count > 0)
            .map(|(&label, &count)| (label, count))
            .collect();

        let mut card_role_counts: Vec<(&'static str, usize)> = all_cats
            .iter()
            .zip(cat_buckets.iter())
            .filter(|&(_, count)| *count > 0)
            .map(|(cat, &count)| (cat.to_short_name(), count))
            .collect();
        card_role_counts.sort_by_key(|a| std::cmp::Reverse(a.1));
        let card_role_tags: BTreeMap<&'static str, Vec<String>> = all_cats
            .iter()
            .zip(cat_tag_counts)
            .filter(|(_, counts)| !counts.is_empty())
            .map(|(cat, counts)| (cat.to_short_name(), ranked_tags(counts)))
            .collect();
        let oracle_tag_counts = ranked_counts(oracle_tag_tally);

        let total_price_usd = if usd_copies > 0.0 {
            Some(usd_sum)
        } else {
            None
        };
        let avg_price_usd = if usd_copies > 0.0 {
            Some(usd_sum / usd_copies)
        } else {
            None
        };
        let total_price_eur = if eur_copies > 0.0 {
            Some(eur_sum)
        } else {
            None
        };
        let avg_price_eur = if eur_copies > 0.0 {
            Some(eur_sum / eur_copies)
        } else {
            None
        };
        let total_price_tix = if tix_copies > 0.0 {
            Some(tix_sum)
        } else {
            None
        };
        let avg_price_tix = if tix_copies > 0.0 {
            Some(tix_sum / tix_copies)
        } else {
            None
        };
        let avg_power = if power_copies > 0.0 {
            Some(power_sum / power_copies)
        } else {
            None
        };
        let avg_toughness = if toughness_copies > 0.0 {
            Some(toughness_sum / toughness_copies)
        } else {
            None
        };

        DeckMetrics {
            total_cards,
            avg_cmc,
            land_count,
            nonland_count,
            cmc_histogram,
            type_counts,
            color_counts,
            mana_balance,
            commander_identity,
            total_price_usd,
            avg_price_usd,
            total_price_eur,
            avg_price_eur,
            total_price_tix,
            avg_price_tix,
            unpriced_usd,
            unpriced_eur,
            unpriced_tix,
            usd_eur,
            card_role_counts,
            card_role_tags,
            oracle_tag_counts,
            avg_power,
            avg_toughness,
        }
    }
}

/// Tag slugs with their counts, most first, ties by slug.
fn ranked_counts(counts: BTreeMap<String, usize>) -> Vec<(String, usize)> {
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    // Stable over the map's slug order, so equal counts stay alphabetical.
    ranked.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    ranked
}

/// Tag slugs by count, most first, ties by slug.
fn ranked_tags(counts: BTreeMap<String, usize>) -> Vec<String> {
    ranked_counts(counts)
        .into_iter()
        .map(|(slug, _)| slug)
        .collect()
}

/// Numeric stat for averaging: the top-level value, falling back to the front
/// face when the top level has none (transform DFCs). Non-numeric values
/// (`*`, `1+*`, `X`) return `None`; f64 parse keeps Un-set half stats.
fn numeric_stat(top: Option<&str>, front_face: Option<&str>) -> Option<f64> {
    top.or(front_face).and_then(|v| v.parse::<f64>().ok())
}

#[cfg(test)]
mod budget_tests {
    use super::{DeckMetrics, budget_tier};

    #[test]
    fn bar_pct_holds_at_the_usize_limit() {
        assert_eq!(DeckMetrics::bar_pct(usize::MAX, usize::MAX), 100);
        assert_eq!(DeckMetrics::bar_pct(usize::MAX / 2, usize::MAX), 49);
        assert_eq!(DeckMetrics::bar_pct(1, usize::MAX), 4);
        assert_eq!(DeckMetrics::bar_pct(3, 4), 75);
        assert_eq!(DeckMetrics::bar_pct(0, 4), 0);
    }

    #[test]
    fn tiers_track_total_against_budget() {
        assert_eq!(budget_tier(100.0, 40.0), 0);
        assert_eq!(budget_tier(100.0, 50.0), 1);
        assert_eq!(budget_tier(100.0, 80.0), 2);
        assert_eq!(budget_tier(100.0, 100.0), 3);
        assert_eq!(budget_tier(100.0, 130.0), 3);
        // No budget → tier 0 (no alerts).
        assert_eq!(budget_tier(0.0, 50.0), 0);
    }

    #[test]
    fn fires_when_band_increases_between_before_and_after() {
        // Screens toast when budget_tier(after) > budget_tier(before): once per
        // upward crossing, re-firing if the total dips and crosses again.
        let crossed = |before, after| budget_tier(100.0, after) > budget_tier(100.0, before);
        assert!(crossed(10.0, 89.0)); // 0 → 2, single fire across two markers
        assert!(crossed(49.0, 52.0)); // crosses 50%
        assert!(!crossed(24.0, 25.0)); // same band, no fire
        assert!(!crossed(80.0, 85.0)); // same band, no fire
        assert!(!crossed(80.0, 40.0)); // downward, no fire
        // Teeter across 50%: down (no), back up (yes).
        assert!(!crossed(52.0, 48.0));
        assert!(crossed(48.0, 51.0));
    }
}

/// A count as `u32` for the draw-odds display. A deck never nears
/// `u32::MAX` cards; past it the count saturates rather than wraps.
fn display_count(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Smallest bar height, in percent, for a nonzero count, so it shows as a sliver.
const BAR_SLIVER_PCT: u32 = 4;

/// Bucket index of "other" in [`TYPE_LABELS`], after the seven checked types.
const OTHER_CARD_TYPE: usize = 7;

/// Chart labels for the type buckets, in [`classify_type`] order.
const TYPE_LABELS: [&str; 8] = [
    "lands",
    "creatures",
    "planeswalkers",
    "artifacts",
    "enchantments",
    "instants",
    "sorceries",
    "other",
];

/// Chart labels for the color buckets: WUBRG, then colorless.
const COLOR_LABELS: [&str; 6] = ["white", "blue", "black", "red", "green", "colorless"];

/// The color bucket of a card with no color identity, after the five colors.
const COLORLESS_SLOT: usize = 5;

/// The bucket of `color`: its position in WUBRG order.
fn color_slot(color: Color) -> usize {
    // Every color is in `Color::all`, so the fallback never applies.
    Color::all()
        .iter()
        .position(|c| *c == color)
        .unwrap_or(COLORLESS_SLOT)
}

/// Card type classification; first match wins (matches `group_cards.rs` logic).
fn classify_type(card: &Card) -> usize {
    const CHECKS: &[&str] = &[
        "Land",
        "Creature",
        "Planeswalker",
        "Artifact",
        "Enchantment",
        "Instant",
        "Sorcery",
    ];
    let type_line = match &card.scryfall_data.type_line {
        Some(tl) => tl.as_str(),
        None => return OTHER_CARD_TYPE,
    };
    CHECKS
        .iter()
        .position(|keyword| type_line.contains(keyword))
        .unwrap_or(OTHER_CARD_TYPE)
}

/// Count colored pip symbols in a Scryfall `mana_cost` string (e.g. "{2}{R}{R}").
/// Only counts pure single-color symbols; skips hybrid ({W/U}), phyrexian ({W/P}), etc.
fn count_color_pips(mana_cost: &str) -> [usize; 5] {
    // {2}, {X}, {C}, {W/U}, {W/P} match no color and are ignored.
    ["W", "U", "B", "R", "G"].map(|color| {
        mana_cost
            .split('{')
            .skip(1)
            .filter(|token| token.trim_end_matches('}') == color)
            .count()
    })
}

/// Map a `produced_mana` string ("W","U","B","R","G") to WUBRG index.
/// Returns None for "C" (colorless), "S" (snow), or unknown values.
fn produced_color_index(s: &str) -> Option<usize> {
    Color::try_from(s).ok().map(color_slot)
}

/// Adds `copies` to each currency's slot in `unpriced` (USD, EUR, tix) the
/// printing has no price in, in `finish`.
fn count_unpriced(
    unpriced: &mut [usize; 3],
    scryfall_data: &ScryfallData,
    finish: CardFinish,
    copies: usize,
) {
    let currencies = [PriceCurrency::Usd, PriceCurrency::Eur, PriceCurrency::Tix];
    for (slot, currency) in unpriced.iter_mut().zip(currencies) {
        if copy_price(scryfall_data, currency, finish).is_none() {
            *slot = slot.saturating_add(copies);
        }
    }
}

/// Parse an optional price string (e.g. "1.50") into f64.
fn parse_price(price: Option<&str>) -> Option<f64> {
    price.and_then(|s| s.parse::<f64>().ok())
}

/// Price of a single card in the given currency where no copy records a finish:
/// the price of the printing's default copy ([`CardFinish::default_for`]), so a
/// foil-only printing is priced as a foil. `None` when that copy has no price in
/// that currency.
#[must_use]
pub fn card_price(scryfall_data: &ScryfallData, currency: PriceCurrency) -> Option<f64> {
    copy_price(
        scryfall_data,
        currency,
        CardFinish::default_for(scryfall_data),
    )
}

/// Price of one copy of a deck entry in the given currency: its printing's price
/// in the copy's finish ([`crate::domain::deck::DeckCard::shown_finish`]), as its
/// row shows it.
#[must_use]
pub fn entry_price(entry: &DeckEntry, currency: PriceCurrency) -> Option<f64> {
    let sd = &entry.card.scryfall_data;
    copy_price(sd, currency, entry.deck_card.shown_finish(sd))
}

/// Price of one copy of a printing in `finish`, in the given currency: the
/// printing's USD or EUR price in that finish, or its TIX price, which has no
/// finish. `None` when that finish has no price in that currency.
#[must_use]
pub fn copy_price(
    scryfall_data: &ScryfallData,
    currency: PriceCurrency,
    finish: CardFinish,
) -> Option<f64> {
    match currency {
        PriceCurrency::Usd => parse_price(finish.usd(scryfall_data)),
        PriceCurrency::Eur => parse_price(finish.eur(scryfall_data)),
        PriceCurrency::Tix => parse_price(scryfall_data.prices.tix.as_deref()),
    }
}

/// How many budget markers (50% / 75% / 100%) a total has reached: `0` (<50%),
/// `1` (≥50%), `2` (≥75%), `3` (≥100%). `0` when there is no budget.
///
/// Screens track the highest band already announced and only toast when the band
/// increases, so each marker alerts exactly once (no re-fire on re-crossing, and
/// nothing once already over). The toast itself reports the *exact* percentage.
#[must_use]
pub fn budget_tier(budget: f64, total: f64) -> u8 {
    if budget <= 0.0 {
        0
    } else if total >= budget {
        3
    } else if total >= 0.75 * budget {
        2
    } else {
        u8::from(total >= 0.5 * budget)
    }
}

/// Total price of the mainboard (active board) in the given currency,
/// quantity-aware. Cards without a price in that currency contribute 0 (matching
/// the deck price estimate), so the budget total is a lower bound.
#[must_use]
pub fn mainboard_total_price(entries: &[DeckEntry], currency: PriceCurrency) -> f64 {
    entries
        .iter()
        .filter(|e| e.deck_card.board.is_active())
        .map(|e| entry_price(e, currency).unwrap_or(0.0) * f64::from(*e.deck_card.quantity))
        .sum()
}

/// Full deck price in the given currency: the mainboard total plus the command
/// zone (commander, partner, background, signature spell). Command-zone cards
/// already present as active entries are skipped so they are not double-counted.
/// Cards without a price in that currency contribute 0.
#[must_use]
pub fn deck_price(entries: &[DeckEntry], command_zone: &[Card], currency: PriceCurrency) -> f64 {
    let command_zone_total: f64 = command_zone
        .iter()
        .filter(|c| {
            !entries.iter().any(|e| {
                e.deck_card.board.is_active() && e.card.scryfall_data.id == c.scryfall_data.id
            })
        })
        .map(|c| card_price(&c.scryfall_data, currency).unwrap_or(0.0))
        .sum();
    mainboard_total_price(entries, currency) + command_zone_total
}

/// The color buckets a card counts in: one per color of its color identity,
/// so a two-color card counts for both, or the colorless bucket when it has
/// none.
fn color_slots(card: &Card) -> Vec<usize> {
    let ci = &card.scryfall_data.color_identity;
    if ci.is_empty() {
        return vec![COLORLESS_SLOT];
    }
    ci.iter().map(|color| color_slot(*color)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::card::scryfall_data::card_faces::CardFace;
    use crate::domain::card::scryfall_data::colors::{Color, Colors};
    use crate::test_utils::make_entry;

    #[test]
    fn empty_deck() {
        let metrics = DeckMetrics::from_entries(&[]);
        assert_eq!(metrics.total_cards, 0);
        assert_eq!(metrics.avg_cmc, 0.0);
        assert_eq!(metrics.land_count, 0);
        assert_eq!(metrics.nonland_count, 0);
        assert_eq!(metrics.cmc_histogram, [0; 7]);
        assert_eq!(metrics.type_counts, Vec::<(&str, usize)>::new());
        assert_eq!(metrics.color_counts, Vec::<(&str, usize)>::new());
        assert_eq!(metrics.total_price_usd, None);
        assert_eq!(metrics.avg_price_usd, None);
        assert_eq!(metrics.total_price_eur, None);
        assert_eq!(metrics.avg_price_eur, None);
        assert_eq!(metrics.total_price_tix, None);
        assert_eq!(metrics.avg_price_tix, None);
        assert_eq!(metrics.avg_power, None);
        assert_eq!(metrics.avg_toughness, None);
    }

    #[test]
    fn each_type_reads_as_its_singular() {
        let one = DeckMetrics {
            type_counts: vec![("creatures", 5)],
            ..DeckMetrics::from_entries(&[])
        };
        assert_eq!(one.type_bars(), vec![("Creature", 5, 100)]);
        let two = DeckMetrics {
            type_counts: vec![("creatures", 4), ("lands", 2)],
            ..DeckMetrics::from_entries(&[])
        };
        assert_eq!(two.type_bars(), vec![("Creature", 4, 100), ("Land", 2, 50)]);
    }

    #[test]
    fn single_land() {
        let mut entry = make_entry("Forest", 1);
        entry.card.scryfall_data.type_line = Some("Basic Land — Forest".to_string());
        entry.card.scryfall_data.cmc = Some(0.0);
        entry.card.scryfall_data.color_identity = Colors::from([Color::Green]);

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.total_cards, 1);
        assert_eq!(metrics.land_count, 1);
        assert_eq!(metrics.nonland_count, 0);
        assert_eq!(metrics.avg_cmc, 0.0);
        assert_eq!(metrics.cmc_histogram, [0; 7]); // lands excluded from mana curve
        assert_eq!(metrics.type_counts, vec![("lands", 1)]);
        assert_eq!(metrics.color_counts, vec![("green", 1)]);
    }

    #[test]
    fn mixed_deck() {
        let mut land = make_entry("Forest", 1);
        land.card.scryfall_data.type_line = Some("Basic Land — Forest".to_string());
        land.card.scryfall_data.cmc = Some(0.0);
        land.card.scryfall_data.color_identity = Colors::from([Color::Green]);

        let mut creature = make_entry("Llanowar Elves", 1);
        creature.card.scryfall_data.type_line = Some("Creature — Elf Druid".to_string());
        creature.card.scryfall_data.cmc = Some(1.0);
        creature.card.scryfall_data.color_identity = Colors::from([Color::Green]);

        let mut instant = make_entry("Counterspell", 1);
        instant.card.scryfall_data.type_line = Some("Instant".to_string());
        instant.card.scryfall_data.cmc = Some(2.0);
        instant.card.scryfall_data.color_identity = Colors::from([Color::Blue]);

        let mut artifact = make_entry("Sol Ring", 1);
        artifact.card.scryfall_data.type_line = Some("Artifact".to_string());
        artifact.card.scryfall_data.cmc = Some(1.0);

        let metrics = DeckMetrics::from_entries(&[land, creature, instant, artifact]);

        assert_eq!(metrics.total_cards, 4);
        assert_eq!(metrics.land_count, 1);
        assert_eq!(metrics.nonland_count, 3);
        assert!((metrics.avg_cmc - 4.0 / 3.0).abs() < f64::EPSILON);
        assert_eq!(metrics.cmc_histogram, [0, 2, 1, 0, 0, 0, 0]); // land excluded
        assert_eq!(
            metrics.type_counts,
            vec![
                ("lands", 1),
                ("creatures", 1),
                ("artifacts", 1),
                ("instants", 1)
            ]
        );
        assert_eq!(
            metrics.color_counts,
            vec![("blue", 1), ("green", 2), ("colorless", 1)]
        );
    }

    #[test]
    fn no_type_line_is_other() {
        let entry = make_entry("Mystery", 1);
        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.type_counts, vec![("other", 1)]);
    }

    #[test]
    fn no_cmc_is_zero() {
        let entry = make_entry("Ancestral Vision", 1);
        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.cmc_histogram[0], 1);
    }

    #[test]
    fn cmc_capped_at_six() {
        let mut entry = make_entry("Emrakul", 1);
        entry.card.scryfall_data.cmc = Some(15.0);
        entry.card.scryfall_data.type_line = Some("Creature — Eldrazi".to_string());

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.cmc_histogram[6], 1);
        assert_eq!(metrics.cmc_histogram[0..6], [0; 6]);
    }

    #[test]
    fn a_multicolor_card_counts_once_per_color() {
        let mut entry = make_entry("Atraxa", 1);
        entry.card.scryfall_data.color_identity =
            Colors::from([Color::White, Color::Blue, Color::Black, Color::Green]);
        entry.card.scryfall_data.type_line = Some("Creature — Phyrexian Angel Horror".to_string());

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(
            metrics.color_counts,
            vec![("white", 1), ("blue", 1), ("black", 1), ("green", 1)]
        );
    }

    #[test]
    fn quantity_multiplies_counts() {
        let mut bolt = make_entry("Lightning Bolt", 4);
        bolt.card.scryfall_data.type_line = Some("Instant".to_string());
        bolt.card.scryfall_data.cmc = Some(1.0);
        bolt.card.scryfall_data.color_identity = Colors::from([Color::Red]);

        let mut forest = make_entry("Forest", 10);
        forest.card.scryfall_data.type_line = Some("Basic Land — Forest".to_string());
        forest.card.scryfall_data.cmc = Some(0.0);
        forest.card.scryfall_data.color_identity = Colors::from([Color::Green]);

        let metrics = DeckMetrics::from_entries(&[bolt, forest]);

        assert_eq!(metrics.total_cards, 14);
        assert_eq!(metrics.land_count, 10);
        assert_eq!(metrics.nonland_count, 4);
        // avg_cmc = (1.0 * 4) / 4 = 1.0
        assert!((metrics.avg_cmc - 1.0).abs() < f64::EPSILON);
        assert_eq!(metrics.cmc_histogram, [0, 4, 0, 0, 0, 0, 0]); // lands excluded
        assert_eq!(metrics.type_counts, vec![("lands", 10), ("instants", 4)]);
        assert_eq!(metrics.color_counts, vec![("red", 4), ("green", 10)]);
    }

    #[test]
    fn color_buckets_run_wubrg_then_colorless_with_zeros() {
        let mut bolt = make_entry("Lightning Bolt", 4);
        bolt.card.scryfall_data.color_identity = Colors::from([Color::Red]);
        let mut forest = make_entry("Forest", 10);
        forest.card.scryfall_data.color_identity = Colors::from([Color::Green]);
        let mut sol_ring = make_entry("Sol Ring", 1);
        sol_ring.card.scryfall_data.color_identity = Colors::from([]);
        let mut atraxa = make_entry("Atraxa", 1);
        atraxa.card.scryfall_data.color_identity = Colors::from([Color::White, Color::Blue]);

        let metrics = DeckMetrics::from_entries(&[bolt, forest, sol_ring, atraxa]);
        assert_eq!(
            metrics.color_buckets(),
            ([1, 1, 0, 4, 10], 1),
            "a two-color card counts in both of its buckets"
        );
        assert_eq!(DeckMetrics::from_entries(&[]).color_buckets(), ([0; 5], 0));
        assert_eq!(produced_color_index("G"), Some(4));
        assert_eq!(produced_color_index("C"), None);
    }

    fn tagged(name: &str, qty: i32, by_role: &[(&str, &[&str])]) -> DeckEntry {
        let mut entry = make_entry(name, qty);
        entry.card.scryfall_data.type_line = Some("Instant".to_string());
        let profile = &mut entry.card.card_profile;
        for (role, tags) in by_role {
            profile.card_roles.push((*role).to_string());
            profile.oracle_tags_by_role.insert(
                (*role).to_string(),
                tags.iter().map(|t| (*t).to_string()).collect(),
            );
        }
        entry
    }

    #[test]
    fn oracle_tags_count_once_per_card_under_its_roles() {
        let mut ring = tagged(
            "Sol Ring",
            2,
            &[("ramp", &["mana-rock"]), ("fast_mana", &["mana-rock"])],
        );
        let profile = &mut ring.card.card_profile;
        profile.other_oracle_tags.push("eponymous".to_string());
        profile.oracle_tags.push("activated-ability".to_string());
        let metrics = DeckMetrics::from_entries(&[ring]);
        assert_eq!(
            metrics.oracle_tag_counts,
            vec![("mana-rock".to_string(), 2)],
            "a tag under two roles counts once; tags outside every role do not count"
        );
    }

    #[test]
    fn oracle_tags_rank_by_copies_then_slug() {
        let bolt = tagged("Lightning Bolt", 4, &[("removal", &["burn-creature"])]);
        let doom = tagged("Doom Blade", 1, &[("removal", &["destroy-creature"])]);
        let path = tagged(
            "Path to Exile",
            1,
            &[("removal", &["exile-creature", "destroy-creature"])],
        );
        let ring = tagged("Sol Ring", 1, &[("ramp", &["mana-rock"])]);
        let metrics = DeckMetrics::from_entries(&[ring, doom, path, bolt]);
        assert_eq!(
            metrics.oracle_tag_counts,
            vec![
                ("burn-creature".to_string(), 4),
                ("destroy-creature".to_string(), 2),
                ("exile-creature".to_string(), 1),
                ("mana-rock".to_string(), 1),
            ],
            "copies first, then the slug breaks a tie"
        );
        assert_eq!(
            metrics.oracle_tag_bars(),
            Some(vec![
                ("burn-creature".to_string(), 4, 100),
                ("destroy-creature".to_string(), 2, 50),
                ("exile-creature".to_string(), 1, 25),
                ("mana-rock".to_string(), 1, 25),
            ])
        );
    }

    #[test]
    fn oracle_tags_absent_without_tagged_cards() {
        let metrics = DeckMetrics::from_entries(&[make_entry("Forest", 1)]);
        assert_eq!(metrics.oracle_tag_counts, Vec::<(String, usize)>::new());
        assert_eq!(metrics.oracle_tag_bars(), None);
    }

    #[test]
    fn oracle_tags_skip_other_boards() {
        let mut side = tagged("Negate", 1, &[("counterspell", &["counter-noncreature"])]);
        side.deck_card.board = crate::domain::deck::Board::Sideboard;
        let metrics = DeckMetrics::from_entries(&[side]);
        assert_eq!(metrics.oracle_tag_counts, Vec::<(String, usize)>::new());
    }

    #[test]
    fn draw_odds_buckets_lead_with_the_largest() {
        let mut land = make_entry("Forest", 3);
        land.card.scryfall_data.type_line = Some("Basic Land — Forest".to_string());
        let bolt = tagged("Lightning Bolt", 4, &[("removal", &["burn-creature"])]);
        let ring = tagged("Sol Ring", 3, &[("ramp", &[])]);
        let metrics = DeckMetrics::from_entries(&[land, bolt, ring]);
        let (deck_size, buckets) = metrics.draw_odds_buckets();
        assert_eq!(deck_size, 10);
        assert_eq!(
            buckets,
            vec![("Removal", 4), ("Land", 3), ("Ramp", 3)],
            "Land stays ahead of a role it ties"
        );
    }

    #[test]
    fn role_tags_rank_by_copies_then_slug() {
        let bolt = tagged("Lightning Bolt", 4, &[("removal", &["burn-creature"])]);
        let doom = tagged("Doom Blade", 1, &[("removal", &["destroy-creature"])]);
        let path = tagged(
            "Path to Exile",
            1,
            &[("removal", &["exile-creature", "destroy-creature"])],
        );
        let metrics = DeckMetrics::from_entries(&[doom, path, bolt]);
        assert_eq!(
            metrics.card_role_tags.get("remov"),
            Some(&vec![
                "burn-creature".to_string(),
                "destroy-creature".to_string(),
                "exile-creature".to_string(),
            ]),
            "four copies lead, two cards next, then one, keyed like the role chart"
        );
    }

    #[test]
    fn role_tags_skip_unknown_roles_and_empty_roles() {
        let ring = tagged("Sol Ring", 1, &[("ramp", &[]), ("future_role", &["x"])]);
        let metrics = DeckMetrics::from_entries(&[ring]);
        assert_eq!(metrics.card_role_counts, vec![("ramp", 1)]);
        assert!(
            metrics.card_role_tags.is_empty(),
            "a role with no tags and an uncharted role add nothing"
        );
    }

    #[test]
    fn role_tags_skip_other_boards() {
        let mut side = tagged("Negate", 1, &[("counterspell", &["counter-noncreature"])]);
        side.deck_card.board = crate::domain::deck::Board::Sideboard;
        let metrics = DeckMetrics::from_entries(&[side]);
        assert!(metrics.card_role_tags.is_empty());
    }

    #[test]
    fn pip_consumed_counts_pips() {
        let mut entry = make_entry("Lightning Bolt", 1);
        entry.card.scryfall_data.mana_cost = Some("{2}{R}{R}".to_string());
        entry.card.scryfall_data.type_line = Some("Instant".to_string());

        let metrics = DeckMetrics::from_entries(&[entry]);
        // R=2, all others 0
        assert_eq!(metrics.mana_balance[3].0, 2); // R consumed
        assert_eq!(metrics.mana_balance[0].0, 0); // W consumed
    }

    #[test]
    fn pip_consumed_skips_hybrid() {
        let mut entry = make_entry("Hybrid Card", 1);
        entry.card.scryfall_data.mana_cost = Some("{W/U}".to_string());
        entry.card.scryfall_data.type_line = Some("Instant".to_string());

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.mana_balance, [(0, 0); 5]);
    }

    #[test]
    fn pip_produced_from_land() {
        let mut entry = make_entry("Forest", 1);
        entry.card.scryfall_data.type_line = Some("Basic Land — Forest".to_string());
        entry.card.scryfall_data.produced_mana = Some(vec!["G".to_string()]);

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.mana_balance[4].1, 1); // G produced
    }

    #[test]
    fn pip_produced_quantity_aware() {
        let mut entry = make_entry("Forest", 4);
        entry.card.scryfall_data.type_line = Some("Basic Land — Forest".to_string());
        entry.card.scryfall_data.produced_mana = Some(vec!["G".to_string()]);

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.mana_balance[4].1, 4); // G produced × 4
    }

    #[test]
    fn a_mono_color_deck_reads_one_full_row() {
        let mut land = make_entry("Forest", 3);
        land.card.scryfall_data.type_line = Some("Basic Land — Forest".to_string());
        land.card.scryfall_data.produced_mana = Some(vec!["G".to_string()]);

        let mut spell = make_entry("Giant Growth", 1);
        spell.card.scryfall_data.mana_cost = Some("{G}".to_string());
        spell.card.scryfall_data.type_line = Some("Instant".to_string());

        let metrics = DeckMetrics::from_entries(&[land, spell]);
        assert_eq!(metrics.mana_balance[4], (1, 3)); // G
        assert_eq!(
            metrics.mana_balance_rows(),
            vec![ManaBalanceRow {
                color: Color::Green,
                sources_pct: 100,
                spells_pct: 100,
                fill_pct: 100,
                keeps_up: true,
            }]
        );
    }

    /// Each share's color and whether it keeps up.
    fn verdicts(balance: &[(usize, usize); 5]) -> Vec<(Color, bool)> {
        mana_shares(balance, None)
            .into_iter()
            .map(|share| (share.color, keeps_up(share.sources_pct, share.spells_pct)))
            .collect()
    }

    #[test]
    fn a_color_short_of_its_pips_share_fails_and_the_other_passes() {
        let balance = [(60, 50), (40, 50), (0, 0), (0, 0), (0, 0)];
        assert_eq!(
            verdicts(&balance),
            vec![(Color::White, false), (Color::Blue, true)]
        );
    }

    #[test]
    fn a_share_within_the_tolerance_keeps_up() {
        let balance = [(54, 50), (46, 50), (0, 0), (0, 0), (0, 0)];
        assert_eq!(
            verdicts(&balance),
            vec![(Color::White, true), (Color::Blue, true)]
        );
    }

    #[test]
    fn a_color_with_pips_and_no_sources_fails_at_zero() {
        let rows = DeckMetrics {
            mana_balance: [(10, 0), (10, 10), (0, 0), (0, 0), (0, 0)],
            ..DeckMetrics::from_entries(&[])
        }
        .mana_balance_rows();
        assert_eq!(
            rows.first(),
            Some(&ManaBalanceRow {
                color: Color::White,
                sources_pct: 0,
                spells_pct: 50,
                fill_pct: 0,
                keeps_up: false,
            })
        );
    }

    #[test]
    fn sources_of_an_unconsumed_color_are_ignored() {
        let shares = mana_shares(&[(10, 5), (0, 20), (0, 0), (0, 0), (0, 0)], None);
        assert_eq!(
            shares,
            vec![ManaShare {
                color: Color::White,
                spells_pct: 100.0,
                sources_pct: 100.0,
            }]
        );
    }

    #[test]
    fn no_production_reads_zero_without_dividing_by_zero() {
        let shares = mana_shares(&[(10, 0), (5, 0), (0, 0), (0, 0), (0, 0)], None);
        assert!(
            shares.iter().all(|share| share.sources_pct == 0.0),
            "{shares:?}"
        );
        assert!(shares.iter().all(|share| share.spells_pct.is_finite()));
        assert_eq!(
            verdicts(&[(10, 0), (5, 0), (0, 0), (0, 0), (0, 0)]),
            vec![(Color::White, false), (Color::Blue, false)]
        );
    }

    #[test]
    fn no_colored_pips_reads_no_rows() {
        let shares = mana_shares(&[(0, 4), (0, 0), (0, 0), (0, 0), (0, 2)], None);
        assert!(shares.is_empty(), "{shares:?}");
    }

    /// A copy of `name` with mana cost `cost`, an instant.
    fn spell(name: &str, cost: &str) -> DeckEntry {
        let mut entry = make_entry(name, 1);
        entry.card.scryfall_data.mana_cost = Some(cost.to_string());
        entry.card.scryfall_data.type_line = Some("Instant".to_string());
        entry
    }

    /// `copies` of a land named `name` that makes every color.
    fn five_color_land(name: &str, copies: i32) -> DeckEntry {
        let mut entry = make_entry(name, copies);
        entry.card.scryfall_data.type_line = Some("Land".to_string());
        entry.card.scryfall_data.produced_mana = Some(
            ["W", "U", "B", "R", "G"]
                .iter()
                .map(|symbol| (*symbol).to_string())
                .collect(),
        );
        entry
    }

    /// A commander named `name` with color identity `identity`.
    fn commander(name: &str, identity: &[Color]) -> Card {
        let mut card = make_entry(name, 1).card;
        card.scryfall_data.color_identity = identity.iter().copied().collect();
        card
    }

    #[test]
    fn an_off_color_pip_does_not_claim_any_color_lands() {
        let entries = [
            spell("Swords to Plowshares", "{W}"),
            spell("Path to Exile", "{W}"),
            spell("Lightning Bolt", "{R}"),
            five_color_land("Command Tower", 5),
        ];
        let metrics = DeckMetrics::from_entries_and_command_zone(
            &entries,
            &[commander("Heliod", &[Color::White])],
        );
        assert_eq!(
            metrics.mana_balance_rows(),
            vec![ManaBalanceRow {
                color: Color::White,
                sources_pct: 100,
                spells_pct: 100,
                fill_pct: 100,
                keeps_up: true,
            }]
        );
    }

    #[test]
    fn partner_identities_union() {
        let entries = [
            spell("Swords to Plowshares", "{W}"),
            spell("Counterspell", "{U}{U}"),
            spell("Lightning Bolt", "{R}"),
            five_color_land("Command Tower", 4),
        ];
        let zone = [
            commander("Thrasios", &[Color::White]),
            commander("Tymna", &[Color::Blue]),
        ];
        let rows = DeckMetrics::from_entries_and_command_zone(&entries, &zone).mana_balance_rows();
        let colors: Vec<Color> = rows.iter().map(|row| row.color).collect();
        assert_eq!(colors, vec![Color::White, Color::Blue], "{rows:?}");
        assert!(rows.iter().all(|row| row.sources_pct == 50), "{rows:?}");
    }

    #[test]
    fn no_commander_counts_every_consumed_color() {
        let entries = [
            spell("Swords to Plowshares", "{W}"),
            spell("Lightning Bolt", "{R}"),
            five_color_land("Command Tower", 4),
        ];
        let rows = DeckMetrics::from_entries(&entries).mana_balance_rows();
        let colors: Vec<Color> = rows.iter().map(|row| row.color).collect();
        assert_eq!(colors, vec![Color::White, Color::Red], "{rows:?}");
    }

    #[test]
    fn an_identity_without_the_consumed_colors_reads_no_rows() {
        let entries = [
            spell("Lightning Bolt", "{R}"),
            five_color_land("Command Tower", 4),
        ];
        let off_color = DeckMetrics::from_entries_and_command_zone(
            &entries,
            &[commander("Heliod", &[Color::White])],
        );
        assert_eq!(off_color.mana_balance_rows(), Vec::new());
        let colorless =
            DeckMetrics::from_entries_and_command_zone(&entries, &[commander("Kozilek", &[])]);
        assert_eq!(colorless.mana_balance_rows(), Vec::new());
    }

    #[test]
    fn shares_round_to_whole_percents() {
        let rows = DeckMetrics {
            mana_balance: [(1, 1), (1, 1), (1, 1), (0, 0), (0, 0)],
            ..DeckMetrics::from_entries(&[])
        }
        .mana_balance_rows();
        assert!(
            rows.iter()
                .all(|row| row.sources_pct == 33 && row.spells_pct == 33 && row.keeps_up),
            "{rows:?}"
        );
    }

    #[test]
    fn pip_produced_skips_colorless() {
        let mut entry = make_entry("Wastes", 1);
        entry.card.scryfall_data.type_line = Some("Basic Land".to_string());
        entry.card.scryfall_data.produced_mana = Some(vec!["C".to_string()]);

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.mana_balance, [(0, 0); 5]);
    }

    #[test]
    fn price_aggregation_usd() {
        let mut a = make_entry("Sol Ring", 2);
        a.card.scryfall_data.prices.usd = Some("1.50".to_string());
        let mut b = make_entry("Mana Crypt", 3);
        b.card.scryfall_data.prices.usd = Some("1.50".to_string());

        let metrics = DeckMetrics::from_entries(&[a, b]);
        assert!((metrics.total_price_usd.unwrap() - 7.50).abs() < f64::EPSILON);
        assert!((metrics.avg_price_usd.unwrap() - 1.50).abs() < f64::EPSILON);
    }

    #[test]
    fn price_none_when_no_prices() {
        let entry = make_entry("Mystery Card", 1);
        let metrics = DeckMetrics::from_entries(&[entry]);
        assert_eq!(metrics.total_price_usd, None);
        assert_eq!(metrics.avg_price_usd, None);
        assert_eq!(metrics.total_price_eur, None);
        assert_eq!(metrics.avg_price_eur, None);
        assert_eq!(metrics.total_price_tix, None);
        assert_eq!(metrics.avg_price_tix, None);
    }

    #[test]
    fn price_mixed_availability() {
        let mut priced = make_entry("Sol Ring", 1);
        priced.card.scryfall_data.prices.usd = Some("2.00".to_string());
        let unpriced = make_entry("Mystery Card", 1);

        let metrics = DeckMetrics::from_entries(&[priced, unpriced]);
        assert!((metrics.total_price_usd.unwrap() - 2.00).abs() < f64::EPSILON);
        assert!((metrics.avg_price_usd.unwrap() - 2.00).abs() < f64::EPSILON);
    }

    #[test]
    fn unpriced_counts_copies_per_currency() {
        let mut priced = make_entry("Sol Ring", 1);
        priced.card.scryfall_data.prices.usd = Some("2.00".to_string());
        let unpriced = make_entry("Mystery Card", 3);

        let metrics = DeckMetrics::from_entries(&[priced, unpriced]);
        assert_eq!(metrics.unpriced(PriceCurrency::Usd), 3);
        assert_eq!(metrics.unpriced(PriceCurrency::Eur), 4);
        assert_eq!(metrics.unpriced(PriceCurrency::Tix), 4);
    }

    #[test]
    fn an_unpriced_commander_counts_once() {
        let spell = make_entry("Sol Ring", 1);
        let commander = make_entry("Mystery Commander", 1).card;

        let metrics = DeckMetrics::from_entries_and_command_zone(&[spell], &[commander]);
        assert_eq!(metrics.unpriced(PriceCurrency::Usd), 2);
    }

    /// An entry sold in `finishes` priced $1 nonfoil, $5 foil and $4 etched, its copy in `finish`.
    fn finished(name: &str, finishes: &[&str], finish: CardFinish) -> DeckEntry {
        let mut entry = make_entry(name, 1);
        let sd = &mut entry.card.scryfall_data;
        sd.finishes = finishes.iter().map(|f| (*f).to_owned()).collect();
        sd.prices.usd = finishes.contains(&"nonfoil").then(|| "1.00".to_owned());
        sd.prices.usd_foil = Some("5.00".to_owned());
        sd.prices.usd_etched = Some("4.00".to_owned());
        entry.deck_card.finish = finish;
        entry
    }

    #[test]
    fn totals_price_each_copy_in_its_finish() {
        let foil = finished("Shiny", &["nonfoil", "foil"], CardFinish::Foil);
        let plain = finished("Plain", &["nonfoil", "foil"], CardFinish::Nonfoil);
        let etched = finished("Etched", &["foil", "etched"], CardFinish::Etched);
        // A finish the printing isn't sold in falls back to its default copy, as the row does.
        let foil_only = finished("Foil Only", &["foil"], CardFinish::Nonfoil);
        let entries = [foil, plain, etched, foil_only];

        assert_eq!(
            card_price(&entries[3].card.scryfall_data, PriceCurrency::Usd),
            Some(5.0)
        );
        let metrics = DeckMetrics::from_entries(&entries);
        assert_eq!(metrics.total_price_usd, Some(15.0));
        assert_eq!(metrics.unpriced(PriceCurrency::Usd), 0);
        assert!((deck_price(&entries, &[], PriceCurrency::Usd) - 15.0).abs() < f64::EPSILON);
    }

    /// Only rows priced in both USD and EUR enter the overlap, each in its copy's finish and
    /// by quantity, so the rate compares the same copies.
    #[test]
    fn the_usd_eur_overlap_takes_cards_priced_in_both_in_their_finish() {
        let mut both = make_entry("Both", 2);
        both.card.scryfall_data.prices.usd = Some("2.00".to_owned());
        both.card.scryfall_data.prices.eur = Some("1.80".to_owned());
        let mut usd_only = make_entry("Usd Only", 1);
        usd_only.card.scryfall_data.prices.usd = Some("9.00".to_owned());
        let mut foil = finished("Shiny", &["nonfoil", "foil"], CardFinish::Foil);
        foil.card.scryfall_data.prices.eur = Some("0.90".to_owned());
        foil.card.scryfall_data.prices.eur_foil = Some("4.00".to_owned());
        let mut tix_only = make_entry("Tix Only", 1);
        tix_only.card.scryfall_data.prices.tix = Some("0.50".to_owned());

        let overlap = DeckMetrics::from_entries(&[both, usd_only, foil, tix_only]).usd_eur;
        assert_eq!(overlap.cards, 2);
        assert!((overlap.usd - 9.0).abs() < 1e-9, "{overlap:?}");
        assert!((overlap.eur - 7.6).abs() < 1e-9, "{overlap:?}");
    }

    #[test]
    fn command_zone_folds_into_count_and_price() {
        let mut spell = make_entry("Sol Ring", 1);
        spell.card.scryfall_data.prices.usd = Some("2.00".to_string());
        spell.card.scryfall_data.type_line = Some("Artifact".to_string());

        let mut commander = make_entry("Atraxa", 1).card;
        commander.scryfall_data.prices.usd = Some("10.00".to_string());
        commander.scryfall_data.type_line = Some("Creature".to_string());
        commander.scryfall_data.cmc = Some(4.0);

        let metrics = DeckMetrics::from_entries_and_command_zone(&[spell], &[commander]);
        // Card count includes the commander.
        assert_eq!(metrics.total_cards, 2);
        // Price includes the commander (2.00 + 10.00).
        assert!((metrics.total_price_usd.unwrap() - 12.00).abs() < f64::EPSILON);
        assert!((metrics.avg_price_usd.unwrap() - 6.00).abs() < f64::EPSILON);
        // The commander does NOT dilute the mainboard-only avg_cmc (Sol Ring is
        // an artifact = nonland with cmc 0, so avg stays 0.0).
        assert_eq!(metrics.avg_cmc, 0.0);
    }

    #[test]
    fn command_zone_skips_card_already_in_entries() {
        let mut entry = make_entry("Sol Ring", 1);
        entry.card.scryfall_data.prices.usd = Some("2.00".to_string());
        let commander = entry.card.clone();

        let metrics = DeckMetrics::from_entries_and_command_zone(&[entry], &[commander]);
        // Same scryfall id already active, so not double-counted.
        assert_eq!(metrics.total_cards, 1);
        assert!((metrics.total_price_usd.unwrap() - 2.00).abs() < f64::EPSILON);
    }

    #[test]
    fn deck_price_includes_command_zone() {
        let mut entry = make_entry("Forest", 1);
        entry.card.scryfall_data.prices.usd = Some("1.00".to_string());

        let mut commander = make_entry("Atraxa", 1).card;
        commander.scryfall_data.prices.usd = Some("10.00".to_string());

        let total = deck_price(&[entry], &[commander], PriceCurrency::Usd);
        assert!((total - 11.00).abs() < f64::EPSILON);
    }

    #[test]
    fn price_quantity_multiplied() {
        let mut entry = make_entry("Lightning Bolt", 4);
        entry.card.scryfall_data.prices.usd = Some("1.00".to_string());

        let metrics = DeckMetrics::from_entries(&[entry]);
        assert!((metrics.total_price_usd.unwrap() - 4.00).abs() < f64::EPSILON);
        assert!((metrics.avg_price_usd.unwrap() - 1.00).abs() < f64::EPSILON);
    }

    fn make_face(power: Option<&str>, toughness: Option<&str>) -> CardFace {
        CardFace {
            artist: None,
            artist_id: None,
            cmc: None,
            color_indicator: None,
            colors: None,
            defense: None,
            flavor_text: None,
            illustration_id: None,
            image_uris: None,
            layout: None,
            loyalty: None,
            mana_cost: String::new(),
            name: "Face".to_string(),
            object: "card_face".to_string(),
            oracle_id: None,
            oracle_text: None,
            power: power.map(str::to_string),
            printed_name: None,
            printed_text: None,
            printed_type_line: None,
            toughness: toughness.map(str::to_string),
            type_line: None,
            watermark: None,
        }
    }

    #[test]
    fn avg_power_toughness_quantity_weighted() {
        let mut bear = make_entry("Grizzly Bears", 2);
        bear.card.scryfall_data.power = Some("2".to_string());
        bear.card.scryfall_data.toughness = Some("2".to_string());

        let mut angel = make_entry("Serra Angel", 1);
        angel.card.scryfall_data.power = Some("4".to_string());
        angel.card.scryfall_data.toughness = Some("5".to_string());

        let metrics = DeckMetrics::from_entries(&[bear, angel]);
        assert!((metrics.avg_power.unwrap() - 8.0 / 3.0).abs() < f64::EPSILON);
        assert!((metrics.avg_toughness.unwrap() - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn avg_power_star_sides_independent() {
        // `*`/4: power side skipped, toughness side still counts.
        let mut goyf = make_entry("Tarmogoyf-ish", 1);
        goyf.card.scryfall_data.power = Some("*".to_string());
        goyf.card.scryfall_data.toughness = Some("4".to_string());

        let metrics = DeckMetrics::from_entries(&[goyf]);
        assert_eq!(metrics.avg_power, None);
        assert!((metrics.avg_toughness.unwrap() - 4.0).abs() < f64::EPSILON);
    }

    #[test]
    fn avg_power_dfc_uses_front_face() {
        let mut delver = make_entry("Delver of Secrets", 1);
        delver.card.scryfall_data.card_faces = Some(
            vec![
                make_face(Some("1"), Some("1")),
                make_face(Some("3"), Some("2")),
            ]
            .into(),
        );

        let metrics = DeckMetrics::from_entries(&[delver]);
        assert!((metrics.avg_power.unwrap() - 1.0).abs() < f64::EPSILON);
        assert!((metrics.avg_toughness.unwrap() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn avg_power_none_without_stats() {
        let mut instant = make_entry("Counterspell", 1);
        instant.card.scryfall_data.type_line = Some("Instant".to_string());

        let metrics = DeckMetrics::from_entries(&[instant]);
        assert_eq!(metrics.avg_power, None);
        assert_eq!(metrics.avg_toughness, None);
    }
}
