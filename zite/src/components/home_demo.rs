//! Home's self-playing demo under the hero: the web app's wide Add cards screen, built from the
//! same components, swiping a deck together on its own. Once the section is half on screen a
//! small script drags the top card nine times (add, skip, maybe) with the real swipe gesture, so
//! the card moves, the dock's button for its way fills as the drag nears the commit distance and
//! flashes as the card goes, the Deck drawer's charts take each added card and the details follow
//! the card on top. It pauses while scrolled away and ends on a Replay button. With reduced
//! motion nothing moves: the screen stands at the end of its swipes.
//!
//! The decks are a commander with ten of its synergy cards each, baked into the site as the
//! server sends them (`home_demo.json`), so nothing waits on a session or the network. The deck
//! they join is a fixed 84 of 100 whose charts the demo carries as figures.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use components::icons::{BoltIcon, DockIcon, REFRESH};
use components::swipe_stack::{Swipe, SwipeDock, SwipeStack, use_swipe_control};
use components::{
    ADD_LABELS, CardDetailsPanel, CardStatsFolds, CardStatsSource, DeckDrawerBody, DockFilter,
    FromRow, SCREENS_CSS, ScreenHint, SendTo, use_stat_hints,
};
use dioxus::prelude::*;
use serde::Deserialize;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::card_role::CardRole;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_metrics;
use zwipe_core::domain::deck::{Board, DeckCard, DeckEntry, DeckMetrics, Format, Quantity};
use zwipe_core::http::contracts::card::HttpCardStats;
use zwipe_ui::confirm;
use zwipe_ui::deck::drawer::{DeckDrawer, Totals, Verb, ZoneCard};
use zwipe_ui::deck_signals::DeckFill;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::add_cards::{self, Source};
use zwipe_ui::screens::card_lookup::CardStats;

/// A demo deck: its commander and ten of its synergy cards, best first.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct DemoDeck {
    commander: Card,
    cards: Vec<Card>,
}

/// The demo decks in [`SHOWN`], empty if the file does not parse, when the demo leaves itself out.
static DECKS: LazyLock<Vec<DemoDeck>> = LazyLock::new(|| {
    serde_json::from_str::<Vec<DemoDeck>>(include_str!("../home_demo.json"))
        .unwrap_or_default()
        .into_iter()
        .filter(|deck| SHOWN.contains(&deck.commander.scryfall_data.name.as_str()))
        .collect()
});

/// The demos the home page picks from. The other decks in `home_demo.json` wait for their turn;
/// a name added here joins the random pick.
const SHOWN: [&str; 1] = ["Satya, Aetherflux Genius"];

/// What each of the demo's nine swipes does; the tenth card stays on top. The play script
/// carries the same list as directions.
const SWIPES: [Swipe; 9] = [
    Swipe::Right,
    Swipe::Right,
    Swipe::Right,
    Swipe::Left,
    Swipe::Right,
    Swipe::Up,
    Swipe::Right,
    Swipe::Right,
    Swipe::Left,
];

/// The swipes the screen takes, as Add's Search pile does.
const ALLOWED: [Swipe; 4] = [Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down];

/// The deck's name in the drawer's title.
const DECK_NAME: &str = "Satya Blink";

/// The main board the swipes add to before the first one: 83 cards, with the commander 84 of
/// 100.
const BASE_MAIN: usize = 83;

/// Its lands.
const BASE_LANDS: usize = 33;

/// Its nonland mana values: 0 through 5, then 6 and up.
const BASE_CURVE: [usize; 7] = [1, 7, 12, 11, 9, 6, 4];

/// Its cards by type, in the charts' order.
const BASE_TYPES: [(&str, usize); 6] = [
    ("lands", 33),
    ("creatures", 24),
    ("artifacts", 10),
    ("enchantments", 5),
    ("instants", 7),
    ("sorceries", 4),
];

/// Its cards by color identity, a card counting in each of its colors.
const BASE_COLORS: [(&str, usize); 4] = [
    ("white", 27),
    ("blue", 29),
    ("red", 26),
    ("colorless", 14),
];

/// Its price in dollars, the commander left out.
const BASE_PRICE: f64 = 186.4;

