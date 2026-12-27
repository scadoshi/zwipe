//! The deck view's rules: the route's view ([`DeckView`]), which sections show, the Tags badge, the Budget section's total, the share link, the clone dialog's prefill, and the toasts its actions raise.

use std::fmt;
use std::str::FromStr;

use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics::UsdEurOverlap;
use zwipe_core::domain::deck::{DeckOtherTag, DeckProfile, Format, TargetKind, deck_name};
use zwipe_core::domain::share_link;
use zwipe_core::http::contracts::deck::HttpSharedDeck;

use crate::deck::command_zone::Slot;
use crate::toast::{Toast, ToastKind};

/// Which of a deck's two views its route opens, which the route's `view` query names:
/// `?view=profile` opens the Profile, and `?view=cards` or no `view` at all opens the Cards, so a
/// deck opens on its cards and the route holds an `Option<DeckView>` ([`DeckView::of_route`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DeckView {
    /// The deck's cards: below the deck page's side column breakpoint a full-screen layer over
    /// the Profile, and on a wide window the page's main column. The default the router asks for
    /// when it parses a query, and what a route with no `view` opens.
    #[default]
    Cards,
    /// The deck's profile, stats, warnings and data: below the breakpoint the page under the
    /// Cards, and on a wide window the page's side column.
    Profile,
}

impl DeckView {
    /// Both views in the order the switch between them shows them.
    pub const ALL: [Self; 2] = [Self::Cards, Self::Profile];

    /// The view a route with `view` opens: the Cards unless it names the Profile.
    #[must_use]
    pub fn of_route(view: Option<Self>) -> Self {
        view.unwrap_or_default()
    }

    /// The query's value.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cards => "cards",
            Self::Profile => "profile",
        }
    }

    /// The view's chip in the switch between the two.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cards => "Cards",
            Self::Profile => "Profile",
        }
    }
}

