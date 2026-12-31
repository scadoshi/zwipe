//! The swipe screens' Deck drawer, for Add and Remove on the web and in the app: the title with
//! its verb, the targets, the command zone, then the deck page's Mana curve, Colors, Types and
//! Card roles charts. On a wide window it stands at the left beside the card; narrower, the
//! dock's [`DeckOpener`] opens it as a [`DeckDrawerSheet`].

use std::cell::Cell;
use std::rc::Rc;

use dioxus::prelude::*;
use zwipe_ui::colors::ColorCounts;
use zwipe_ui::deck::drawer::{DeckDrawer, ZoneCard};
use zwipe_ui::deck::type_symbol::TypeSymbol;
use zwipe_ui::deck_signals::DeckFill;
use zwipe_ui::screens::deck_cards::LOAD_FAILED;

use crate::deck_colors::DeckColorsGhost;
use crate::deck_entry::count_class;
use crate::deck_stats::{StatTopic, average_pt, charted, hint};
use crate::icons::DockIcon;
use crate::{
    DeckColors, DockCountGhost, DrawerEdge, DrawerSheet, GhostText, LoadFailed, ManaCurve,
    RoleOdds, ScreenHintButton, SheetDim, Skeleton, SkeletonBar, TypesLine, use_overlay_back,
};

/// A bar chart: the opener's icon where the deck has no count to show.
pub(crate) const DECK_CHART: &str = "M9.7 20V5Q9.7 4.4 10.3 4.4H13.7Q14.3 4.4 14.3 5V20Q14.3 20.6 13.7 20.6H10.3Q9.7 20.6 9.7 20ZM16 20V9Q16 8.4 16.6 8.4H20Q20.6 8.4 20.6 9V20Q20.6 20.6 20 20.6H16.6Q16 20.6 16 20ZM3.4 20V12Q3.4 11.4 4 11.4H7.4Q8 11.4 8 12V20Q8 20.6 7.4 20.6H4Q3.4 20.6 3.4 20Z";

/// The opener's name, and the drawer's title while it has no deck to name.
const DECK: &str = "Deck";

/// The drawer's body for `drawer`. `titled` puts the title in as the page's h1, where the drawer
/// stands beside the card; over the page the sheet's own title bar carries it. A page with an h1
/// of its own, such as a demo embedded in it, clears `page_title` and the title is an h2.
/// `count` follows the name in the muted color, as a place in a list such as 1/5.
#[component]
pub fn DeckDrawerBody(
    drawer: DeckDrawer,
    #[props(default = true)] titled: bool,
    #[props(default = true)] page_title: bool,
    #[props(default)] count: Option<String>,
) -> Element {
    let charts = charted(Some(&drawer.metrics));
    let DeckDrawer {
        verb,
        name,
        targets,
        off_size,
        zone,
        ..
    } = &drawer;
    rsx! {
        div { class: "deck-drawer-body",
            if titled {
                // The head a swipe panel pins: the title, its `?` and the targets.
                div { class: "deck-drawer-head",
                    div { class: "with-hint",
                        if page_title {
                            h1 { class: "deck-drawer-title",
                                span { class: "deck-drawer-verb", "{verb.words()} " }
                                "{name}"
                                if let Some(count) = count.as_deref() {
                                    span { class: "title-count", " {count}" }
                                }
                            }
                        } else {
                            h2 { class: "deck-drawer-title",
                                span { class: "deck-drawer-verb", "{verb.words()} " }
                                "{name}"
                                if let Some(count) = count.as_deref() {
                                    span { class: "title-count", " {count}" }
                                }
                            }
                        }
                        ScreenHintButton {}
                    }
                    DrawerTargets { targets: targets.clone(), off_size: *off_size }
                }
            } else {
                DrawerTargets { targets: targets.clone(), off_size: *off_size }
            }
            for row in zone.iter().cloned() {
                ZoneRow { key: "{row.card.scryfall_data.id}", row }
            }
            if let Some(m) = charts {
                ManaCurve {
                    mana_curve_bars: m.mana_curve_bars(),
                    average: m.avg_cmc,
                    hint: hint(StatTopic::ManaCurve),
                }
                DeckColors {
                    counts: ColorCounts::from(&m),
                    balance: m.mana_balance_rows(),
                    hint: hint(StatTopic::ColorChart),
                }
                TypesLine {
                    counts: TypeSymbol::counts(&m),
                    hint: hint(StatTopic::TypeChart),
                    aside: average_pt(&m),
                }
                RoleOdds { hint: hint(StatTopic::RoleChart), metrics: m }
            }
        }
    }
}

