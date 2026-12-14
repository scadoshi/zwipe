//! Home's demo under the hero: the web app's wide Add cards screen, built from the same
//! components, that a visitor works with their own hands. The top card swipes by drag, by the
//! dock's buttons and, once the visitor has pressed or focused inside the demo, by the arrow
//! keys; the Deck drawer's charts take each added card, the details follow the card on top, the
//! From chips switch to the cards swiped up, the eye opens the details below the breakpoint and
//! Send to opens its popup over a few made-up decks. Everything stays on the page: nothing is
//! fetched, sent or saved. Play runs the scripted swipes from the first card for anyone who would
//! rather watch, and any press or key of the visitor's own stops it and hands the screen back.
//! Start over and the dock's Refresh deal the cards again.
//!
//! The decks are a commander with ten of its synergy cards each, baked into the site as the
//! server sends them (`home_demo.json`), so nothing waits on a session or the network. The deck
//! they join is a fixed 84 of 100 whose charts the demo carries as figures.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use components::icons::{BoltIcon, DockIcon, REFRESH};
use components::swipe_stack::{
    Swipe, SwipeControl, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    ADD_LABELS, CardDetailsPanel, CardDetailsSheet, CardGhost, CardStatsFolds, CardStatsSource,
    DeckDrawerBody, DockEye, DockFilter, FromRow, PileEnd, SCREENS_CSS, ScreenHint, SendTo,
    SendToPopup, use_details_eye, use_stat_hints,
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
use zwipe_ui::send_to::Target;
use zwipe_ui::stack::Direction;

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

/// The swipes Search takes, as Add's Search pile does: up keeps a card on the maybeboard and
/// down undoes.
const SEARCH_SWIPES: [Swipe; 4] = [Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down];

/// The swipes the Maybe pile takes, as Add's does: no up.
const MAYBE_SWIPES: [Swipe; 3] = [Swipe::Left, Swipe::Right, Swipe::Down];

/// The deck's name in the drawer's title.
const DECK_NAME: &str = "Satya Blink";

/// The deck the demo builds, and the made-up decks Send to lists beside it, most recently
/// changed first.
const SEND_DECKS: [(u128, &str); 4] = [
    (1, DECK_NAME),
    (2, "Atraxa Counters"),
    (3, "Urza Artifacts"),
    (4, "Edgar Vampires"),
];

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

/// The demo's script, in the page. A first message carries how many decks there are, and it
/// answers with the one to show, `?c=` or random.
///
/// It then watches for the visitor taking hold of the demo: a press or focus inside it turns the
/// arrow keys on (`keys-on`), and a press outside it or the demo scrolling mostly out of sight
/// turns them off (`keys-off`), so the keys never swipe a demo nobody is using and the page
/// keeps its arrow-key scrolling.
///
/// On `play` it waits for the screen the page has just dealt again, then drags the top card
/// nine times (add, skip, maybe) with pointer events, the gesture a mouse makes, so the stack's
/// own swipe takes each one: a press, 26 frames' drag along the swipe's way over 380
/// milliseconds, a release, then 650 before the next. It waits while less than a fifth of the
/// demo shows and goes on once half of it does, then tells the page `done`. Any press inside the
/// screen or any key of the visitor's own (a trusted event, never its own synthetic ones) stops
/// it at once: a drag under way is let go where it started, so the card springs back, and it
/// tells the page `stopped`. So does `stop`. A synthetic press has no pointer to capture, so the
/// card's capture calls are stubbed on the card it drags.
const DEMO_JS: &str = r"
const decks = await dioxus.recv();
const c = new URLSearchParams(location.search).get('c');
dioxus.send(c != null && +c >= 0 && +c < decks ? +c : Math.floor(Math.random() * decks));
const SW = ['right', 'right', 'right', 'left', 'right', 'up', 'right', 'right', 'left'];
const DIR = { right: [1, 0], left: [-1, 0], up: [0, -1] };
const LEAD = 300, DRAG = 380, GAP = 650, REACH = 170;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const frame = () => new Promise((r) => requestAnimationFrame(r));
let demo = null;
while (!(demo = document.querySelector('.home-demo'))) await frame();
let keys = false;
const setKeys = (on) => { if (on !== keys) { keys = on; dioxus.send(on ? 'keys-on' : 'keys-off'); } };
let half = false, wake = null;
const check = () => {
  const box = demo.getBoundingClientRect();
  const seen = Math.max(0, Math.min(box.bottom, innerHeight) - Math.max(box.top, 0));
  const share = box.height ? seen / box.height : 0;
  if (share >= 0.5 || seen >= innerHeight * 0.5) { half = true; if (wake) { wake(); wake = null; } }
  else if (share < 0.2) { half = false; }
  if (share < 0.3 && seen < innerHeight * 0.3) setKeys(false);
};
addEventListener('scroll', check, { passive: true });
addEventListener('resize', check);
const poll = setInterval(() => (demo.isConnected ? check() : clearInterval(poll)), 250);
check();
let run = 0, playing = false;
const stop = () => { if (playing) { playing = false; run += 1; dioxus.send('stopped'); } };
document.addEventListener('pointerdown', (e) => {
  if (!e.isTrusted) return;
  const inside = demo.contains(e.target);
  setKeys(inside);
  if (inside && e.target.closest('.home-demo-frame')) stop();
}, true);
document.addEventListener('focusin', (e) => { if (demo.contains(e.target)) setKeys(true); });
document.addEventListener('keydown', (e) => {
  if (e.isTrusted && !['Shift', 'Control', 'Alt', 'Meta', 'Tab'].includes(e.key)) stop();
}, true);
const shown = () => (half ? Promise.resolve() : new Promise((r) => { wake = r; }));
const drag = async (way, mine) => {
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
    if (mine !== run) { fire('pointerup', x0, y0); return; }
    t = Math.min(1, (performance.now() - t0) / DRAG);
    const e = t * t * (3 - 2 * t);
    x = x0 + dx * REACH * e;
    y = y0 + dy * REACH * e - Math.abs(dx) * 14 * Math.sin(Math.PI * e);
    fire('pointermove', x, y);
  }
  fire('pointerup', x, y);
};
const play = async (mine) => {
  await frame();
  await frame();
  await sleep(LEAD);
  for (const way of SW) {
    await shown();
    if (mine !== run) return;
    await drag(way, mine);
    await sleep(GAP);
  }
  if (mine === run) { playing = false; dioxus.send('done'); }
};
while (true) {
  const said = await dioxus.recv();
  if (said === 'play') { run += 1; playing = true; play(run); }
  else if (said === 'stop') { stop(); }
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
    let mut playing = use_signal(|| false);
    let mut keys = use_signal(|| false);
    // Bumped to deal the cards again: the screen is keyed on it.
    let mut run = use_signal(|| 0u32);
    // Whether the screen has had a swipe since it was dealt, for Start over.
    let swiped = use_signal(|| false);
    let mut script = use_signal(|| None::<document::Eval>);
    // The screen draws in the browser only: its card images report their load to the stack,
    // which an image already loaded in the prerendered page would never do.
    let mut client = use_signal(|| false);
    use_effect(move || client.set(true));
    use_future(move || async move {
        if DECKS.is_empty() {
            return;
        }
        let mut demo = document::eval(DEMO_JS);
        if demo.send(DECKS.len()).is_err() {
            return;
        }
        script.set(Some(demo));
        if let Ok(first) = demo.recv::<usize>().await {
            deck_at.set(first);
        }
        while let Ok(said) = demo.recv::<String>().await {
            match said.as_str() {
                "done" | "stopped" => playing.set(false),
                "keys-on" => keys.set(true),
                "keys-off" => keys.set(false),
                _ => {}
            }
        }
    });
    let tell = move |what: &str| {
        if let Some(demo) = script() {
            // A closed script means Play can't move the screen, which is still the visitor's.
            let _ = demo.send(what);
        }
    };
    let mut deal = move || {
        let mut swiped = swiped;
        swiped.set(false);
        run.with_mut(|n| *n = n.wrapping_add(1));
    };
    let Some(deck) = DECKS.get(deck_at()).or_else(|| DECKS.first()) else {
        return rsx! {};
    };
    let deck = deck.clone();

    rsx! {
        DemoStyle {}
        section {
            class: "home-demo",
            "aria-label": "How swiping builds a deck",
            h2 { class: "sr-only", "Swipe to build" }
            div { class: "home-demo-frame",
                for run in client().then_some(run()) {
                    DemoScreen {
                        key: "{run}",
                        deck: deck.clone(),
                        keys: keys(),
                        swiped,
                        on_refresh: move |()| {
                            tell("stop");
                            deal();
                        },
                    }
                }
            }
            div { class: "home-demo-foot",
                button {
                    class: "btn-action home-demo-play",
                    r#type: "button",
                    "aria-pressed": "{playing()}",
                    onclick: move |_| {
                        if playing() {
                            playing.set(false);
                            tell("stop");
                        } else {
                            deal();
                            playing.set(true);
                            tell("play");
                        }
                    },
                    if playing() { "Stop" } else { "Play" }
                }
                if swiped() && !playing() {
                    button {
                        class: "btn-action home-demo-reset",
                        r#type: "button",
                        onclick: move |_| deal(),
                        "Start over"
                    }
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

/// One swipe the visitor made: which of the deck's cards, which way, and on which pile.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Taken {
    /// The card's place in the deck's cards.
    card: usize,
    swipe: Swipe,
    from: Source,
}

/// What became of the deck's cards after `taken`, in order: each card's last swipe decides.
/// Search holds the cards never swiped, Maybe the ones last swiped up, and the drawer the ones
/// last swiped right, in the order they were added.
#[derive(Debug, Clone, PartialEq, Default)]
struct Piles {
    search: Vec<usize>,
    maybe: Vec<usize>,
    added: Vec<usize>,
}

impl Piles {
    /// The piles for `count` cards after `taken`.
    fn after(count: usize, taken: &[Taken]) -> Self {
        let last = |card: usize| taken.iter().rev().find(|t| t.card == card).map(|t| t.swipe);
        let search = (0..count).filter(|&card| last(card).is_none()).collect();
        let maybe = (0..count)
            .filter(|&card| last(card) == Some(Swipe::Up))
            .collect();
        let mut added: Vec<usize> = Vec::new();
        for t in taken {
            added.retain(|&card| card != t.card);
            if t.swipe == Swipe::Right {
                added.push(t.card);
            }
        }
        Self {
            search,
            maybe,
            added,
        }
    }

    /// The pile `source` deals.
    fn of(&self, source: Source) -> &[usize] {
        match source {
            Source::Search => &self.search,
            Source::Maybeboard => &self.maybe,
        }
    }
}

/// The From chip's word for `swipe` on `from`'s pile, as Add says it.
fn word_for(swipe: Swipe, from: Source) -> &'static str {
    confirm::chip_word(match (swipe, from) {
        (Swipe::Right, Source::Search) => add_cards::ADDED_TO_DECK,
        (Swipe::Right, Source::Maybeboard) => add_cards::MOVED_TO_MAINBOARD_CHIP,
        (Swipe::Up, _) => add_cards::ADDED_TO_MAYBEBOARD,
        (Swipe::Left | Swipe::Down, _) => add_cards::SKIPPED,
    })
}

/// The From chip's word for undoing `swipe`.
fn undid_word(swipe: Swipe) -> &'static str {
    confirm::chip_word(match swipe {
        Swipe::Right => add_cards::UNDID_ADD,
        Swipe::Up => add_cards::UNDID_MAYBEBOARD,
        Swipe::Left | Swipe::Down => add_cards::UNDID_SKIP,
    })
}

/// The arrow keys and the swipe letters on `control`, routed as Add routes them. Mounted only
/// while the visitor has hold of the demo, so the page keeps its keys otherwise.
#[component]
fn DemoKeys(control: SwipeControl, card_on_top: Callback<(), bool>, on_undo: Callback<()>) -> Element {
    use_swipe_keys_or_undo(control, SEARCH_SWIPES.to_vec(), card_on_top, on_undo);
    rsx! {}
}

/// Add cards on a wide window for `deck`: the Deck drawer at the left, From and the stack in the
/// middle, the top card's details at the right and the swipe dock at the bottom right. Every
/// swipe is the visitor's (or Play's) and stays on the page; an add joins the drawer's charts and
/// down undoes. `keys` mounts the arrow keys. `swiped` is set once anything is swiped, and
/// `on_refresh` is the dock's Refresh, which deals again.
#[component]
fn DemoScreen(
    deck: DemoDeck,
    keys: bool,
    swiped: Signal<bool>,
    on_refresh: EventHandler<()>,
) -> Element {
    let mut taken = use_signal(Vec::<Taken>::new);
    let mut source = use_signal(|| Source::Search);
    let mut said = use_signal(|| None::<(u32, String)>);
    let mut entering = use_signal(|| None::<Direction>);
    let control = use_swipe_control();
    let mut say = move |word: &str| {
        let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
        said.set(Some((count, word.to_owned())));
    };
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
    // The charts' `?` buttons, as the app draws them.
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
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);

    let count = deck.cards.len();
    let piles = use_memo(move || Piles::after(count, &taken.read()));
    let card_on_top = Callback::new(move |()| !piles.peek().of(*source.peek()).is_empty());
    let undo = Callback::new(move |()| {
        let from = *source.peek();
        let at = taken.peek().iter().rposition(|t| t.from == from);
        let Some(at) = at else {
            return;
        };
        let back = taken.write().remove(at);
        entering.set(back.swipe.exit());
        say(undid_word(back.swipe));
    });

    let at = source();
    let piles = piles.read();
    let cards_of = |places: &[usize]| -> Vec<Card> {
        places
            .iter()
            .filter_map(|&card| deck.cards.get(card).cloned())
            .collect()
    };
    let pile = cards_of(piles.of(at));
    let added = cards_of(&piles.added);
    let order = piles.of(at).to_vec();
    drop(piles);
    let drawer = drawer_of(&deck.commander, &added);
    let top = pile.first().cloned();
    let next = pile.get(1).cloned();
    let card_shown = top.is_some();
    let can_undo = taken.read().iter().any(|t| t.from == at);
    let allowed = match at {
        Source::Search => SEARCH_SWIPES.to_vec(),
        Source::Maybeboard => MAYBE_SWIPES.to_vec(),
    };
    let buttons = match at {
        Source::Search => ADD_LABELS.buttons(),
        Source::Maybeboard => ADD_LABELS.without_up().buttons(),
    };
    let targets: Vec<Target> = SEND_DECKS
        .iter()
        .map(|&(id, name)| Target {
            id: Uuid::from_u128(id),
            name: name.to_owned(),
        })
        .collect();

    rsx! {
        if keys {
            DemoKeys { control, card_on_top, on_undo: undo }
        }
        div { class: "home-demo-screen",
            div { class: "web-deck-drawer",
                DeckDrawerBody { drawer }
            }
            div { class: "web-cards-swipe-main",
                div { class: "form-container",
                    FromRow {
                        picked: at,
                        on_pick: move |picked: Source| {
                            source.set(picked);
                            entering.set(None);
                            said.set(None);
                        },
                        said: said(),
                        at_end: !card_shown,
                    }
                    if card_shown {
                        div { class: "swipe-reveal",
                            SwipeStack {
                                key: "{at:?}",
                                cards: pile,
                                allowed,
                                control,
                                entering: entering(),
                                on_entered: move |()| entering.set(None),
                                on_swipe: move |(swipe, _): (Swipe, Card)| {
                                    if swipe == Swipe::Down {
                                        undo.call(());
                                        return;
                                    }
                                    let Some(&card) = order.first() else {
                                        return;
                                    };
                                    taken.write().push(Taken { card, swipe, from: at });
                                    entering.set(None);
                                    say(word_for(swipe, at));
                                    let mut swiped = swiped;
                                    swiped.set(true);
                                },
                            }
                        }
                    } else {
                        PileEnd { on_back: move |()| undo.call(()),
                            CardGhost { spans: at.end_note() }
                        }
                    }
                }
            }
            div { class: "web-swipe-details",
                if let Some(card) = top.clone() {
                    CardDetailsPanel {
                        key: "{card.scryfall_data.id}",
                        card: card.clone(),
                        on_image: move |()| control.lift(),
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
                    buttons,
                    right_tone: ADD_LABELS.right_tone,
                    card_on_top: card_shown,
                    can_undo,
                    on_undo: move |()| undo.call(()),
                    div { class: "action-dock",
                        if at == Source::Search {
                            button {
                                class: "action-dock-btn action-dock-on",
                                r#type: "button",
                                "aria-label": add_cards::SYNERGY,
                                "aria-pressed": "true",
                                BoltIcon {}
                            }
                        }
                        DockFilter { label: add_cards::FILTER, dot: false, onclick: |()| {} }
                        button {
                            class: "action-dock-btn",
                            r#type: "button",
                            "aria-label": add_cards::REFRESH,
                            onclick: move |_| on_refresh.call(()),
                            DockIcon { path: REFRESH }
                        }
                        DockEye { eye, disabled: !card_shown }
                    }
                }
            }
        }
        if let Some(card) = top {
            CardDetailsSheet {
                on_image: move |_| control.lift(),
                open: show_details,
                card,
            }
        }
        SendToPopup {
            open: send_open,
            decks: Some(targets),
            current: Some(Uuid::from_u128(1)),
            on_send: move |_| {
                let mut open = send_open;
                open.set(false);
            },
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
