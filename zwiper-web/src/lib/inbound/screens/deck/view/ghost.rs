//! The deck page while the deck loads, in the loaded page's own elements:
//! on a wide window the head, the controls, the bands, the folded stats and
//! the foot; on the phone the Profile list, Budget, the shut sections and
//! the foot. Nothing in them works.

use components::featured_strip::FeaturedStrip;
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck_cards::stacks::CardsView;

use crate::inbound::chrome::ghost::{
    GhostActionRow, GhostChip, GhostChipRow, GhostFold, GhostIconButton, GhostInfoRow, GhostList,
    GhostSection, GhostText, GhostWords,
};

/// The phone head's name ghost, in characters: a typical deck name, which fits one line.
const PHONE_TITLE_CHARS: u16 = 10;

/// Ghost rows in each band, the Commander band's one then a full group.
const BAND_ROWS: [usize; 2] = [1, 5];

/// The featured cards' ghosts, each its name and role chips' widths: the commander and the MVP
/// a commander deck shows, so on a phone they share the row at the size loaded cards take.
const FEATURED_GHOSTS: [(u8, u8); 2] = [(15, 9), (13, 3)];

/// The head: the deck name's words over the facts as tinted chips, the commander's at a
/// commander name's width, then the featured cards with their name and role chips. The icons sit
/// in the dock. On a `phone` the name is one line, as a typical deck name loads, and the featured
/// cards are the strip's own ghost under the head, one card at the strip's height, which holds
/// one row however many cards the deck features.
#[component]
pub fn DeckHeadGhost(phone: bool) -> Element {
    let title_chars = if phone { PHONE_TITLE_CHARS } else { 24 };
    rsx! {
        div { class: "deck-head",
            div { class: "deck-head-text",
                div { class: "deck-head-title-row",
                    div { class: "deck-head-title", GhostWords { chars: title_chars } }
                }
                div { class: "deck-head-meta",
                    for (i, (tone, chars)) in [("p5", 8), ("p3", 9), ("p3", 24), ("money", 7)].into_iter().enumerate() {
                        span { key: "{i}", class: "stat-chip stat-chip-{tone} web-ghost-chip", GhostText { chars } }
                    }
                }
            }
            if !phone {
                div { class: "deck-head-featured",
                for (i, (name, role)) in FEATURED_GHOSTS.into_iter().enumerate() {
                    div { key: "{i}", class: "deck-head-card",
                        div { class: "deck-head-card-image",
                            div { class: "skeleton-bar web-ghost-card" }
                        }
                        div { class: "deck-head-card-chips",
                            span { class: "stat-chip deck-head-card-name web-ghost-chip", GhostText { chars: name } }
                            span { class: "stat-chip deck-head-card-role-zone web-ghost-chip", GhostText { chars: role } }
                        }
                    }
                }
                }
            }
        }
        if phone {
            FeaturedStrip { cards: Vec::new(), loaded: false, ghost: true, on_tap: move |_: Card| {} }
        }
    }
}

/// The controls: Quick add, View with `view` selected, Group by, Boards, then
/// Show with the fold-all button.
#[component]
pub fn DeckControlsGhost(view: CardsView) -> Element {
    let view_selected = usize::from(view == CardsView::Stacks);
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label web-ghost-chip", GhostText { chars: 9 } }
            div {
                class: "input-clear-wrap web-ghost-field",
                // An empty field ghosts empty; the space keeps a typed field's height.
                div {
                    class: "input input-compact input-placeholder",
                    style: "line-height: normal;",
                    "\u{a0}"
                }
            }
        }
        GhostChipRow { label: 4, chips: vec![4, 6], selected: view_selected, class: "deck-view-switch" }
        GhostChipRow { label: 8, chips: vec![4, 10, 5, 9], selected: 0 }
        GhostChipRow { label: 6, chips: vec![4, 5, 4], selected: 0 }
        GhostChipRow { label: 4, chips: vec![12, 3], selected: 1, trailing: rsx! { GhostIconButton {} } }
    }
}

/// The bands: a group's fold with its card rows.
#[component]
pub fn DeckBandsGhost() -> Element {
    rsx! {
        for (i, rows) in BAND_ROWS.into_iter().enumerate() {
            GhostFold { key: "{i}", chars: 12, hint: false,
                div { class: "deck-band-rows",
                    for r in 0..rows {
                        div { key: "{r}", class: "skeleton-card-row web-ghost-card-row",
                            div { class: "skeleton-bar skeleton-card-thumb" }
                            div { class: "skeleton-bar skeleton-card-bar-row" }
                        }
                    }
                }
            }
        }
    }
}