impl fmt::Display for DeckView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A `view` query value that names no [`DeckView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseDeckViewError(pub String);

impl fmt::Display for ParseDeckViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown deck view {:?}", self.0)
    }
}

impl std::error::Error for ParseDeckViewError {}

impl FromStr for DeckView {
    type Err = ParseDeckViewError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "cards" => Ok(Self::Cards),
            "profile" => Ok(Self::Profile),
            other => Err(ParseDeckViewError(other.to_owned())),
        }
    }
}

/// What the deck's stat panels read from its profile: its tags and its targets. An owner's deck
/// and a shared deck both give one, so the panels draw the same for either.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatsProfile {
    /// The deck's own tags, as stored.
    pub tags: Vec<String>,
    /// The deck's Oracle tag slugs.
    pub oracle_tags: Vec<String>,
    /// The deck's other tags.
    pub other_tags: Vec<DeckOtherTag>,
    /// How many lands the owner aims for.
    pub land_target: Option<i32>,
    /// The price the owner aims to stay under, in `price_target_currency`.
    pub price_target: Option<f64>,
    /// The currency `price_target` is in; dollars when none is stored.
    pub price_target_currency: Option<PriceCurrency>,
}

impl From<&DeckProfile> for StatsProfile {
    fn from(profile: &DeckProfile) -> Self {
        Self {
            tags: profile.tags.clone(),
            oracle_tags: profile.oracle_tags.clone(),
            other_tags: profile.other_tags.clone(),
            land_target: profile.own_target(TargetKind::Lands).map(i32::from),
            price_target: profile.price_target,
            price_target_currency: profile.price_target_currency,
        }
    }
}

impl From<&HttpSharedDeck> for StatsProfile {
    fn from(deck: &HttpSharedDeck) -> Self {
        Self {
            tags: deck.tags.clone(),
            oracle_tags: deck.oracle_tags.clone(),
            other_tags: deck.other_tags.clone(),
            land_target: deck.land_target,
            price_target: deck.price_target,
            price_target_currency: deck.price_target_currency,
        }
    }
}

impl StatsProfile {
    /// Whether the `Budget` panel shows: the deck has a price target, or it has metrics, which
    /// carry the running prices.
    #[must_use]
    pub fn has_budget(&self, has_metrics: bool) -> bool {
        self.price_target.is_some() || has_metrics
    }

    /// The deck, oracle and other tags together; the `Tags` panel shows only when this is above
    /// zero.
    #[must_use]
    pub fn tag_count(&self) -> usize {
        self.tags
            .len()
            .saturating_add(self.oracle_tags.len())
            .saturating_add(self.other_tags.len())
    }

    /// The currency Budget opens in: the deck's own, USD when it has none.
    #[must_use]
    pub fn currency(&self) -> PriceCurrency {
        self.price_target_currency.unwrap_or_default()
    }

    /// The `Total price` row's value with no rate to convert by: the running total in
    /// `currency`, then ` / ` and the price target in its own stored currency when the deck has
    /// one. Nothing priced reads as the currency's zero.
    #[must_use]
    pub fn total_price_line(&self, total: Option<f64>, currency: PriceCurrency) -> String {
        self.budget_total_line(total, currency, None)
    }

    /// The `Total price` row's value: the running total in `currency`, then ` / ` and the price
    /// target when the deck has one. A USD target shown in EUR, or an EUR target shown in USD,
    /// converts by the deck's own rate from `overlap` (its cards priced in both). The target
    /// keeps its stored currency when there is no such rate: no `overlap`, too few cards priced
    /// in both, or TIX on either side. Nothing priced reads as the currency's zero.
    #[must_use]
    pub fn budget_total_line(
        &self,
        total: Option<f64>,
        currency: PriceCurrency,
        overlap: Option<&UsdEurOverlap>,
    ) -> String {
        let running = currency.format_amount(total.unwrap_or(0.0));
        let Some(target) = self.price_target else {
            return running;
        };
        let stored = self.currency();
        let shown = match overlap.and_then(|o| o.rate(stored, currency)) {
            Some(rate) => currency.format_amount(target * rate),
            None => stored.format_amount(target),
        };
        format!("{running} / {shown}")
    }
}

/// Whether the deck view shows its `Budget` section: the deck has a price target, or it has metrics, which carry the running prices.
#[must_use]
pub fn has_budget(profile: &DeckProfile, has_metrics: bool) -> bool {
    StatsProfile::from(profile).has_budget(has_metrics)
}

/// The number on the `Tags` section's badge: deck, oracle and other tags together. The section shows only when this is above zero.
#[must_use]
pub fn tag_count(profile: &DeckProfile) -> usize {
    StatsProfile::from(profile).tag_count()
}

/// Whether the deck can have stats once it loads: a card in it, or any command-zone card. While the deck loads, a skeleton stands in for the stats only when this holds.
#[must_use]
pub fn metrics_possible(profile: &DeckProfile) -> bool {
    profile.card_count > 0
        || profile.commander_id.is_some()
        || profile.partner_commander_id.is_some()
        || profile.background_id.is_some()
        || profile.signature_spell_id.is_some()
}

/// The public link to the deck `owner` shares as `deck_name` under `token`: `{APP_BASE}/<owner>/deck/<slug>/<token>`, from [`share_link::shared_deck_url`]. Debug builds point at the local web app, release builds at app.zwipe.net.
#[must_use]
pub fn share_link(owner: &str, deck_name: &str, token: Uuid) -> String {
    share_link::shared_deck_url(owner, deck_name, token)
}

/// The `Total price` row's value: the running total in `currency`, then ` / ` and the price target in its own stored currency when the deck has one.
///
/// A deck with nothing priced reads as the currency's zero, since the total is a sum. With no rate to convert by, the target reads its own stored figure, and a target with no stored currency reads as dollars; [`StatsProfile::budget_total_line`] converts it between USD and EUR.
#[must_use]
pub fn total_price_line(
    profile: &DeckProfile,
    total: Option<f64>,
    currency: PriceCurrency,
) -> String {
    StatsProfile::from(profile).total_price_line(total, currency)
}

/// What [`clone_name`] appends.
const CLONE_SUFFIX: &str = " (clone)";

/// The clone dialog's prefilled name: `{name} (clone)`, the name cut short when the whole would
/// pass [`deck_name::MAX_LENGTH`], so the prefill is a name Clone accepts.
#[must_use]
pub fn clone_name(deck_name: &str) -> String {
    let room = deck_name::MAX_LENGTH.saturating_sub(CLONE_SUFFIX.chars().count());
    let base: String = deck_name.trim().chars().take(room).collect();
    format!("{}{CLONE_SUFFIX}", base.trim_end())
}

/// An action on the deck view that went through, for its toast. Failures are not here: each client maps the error to its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// The deck was cloned under this name, as the user typed it, trimmed.
    Cloned(String),
    /// A share link was copied to the clipboard, after Share or Copy link.
    LinkCopied,
    /// Stop sharing disabled the link.
    LinkDisabled,
    /// Clear skips went through.
    SkipsCleared,
    /// A warning's fix set a card's quantity to this many.
    QuantitySet(i32),
    /// A warning's fix cleared the commander of a deck in this format: "Oathbreaker" where the format has a signature spell.
    CommanderCleared(Option<Format>),
    /// A warning's fix took the card out of the deck.
    CardRemoved,
}

impl Done {
    /// The toast to raise. Every one is info, up for [`QUICK`](crate::toast::QUICK).
    #[must_use]
    pub fn toast(&self) -> Toast {
        let text = match self {
            Self::Cloned(name) => format!("Cloned as \"{name}\""),
            Self::LinkCopied => "Share link copied".to_owned(),
            Self::LinkDisabled => "Link disabled".to_owned(),
            Self::SkipsCleared => "Skips cleared".to_owned(),
            Self::QuantitySet(quantity) => format!("Quantity set to {quantity}"),
            Self::CommanderCleared(format) => {
                format!("{} cleared", Slot::Commander.label(*format))
            }
            Self::CardRemoved => "Card removed".to_owned(),
        };
        let toast = Toast::quick(ToastKind::Info, text);
        match self {
            Self::Cloned(_) | Self::LinkCopied => toast.carried(),
            Self::LinkDisabled
            | Self::SkipsCleared
            | Self::QuantitySet(_)
            | Self::CommanderCleared(_)
            | Self::CardRemoved => toast,
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::deck::deck_name::MAX_LENGTH;
    use zwipe_core::domain::deck::{DeckName, DeckOtherTag};
    use zwipe_core::domain::site::APP_BASE;

    use super::*;

    #[test]
    fn the_view_reads_and_writes_cards_and_profile_and_nothing_else() {
        for view in DeckView::ALL {
            assert_eq!(view.to_string().parse::<DeckView>(), Ok(view), "{view:?}");
        }
        assert_eq!(DeckView::Cards.to_string(), "cards");
        assert_eq!(DeckView::Profile.to_string(), "profile");
        assert!("stats".parse::<DeckView>().is_err());
        assert!("".parse::<DeckView>().is_err());
    }

    #[test]
    fn a_route_opens_the_cards_unless_it_names_the_profile() {
        assert_eq!(DeckView::of_route(None), DeckView::Cards);
        assert_eq!(DeckView::of_route(Some(DeckView::Cards)), DeckView::Cards);
        assert_eq!(
            DeckView::of_route(Some(DeckView::Profile)),
            DeckView::Profile
        );
    }

    #[test]
    fn the_switch_reads_cards_then_profile() {
        let labels: Vec<&str> = DeckView::ALL.iter().map(|v| v.label()).collect();
        assert_eq!(labels, ["Cards", "Profile"]);
    }
    use crate::test_support::deck_profile;
    use crate::toast::QUICK;

    #[test]
    fn budget_shows_for_a_target_or_metrics() {
        let mut profile = deck_profile("Budget");
        assert!(!has_budget(&profile, false));
        assert!(has_budget(&profile, true));
        profile.price_target = Some(50.0);
        assert!(has_budget(&profile, false));
    }

    #[test]
    fn the_tag_badge_counts_all_three_lists() {
        let mut profile = deck_profile("Tags");
        assert_eq!(tag_count(&profile), 0);
        profile.tags = vec!["burn".to_owned(), "aggro".to_owned()];
        profile.oracle_tags = vec!["ramp".to_owned()];
        profile.other_tags = vec![DeckOtherTag::Jank];
        assert_eq!(tag_count(&profile), 4);
    }

    #[test]
    fn metrics_are_possible_with_a_card_or_any_command_zone_card() {
        let profile = deck_profile("Empty");
        assert!(!metrics_possible(&profile));

        let mut cards = profile.clone();
        cards.card_count = 1;
        assert!(metrics_possible(&cards));

        let id = Some(Uuid::new_v4());
        let mut commander = profile.clone();
        commander.commander_id = id;
        let mut partner = profile.clone();
        partner.partner_commander_id = id;
        let mut background = profile.clone();
        background.background_id = id;
        let mut spell = profile;
        spell.signature_spell_id = id;
        for slot in [commander, partner, background, spell] {
            assert!(metrics_possible(&slot), "{slot:?}");
        }
    }

    #[test]
    fn the_target_keeps_its_own_currency() {
        let mut profile = deck_profile("Budget");
        assert_eq!(
            total_price_line(&profile, None, PriceCurrency::Eur),
            "\u{20ac}0.00"
        );
        profile.price_target = Some(100.0);
        assert_eq!(
            total_price_line(&profile, Some(12.5), PriceCurrency::Eur),
            "\u{20ac}12.50 / $100.00"
        );
        profile.price_target_currency = Some(PriceCurrency::Tix);
        assert_eq!(
            total_price_line(&profile, Some(3.0), PriceCurrency::Usd),
            "$3.00 / 100.00 TIX"
        );
    }

    /// A deck whose `cards` cards priced in both read $100 and 90 euros together.
    fn overlap(cards: usize) -> UsdEurOverlap {
        UsdEurOverlap {
            cards,
            usd: 100.0,
            eur: 90.0,
        }
    }

    /// A Budget profile with a target of `target` in `currency`.
    fn budget(target: f64, currency: PriceCurrency) -> StatsProfile {
        let mut profile = deck_profile("Budget");
        profile.price_target = Some(target);
        profile.price_target_currency = Some(currency);
        StatsProfile::from(&profile)
    }

    #[test]
    fn a_usd_target_shown_in_eur_converts_by_the_deck_s_rate() {
        let line = budget(300.0, PriceCurrency::Usd).budget_total_line(
            Some(226.27),
            PriceCurrency::Eur,
            Some(&overlap(5)),
        );
        assert_eq!(line, "\u{20ac}226.27 / \u{20ac}270.00");
    }

    #[test]
    fn an_eur_target_shown_in_usd_converts_by_the_deck_s_rate() {
        let line = budget(150.0, PriceCurrency::Eur).budget_total_line(
            Some(150.0),
            PriceCurrency::Usd,
            Some(&overlap(8)),
        );
        assert_eq!(line, "$150.00 / $166.67");
    }

    #[test]
    fn the_target_in_the_shown_currency_reads_as_stored() {
        let line = budget(300.0, PriceCurrency::Usd).budget_total_line(
            Some(12.5),
            PriceCurrency::Usd,
            Some(&overlap(8)),
        );
        assert_eq!(line, "$12.50 / $300.00");
    }

    #[test]
    fn tix_never_converts_either_way() {
        let usd_in_tix = budget(300.0, PriceCurrency::Usd).budget_total_line(
            Some(3.0),
            PriceCurrency::Tix,
            Some(&overlap(8)),
        );
        assert_eq!(usd_in_tix, "3.00 TIX / $300.00");
        let tix_in_usd = budget(50.0, PriceCurrency::Tix).budget_total_line(
            Some(310.44),
            PriceCurrency::Usd,
            Some(&overlap(8)),
        );
        assert_eq!(tix_in_usd, "$310.44 / 50.00 TIX");
        let tix_in_eur = budget(50.0, PriceCurrency::Tix).budget_total_line(
            Some(1.0),
            PriceCurrency::Eur,
            Some(&overlap(8)),
        );
        assert_eq!(tix_in_eur, "\u{20ac}1.00 / 50.00 TIX");
    }

    #[test]
    fn under_five_cards_priced_in_both_keeps_the_target_in_its_own_currency() {
        let profile = budget(300.0, PriceCurrency::Usd);
        assert_eq!(
            profile.budget_total_line(Some(1.0), PriceCurrency::Eur, Some(&overlap(4))),
            "\u{20ac}1.00 / $300.00"
        );
        assert_eq!(
            profile.budget_total_line(Some(1.0), PriceCurrency::Eur, None),
            "\u{20ac}1.00 / $300.00"
        );
    }

    #[test]
    fn budget_opens_in_the_deck_s_own_currency_else_usd() {
        let mut profile = deck_profile("Budget");
        assert_eq!(StatsProfile::from(&profile).currency(), PriceCurrency::Usd);
        profile.price_target_currency = Some(PriceCurrency::Eur);
        assert_eq!(StatsProfile::from(&profile).currency(), PriceCurrency::Eur);
    }

    #[test]
    fn the_share_link_names_the_owner_and_the_deck_then_the_token() {
        let token = Uuid::nil();
        assert_eq!(
            share_link("scotty", "Elves Go Wide", token),
            format!("{APP_BASE}/scotty/deck/elves-go-wide/00000000-0000-0000-0000-000000000000")
        );
    }

    #[test]
    fn the_clone_prefill_appends_clone() {
        assert_eq!(clone_name("Elves"), "Elves (clone)");
    }

    /// A name near the limit is cut so the prefill is still a name Clone accepts.
    #[test]
    fn the_clone_prefill_fits_the_name_limit() {
        for len in [MAX_LENGTH - 8, MAX_LENGTH - 7, MAX_LENGTH] {
            let name = "é".repeat(len);
            let prefill = clone_name(&name);
            assert!(prefill.ends_with(" (clone)"), "{prefill}");
            assert!(DeckName::new(&*prefill).is_ok(), "{len}: {prefill}");
        }
        let spaced = format!("{} Elves", "x".repeat(55));
        assert_eq!(
            clone_name(&spaced),
            format!("{} (clone)", "x".repeat(55)),
            "the cut drops a trailing space"
        );
    }

    #[test]
    fn each_toast_has_the_apps_words_kind_and_band() {
        let cases = [
            (
                Done::Cloned("Elves (clone)".to_owned()),
                "Cloned as \"Elves (clone)\"",
            ),
            (Done::LinkCopied, "Share link copied"),
            (Done::LinkDisabled, "Link disabled"),
            (Done::SkipsCleared, "Skips cleared"),
            (Done::QuantitySet(1), "Quantity set to 1"),
            (
                Done::CommanderCleared(Some(Format::Commander)),
                "Commander cleared",
            ),
            (Done::CommanderCleared(None), "Commander cleared"),
            (
                Done::CommanderCleared(Some(Format::Oathbreaker)),
                "Oathbreaker cleared",
            ),
            (Done::CardRemoved, "Card removed"),
        ];
        for (done, text) in cases {
            let toast = Toast::new(ToastKind::Info, text, QUICK);
            let carries = matches!(done, Done::Cloned(_) | Done::LinkCopied);
            assert_eq!(
                done.toast(),
                if carries { toast.carried() } else { toast },
                "{done:?}"
            );
        }
    }
}