/// Its cards by role.
fn base_roles() -> [(&'static str, usize); 7] {
    [
        (CardRole::Ramp.to_short_name(), 12),
        (CardRole::Draw.to_short_name(), 10),
        (CardRole::Removal.to_short_name(), 8),
        (CardRole::Blink.to_short_name(), 7),
        (CardRole::Tokens.to_short_name(), 6),
        (CardRole::Protection.to_short_name(), 5),
        (CardRole::Evasion.to_short_name(), 4),
    ]
}

/// The play script. Once the section is half on screen and the hero's reveal has brought it in
/// (it shows at full opacity), it drags the screen's top card nine times
/// with pointer events, the gesture a mouse makes, so the stack's own swipe takes each one: a
/// press, 26 frames' drag along the swipe's way over 380 milliseconds, a release, then 650 before
/// the next. It waits while less than a fifth of the section shows and starts a swipe only while
/// half of it does and its reveal is well under way, looking again on a short timer as well as on
/// scroll (a scripted jump's scroll event can come before the reveal has caught up), then tells
/// the page `done`. A first message carries how many decks there
/// are, and it answers with the one to show, `?c=` or random; a later `replay` message plays the
/// swipes again on the screen the page has just put back. Under reduced motion it sends `still`
/// and moves nothing. A synthetic press has no pointer to capture, so the card's capture calls
/// are stubbed on the card it drags.
const PLAY_JS: &str = r"
const decks = await dioxus.recv();
const c = new URLSearchParams(location.search).get('c');
dioxus.send(c != null && +c >= 0 && +c < decks ? +c : Math.floor(Math.random() * decks));
if (matchMedia('(prefers-reduced-motion: reduce)').matches) { dioxus.send('still'); return; }
const SW = ['right', 'right', 'right', 'left', 'right', 'up', 'right', 'right', 'left'];
const DIR = { right: [1, 0], left: [-1, 0], up: [0, -1] };
const LEAD = 700, DRAG = 380, GAP = 650, REACH = 170;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const frame = () => new Promise((r) => requestAnimationFrame(r));
let demo = null;
while (!(demo = document.querySelector('.home-demo'))) await frame();
let half = false, wake = null;
const check = () => {
  const box = demo.getBoundingClientRect();
  const seen = Math.max(0, Math.min(box.bottom, innerHeight) - Math.max(box.top, 0));
  const share = box.height ? seen / box.height : 0;
  const now = (share >= 0.5 || seen >= innerHeight * 0.5) && +getComputedStyle(demo).opacity >= 0.6;
  if (now) { half = true; if (wake) { wake(); wake = null; } } else if (share < 0.2) { half = false; }
};
addEventListener('scroll', check, { passive: true });
addEventListener('resize', check);
const poll = setInterval(() => (demo.isConnected ? check() : clearInterval(poll)), 250);
check();
const shown = () => (half ? Promise.resolve() : new Promise((r) => { wake = r; }));
const drag = async (way) => {
  const el = demo.querySelector('.home-demo-screen .swipe-stack-card.top');
  if (!el) return;
  el.setPointerCapture = () => {};
  el.releasePointerCapture = () => {};
  const box = el.getBoundingClientRect();
  const x0 = box.left + box.width / 2, y0 = box.top + box.height * 0.6;
  const [dx, dy] = DIR[way];
  const fire = (type, x, y) => el.dispatchEvent(new PointerEvent(type, {
    bubbles: true, cancelable: true, composed: true, pointerId: 41, pointerType: 'mouse',
    isPrimary: true, button: 0, buttons: type === 'pointerup' ? 0 : 1, clientX: x, clientY: y,
  }));
  fire('pointerdown', x0, y0);
  const t0 = performance.now();
  let x = x0, y = y0;
  for (let t = 0; t < 1;) {
    await frame();
    t = Math.min(1, (performance.now() - t0) / DRAG);
    const e = t * t * (3 - 2 * t);
    x = x0 + dx * REACH * e;
    y = y0 + dy * REACH * e - Math.abs(dx) * 14 * Math.sin(Math.PI * e);
    fire('pointermove', x, y);
  }
  fire('pointerup', x, y);
};
let run = 0;
const play = async (mine) => {
  await shown();
  await sleep(LEAD);
  for (const way of SW) {
    await shown();
    if (mine !== run) return;
    await drag(way);
    await sleep(GAP);
  }
  if (mine === run) dioxus.send('done');
};
play(run);
while (true) {
  if ((await dioxus.recv()) === 'replay') {
    run += 1;
    await frame();
    await frame();
    await sleep(300);
    play(run);
  }
}
";

/// The app's screen rules, which zite does not load, scoped to the demo's screen so nothing else
/// on the site takes them: every `@keyframes` lifted out, since a scope cannot hold one, the
/// font `@import` dropped (the site loads the mana font itself) and the rest inside
/// `@scope (.home-demo-screen)`.
static DEMO_CSS: LazyLock<String> = LazyLock::new(|| scoped_css(SCREENS_CSS));

/// `css` with its comments dropped, its `@keyframes` blocks first, its `@import`s gone and the
/// rest inside the demo screen's scope.
fn scoped_css(css: &str) -> String {
    let mut plain = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        plain.push_str(rest.get(..open).unwrap_or_default());
        let after = rest.get(open..).unwrap_or_default();
        rest = after
            .find("*/")
            .and_then(|close| after.get(close.saturating_add(2)..))
            .unwrap_or_default();
    }
    plain.push_str(rest);

    let mut keyframes = String::new();
    let mut scoped = String::with_capacity(plain.len());
    let mut rest = plain.as_str();
    loop {
        let next = [rest.find("@keyframes"), rest.find("@import")]
            .into_iter()
            .flatten()
            .min();
        let Some(at) = next else {
            scoped.push_str(rest);
            break;
        };
        scoped.push_str(rest.get(..at).unwrap_or_default());
        let from = rest.get(at..).unwrap_or_default();
        if from.starts_with("@import") {
            rest = from
                .find(';')
                .and_then(|end| from.get(end.saturating_add(1)..))
                .unwrap_or_default();
            continue;
        }
        let end = block_end(from).unwrap_or(from.len());
        keyframes.push_str(from.get(..end).unwrap_or_default());
        keyframes.push('\n');
        rest = from.get(end..).unwrap_or_default();
    }
    format!("{keyframes}\n@scope (.home-demo-screen) {{\n{scoped}\n}}\n")
}

