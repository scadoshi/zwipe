//! Home's body under its title, the same on the web and in the app: the activity line with its
//! You | All choice, This week beside Playstyle, the hand of cards, then Recent decks beside
//! Explore. Every part draws a skeleton of its own shapes while it loads.
//!
//! Home's model works out what each part shows (`zwipe_ui::screens::home`); this draws it and
//! hands every click back as a [`Destination`] or a scope.

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use zwipe_ui::home::Scope;
use zwipe_ui::screens::home::fan::{self, Fan};
use zwipe_ui::screens::home::view::{self, countdown};
use zwipe_ui::screens::home::{
    ActivityLine, Decks, Destination, ExploreEntry, HOME_FAILED, Hand, HandCard, PlayStyle,
    Segment, Slot, Thumb, Week, WeekDay,
};

use crate::{
    Chip, DeckEntry, DeckRowGhost, LoadFailed, Pressable, SetChips, SetSymbol, SetsGlyph, mana_var,
};

/// How many cards the hand ghosts while it loads: a wide hand's seven, a phone's five.
const GHOST_HAND: [usize; 2] = [7, view::PHONE_HAND];

/// How many Explore entries ghost while they load.
const GHOST_EXPLORE: usize = 4;

/// The names of the ghost deck rows, each its words' widths in characters.
const GHOST_DECKS: [&[u8]; 4] = [&[8, 3, 11], &[9, 9, 6], &[5, 6, 11], &[7, 7, 8]];

/// Home's body. Every part comes from Home's model; `on_scope` picks You or All, `on_open` goes
/// where a click leads, and the retries fetch a failed part again.
#[component]
pub fn HomeBoard(
    scope: Scope,
    activity: ActivityLine,
    home_failed: bool,
    week: Week,
    play_style: PlayStyle,
    hand: Hand,
    decks: Decks,
    explore: Option<Vec<ExploreEntry>>,
    on_scope: EventHandler<Scope>,
    on_open: EventHandler<Destination>,
    on_retry_home: EventHandler,
    on_retry_decks: EventHandler,
) -> Element {
    rsx! {
        div { class: "home-board",
            ActivityRow { scope, activity, on_scope }
            if home_failed {
                LoadFailed { message: HOME_FAILED, on_retry: on_retry_home, class: "home-failed" }
            } else {
                div { class: "home-widgets",
                    WeekWidget { week, on_open }
                    PlayStyleWidget { play_style, on_open }
                }
            }
            HandFan { hand, on_open }
            div { class: "home-lower",
                RecentDecks { decks, on_open, on_retry: on_retry_decks }
                Explore { explore, on_open }
            }
        }
    }
}

