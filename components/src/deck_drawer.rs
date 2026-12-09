//! The swipe screens' Deck drawer body, for Add and Remove on the web and in the app: the title
//! with its verb, the targets, the command zone, then the deck page's Mana curve, Colors, Types
//! and Card roles charts. The host places it: a fixed drawer at the left on a wide window, a
//! drawer the dock's count opens narrower.

use dioxus::prelude::*;
use zwipe_ui::colors::ColorCounts;
use zwipe_ui::deck::drawer::{DeckDrawer, ZoneCard};

use crate::deck_stats::{StatTopic, charted, hint};
use crate::{
    ColorChart, DeckCharts, DrawerEdge, DrawerSheet, GhostText, ManaCurve, SheetDim, Skeleton,
    SkeletonBar,
};

/// Which heading the drawer's title is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DrawerHeading {
    /// The page's one h1, where the drawer stands beside the card.
    #[default]
    Page,
    /// An h2 under the page's own h1, where the drawer opens over the page.
    Sheet,
}

/// The drawer's body for `drawer`, its title as `heading`.
#[component]
pub fn DeckDrawerBody(drawer: DeckDrawer, #[props(default)] heading: DrawerHeading) -> Element {
    let DeckDrawer {
        verb,
        name,
        targets,
        zone,
        metrics,
    } = drawer;
    let charts = charted(Some(&metrics));
    rsx! {
        div { class: "deck-drawer-body",
            match heading {
                DrawerHeading::Page => rsx! {
                    h1 { class: "deck-drawer-title",
                        span { class: "deck-drawer-verb", "{verb.words()} " }
                        "{name}"
                    }
                },
                DrawerHeading::Sheet => rsx! {
                    h2 { class: "deck-drawer-title",
                        span { class: "deck-drawer-verb", "{verb.words()} " }
                        "{name}"
                    }
                },
            }
            div { class: "chip-row deck-drawer-targets",
                for target in targets {
                    span { key: "{target}", class: "stat-chip", "{target}" }
                }
            }
            for row in zone {
                ZoneRow { key: "{row.card.scryfall_data.id}", row }
            }
            if let Some(m) = charts {
                ManaCurve { mana_curve_bars: m.mana_curve_bars(), hint: hint(StatTopic::ManaCurve) }
                ColorChart { bars: ColorCounts::from(&m).bars(), hint: hint(StatTopic::ColorChart) }
                DeckCharts {
                    type_bars: m.type_bars(),
                    category_bars: m.card_role_bars(),
                    type_hint: hint(StatTopic::TypeChart),
                    role_hint: hint(StatTopic::RoleChart),
                }
            }
        }
    }
}

/// The Deck drawer where it doesn't fit beside the card: a drawer from the left at every width
/// that the dock's count opens, with the page in view on a wide window. `drawer` is `None`
/// until the deck is in.
#[component]
pub fn DeckDrawerSheet(open: Signal<bool>, drawer: Option<DeckDrawer>) -> Element {
    let mut close = open;
    rsx! {
        DrawerSheet {
            open,
            on_close: move |()| close.set(false),
            class: "deck-drawer-sheet",
            every_width: true,
            edge: DrawerEdge::Left,
            dim: SheetDim::Phone,
            if let Some(drawer) = drawer {
                DeckDrawerBody { drawer, heading: DrawerHeading::Sheet }
            } else {
                DeckDrawerGhost {}
            }
        }
    }
}

/// A command zone card: its square art, its name and its role.
#[component]
fn ZoneRow(row: ZoneCard) -> Element {
    let ZoneCard { card, role } = row;
    let data = &card.scryfall_data;
    rsx! {
        div { class: "deck-drawer-zone",
            if let Some(art) = data.face_art_crop_url(0) {
                img { class: "deck-drawer-art", src: "{art}", alt: "" }
            } else {
                SkeletonBar { class: "deck-drawer-art" }
            }
            span { class: "deck-drawer-zone-name", "{data.name}" }
            span { class: "stat-chip", "{role}" }
        }
    }
}

/// The drawer while the deck loads: the title, the targets and one command zone row as shapes.
#[component]
pub fn DeckDrawerGhost() -> Element {
    rsx! {
        Skeleton { label: "Loading the deck", class: "deck-drawer-body",
            h1 { class: "deck-drawer-title", GhostText { chars: 24 } }
            div { class: "chip-row deck-drawer-targets",
                for chars in [12u16, 10, 7] {
                    span { key: "{chars}", class: "stat-chip ghost-box", GhostText { chars } }
                }
            }
            div { class: "deck-drawer-zone",
                SkeletonBar { class: "deck-drawer-art" }
                span { class: "deck-drawer-zone-name", GhostText { chars: 18 } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;
    use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
    use zwipe_ui::deck::drawer::Verb;

    use super::*;

    fn render(drawer: DeckDrawer) -> String {
        fn app(drawer: DeckDrawer) -> Element {
            rsx! { DeckDrawerBody { drawer } }
        }
        let mut dom = VirtualDom::new_with_props(app, drawer);
        dom.rebuild(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_title_leads_with_its_verb_then_the_targets() {
        let html = render(DeckDrawer {
            verb: Verb::RemoveFrom,
            name: "Ragavan 6".to_owned(),
            targets: vec!["47/100 cards".to_owned(), "$117.96".to_owned()],
            zone: Vec::new(),
            metrics: DeckMetrics::from_entries(&[]),
        });
        let title = html.find("<h1").expect("one h1");
        let verb = html.find(">Remove from <").expect("the verb");
        let name = html.find("Ragavan 6").expect("the name");
        let cards = html.find(">47/100 cards<").expect("the targets");
        assert!(title < verb && verb < name && name < cards, "{html}");
        assert!(
            !html.contains("Mana curve"),
            "an empty deck draws no charts: {html}"
        );
    }

    #[test]
    fn over_the_page_the_title_is_an_h2() {
        fn app() -> Element {
            let drawer = DeckDrawer {
                verb: Verb::AddTo,
                name: "Pile".to_owned(),
                targets: Vec::new(),
                zone: Vec::new(),
                metrics: DeckMetrics::from_entries(&[]),
            };
            rsx! { DeckDrawerBody { drawer, heading: DrawerHeading::Sheet } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"<h2 class="deck-drawer-title""#), "{html}");
        assert!(!html.contains("<h1"), "{html}");
    }
}