/// The byte just past the brace that closes the first block in `css`.
fn block_end(css: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, ch) in css.char_indices() {
        match ch {
            '{' => depth = depth.saturating_add(1),
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at.saturating_add(1));
                }
            }
            _ => {}
        }
    }
    None
}

/// The demo, or nothing if the baked decks are missing.
#[component]
pub(crate) fn HomeDemo() -> Element {
    let mut deck_at = use_signal(|| 0usize);
    let mut still = use_signal(|| false);
    let mut played = use_signal(|| false);
    let mut run = use_signal(|| 0u32);
    let mut script = use_signal(|| None::<document::Eval>);
    // The screen draws in the browser only: its card images report their load to the stack,
    // which an image already loaded in the prerendered page would never do.
    let mut client = use_signal(|| false);
    use_effect(move || client.set(true));
    use_future(move || async move {
        if DECKS.is_empty() {
            return;
        }
        let mut play = document::eval(PLAY_JS);
        if play.send(DECKS.len()).is_err() {
            return;
        }
        script.set(Some(play));
        if let Ok(first) = play.recv::<usize>().await {
            deck_at.set(first);
        }
        while let Ok(said) = play.recv::<String>().await {
            match said.as_str() {
                "still" => {
                    still.set(true);
                    played.set(true);
                }
                "done" => played.set(true),
                _ => {}
            }
        }
    });
    let Some(deck) = DECKS.get(deck_at()).or_else(|| DECKS.first()) else {
        return rsx! {};
    };
    let deck = deck.clone();

    rsx! {
        DemoStyle {}
        section {
            class: "home-demo",
            "data-still": still().then_some("true"),
            "data-played": played().then_some("true"),
            "aria-label": "How swiping builds a deck",
            h2 { class: "home-demo-line", "Swipe to build" }
            // The screen shows the app; it takes no input, so the script's swipes are the only
            // ones. Keyed on the run, so Replay puts the first card back on top, and on the still
            // marker, so a reduced-motion page opens it at the end.
            div { class: "home-demo-frame", "inert": "true",
                for run in client().then_some(run()) {
                    DemoScreen { key: "{run}-{still}", deck: deck.clone(), still: still() }
                }
            }
            div { class: "home-demo-foot",
                button {
                    class: "btn-action home-demo-replay",
                    r#type: "button",
                    onclick: move |_| {
                        played.set(false);
                        run += 1;
                        if let Some(play) = script() {
                            // A closed script means the demo can't move, so the button does
                            // nothing more.
                            let _ = play.send("replay");
                        }
                    },
                    "Replay"
                }
            }
        }
    }
}