/// The deck's targets as read-only chips: the card count as the deck page shows it, the lands in
/// plain gray, the price last, in the money green.
#[component]
fn DrawerTargets(targets: Vec<String>, off_size: bool) -> Element {
    let price = targets.len().saturating_sub(1);
    rsx! {
        div { class: "chip-row deck-drawer-targets",
            for (i , target) in targets.into_iter().enumerate() {
                span { key: "{target}", class: target_class(i, price, off_size), "{target}" }
            }
        }
    }
}

/// The class of the target chip at `index`, where the one at `price` is the price.
fn target_class(index: usize, price: usize, off_size: bool) -> &'static str {
    if index == price {
        "stat-chip stat-chip-money"
    } else if index == 0 {
        count_class(off_size)
    } else {
        "stat-chip stat-chip-muted"
    }
}

/// The Deck drawer where it doesn't fit beside the card: a drawer from the left over the gray
/// blurred page, titled with the verb and the deck's name, that the dock's [`DeckOpener`] opens.
/// `on_retry` is set when the deck failed to load: the drawer says so with a Retry that calls it,
/// and holds the deck's shapes while that load runs. Nothing before then until the deck is in.
#[component]
pub fn DeckDrawerSheet(
    open: Signal<bool>,
    drawer: ReadSignal<Option<DeckDrawer>>,
    #[props(default)] on_retry: Option<EventHandler<()>>,
) -> Element {
    let mut close = open;
    // Escape and the back gesture close it before they leave the screen.
    let layer = use_overlay_back(open);
    // A load that failed here keeps the drawer up while Retry runs.
    let failed = use_hook(|| Rc::new(Cell::new(false)));
    if on_retry.is_some() {
        failed.set(true);
    }
    let drawer = drawer();
    if drawer.is_none() && !failed.get() {
        return rsx! {};
    }
    rsx! {
        DrawerSheet {
            open,
            layer: layer(),
            title: drawer.as_ref().map_or_else(|| DECK.to_owned(), DeckDrawer::title),
            on_close: move |()| close.set(false),
            class: "deck-drawer-sheet",
            edge: DrawerEdge::Left,
            dim: SheetDim::Always,
            if let Some(drawer) = drawer {
                DeckDrawerBody { drawer, titled: false }
            } else if let Some(on_retry) = on_retry {
                LoadFailed { message: LOAD_FAILED, on_retry }
            } else {
                DeckDrawerGhost { titled: false }
            }
        }
    }
}

/// The dock's last item, after a divider, that opens the [`DeckDrawerSheet`] and stays lit while
/// it is open: the deck's count where its format has a fixed size, a bar chart where it has not,
/// and the count's ghost while the deck `loading`.
#[component]
pub fn DeckOpener(fill: Option<DeckFill>, loading: bool, open: Signal<bool>) -> Element {
    if loading {
        return rsx! { DockCountGhost {} };
    }
    let mut toggle = open;
    let lit = if open() { " action-dock-on" } else { "" };
    let (class, label) = match fill {
        Some(fill) => (" dock-count", format!("Deck, {}", fill.label())),
        None => ("", DECK.to_owned()),
    };
    rsx! {
        button {
            class: "action-dock-btn{class}{lit}",
            "aria-label": "{label}",
            "aria-haspopup": "dialog",
            "aria-expanded": "{open()}",
            onclick: move |_| toggle.toggle(),
            if let Some(fill) = fill {
                "{fill.label()}"
            } else {
                DockIcon { path: DECK_CHART }
            }
        }
    }
}

