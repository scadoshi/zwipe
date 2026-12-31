//! Home's demo under the hero: the web app's wide Add cards screen, built from the same
//! components, that a visitor works with their own hands. The top card swipes by drag, by the
//! dock's buttons and by the arrow keys; the Deck drawer's charts take each added card, the details follow the card on top, the
//! From chips switch to the cards swiped up, the eye opens the details below the breakpoint and
//! the filter narrows the cards on hand. The swipe screen's letter keys answer as on the web
//! while the demo is on screen. Nothing the visitor does is sent or saved. Play runs the scripted swipes from the first card for anyone who would
//! rather watch, and any press or key of the visitor's own stops it and hands the screen back.
//! Start over deals the cards again; the dock's Refresh deals the pile again and keeps the deck.
//! The visit keeps the run at the root ([`DemoKeep`]), so a set chip's page and the browser's Back
//! bring the demo back as the visitor left it.
//!
//! The decks are a commander with ten of its synergy cards each, baked into the site as the
//! server sends them (`home_demo.json`), so nothing waits on a session or the network. The deck
//! they join is a fixed 84 of 100 whose charts the demo carries as figures.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use components::hint::{ContentHintDialog, HintButton, HintHost, guide_for_one_time};
use components::icons::{BoltIcon, DockIcon, PLAY, REFRESH};
use components::keys::{
    Shortcut, ShortcutsList, swipe_screen_shortcut, use_global_keys, use_offer_shortcuts,
    use_page_keys, use_undo_key,
};
use components::swipe_stack::{
    Swipe, SwipeControl, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    ADD_LABELS, CardDetailsSheet, CardFilterPanel, CardGhost, CardStatsSource, DeckDrawerBody,
    DockEye, DockFilter, DockedDetails, FromRow, PanelSide, PileEnd, PrintingSheet, ScreenHint,
    SwipePanel, open_at_name, raise_toast, share_face, swipe_stack, use_details_eye,
    use_stat_hints, use_toast, use_wide,
};
use dioxus::prelude::*;
use serde::Deserialize;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::card_role::CardRole;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{
    Board, DeckCard, DeckEntry, DeckMetrics, Format, Quantity, deck_metrics,
};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::card::{HttpCardStats, HttpCardSwipes, HttpCommanderPicks};
use zwipe_ui::confirm;
use zwipe_ui::deck::drawer::{DeckDrawer, Totals, Verb, ZoneCard};
use zwipe_ui::deck_signals::DeckFill;
use zwipe_ui::filter::AddContext;
use zwipe_ui::filter::draft::{self, ResetRule, SheetConfig};
use zwipe_ui::hint::{HintTopic, one_time};
use zwipe_ui::screens::add_cards::{self, Source};
use zwipe_ui::screens::card_lookup::CardStats;
use zwipe_ui::shortcuts::{
    self, FILTER_NAME_ROW, FLIP_ROW, IMAGE_ROW, PRINTINGS_ROW, ScreenKeys, UNDO_COMBO,
};
use zwipe_ui::stack::Direction;
use zwipe_ui::stores::catalog::Kind;
use zwipe_ui::toast::Toast;

use crate::catalog::{SiteCatalog, use_set_chips};
use crate::components::card_sources::use_printings_source;
use crate::components::{
    DemoExamplesStyle, Examples, ScreenStyle, use_describe_tag, use_tag_browser,
};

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

/// Every card baked into `home_demo.json`, each once, commanders left out: what Search deals with
/// Synergy off, where the filter's commander colors and legality pick from them.
static EVERY_CARD: LazyLock<Vec<Card>> = LazyLock::new(|| {
    let decks = serde_json::from_str::<Vec<DemoDeck>>(include_str!("../home_demo.json"))
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    decks
        .into_iter()
        .flat_map(|deck| deck.cards)
        .filter(|card| seen.insert(card.scryfall_data.name.clone()))
        .collect()
});