/// The demo screen's scoped rules ([`DEMO_CSS`]), in a component of their own that never redraws,
/// since a style element's content can't change once it is in.
#[component]
fn DemoStyle() -> Element {
    let css = DEMO_CSS.as_str();
    rsx! {
        document::Style { {css} }
    }
}

/// Add cards on a wide window for `deck`: the Deck drawer at the left, From and the stack in the
/// middle, the top card's details at the right and the swipe dock at the bottom right. Each swipe
/// moves the stack on by one; an add joins the drawer's charts. With `still` the screen opens
/// with every swipe made.
#[component]
fn DemoScreen(deck: DemoDeck, still: bool) -> Element {
    let mut swiped = use_signal(|| if still { SWIPES.len() } else { 0 });
    // The last swipe's word; a still screen ends on the last swipe, a skip.
    let mut said = use_signal(|| {
        still.then(|| (0, confirm::chip_word(add_cards::SKIPPED).to_owned()))
    });
    let control = use_swipe_control();
    // The details' stats come from a source that answers at once with no figures; their folds
    // start shut, so the screen shows the fold headings as the app does.
    let mut stats = use_signal(HashMap::<Uuid, CardStats>::new);
    use_context_provider(|| CardStatsSource {
        results: stats,
        request: Callback::new(move |id: Uuid| {
            stats
                .write()
                .insert(id, CardStats::Loaded(HttpCardStats::default()));
        }),
    });
    let hint: Signal<Option<Callback<()>>> = use_signal(|| Some(Callback::new(|()| {})));
    use_context_provider(|| ScreenHint(hint.into()));
    // The charts' `?` buttons, as the app draws them; the screen takes no clicks.
    let topic = use_signal(|| None::<HintTopic>);
    use_context_provider(|| topic);
    use_stat_hints();
    let send_open = use_signal(|| false);
    let send_card = use_signal(|| None::<Card>);
    let send_picked = use_signal(|| false);
    // The demo plays a signed-in screen, so its Send to buttons show as they do in the app.
    let send_signed_in = use_signal(|| true);
    use_context_provider(|| SendTo {
        open: send_open,
        card: send_card,
        picked: send_picked,
        signed_in: send_signed_in.into(),
    });

    let made = swiped().min(SWIPES.len());
    let added: Vec<Card> = deck
        .cards
        .iter()
        .zip(SWIPES)
        .take(made)
        .filter(|(_, swipe)| *swipe == Swipe::Right)
        .map(|(card, _)| card.clone())
        .collect();
    let drawer = drawer_of(&deck.commander, &added);
    let pile: Vec<Card> = deck.cards.iter().skip(made).cloned().collect();
    let top = pile.first().cloned();
    let next = pile.get(1).cloned();
    let card_on_top = top.is_some();

    rsx! {
        div { class: "home-demo-screen",
            div { class: "web-deck-drawer",
                DeckDrawerBody { drawer }
            }
            div { class: "web-cards-swipe-main",
                div { class: "form-container",
                    FromRow {
                        picked: Source::Search,
                        on_pick: |_: Source| {},
                        said: said(),
                        at_end: false,
                    }
                    div { class: "swipe-reveal",
                        SwipeStack {
                            cards: pile,
                            allowed: ALLOWED.to_vec(),
                            control,
                            on_swipe: move |(swipe, _): (Swipe, Card)| {
                                let word = confirm::chip_word(match swipe {
                                    Swipe::Right => add_cards::ADDED_TO_DECK,
                                    Swipe::Up => add_cards::ADDED_TO_MAYBEBOARD,
                                    Swipe::Left | Swipe::Down => add_cards::SKIPPED,
                                });
                                let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
                                said.set(Some((count, word.to_owned())));
                                swiped += 1;
                            },
                        }
                    }
                }
            }
            div { class: "web-swipe-details",
                if let Some(card) = top {
                    CardDetailsPanel {
                        key: "{card.scryfall_data.id}",
                        card: card.clone(),
                        on_printings: |()| {},
                        on_image: |()| {},
                        body_end: rsx! {
                            div { class: "card-details-stats",
                                CardStatsFolds { card, next }
                            }
                        },
                    }
                }
            }
            div { class: "swipe-bottom-row",
                SwipeDock {
                    control,
                    buttons: ADD_LABELS.buttons(),
                    right_tone: ADD_LABELS.right_tone,
                    card_on_top,
                    can_undo: made > 0,
                    on_undo: |()| {},
                    div { class: "action-dock",
                        button {
                            class: "action-dock-btn action-dock-on",
                            r#type: "button",
                            "aria-label": add_cards::SYNERGY,
                            "aria-pressed": "true",
                            BoltIcon {}
                        }
                        DockFilter { label: add_cards::FILTER, dot: false, onclick: |()| {} }
                        button {
                            class: "action-dock-btn",
                            r#type: "button",
                            "aria-label": add_cards::REFRESH,
                            DockIcon { path: REFRESH }
                        }
                    }
                }
            }
        }
    }
}