/// The activity line: its heading, You and All as two separate filled choices, then the counts
/// or, for You with nothing counted, one line.
#[component]
fn ActivityRow(scope: Scope, activity: ActivityLine, on_scope: EventHandler<Scope>) -> Element {
    rsx! {
        section { class: "home-activity",
            h2 { class: "settings-list-title home-h2", {view::ACTIVITY} }
            div { class: "home-scope", role: "group", "aria-label": "Whose counts",
                for choice in [Scope::OnlyMe, Scope::Everybody] {
                    Chip {
                        key: "{choice.choice()}",
                        selected: scope == choice,
                        onclick: move |_| on_scope.call(choice),
                        {choice.choice()}
                    }
                }
            }
            match activity {
                ActivityLine::Loading => rsx! {
                    div { class: "home-stats",
                        for chars in [15_u8, 12, 11] {
                            span { key: "{chars}", class: "home-stat",
                                span { class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                            }
                        }
                    }
                },
                ActivityLine::Stats(stats) => rsx! {
                    div { class: "home-stats",
                        for stat in stats {
                            span { key: "{stat.words}", class: "home-stat",
                                b { "{stat.value}" }
                                " {stat.words}"
                            }
                        }
                    }
                },
                ActivityLine::Nothing => rsx! {
                    p { class: "home-muted", {view::NO_COUNTS} }
                },
            }
        }
    }
}

/// A widget's heading, a link to its screen.
#[component]
fn WidgetHeading(
    text: &'static str,
    to: Destination,
    on_open: EventHandler<Destination>,
) -> Element {
    rsx! {
        h2 { class: "settings-list-title home-h2",
            button {
                r#type: "button",
                class: "home-h2-link",
                onclick: move |_| on_open.call(to.clone()),
                {text}
            }
        }
    }
}

/// This week: its heading, the summary line, a stacked bar per day Monday to Sunday with the
/// day's total over it and its letter under it, and the week's key. A day under the pointer or
/// focused shows its split in a chip over the key; today's letter is filled.
#[component]
fn WeekWidget(week: Week, on_open: EventHandler<Destination>) -> Element {
    let (summary, days, key) = match week {
        Week::Loading => (None, None, Vec::new()),
        Week::Empty(days) => (
            Some(rsx! { p { class: "home-line", {view::NO_SWIPES} } }),
            Some(days),
            Vec::new(),
        ),
        Week::Bars {
            total,
            line,
            days,
            key,
        } => (
            Some(rsx! {
                p { class: "home-line",
                    b { "{total}" }
                    " {line}"
                }
            }),
            Some(days),
            key,
        ),
    };
    rsx! {
        section { class: "home-widget home-week",
            WidgetHeading { text: view::THIS_WEEK, to: Destination::Activity, on_open }
            match summary {
                Some(line) => line,
                None => rsx! {
                    p { class: "home-line",
                        span { class: "skeleton-bar ghost-text", style: "width: 30ch;" }
                    }
                },
            }
            div { class: "home-week-chart",
                match days {
                    Some(days) => rsx! {
                        for (i, day) in days.into_iter().enumerate() {
                            Day { key: "{i}", index: i, day }
                        }
                    },
                    None => rsx! {
                        for i in 0..7 {
                            div { key: "{i}", class: "home-day ghost",
                                span { class: "home-day-n" }
                                span { class: "home-day-bar skeleton-bar" }
                                span { class: "home-day-letter" }
                            }
                        }
                    },
                }
            }
            if !key.is_empty() {
                div { class: "home-key",
                    for (outcome, count) in key {
                        span { key: "{outcome.label()}",
                            i { class: "home-sq {outcome.class()}" }
                            "{outcome.label()} "
                            b { "{count}" }
                        }
                    }
                }
            }
        }
    }
}

/// One day of the week's chart.
#[component]
fn Day(index: usize, day: WeekDay) -> Element {
    let mut class = String::from("home-day");
    for (on, name) in [
        (day.today, " today"),
        (day.future, " future"),
        (day.slot, " slot"),
    ] {
        if on {
            class.push_str(name);
        }
    }
    let side = match index {
        0..=1 => "start",
        5.. => "end",
        _ => "middle",
    };
    let label = if day.parts.is_empty() {
        format!("{}: {}", day.name, view::NO_SWIPES_DAY)
    } else {
        let parts: Vec<String> = day
            .parts
            .iter()
            .map(|(o, n)| format!("{} {n}", o.label()))
            .collect();
        format!("{}: {}", day.name, parts.join(", "))
    };
    rsx! {
        div { class: "{class}", tabindex: "0", "aria-label": "{label}",
            span { class: "home-day-n",
                if let Some(total) = day.total {
                    "{total}"
                }
            }
            span { class: "home-day-bar",
                if !day.parts.is_empty() {
                    span { class: "home-day-stack", style: "height: {day.height:.1}%;",
                        for (outcome, count) in day.parts.iter() {
                            i { key: "{outcome.label()}", class: "{outcome.class()}", style: "flex: {count};" }
                        }
                    }
                }
            }
            span { class: "home-day-letter", "aria-hidden": "true", {day.letter} }
            if !day.future {
                span { class: "home-chip home-day-chip {side}", "aria-hidden": "true",
                    b { {day.name} }
                    if day.parts.is_empty() {
                        span { {view::NO_SWIPES_DAY} }
                    }
                    for (outcome, count) in day.parts.iter() {
                        span { key: "{outcome.label()}",
                            i { class: "home-sq {outcome.class()}" }
                            "{outcome.label()} "
                            b { "{count}" }
                        }
                    }
                }
            }
        }
    }
}

/// Playstyle: its heading, the summary line and one bar of every color's share, each segment
/// holding its pip with its share under it; a segment too narrow for them shows them only when
/// pointed at or focused, beside the chip.
#[component]
fn PlayStyleWidget(play_style: PlayStyle, on_open: EventHandler<Destination>) -> Element {
    rsx! {
        section { class: "home-widget home-play",
            WidgetHeading { text: view::PLAYSTYLE, to: Destination::Playstyle, on_open }
            match play_style {
                PlayStyle::Loading => rsx! {
                    p { class: "home-line",
                        span { class: "skeleton-bar ghost-text", style: "width: 20ch;" }
                    }
                    div { class: "home-ps",
                        div { class: "home-ps-seg ghost", span { class: "home-ps-fill skeleton-bar" } }
                    }
                },
                PlayStyle::Empty => rsx! {
                    p { class: "home-line", {view::NO_COLORS} }
                    div { class: "home-ps empty",
                        div { class: "home-ps-seg", span { class: "home-ps-fill" } }
                    }
                },
                PlayStyle::Bar { line, segments } => rsx! {
                    p { class: "home-line", "{line}" }
                    div { class: "home-ps",
                        for (i, segment) in segments.into_iter().enumerate() {
                            PlaySegment { key: "{i}", index: i, segment }
                        }
                    }
                },
            }
        }
    }
}

/// One color's segment of the Playstyle bar.
#[component]
fn PlaySegment(index: usize, segment: Segment) -> Element {
    let fill = segment.color.map_or_else(
        || "var(--text-muted)".to_owned(),
        |c| format!("var({})", mana_var(c)),
    );
    let chip = segment.chip();
    let side = match index {
        0 => "start",
        5.. => "end",
        _ => "middle",
    };
    rsx! {
        div {
            class: "home-ps-seg",
            tabindex: "0",
            "aria-label": "{chip}",
            style: "flex: {segment.cards} 1 0; --c: {fill};",
            span { class: "home-ps-fill",
                i { class: "ms ms-{segment.symbol()}", "aria-hidden": "true" }
            }
            span { class: "home-ps-pct", "{segment.pct}%" }
            span { class: "home-chip home-ps-chip {side}", "aria-hidden": "true",
                i { class: "home-sq" }
                "{segment.name} "
                b { "{segment.pct}%" }
            }
        }
    }
}

/// The hand: the cards fanned on an arc across the page's width, a phone holding fewer. With a
/// mouse the card under it lifts out of the hand with its label chip and leans toward the
/// pointer; a touch lifts it first and a second touch follows it. While the hand loads, ghost
/// cards hold its shape.
#[component]
fn HandFan(hand: Hand, on_open: EventHandler<Destination>) -> Element {
    crate::card_tilt::use_card_tilt();
    let mut width: Signal<Option<f64>> = use_signal(|| None);
    let mut lifted: Signal<Option<usize>> = use_signal(|| None);
    let mut touch = use_signal(|| false);
    let phone = width().is_some_and(|w| w < fan::PHONE_WIDTH);
    let cards: Option<Vec<HandCard>> = match hand {
        Hand::Loading => None,
        Hand::Cards(cards) => Some(cards.into_iter().filter(|c| !phone || c.phone).collect()),
    };
    let ghosts = if phone { GHOST_HAND[1] } else { GHOST_HAND[0] };
    let count = cards.as_ref().map_or(ghosts, Vec::len);
    let layout: Option<Fan> = width().map(|w| fan::fan(w, count));
    let height = layout.as_ref().map_or_else(
        || "--home-hand-h: 0px;".to_owned(),
        |f| format!("--home-hand-h: {:.0}px;", f.height),
    );
    let class = if cards.is_some() {
        "home-hand"
    } else {
        "home-hand loading"
    };
    rsx! {
        nav {
            class,
            "aria-label": "Your hand",
            style: "{height}",
            onmounted: move |event| async move {
                if let Ok(rect) = event.get_client_rect().await {
                    width.set(Some(rect.width()));
                }
            },
            onresize: move |event| {
                if let Ok(size) = event.get_border_box_size() {
                    width.set(Some(size.width));
                }
            },
            onpointerleave: move |event| {
                if event.pointer_type() == "mouse" {
                    lifted.set(None);
                }
            },
            if let Some(layout) = layout {
                match cards {
                    None => rsx! {
                        for i in 0..layout.places.len() {
                            div {
                                key: "{i}",
                                class: "home-hand-card",
                                style: "{place_style(&layout, i, None)}",
                                span { class: "home-hand-lift",
                                    span { class: "home-hand-tilt home-hand-ghost skeleton-bar" }
                                }
                            }
                        }
                    },
                    Some(cards) => rsx! {
                        for (i, card) in cards.into_iter().enumerate() {
                            HandCardView {
                                key: "{i}-{card.name}",
                                card,
                                style: place_style(&layout, i, lifted()),
                                lifted: lifted() == Some(i),
                                on_lift: move |up: bool| lifted.set(up.then_some(i)),
                                on_pointer: move |is_touch: bool| touch.set(is_touch),
                                touch: touch(),
                                on_open,
                            }
                        }
                    },
                }
            }
        }
    }
}

/// The card at `index`'s place as CSS variables, parted from the lifted card.
fn place_style(layout: &Fan, index: usize, lifted: Option<usize>) -> String {
    let Some(place) = layout.places.get(index) else {
        return String::new();
    };
    let dx = fan::parted(layout, index, lifted);
    format!(
        "--x: {:.1}px; --y: {:.1}px; --a: {:.2}deg; --dx: {dx:.1}px; --z: {}; --cw: {:.0}px; --lift: {:.0}px;",
        place.x,
        place.y,
        place.angle,
        index.saturating_add(1),
        layout.card_width,
        layout.lift,
    )
}

/// One card of the hand: its label chip, then the card image or, for a user with no deck, a
/// card back with a filled Create deck.
#[component]
fn HandCardView(
    card: HandCard,
    style: String,
    lifted: bool,
    touch: bool,
    on_lift: EventHandler<bool>,
    on_pointer: EventHandler<bool>,
    on_open: EventHandler<Destination>,
) -> Element {
    let label = card.slot.label();
    let destination = card.destination.clone();
    rsx! {
        a {
            class: if lifted { "home-hand-card lifted" } else { "home-hand-card" },
            style: "{style}",
            href: "#",
            "aria-label": "{label}: {card.name}",
            onpointerdown: move |event| on_pointer.call(event.pointer_type() != "mouse"),
            onpointerenter: move |event| {
                if event.pointer_type() == "mouse" {
                    on_lift.call(true);
                }
            },
            onfocus: move |_| on_lift.call(true),
            onblur: move |_| on_lift.call(false),
            onclick: move |event| {
                event.prevent_default();
                if touch && !lifted {
                    on_lift.call(true);
                } else {
                    on_open.call(destination.clone());
                }
            },
            span { class: "home-hand-lift",
                span { class: "home-hand-chip",
                    {label}
                    if let Some(expires_at) = card.expires_at {
                        Countdown { expires_at }
                    }
                }
                span { class: "home-hand-tilt",
                    match (card.slot, card.image) {
                        (Slot::FirstDeck, _) | (_, None) => rsx! {
                            span { class: "home-hand-back",
                                span { class: "home-hand-plus", "aria-hidden": "true", "+" }
                                span { class: "home-hand-create", {view::CREATE_DECK} }
                            }
                        },
                        (_, Some(src)) => rsx! {
                            img { src, alt: "", draggable: false }
                        },
                    }
                }
            }
        }
    }
}

/// The time to the next featured card, `mm:ss`, counting down each second.
#[component]
fn Countdown(expires_at: DateTime<Utc>) -> Element {
    let mut now = use_signal(Utc::now);
    use_future(move || async move {
        loop {
            crate::card_filter::sleep_ms(1000).await;
            now.set(Utc::now());
        }
    });
    rsx! {
        span { class: "home-hand-timer", "{countdown(expires_at, now())}" }
    }
}

/// Recent decks: the newest decks as the deck list's rows, or for a user with none one entry
/// that creates the first.
#[component]
fn RecentDecks(
    decks: Decks,
    on_open: EventHandler<Destination>,
    on_retry: EventHandler,
) -> Element {
    rsx! {
        section { class: "home-recent",
            h2 { class: "settings-list-title home-h2", {view::RECENT_DECKS} }
            div { class: "home-deck-rows",
                match decks {
                    Decks::Loading => rsx! {
                        for (i, words) in GHOST_DECKS.into_iter().enumerate() {
                            DeckRowGhost { key: "{i}", words: words.to_vec() }
                        }
                    },
                    Decks::Failed => rsx! {
                        LoadFailed { message: view::DECKS_FAILED, on_retry }
                    },
                    Decks::Empty => rsx! {
                        Pressable {
                            class: "card-row deck-row home-first-deck",
                            onpress: move |()| on_open.call(Destination::CreateDeck),
                            div { class: "deck-list-row",
                                span { class: "home-deck-plus", "aria-hidden": "true", "+" }
                                div { class: "deck-row-text",
                                    h3 { class: "deck-list-name", {view::FIRST_DECK} }
                                }
                            }
                        }
                    },
                    Decks::Rows(rows) => rsx! {
                        for deck in rows {
                            DeckEntry {
                                key: "{deck.id}",
                                profile: deck.profile,
                                onopen: move |()| on_open.call(Destination::Deck(deck.id)),
                            }
                        }
                    },
                }
            }
        }
    }
}

/// Explore: one outlined entry per area, each a thumb, a bold line and a hint.
#[component]
fn Explore(explore: Option<Vec<ExploreEntry>>, on_open: EventHandler<Destination>) -> Element {
    rsx! {
        section { class: "home-explore",
            h2 { class: "settings-list-title home-h2", {view::EXPLORE} }
            div { class: "home-explore-list",
                match explore {
                    None => rsx! {
                        for i in 0..GHOST_EXPLORE {
                            div { key: "{i}", class: "home-explore-entry ghost",
                                span { class: "home-explore-thumb skeleton-bar" }
                                span { class: "home-explore-text",
                                    span { class: "home-explore-line",
                                        span { class: "skeleton-bar ghost-text", style: "width: 16ch;" }
                                    }
                                    span { class: "home-explore-hint",
                                        span { class: "skeleton-bar ghost-text", style: "width: 24ch;" }
                                    }
                                }
                            }
                        }
                    },
                    Some(entries) => rsx! {
                        for entry in entries {
                            ExploreItem { key: "{entry.line}", entry, on_open }
                        }
                    },
                }
            }
        }
    }
}

/// One Explore entry.
#[component]
fn ExploreItem(entry: ExploreEntry, on_open: EventHandler<Destination>) -> Element {
    let to = entry.destination.clone();
    let catalog = try_use_context::<SetChips>();
    let thumb = match entry.thumb {
        Thumb::Art(src) => {
            rsx! { img { class: "home-explore-thumb", src, alt: "", loading: "lazy" } }
        }
        Thumb::Set(code) => {
            let icon = catalog.and_then(|chips| {
                chips
                    .catalog
                    .read()
                    .catalog_set(&code)
                    .map(|set| set.icon_svg_uri.clone())
            });
            rsx! {
                span { class: "home-explore-thumb home-explore-icon",
                    match icon {
                        Some(icon) => rsx! { SetSymbol { icon } },
                        None => rsx! { SetsGlyph { class: "home-explore-glyph" } },
                    }
                }
            }
        }
        Thumb::Guide => {
            rsx! { span { class: "home-explore-thumb home-explore-icon", "aria-hidden": "true", "?" } }
        }
        Thumb::New => {
            rsx! { span { class: "home-explore-thumb home-explore-icon", "aria-hidden": "true", "✦" } }
        }
    };
    rsx! {
        button {
            r#type: "button",
            class: "home-explore-entry",
            onclick: move |_| on_open.call(to.clone()),
            {thumb}
            span { class: "home-explore-text",
                span { class: "home-explore-line", "{entry.line}" }
                span { class: "home-explore-hint", "{entry.hint}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_skeleton_draws_every_part_with_no_loaded_words() {
        fn app() -> Element {
            rsx! {
                HomeBoard {
                    scope: Scope::OnlyMe,
                    activity: ActivityLine::Loading,
                    home_failed: false,
                    week: Week::Loading,
                    play_style: PlayStyle::Loading,
                    hand: Hand::Loading,
                    decks: Decks::Loading,
                    explore: None,
                    on_scope: |_| {},
                    on_open: |_| {},
                    on_retry_home: |()| {},
                    on_retry_decks: |()| {},
                }
            }
        }
        let html = render(app);
        for heading in [
            view::ACTIVITY,
            view::THIS_WEEK,
            view::PLAYSTYLE,
            view::RECENT_DECKS,
            view::EXPLORE,
        ] {
            assert!(html.contains(heading), "{heading} missing");
        }
        assert_eq!(html.matches("class=\"home-day ghost\"").count(), 7);
        assert_eq!(
            html.matches("home-explore-entry ghost").count(),
            GHOST_EXPLORE
        );
        assert_eq!(html.matches("card-row deck-row").count(), GHOST_DECKS.len());
        assert!(!html.contains("swipes so far"));
    }

    #[test]
    fn you_and_all_are_two_separate_choices_with_the_scope_selected() {
        fn app() -> Element {
            rsx! {
                ActivityRow { scope: Scope::Everybody, activity: ActivityLine::Nothing, on_scope: |_| {} }
            }
        }
        let html = render(app);
        assert!(html.contains(">You</button>"), "{html}");
        assert!(
            html.contains("class=\"chip selected\">All</button>"),
            "{html}"
        );
        assert!(html.contains(view::NO_COUNTS));
    }

    #[test]
    fn a_new_users_recent_decks_is_one_create_entry() {
        fn app() -> Element {
            rsx! {
                RecentDecks { decks: Decks::Empty, on_open: |_| {}, on_retry: |()| {} }
            }
        }
        let html = render(app);
        assert!(html.contains(view::FIRST_DECK));
        assert_eq!(html.matches("card-row deck-row").count(), 1);
    }
}