/// The Pause icon for Play while it runs: two solid bars.
const PAUSE: &str = "M10 5.5V18.5Q10 20.5 8 20.5Q6 20.5 6 18.5V5.5Q6 3.5 8 3.5Q10 3.5 10 5.5ZM18 5.5V18.5Q18 20.5 16 20.5Q14 20.5 14 18.5V5.5Q14 3.5 16 3.5Q18 3.5 18 5.5Z";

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
const BASE_COLORS: [(&str, usize); 4] =
    [("white", 27), ("blue", 29), ("red", 26), ("colorless", 14)];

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
/// It then tells the page when the demo's keys should answer (`keys-on`, `keys-off`): while
/// most of the demo is on screen or focus is inside it, so the keys never act on a demo out of
/// sight and the rest of the page keeps its arrow-key scrolling.
///
/// On `play` it waits for the screen the page has just dealt again, then drags the top card
/// nine times (add, skip, maybe) with pointer events, the gesture a mouse makes, so the stack's
/// own swipe takes each one: a press, 26 frames' drag along the swipe's way over 380
/// milliseconds, a release, then 650 before the next. It waits while less than a fifth of the
/// demo shows and goes on once half of it does, then tells the page `done`. Any press inside the
/// screen or any key of the visitor's own (a trusted event, never its own synthetic ones) stops
/// it at once. The press is heard on the window, as the swipe stack's own window listener stops a
/// press on the top card from reaching the document. A drag under way is cancelled there and
/// then, so the card springs back and the visitor's own press takes it, and it tells the page
/// `stopped`. So does `stop`. A synthetic press has no pointer to capture, so the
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
  setKeys(share >= 0.6 || seen >= innerHeight * 0.6 || demo.contains(document.activeElement));
};
addEventListener('scroll', check, { passive: true });
addEventListener('resize', check);
const poll = setInterval(() => (demo.isConnected ? check() : clearInterval(poll)), 250);
check();
let run = 0, playing = false, letGo = null;
const stop = () => { if (playing) { playing = false; run += 1; if (letGo) letGo(); dioxus.send('stopped'); } };
addEventListener('pointerdown', (e) => {
  if (!e.isTrusted) return;
  if (e.target.closest && e.target.closest('.home-demo-frame')) stop();
}, true);
document.addEventListener('focusin', check);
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
  letGo = () => { letGo = null; fire('pointercancel', x0, y0); };
  const t0 = performance.now();
  let x = x0, y = y0;
  for (let t = 0; t < 1;) {
    await frame();
    if (mine !== run) { if (letGo) letGo(); return; }
    t = Math.min(1, (performance.now() - t0) / DRAG);
    const e = t * t * (3 - 2 * t);
    x = x0 + dx * REACH * e;
    y = y0 + dy * REACH * e - Math.abs(dx) * 14 * Math.sin(Math.PI * e);
    fire('pointermove', x, y);
  }
  letGo = null;
  fire('pointerup', x, y);
};
let step = 0;
const play = async (mine) => {
  await frame();
  await frame();
  await sleep(LEAD);
  for (; step < SW.length; step += 1) {
    await shown();
    if (mine !== run) return;
    await drag(SW[step], mine);
    if (mine !== run) return;
    await sleep(GAP);
  }
  if (mine === run) { step = 0; playing = false; dioxus.send('done'); }
};
while (true) {
  const said = await dioxus.recv();
  if (said === 'play') { step = 0; run += 1; playing = true; play(run); }
  else if (said === 'resume') { run += 1; playing = true; play(run); }
  else if (said === 'stop') { stop(); }
}
";

/// The demo, or nothing if the baked decks are missing.
/// Where the visitor left the demo: the deck, every swipe, how far back Undo reaches, the pile on
/// show, the filter and whether anything was swiped. Kept for the visit, not saved anywhere.
#[derive(Debug, Clone, PartialEq)]
struct DemoRun {
    deck_at: usize,
    taken: Vec<Taken>,
    undo_floor: usize,
    source: Source,
    filter: CardQueryBuilder,
    swiped: bool,
}