/// The Deck drawer for the demo deck led by `commander` once `added` have joined it: the fixed
/// base deck's figures with the added cards' own on top.
fn drawer_of(commander: &Card, added: &[Card]) -> DeckDrawer {
    let entries: Vec<DeckEntry> = added.iter().map(entry_of).collect();
    let mut metrics = DeckMetrics::from_entries(&entries);
    metrics.total_cards = metrics.total_cards.saturating_add(BASE_MAIN);
    metrics.land_count = metrics.land_count.saturating_add(BASE_LANDS);
    metrics.nonland_count = metrics
        .nonland_count
        .saturating_add(BASE_MAIN.saturating_sub(BASE_LANDS));
    for (slot, base) in metrics.cmc_histogram.iter_mut().zip(BASE_CURVE) {
        *slot = slot.saturating_add(base);
    }
    metrics.type_counts = merged(&BASE_TYPES, &metrics.type_counts);
    metrics.color_counts = merged(&BASE_COLORS, &metrics.color_counts);
    let mut roles = merged(&base_roles(), &metrics.card_role_counts);
    roles.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    metrics.card_role_counts = roles;
    metrics.card_role_tags = BTreeMap::new();

    let cards = i64::try_from(metrics.total_cards.saturating_add(1)).unwrap_or(i64::MAX);
    let lands = i32::try_from(metrics.land_count).unwrap_or(i32::MAX);
    let price = BASE_PRICE
        + [commander]
            .into_iter()
            .chain(added)
            .filter_map(|card| deck_metrics::card_price(&card.scryfall_data, PriceCurrency::Usd))
            .sum::<f64>();
    let format = Some(Format::Commander);
    let totals = Totals {
        format,
        cards,
        lands,
        land_target: None,
        price,
        budget: None,
        currency: PriceCurrency::Usd,
    };
    DeckDrawer {
        verb: Verb::AddTo,
        name: DECK_NAME.to_owned(),
        targets: totals.line(),
        fill: DeckFill::new(format, cards),
        zone: vec![ZoneCard {
            card: commander.clone(),
            role: "Commander",
        }],
        metrics,
    }
}

/// `card` as one copy on the main board.
fn entry_of(card: &Card) -> DeckEntry {
    let sd = &card.scryfall_data;
    DeckEntry {
        card: card.clone(),
        deck_card: DeckCard {
            deck_id: Uuid::nil(),
            scryfall_data_id: sd.id,
            oracle_id: sd.oracle_id.unwrap_or_default(),
            quantity: Quantity::one(),
            board: Board::Deck,
            mvp_at: None,
            flagged: false,
            finish: CardFinish::default(),
        },
    }
}

/// `base`'s counts with `more`'s added by label, in `base`'s order, labels only `more` has after.
fn merged(
    base: &[(&'static str, usize)],
    more: &[(&'static str, usize)],
) -> Vec<(&'static str, usize)> {
    let mut counts: Vec<(&'static str, usize)> = base.to_vec();
    for (label, count) in more {
        match counts.iter_mut().find(|(have, _)| have == label) {
            Some(row) => row.1 = row.1.saturating_add(*count),
            None => counts.push((label, *count)),
        }
    }
    counts
}