/// The currency chips in Budget's header.
#[component]
fn CurrencyGhost() -> Element {
    rsx! {
        div { class: "chip-row", style: "margin-bottom:0;",
            for i in 0..3 {
                GhostChip { key: "{i}", chars: 3, selected: i == 0 }
            }
        }
    }
}

/// The stats, shut: Budget with its currency chips, Distributions, Mana
/// and Draw odds with its `?`.
#[component]
pub fn DeckStatsGhost() -> Element {
    rsx! {
        GhostFold { chars: 6, folded: true, accessory: rsx! { CurrencyGhost {} } }
        for (i, chars) in [13u8, 4, 9].into_iter().enumerate() {
            GhostFold { key: "{i}", chars, hint: i == 2, folded: true }
        }
    }
}

/// The wide page's Profile while the deck loads: its title, then Name, Cards, Format and
/// Commander as ghost rows, a Commander deck's four, open or shut as the loaded Profile is.
#[component]
pub fn DeckProfileGhost(folded: bool) -> Element {
    rsx! {
        GhostFold { chars: 7, hint: false, folded,
            div { class: "deck-stat-body",
                GhostInfoRow { label: 4, value: 12 }
                GhostInfoRow { label: 5, value: 2 }
                GhostInfoRow { label: 6, value: 9 }
                GhostInfoRow { label: 9, value: 16 }
            }
        }
    }
}

/// The Data list: Import and Export, a button each.
#[component]
fn DataGhost() -> Element {
    rsx! {
        GhostList { chars: 4,
            GhostActionRow { label: 12, button: 6 }
            GhostActionRow { label: 12, button: 6 }
        }
    }
}

/// The Danger zone list: Clear skips and Delete deck, a button each.
#[component]
fn DangerGhost() -> Element {
    rsx! {
        GhostList { chars: 11, class: "danger-zone",
            GhostActionRow { label: 11, button: 5 }
            GhostActionRow { label: 11, button: 6 }
        }
    }
}

/// The wide page's foot: Data in the left column, the Danger zone beside it.
#[component]
pub fn DeckFootGhost() -> Element {
    rsx! {
        div { class: "web-column", DataGhost {} }
        DangerGhost {}
    }
}

/// The phone's stats while the deck's cards load: Distributions, Mana and
/// Draw odds, shut.
#[component]
pub fn StatsSectionsGhost() -> Element {
    rsx! {
        for (i, chars) in [13u8, 4, 9].into_iter().enumerate() {
            GhostSection { key: "{i}", chars, open: false, hint: false }
        }
    }
}

/// The phone's page while the deck loads: Profile with its four rows (name,
/// cards, format, then a commander's two-line name), Budget open with its
/// currency chips and Buy row, the shut stats, then Data and the Danger
/// zone.
#[component]
pub fn DeckViewGhost() -> Element {
    rsx! {
        div { class: "content-enter web-deck-view",
            GhostList { chars: 7,
                GhostInfoRow { label: 4, value: 11 }
                GhostInfoRow { label: 5, value: 2 }
                GhostInfoRow { label: 6, value: 9 }
                div { class: "settings-row",
                    span { class: "settings-row-label", GhostText { chars: 9 } }
                    span { class: "info-row-value", GhostWords { chars: 24 } }
                }
            }
            GhostSection {
                chars: 6,
                open: true,
                accessory: rsx! { CurrencyGhost {} },
                div { style: "display:flex;flex-direction:column;",
                    GhostInfoRow { label: 11, value: 7 }
                    GhostInfoRow { label: 18, value: 6 }
                }
            }
            StatsSectionsGhost {}
            DataGhost {}
            DangerGhost {}
        }
    }
}

#[cfg(test)]
mod head_tests {
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    /// Renders `app` once.
    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_phone_head_ghosts_one_name_line_and_the_strip_under_it() {
        let html = render(|| rsx! { DeckHeadGhost { phone: true } });
        assert!(
            !html.contains("deck-head-featured"),
            "no wide featured row: {html}"
        );
        let head_end = html.find(r#"<section class="deck-featured""#);
        assert!(
            head_end.is_some_and(|at| html
                .get(..at)
                .is_some_and(|head| head.contains("deck-head-meta"))),
            "the strip's ghost follows the head, as the loaded strip does: {html}"
        );
        assert_eq!(
            html.matches("deck-featured-card").count(),
            1,
            "one card at the strip's height: {html}"
        );
    }

    #[test]
    fn the_wide_head_ghosts_its_featured_row_inside_the_head() {
        let html = render(|| rsx! { DeckHeadGhost { phone: false } });
        assert!(html.contains("deck-head-featured"), "{html}");
        assert!(!html.contains("deck-featured-row"), "{html}");
    }
}