/// The visit's demo run, under the root, which outlives Home: leaving for a set's page and coming
/// back picks the run up where it was. Start over and Play clear it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoKeep(Signal<Option<DemoRun>>);

/// Provides the [`DemoKeep`] under the root. Call once, in the root, which never unmounts.
pub(crate) fn use_demo_keep() {
    use_context_provider(|| DemoKeep(Signal::new_in_scope(None, ScopeId::ROOT)));
}

#[component]
pub(crate) fn HomeDemo() -> Element {
    let DemoKeep(mut kept) = use_context();
    // A run kept from earlier in the visit picks its deck again over the script's pick.
    let resumed = kept.peek().as_ref().map(|run| run.deck_at);
    let mut deck_at = use_signal(move || resumed.unwrap_or(0));
    let mut playing = use_signal(|| false);
    // A run paused partway: Play resumes it; Start over or the run's end clears it.
    let mut paused = use_signal(|| false);
    let mut keys = use_signal(|| false);
    // Bumped to deal the cards again: the screen is keyed on it.
    let mut run = use_signal(|| 0u32);
    // Whether the screen has had a swipe since it was dealt, for Start over.
    let swiped = use_signal(move || kept.peek().as_ref().is_some_and(|run| run.swiped));
    let mut script = use_signal(|| None::<document::Eval>);
    // The screen draws in the browser only: its card images report their load to the stack,
    // which an image already loaded in the prerendered page would never do.
    let mut client = use_signal(|| false);
    // The details' set chip draws its set's symbol from the catalog and opens the set's page.
    let catalog = use_context::<SiteCatalog>();
    use_set_chips();
    use_effect(move || {
        client.set(true);
        catalog.ensure_set_catalog();
    });
    use_future(move || async move {
        if DECKS.is_empty() {
            return;
        }
        let mut demo = document::eval(DEMO_JS);
        if demo.send(DECKS.len()).is_err() {
            return;
        }
        script.set(Some(demo));
        if let Ok(first) = demo.recv::<usize>().await
            && resumed.is_none()
        {
            deck_at.set(first);
        }
        while let Ok(said) = demo.recv::<String>().await {
            match said.as_str() {
                "done" => {
                    playing.set(false);
                    paused.set(false);
                }
                // The visitor took over partway (a press or a key): Play picks the run up again.
                "stopped" => {
                    playing.set(false);
                    paused.set(true);
                }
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
        paused.set(false);
        kept.set(None);
        run.with_mut(|n| *n = n.wrapping_add(1));
    };
    let at = deck_at();
    let Some(deck) = DECKS.get(at).or_else(|| DECKS.first()) else {
        return rsx! {};
    };
    let deck = deck.clone();

    rsx! {
        ScreenStyle {}
        DemoExamplesStyle {}
        section {
            class: "home-demo",
            "aria-label": "How swiping builds a deck",
            h2 { class: "sr-only", "Swipe to build" }
            div { class: "home-demo-frame",
                for run in client().then_some(run()) {
                    DemoScreen {
                        key: "{run}",
                        deck: deck.clone(),
                        deck_at: at,
                        keys: keys(),
                        swiped,
                        on_refresh: move |()| tell("stop"),
                    }
                }
            }
            div { class: "home-demo-foot",
                button {
                    class: "btn-action btn-icon home-demo-play",
                    r#type: "button",
                    "aria-pressed": "{playing()}",
                    "aria-label": if playing() { "Pause" } else { "Play" },
                    title: if playing() { "Pause" } else { "Play" },
                    onclick: move |_| {
                        if playing() {
                            playing.set(false);
                            paused.set(true);
                            tell("stop");
                        } else if paused() {
                            playing.set(true);
                            tell("resume");
                        } else {
                            deal();
                            playing.set(true);
                            tell("play");
                        }
                    },
                    DockIcon { path: if playing() { PAUSE } else { PLAY } }
                }
                if swiped() && !playing() {
                    button {
                        class: "btn-action btn-icon home-demo-reset",
                        r#type: "button",
                        "aria-label": "Start over",
                        title: "Start over",
                        onclick: move |_| deal(),
                        DockIcon { path: REFRESH }
                    }
                }
            }
        }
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
/// Search holds the cards Search deals that were never swiped, Maybe the ones last swiped up, and
/// the drawer the ones last swiped right, in the order they were added.
#[derive(Debug, Clone, PartialEq, Default)]
struct Piles {
    search: Vec<usize>,
    maybe: Vec<usize>,
    added: Vec<usize>,
}

impl Piles {
    /// The piles for `count` cards after `taken`, Search dealing `pool`.
    fn after(count: usize, pool: &[usize], taken: &[Taken]) -> Self {
        let last = |card: usize| taken.iter().rev().find(|t| t.card == card).map(|t| t.swipe);
        let search = pool
            .iter()
            .copied()
            .filter(|&card| last(card).is_none())
            .collect();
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

/// The cards Search deals under `filter`: the places of `cards` the filter lets through. With
/// Synergy on, only the first `synergy` of them, the commander's synergy cards, best first unless
/// the filter sorts them; with it off, every card in the filter's order, most played first when
/// it sets none, as Add's search sorts. This is the demo's one card source; a live search would
/// answer here instead.
fn search_pool(cards: &[Card], synergy: usize, filter: &CardQueryBuilder) -> Vec<usize> {
    let reach = if filter.synergy() {
        synergy.min(cards.len())
    } else {
        cards.len()
    };
    let Ok(criteria) = filter.build_criteria() else {
        return (0..reach).collect();
    };
    let mut hits: Vec<(usize, &Card)> = cards
        .iter()
        .take(reach)
        .enumerate()
        .filter(|(_, card)| criteria.matches(card))
        .collect();
    let sort = filter
        .sort()
        .or_else(|| (!filter.synergy()).then_some(CardSortKey::EdhrecRank));
    if let Some(key) = sort {
        let direction = filter.direction();
        hits.sort_by(|(_, a), (_, b)| {
            key.compare_in(&a.scryfall_data, &b.scryfall_data, direction)
        });
    }
    hits.into_iter().map(|(at, _)| at).collect()
}

/// The deck facts the demo's filter starts from, as Add reads them off a Commander deck led by
/// `commander`: its format, its colors and a commander for Synergy.
fn context_of(commander: &Card) -> AddContext {
    AddContext {
        format: Some(Format::Commander),
        colors: Some(commander.scryfall_data.color_identity.clone()),
        has_commander: true,
        lands_at_target: false,
    }
}

/// The filter Add opens with for `context`: the deck's legality and colors, Synergy on.
fn seeded_filter(context: &AddContext) -> CardQueryBuilder {
    let mut filter = CardQueryBuilder::default();
    context.apply_deck_context(&mut filter);
    filter.set_synergy(true);
    filter
}

/// The keys the shortcuts sheet lists on the demo: the web Add screen's, less Send to, which
/// zwipe.net has no decks for. Synergy's `s` and the up swipe only on Search, and `d` only
/// where the details are not already beside the card (`wide`).
fn demo_shortcuts(on_search: bool, wide: bool) -> ShortcutsList {
    let labels = if on_search {
        ADD_LABELS
    } else {
        ADD_LABELS.without_up()
    };
    let swipe = [
        Some((&["→", "l"][..], labels.right)),
        Some((&["←", "h"][..], labels.left)),
        labels.up.map(|up| (&["↑", "k"][..], up)),
        Some((&["↓", "j", "u", UNDO_COMBO][..], labels.down)),
    ];
    let details = (!wide).then_some((&["d"][..], "Card details"));
    let card = details.into_iter().chain([
        PRINTINGS_ROW,
        (&["i"][..], IMAGE_ROW),
        (&["v"][..], FLIP_ROW),
    ]);
    let synergy = on_search.then_some((&["s"][..], "Synergy on or off"));
    let page = [
        (&["f"][..], "Filter"),
        FILTER_NAME_ROW,
        (&["r"][..], "Refresh"),
    ]
    .into_iter()
    .chain(synergy);
    let groups = shortcuts::sheet_groups(ScreenKeys {
        swipe: swipe.into_iter().flatten().collect(),
        card: card.collect(),
        page: page.collect(),
        ..ScreenKeys::default()
    });
    ShortcutsList {
        groups,
        note: None,
        claims_steps: true,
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

/// The web Add screen's keys on the demo: the arrows and `hjkl` swipe, `u` undoes, and the
/// letters do what their dock buttons do, through the swipe screens' shared key map; `?` opens
/// the screen's hint (`on_hint`) and Shift+H the shortcuts sheet with the demo's keys (`list`).
/// Mounted only while the demo is on screen or holds focus, so the page keeps its keys otherwise.
#[component]
fn DemoKeys(
    control: SwipeControl,
    card_on_top: Callback<(), bool>,
    on_undo: Callback<()>,
    on_key: Callback<Shortcut>,
    on_hint: Callback<()>,
    list: ShortcutsList,
) -> Element {
    use_global_keys(Some(on_hint));
    use_offer_shortcuts(list);
    use_swipe_keys_or_undo(control, SEARCH_SWIPES.to_vec(), card_on_top, on_undo);
    use_undo_key(on_undo);
    use_page_keys(Callback::new(move |key: String| {
        if let Some(shortcut) = swipe_screen_shortcut(&key) {
            on_key.call(shortcut);
        }
    }));
    rsx! {}
}

/// Add cards on a wide window for `deck`: the Deck drawer at the left, From and the stack in the
/// middle, the top card's details at the right and the swipe dock at the bottom right. Every
/// swipe is the visitor's (or Play's) and stays on the page; an add joins the drawer's charts and
/// down undoes. The filter narrows the cards Search deals ([`search_pool`]). `keys` mounts the
/// keys. `swiped` is set once anything is swiped. The dock's Refresh deals the pile again and keeps
/// the deck, as Add's does, and tells the page through `on_refresh`.
#[component]
fn DemoScreen(
    deck: DemoDeck,
    deck_at: usize,
    keys: bool,
    swiped: Signal<bool>,
    on_refresh: EventHandler<()>,
) -> Element {
    let DemoKeep(mut kept) = use_context();
    // The run kept from earlier in the visit, when it was on this deck.
    let resumed = kept.peek().clone().filter(|run| run.deck_at == deck_at);
    let resumed_taken = resumed.as_ref().map(|run| run.taken.clone());
    let mut taken = use_signal(move || resumed_taken.unwrap_or_default());
    // Undo reaches back only to the last Refresh, as Add's does.
    let resumed_floor = resumed.as_ref().map(|run| run.undo_floor);
    let mut undo_floor = use_signal(move || resumed_floor.unwrap_or(0));
    // Bumped by Refresh, so the stack deals its pile in again.
    let mut dealt = use_signal(|| 0u32);
    let resumed_source = resumed.as_ref().map(|run| run.source);
    let mut source = use_signal(move || resumed_source.unwrap_or(Source::Search));
    let mut said = use_signal(|| None::<(u32, String)>);
    // A card role's tags open their descriptions, and Examples opens a tag's cards over the
    // screen, as on Add.
    let describe_tag = use_describe_tag();
    let mut examples_open = use_signal(|| false);
    let mut examples_slug = use_signal(String::new);
    let on_examples = use_callback(move |slug: String| {
        examples_slug.set(slug);
        examples_open.set(true);
    });
    let mut entering = use_signal(|| None::<Direction>);
    let context = context_of(&deck.commander);
    let start = seeded_filter(&context);
    let resumed_filter = resumed.map(|run| run.filter);
    let mut filter = use_signal(move || resumed_filter.unwrap_or(start));
    // Every change to the run is kept for the visit.
    use_effect(move || {
        let run = DemoRun {
            deck_at,
            taken: taken(),
            undo_floor: undo_floor(),
            source: source(),
            filter: filter(),
            swiped: swiped(),
        };
        kept.set(Some(run));
    });
    let mut filter_open = use_signal(|| false);
    // The top card's printings, from `p`, fetched as the sheet asks.
    use_printings_source();
    // The face each card shows, the front where it has none: its stack image, its docked details
    // and its drawer show it, and Flip and `v` turn it.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut printing_open = use_signal(|| false);
    // The pickers' lists and the oracle tag dictionary read the site's catalog, fetched as the
    // filter asks.
    let cache: SiteCatalog = use_context();
    let tag_browser = use_tag_browser();
    let toast = use_toast();
    let control = use_swipe_control();
    let lifted = use_signal(|| None);
    let mut say = move |word: &str| {
        let count = said.peek().as_ref().map_or(0, |(n, _)| n.wrapping_add(1));
        said.set(Some((count, word.to_owned())));
    };
    // The details' stats are the visitor's own: every card's counts from the demo's swipes, kept
    // up to date below, and zero for a card asked about that the demo doesn't deal. Their folds
    // start shut, so the screen shows the fold headings as the app does.
    let mut stats = use_signal(HashMap::<Uuid, CardStats>::new);
    use_context_provider(|| CardStatsSource {
        results: stats,
        request: Callback::new(move |id: Uuid| {
            stats
                .write()
                .insert(id, CardStats::Loaded(stats_of(None, &[], false)));
        }),
    });
    let mut hint_open = use_signal(|| false);
    let on_hint = use_callback(move |()| hint_open.set(true));
    let hint: Signal<Option<Callback<()>>> = use_signal(move || Some(on_hint));
    use_context_provider(|| ScreenHint(hint.into()));
    let wide = use_wide();
    // The charts' `?` buttons, as the app draws them.
    let topic = use_signal(|| None::<HintTopic>);
    use_context_provider(|| topic);
    use_stat_hints();
    // The filter's `?` hints, as the set page's: one by the sheet's title, one in Roles and tags.
    let mut filter_hint_open = use_signal(|| false);
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);

    // The deck's synergy cards first, then every other baked card, for Synergy off.
    let synergy_count = deck.cards.len();
    let all_cards: Vec<Card> = {
        let commander = deck.commander.scryfall_data.name.as_str();
        let mut all = deck.cards.clone();
        let extra: Vec<Card> = EVERY_CARD
            .iter()
            .filter(|card| {
                let name = card.scryfall_data.name.as_str();
                name != commander && !all.iter().any(|have| have.scryfall_data.name == name)
            })
            .cloned()
            .collect();
        all.extend(extra);
        all
    };
    let count = all_cards.len();
    let cards = all_cards.clone();
    let pool = use_memo(move || search_pool(&cards, synergy_count, &filter.read()));
    let piles = use_memo(move || Piles::after(count, &pool.read(), &taken.read()));
    let oracle_ids: Vec<Option<Uuid>> = all_cards
        .iter()
        .map(|card| card.scryfall_data.oracle_id)
        .collect();
    use_effect(move || {
        let taken = taken.read();
        let piles = piles.read();
        let top = piles.of(source()).first().copied();
        let figures: HashMap<Uuid, CardStats> = oracle_ids
            .iter()
            .enumerate()
            .filter_map(|(card, id)| {
                let mut stats = stats_of(Some(card), &taken, piles.added.contains(&card));
                if top == Some(card)
                    && let Some(swipes) = stats.swipes.as_mut()
                {
                    // The card on top is being dealt now.
                    swipes.shown = swipes.shown.saturating_add(1);
                }
                id.map(|id| (id, CardStats::Loaded(stats)))
            })
            .collect();
        stats.set(figures);
    });
    let card_on_top = Callback::new(move |()| !piles.peek().of(*source.peek()).is_empty());
    let undo = Callback::new(move |()| {
        let from = *source.peek();
        let floor = *undo_floor.peek();
        let at = taken
            .peek()
            .iter()
            .enumerate()
            .skip(floor)
            .rev()
            .find(|(_, t)| t.from == from)
            .map(|(at, _)| at);
        let Some(at) = at else {
            return;
        };
        let back = taken.write().remove(at);
        entering.set(back.swipe.exit());
        say(undid_word(back.swipe));
    });
    // Synergy on or off, from its dock button or `s`: only on Search, where the button shows.
    let mut toggle_synergy = move || {
        if *source.peek() == Source::Search {
            let on = filter.peek().synergy();
            filter.write().set_synergy(!on);
            entering.set(None);
        }
    };
    let refresh = Callback::new(move |()| {
        let reached = taken.peek().len();
        undo_floor.set(reached);
        dealt.with_mut(|n| *n = n.wrapping_add(1));
        entering.set(None);
        on_refresh.call(());
    });
    let on_key = Callback::new(move |shortcut: Shortcut| match shortcut {
        Shortcut::Details => {
            if card_on_top.call(()) {
                eye.press();
            }
        }
        Shortcut::Printings => {
            if card_on_top.call(()) {
                printing_open.set(true);
            }
        }
        Shortcut::Image => control.lift(),
        Shortcut::Flip => swipe_stack::flip_top_card(),
        Shortcut::Filter => filter_open.set(true),
        Shortcut::FilterByName => open_at_name(filter_open),
        Shortcut::Refresh => refresh.call(()),
        Shortcut::Synergy => toggle_synergy(),
        // The swipes come through the swipe keys; zwipe.net has no decks to send to.
        Shortcut::Swipe(_) | Shortcut::SendTo => {}
    });

    let at = source();
    let piles = piles.read();
    let cards_of = |places: &[usize]| -> Vec<Card> {
        places
            .iter()
            .filter_map(|&card| all_cards.get(card).cloned())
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
    let can_undo = taken.read().iter().skip(undo_floor()).any(|t| t.from == at);
    let dot = at == Source::Search && context.shows_dot(&filter.read());
    let filter_on = at == Source::Search && context.filter_on(&filter.read());
    let reset = match at {
        Source::Search => ResetRule::AddSearch(context),
        Source::Maybeboard => ResetRule::AddMaybeboard,
    };
    let cleared = draft::cleared(&reset, &filter.read());
    let mut apply_filter = move |applied: CardQueryBuilder| {
        filter.set(applied);
        entering.set(None);
    };
    let synergy_on = filter.read().synergy();
    let allowed = match at {
        Source::Search => SEARCH_SWIPES.to_vec(),
        Source::Maybeboard => MAYBE_SWIPES.to_vec(),
    };
    let buttons = match at {
        Source::Search => ADD_LABELS.buttons(),
        Source::Maybeboard => ADD_LABELS.without_up().buttons(),
    };

    rsx! {
        if keys {
            DemoKeys {
                control,
                card_on_top,
                on_undo: undo,
                on_key,
                on_hint,
                list: demo_shortcuts(at == Source::Search, wide()),
            }
        }
        div { class: "home-demo-screen",
            SwipePanel { side: PanelSide::Left,
                DeckDrawerBody { drawer, page_title: false }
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
                                key: "{at:?}{dealt}",
                                lift_target: lifted,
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
                                faces,
                            }
                        }
                    } else {
                        PileEnd { on_back: move |()| undo.call(()),
                            CardGhost { spans: at.end_note() }
                        }
                    }
                }
            }
            SwipePanel { side: PanelSide::Right,
                if let Some(card) = top.clone() {
                    DockedDetails {
                        key: "{card.scryfall_data.id}",
                        card,
                        next,
                        faces,
                        on_image: move |()| control.lift(),
                        describe_tag,
                        on_examples,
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
                                class: if synergy_on { "action-dock-btn action-dock-on" } else { "action-dock-btn" },
                                r#type: "button",
                                "aria-label": add_cards::SYNERGY,
                                "aria-pressed": "{synergy_on}",
                                onclick: move |_| toggle_synergy(),
                                BoltIcon {}
                            }
                        }
                        DockFilter {
                            label: add_cards::FILTER,
                            dot,
                            active: filter_on,
                            onclick: move |()| filter_open.set(true),
                            on_reset: move |()| {
                                if let Some(reset) = cleared.clone() {
                                    apply_filter(reset);
                                }
                            },
                        }
                        button {
                            class: "action-dock-btn",
                            r#type: "button",
                            "aria-label": add_cards::REFRESH,
                            onclick: move |_| refresh.call(()),
                            DockIcon { path: REFRESH }
                        }
                        DockEye { eye, disabled: !card_shown }
                    }
                }
            }
        }
        // The sheets the screen opens, under the screen's rules but outside its clip.
        div { class: "home-demo-layer",
            swipe_stack::StackLift { card: lifted }
            if let Some(card) = top {
                CardDetailsSheet {
                    on_image: move |_| control.lift(),
                    open: show_details,
                    card: card.clone(),
                    face: faces.read().get(&card.scryfall_data.id).copied().unwrap_or(0),
                    on_face_change: share_face(Some(faces), card.scryfall_data.id),
                    describe_tag,
                    on_examples,
                }
                PrintingSheet { card, open: printing_open }
            }
            CardFilterPanel {
                open: filter_open,
                filter,
                config: SheetConfig {
                    show_format: true,
                    validate: at == Source::Search,
                    deck_format: (at == Source::Search).then_some(Format::Commander),
                    reset,
                    ..SheetConfig::default()
                },
                on_apply: apply_filter,
                catalog: cache.0,
                on_need: move |kinds: &'static [Kind]| cache.ensure(kinds),
                dictionary: tag_browser,
                on_toast: move |t: Toast| raise_toast(toast, &t),
                on_hint: move |()| filter_hint_open.set(true),
                oracle_tags_info: rsx! {
                    HintButton { topic: HintTopic::FilterOracleTags }
                },
                hint: rsx! {
                    if let Some(content) = one_time::content_for(OneTimeHint::Filter) {
                        ContentHintDialog {
                            open: filter_hint_open,
                            content,
                            actions: guide_for_one_time(OneTimeHint::Filter),
                        }
                    }
                },
            }
            if examples_open() {
                for slug in [examples_slug()] {
                    Examples { key: "{slug}", open: examples_open, slug }
                }
            }
            HintHost {}
            if let Some(content) = one_time::content_for(OneTimeHint::AddDeckCards) {
                ContentHintDialog {
                    open: hint_open,
                    content,
                    actions: guide_for_one_time(OneTimeHint::AddDeckCards),
                }
            }
        }
    }
}

/// The stats the demo's details show for the card at place `card`: its swipes in `taken`, and one
/// deck when it is `in_deck`, the visitor's. No place (a card the demo doesn't deal) and no swipes
/// read as zero.
fn stats_of(card: Option<usize>, taken: &[Taken], in_deck: bool) -> HttpCardStats {
    let mut swipes = HttpCardSwipes::default();
    for t in taken.iter().filter(|t| Some(t.card) == card) {
        swipes.shown = swipes.shown.saturating_add(1);
        let kind = match t.swipe {
            Swipe::Right => &mut swipes.added,
            Swipe::Left => &mut swipes.skipped,
            Swipe::Up => &mut swipes.maybed,
            Swipe::Down => continue,
        };
        *kind = kind.saturating_add(1);
    }
    HttpCardStats {
        in_decks: Some(u64::from(in_deck)),
        mvp_decks: Some(0),
        swipes: Some(swipes),
        decks_led: Some(0),
        commander_picks: Some(HttpCommanderPicks::default()),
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
        off_size: !zwipe_ui::deck::count_fits_format(format, cards),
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