/// A command zone card: its square art where it has one, its name and its role.
#[component]
fn ZoneRow(row: ZoneCard) -> Element {
    let ZoneCard { card, role } = row;
    let data = &card.scryfall_data;
    rsx! {
        div { class: "deck-drawer-zone",
            if let Some(art) = data.face_art_crop_url(0) {
                img { class: "deck-drawer-art", src: "{art}", alt: "" }
            }
            span { class: "deck-drawer-zone-name", "{data.name}" }
            span { class: "stat-chip", "{role}" }
        }
    }
}

/// The left column while the deck loads: the title, the targets, one command zone row, the mana
/// curve and the color bars as shapes. `titled` is as [`DeckDrawerBody`]'s.
#[component]
pub fn DeckDrawerGhost(#[props(default = true)] titled: bool) -> Element {
    rsx! {
        Skeleton { label: "Loading the deck", class: "deck-drawer-body",
            div { class: "deck-drawer-head",
                if titled {
                    div { class: "deck-drawer-title", GhostText { chars: 24 } }
                }
                div { class: "chip-row deck-drawer-targets",
                    for (i, chars) in [12u16, 10, 7].into_iter().enumerate() {
                        span {
                            key: "{chars}",
                            class: "{target_class(i, /* price */ 2, /* off_size */ false)} ghost-box",
                            GhostText { chars }
                        }
                    }
                }
            }
            div { class: "deck-drawer-zone",
                SkeletonBar { class: "deck-drawer-art" }
                span { class: "deck-drawer-zone-name", GhostText { chars: 18 } }
            }
            div { class: "deck-drawer-curve-ghost",
                for (i, tall) in [20u8, 45, 70, 100, 60, 35, 25].into_iter().enumerate() {
                    span { key: "{i}", class: "skeleton-bar", style: "height: {tall}%" }
                }
            }
            div { class: "chart-block", DeckColorsGhost {} }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::Card;
    use zwipe_core::domain::deck::Format;
    use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
    use zwipe_ui::deck::drawer::Verb;

    use super::*;

    fn drawer(zone: Vec<ZoneCard>) -> DeckDrawer {
        DeckDrawer {
            verb: Verb::RemoveFrom,
            name: "Ragavan 6".to_owned(),
            targets: vec!["47/100 cards".to_owned(), "$117.96".to_owned()],
            off_size: true,
            fill: DeckFill::new(Some(Format::Commander), 47),
            zone,
            metrics: DeckMetrics::from_entries(&[]),
        }
    }

    fn zone_card(art: bool) -> ZoneCard {
        let json = include_str!("../../zwipe-ui/src/test_support/card.json");
        let mut card: Card = serde_json::from_str(json).expect("the fixture card parses");
        if !art {
            card.scryfall_data.image_uris = None;
            card.scryfall_data.card_faces = None;
        }
        ZoneCard {
            card,
            role: "Commander",
        }
    }

    fn render<P: Clone + 'static>(app: fn(P) -> Element, props: P) -> String {
        let mut dom = VirtualDom::new_with_props(app, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn body((drawer, titled): (DeckDrawer, bool)) -> Element {
        rsx! { DeckDrawerBody { drawer, titled } }
    }

    fn opener((fill, open): (Option<DeckFill>, bool)) -> Element {
        let open = use_signal(|| open);
        rsx! { DeckOpener { fill, loading: false, open } }
    }

    #[test]
    fn beside_the_card_the_title_is_the_page_s_h1_then_the_targets() {
        let html = render(body, (drawer(Vec::new()), true));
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
    fn the_card_count_is_marked_as_on_the_deck_page_and_the_lands_are_gray() {
        let mut deck = drawer(Vec::new());
        deck.targets.insert(1, "8/37 lands".to_owned());
        let short = render(body, (deck.clone(), true));
        for chip in [
            r#"<span class="stat-chip stat-chip-warning">47/100 cards<"#,
            r#"<span class="stat-chip stat-chip-muted">8/37 lands<"#,
            r#"<span class="stat-chip stat-chip-money">$117.96<"#,
        ] {
            assert!(short.contains(chip), "{chip}: {short}");
        }
        deck.off_size = false;
        let full = render(body, (deck, true));
        assert!(
            full.contains(r#"<span class="stat-chip">47/100 cards<"#),
            "{full}"
        );
    }

    #[test]
    fn over_the_page_the_body_leaves_the_title_to_the_sheet() {
        let html = render(body, (drawer(Vec::new()), false));
        assert!(!html.contains("<h1") && !html.contains("<h2"), "{html}");
        assert!(html.contains(">47/100 cards<"), "{html}");
    }

    #[test]
    fn a_zone_card_shows_its_art_and_one_without_art_shows_none() {
        let html = render(body, (drawer(vec![zone_card(true)]), true));
        assert!(html.contains(r#"class="deck-drawer-art""#), "{html}");
        assert!(html.contains(">Commander<"), "{html}");
        let bare = render(body, (drawer(vec![zone_card(false)]), true));
        assert!(!bare.contains("deck-drawer-art"), "no art, no slot: {bare}");
        assert!(!bare.contains("skeleton"), "nothing left loading: {bare}");
    }

    #[test]
    fn the_opener_is_the_count_or_a_chart_and_says_whether_it_is_open() {
        let fill = DeckFill::new(Some(Format::Commander), 47);
        let shut = render(opener, (fill, false));
        assert!(shut.contains(">47/100<"), "{shut}");
        assert!(shut.contains(r#"aria-expanded="false""#), "{shut}");
        assert!(!shut.contains("action-dock-on"), "{shut}");
        let open = render(opener, (None, true));
        assert!(open.contains(r#"aria-label="Deck""#), "{open}");
        assert!(open.contains(DECK_CHART), "the chart icon: {open}");
        assert!(open.contains(r#"aria-expanded="true""#), "{open}");
        assert!(open.contains("action-dock-on"), "{open}");
    }

    #[test]
    fn a_loading_opener_holds_the_count_s_place() {
        fn app(_: ()) -> Element {
            let open = use_signal(|| false);
            rsx! { DeckOpener { fill: None, loading: true, open } }
        }
        let html = render(app, ());
        assert!(
            html.contains("dock-count-ghost") && !html.contains("<button"),
            "{html}"
        );
    }

    #[test]
    fn the_sheet_is_titled_with_the_verb_and_name_and_waits_for_the_deck() {
        fn app(loaded: bool) -> Element {
            let open = use_signal(|| true);
            let drawer = use_signal(move || loaded.then(|| super::tests::drawer(Vec::new())));
            rsx! { DeckDrawerSheet { open, drawer } }
        }
        let html = render(app, true);
        assert!(
            html.contains(r#"aria-label="Remove from Ragavan 6""#),
            "{html}"
        );
        assert!(
            html.contains(r#"aria-modal="true""#),
            "dims at every width: {html}"
        );
        assert!(!html.contains("<h1"), "the page keeps its own h1: {html}");
        assert_eq!(render(app, false), "", "nothing before the deck is in");
    }

    #[test]
    fn the_sheet_offers_retry_when_the_deck_failed() {
        let html = render(
            |(): ()| {
                let open = use_signal(|| true);
                let drawer = use_signal(|| None);
                rsx! { DeckDrawerSheet { open, drawer, on_retry: |()| {} } }
            },
            (),
        );
        assert!(html.contains(r#"aria-label="Deck""#), "{html}");
        assert!(html.contains("load-failed-retry"), "{html}");
        assert!(!html.contains("skeleton"), "{html}");
    }

    #[test]
    fn the_ghost_holds_the_curve_and_the_color_bars_without_a_heading() {
        fn ghost(_: ()) -> Element {
            rsx! { DeckDrawerGhost {} }
        }
        let html = render(ghost, ());
        assert!(html.contains("deck-drawer-curve-ghost"), "{html}");
        assert!(html.contains("deck-colors-bars"), "{html}");
        assert!(
            !html.contains("<h1"),
            "the loaded title is the page's one h1: {html}"
        );
    }
}
