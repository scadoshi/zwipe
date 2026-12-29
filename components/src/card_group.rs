//! A group head's parts: its title words, the level of its heading, and the group's price and
//! cart.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_ui::buy::{group_cards, group_price};
use zwipe_ui::deck::type_symbol::TypeSymbol;
use zwipe_ui::deck_cards::keys::RowInfo;

use crate::type_icon::TypeIcon;
use crate::{CartButton, CopyFinishes, GroupBuy, IdentityPips};

/// The level a group's heading takes in the page's outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeadingLevel {
    /// A group of the page, an `h2`.
    #[default]
    Group,
    /// A group inside one, such as a card's stats fold, an `h3`.
    Sub,
}

/// `title` split into its name and the count in a trailing `" (N)"`, when it has one.
#[must_use]
pub fn split_count(title: &str) -> (&str, Option<&str>) {
    title
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once('('))
        .filter(|(name, count)| {
            (name.is_empty() || name.ends_with(' '))
                && !count.is_empty()
                && count.chars().all(|c| c.is_ascii_digit())
        })
        .map_or((title, None), |(name, count)| {
            (name.trim_end(), Some(count))
        })
}

/// A group header's words: the disclosure arrow, the `pips` for a color group or the `type_icon`
/// for a card type's, the name, then the count small and muted. The count is `count` when given, else the one `title` ends with.
#[component]
pub fn GroupTitle(
    title: String,
    #[props(default)] pips: Option<Vec<Color>>,
    #[props(default)] type_icon: Option<TypeSymbol>,
    #[props(default)] count: Option<usize>,
) -> Element {
    let (name, counted) = split_count(&title);
    let count = count
        .map(|count| count.to_string())
        .or_else(|| counted.map(str::to_owned));
    rsx! {
        crate::FoldCaret {}
        if let Some(pips) = pips.filter(|p| !p.is_empty()) {
            IdentityPips { colors: pips }
        }
        if let Some(symbol) = type_icon {
            TypeIcon { symbol }
        }
        if !name.is_empty() {
            span { class: "card-group-label", "{name}" }
        }
        if let Some(count) = count {
            span { class: "group-count", "{count}" }
        }
    }
}

/// Where a [`group_tail`] sits, which sets its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailPlace {
    /// Under a List group's title ([`crate::GroupFold`]), as `.card-group-tail`.
    List,
    /// At the end of a stack's header chip, as `.deck-stack-tail`.
    Stack,
}

impl TailPlace {
    /// The tail's class here.
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::List => "card-group-tail",
            Self::Stack => "deck-stack-tail",
        }
    }
}

/// A group's total price in `currency` and its cart, which opens `group_buy` on the group's
/// cards under `title`. `None` for a group with neither, such as the tokens, so the host draws
/// its header without a tail.
#[must_use]
pub fn group_tail(
    place: TailPlace,
    title: String,
    rows: Vec<RowInfo>,
    currency: PriceCurrency,
    group_buy: GroupBuy,
) -> Option<Element> {
    let copies = try_consume_context::<CopyFinishes>();
    let price = group_price(&rows, currency, |card| {
        CopyFinishes::finish_of(copies, card)
    });
    let buyable = !group_cards(&rows).is_empty();
    (price.is_some() || buyable).then(|| {
        rsx! {
            span { class: place.class(),
                if let Some(p) = price {
                    span { class: "stat-chip stat-chip-money", "{p}" }
                }
                if buyable {
                    CartButton { onclick: move |_| group_buy.offer(&title, &rows) }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GroupFold;

    /// A group header rendered once, with a cart in its tail or none.
    fn group_html(with_tail: bool) -> String {
        fn tailed() -> Element {
            rsx! {
                GroupFold {
                    title: "Creatures (2)".to_owned(),
                    open: true,
                    on_toggle: move |()| {},
                    accessory: rsx! {
                        span { class: "card-group-tail",
                            CartButton { onclick: move |_| {} }
                        }
                    },
                    "rows"
                }
            }
        }
        fn plain() -> Element {
            rsx! {
                GroupFold { title: "Creatures (2)".to_owned(), open: true, on_toggle: move |()| {}, "rows" }
            }
        }
        let mut dom = VirtualDom::new(if with_tail { tailed } else { plain });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_group_folds_only_from_its_heading() {
        let html = group_html(true);
        let (header, _) = html.split_once("deck-fold-body").unwrap();
        let (_, heading) = header.split_once(r#"<h2 class="group-heading">"#).unwrap();
        let (heading, rest) = heading.split_once("</h2>").unwrap();
        assert!(heading.contains(r#"class="deck-fold-toggle""#), "{heading}");
        assert!(heading.contains(">Creatures<"), "the name: {heading}");
        assert!(
            heading.contains(r#"class="group-count">2<"#),
            "the count muted: {heading}"
        );
        assert!(
            !heading.contains("cart-button"),
            "the cart never folds: {heading}"
        );
        assert!(
            rest.contains("cart-button"),
            "the cart follows the heading: {rest}"
        );
        assert_eq!(header.matches(r#"role="button""#).count(), 1, "{header}");
    }

    #[test]
    fn a_group_without_a_cart_has_the_same_heading() {
        let html = group_html(false);
        assert!(html.contains(r#"<h2 class="group-heading">"#), "{html}");
        assert!(html.contains(r#"class="deck-fold-toggle""#), "{html}");
    }

    #[test]
    fn a_trailing_count_splits_from_the_name() {
        assert_eq!(split_count("Creatures (17)"), ("Creatures", Some("17")));
        assert_eq!(split_count("(3)"), ("", Some("3")));
        assert_eq!(split_count("Lands"), ("Lands", None));
        assert_eq!(split_count("Ponder (Alt)"), ("Ponder (Alt)", None));
        assert_eq!(split_count("Odd ()"), ("Odd ()", None));
    }
}
