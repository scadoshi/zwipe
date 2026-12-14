//! Home's self-playing demo under the intro: a deck builds itself. Once the section is half on
//! screen it plays on its own clock through three beats, one line of text each, and pauses while
//! it is scrolled away. First the cards are swiped in the middle (add, skip, maybe) while the
//! deck's stats tick at the left and the card on top's details change at the right, as on the
//! wide swipe screen. Then the commander's cards line up in synergy order, and last a card shows
//! its role with the role's plain definition. At the end a Replay button starts it over.
//!
//! The deck is a commander from a short demo list with ten of its synergy cards, baked into the
//! site (`home_demo.json`), so nothing waits on a session or the network. A small script keeps
//! the clock: it moves the cards itself, every frame a function of the time played alone, and
//! tells the page only when the swipe or the beat changes, which redraws the stats and details.
//! With reduced motion nothing moves: the finished deck and the three beats stand in flow.

use std::sync::LazyLock;

use components::{ColorBars, OracleText};
use dioxus::prelude::*;
use serde::Deserialize;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_ui::colors::Bar;

/// One card of a demo deck, as Scryfall prints it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct DemoCard {
    name: String,
    /// The mana cost in Scryfall's `{1}{U}` notation.
    cost: String,
    /// The mana value.
    cmc: f64,
    #[serde(rename = "type")]
    type_line: String,
    text: String,
    /// Color letters, `W` through `G`.
    colors: Vec<String>,
    /// The price in dollars, as Scryfall writes it.
    usd: String,
    /// Scryfall's normal image.
    img: String,
    /// The card's role in the deck, tagged by hand.
    #[serde(default)]
    role: String,
}

impl DemoCard {
    /// The curve's column for the card: its mana value, with 7 and up in the last.
    fn curve_slot(&self) -> usize {
        (0..CURVE_SLOTS)
            .find(|slot| {
                u8::try_from(*slot).map_or(true, |slot| f64::from(slot) >= self.cmc.round())
            })
            .unwrap_or(CURVE_SLOTS.saturating_sub(1))
    }

    fn price(&self) -> f64 {
        self.usd.parse().unwrap_or(0.0)
    }

    /// Scryfall's art crop of the card.
    fn art(&self) -> String {
        self.img.replace("/normal/", "/art_crop/")
    }
}

/// A demo deck: its commander and ten of its synergy cards, best first.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct DemoDeck {
    commander: DemoCard,
    cards: Vec<DemoCard>,
}

/// The demo decks in [`SHOWN`], empty if the file does not parse, when the demo leaves itself out.
static DECKS: LazyLock<Vec<DemoDeck>> = LazyLock::new(|| {
    serde_json::from_str::<Vec<DemoDeck>>(include_str!("../home_demo.json"))
        .unwrap_or_default()
        .into_iter()
        .filter(|deck| SHOWN.contains(&deck.commander.name.as_str()))
        .collect()
});

/// What each of the demo's nine swipes does; the tenth card stays on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Play {
    Add,
    Skip,
    Maybe,
}

const SWIPES: [Play; 9] = [
    Play::Add,
    Play::Add,
    Play::Add,
    Play::Skip,
    Play::Add,
    Play::Maybe,
    Play::Add,
    Play::Add,
    Play::Skip,
];

/// The deck the swipes add to: 84 of 100 cards already in, their curve, and their price.
const BASE_COUNT: usize = 84;
const BASE_CURVE: [u32; CURVE_SLOTS] = [2, 9, 12, 11, 8, 5, 3, 2];
const BASE_PRICE: f64 = 186.4;

/// Mana values 0 through 6, then 7 and up.
const CURVE_SLOTS: usize = 8;

/// The plain definitions of the roles the demo decks tag, in the words of the oracle tag
/// dictionary.
const ROLE_DEFINITIONS: [(&str, &str); 6] = [
    (
        "Draw",
        "Draws you one or more cards from a spell or ability.",
    ),
    (
        "Ramp",
        "Increases the mana you have available this turn or in future turns.",
    ),
    (
        "Removal",
        "Destroys, exiles, returns to hand, or otherwise neutralizes a permanent.",
    ),
    (
        "Blink",
        "Exiles a permanent and returns it to the battlefield, retriggering its enter-the-battlefield abilities.",
    ),
    (
        "Anthem",
        "A static effect that boosts your creatures' power and toughness.",
    ),
    (
        "Protection",
        "Keeps permanents or players safe from removal, often with hexproof, indestructible, or ward.",
    ),
];

/// Each beat's one line.
const BEAT_LINES: [&str; 3] = [
    "Swipe to build",
    "Served in synergy order",
    "Know what every card does",
];

/// Where the demo is, as the script reports it: the swipe under way, whether it has landed,
/// whether the next card is up, whether every swipe is done, the beat, and whether the whole
/// demo has played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
struct Frame(usize, bool, bool, bool, usize, bool);

/// The play script. The demo runs on its own clock once the section is half on screen, pauses
/// when less than a fifth of it shows, and resumes where it stopped. In milliseconds: the first
/// card holds 600, nine swipes take 900 each, the swiped deck holds 700, the synergy beat runs
/// 4200 (its rows arrive over the first 1800) and the role beat 4200 (the definition eases in
/// from 500 to 1300), about 18 seconds in all. Each swipe holds the card for its first 28%, then
/// throws it. It moves the cards and the synergy and role reveals through CSS variables every
/// frame, and sends a [`Frame`] when it changes. A first message carries the deck to show, `?c=`
/// or random; a later `replay` message starts it over. Under reduced motion it sends one still
/// frame and stops.
const PLAY_JS: &str = r"
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };
const ease = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
const decks = await dioxus.recv();
const c = new URLSearchParams(location.search).get('c');
dioxus.send([c != null && +c >= 0 && +c < decks ? +c : Math.floor(Math.random() * decks), false, false, false, 0, false]);
if (matchMedia('(prefers-reduced-motion: reduce)').matches) { dioxus.send([-1]); return; }
const SW = ['add', 'add', 'add', 'skip', 'add', 'maybe', 'add', 'add', 'skip'];
const DIR = { add: [1, 0], skip: [-1, 0], maybe: [0, -1] };
const LEAD = 600, SWIPE = 900, HOLD = 700, SYN = 4200, TAG = 4200;
const SWIPES_END = LEAD + SW.length * SWIPE, SYN_AT = SWIPES_END + HOLD, TAG_AT = SYN_AT + SYN, END = TAG_AT + TAG;
let demo = null;
while (!(demo = document.querySelector('.home-demo'))) await new Promise((r) => requestAnimationFrame(r));
let elapsed = 0, seen = false, ticking = false, before = 0, last = '';
const draw = () => {
  const stage = demo.querySelector('.home-demo-stage');
  if (!stage) return;
  const q = clamp((elapsed - LEAD) / (SWIPES_END - LEAD)), n = SW.length, x = q * n, i = Math.min(n - 1, Math.floor(x)), f = q >= 1 ? 1 : x - i;
  const m = ease(clamp((f - 0.28) / 0.5));
  const pile = stage.querySelector('.home-demo-pile');
  const W = pile ? pile.offsetWidth : 300;
  stage.querySelectorAll('.home-demo-card').forEach((el, j) => {
    const st = el.querySelector('.home-demo-stamp');
    if (j < i || (j === i && q >= 1)) { el.style.opacity = 0; el.style.transform = ''; return; }
    if (j === i) {
      const [dx, dy] = DIR[SW[j]];
      el.style.opacity = 1 - smooth(0.62, 1, m);
      el.style.transform = `translate(${dx * m * W * 1.25}px, ${dy * m * W * 0.9}px) rotate(${dx * m * 16}deg)`;
      st.dataset.play = SW[j];
      st.style.opacity = smooth(0.02, 0.22, m);
      st.style.setProperty('--s', 0.8 + 0.2 * smooth(0.02, 0.3, m));
      return;
    }
    st.style.opacity = 0;
    if (j === i + 1) { el.style.opacity = 1; el.style.transform = `translateY(${(1 - m) * 10}px) scale(${0.94 + 0.06 * m})`; return; }
    el.style.opacity = 0; el.style.transform = 'scale(.94)';
  });
  stage.style.setProperty('--syn', clamp((elapsed - SYN_AT) / 1800).toFixed(3));
  stage.style.setProperty('--tag', clamp((elapsed - TAG_AT - 500) / 800).toFixed(3));
  const beat = elapsed < SYN_AT ? 0 : elapsed < TAG_AT ? 1 : 2;
  const key = [i, m >= 0.6, m >= 0.5, q >= 1, beat, elapsed >= END];
  const s = key.join();
  if (s !== last) { last = s; dioxus.send(key); }
};
const tick = (now) => {
  if (!seen || elapsed >= END) { ticking = false; return; }
  elapsed = Math.min(END, elapsed + Math.min(100, now - before));
  before = now;
  draw();
  requestAnimationFrame(tick);
};
const play = () => {
  if (ticking || !seen || elapsed >= END) return;
  ticking = true;
  before = performance.now();
  requestAnimationFrame(tick);
};
new IntersectionObserver(([entry]) => {
  const half = entry.intersectionRatio >= 0.5 || entry.intersectionRect.height >= innerHeight * 0.5;
  if (half) { seen = true; play(); } else if (entry.intersectionRatio < 0.2) { seen = false; }
}, { threshold: [0, 0.2, 0.5, 0.75, 1] }).observe(demo);
addEventListener('resize', draw);
draw();
while (true) {
  if ((await dioxus.recv()) === 'replay') { elapsed = 0; draw(); play(); }
}
";

/// The demos the home page picks from. The other decks in `home_demo.json` wait for their turn;
/// a name added here joins the random pick.
const SHOWN: [&str; 1] = ["Satya, Aetherflux Genius"];

/// The demo, or nothing if the baked decks are missing.
#[component]
pub(crate) fn HomeDemo() -> Element {
    let mut deck_at = use_signal(|| 0usize);
    let mut frame = use_signal(Frame::default);
    let mut still = use_signal(|| false);
    let mut script = use_signal(|| None::<document::Eval>);
    use_future(move || async move {
        if DECKS.is_empty() {
            return;
        }
        let mut play = document::eval(PLAY_JS);
        if play.send(DECKS.len()).is_err() {
            return;
        }
        script.set(Some(play));
        if let Ok(first) = play.recv::<Frame>().await {
            deck_at.set(first.0);
        }
        while let Ok(next) = play.recv::<serde_json::Value>().await {
            // The still frame comes as a marker: the reduced-motion page shows the finished deck
            // and every beat at rest.
            if next.get(0).and_then(serde_json::Value::as_i64) == Some(-1) {
                still.set(true);
                frame.set(Frame(
                    SWIPES.len().saturating_sub(1),
                    true,
                    true,
                    true,
                    0,
                    true,
                ));
                continue;
            }
            if let Ok(next) = serde_json::from_value::<Frame>(next) {
                frame.set(next);
            }
        }
    });
    let Some(deck) = DECKS.get(deck_at()).or_else(|| DECKS.first()) else {
        return rsx! {};
    };
    let Frame(at, landed, next_up, ended, beat, played) = frame();
    let done = |j: usize| j < at || (j == at && landed) || ended;
    let added: Vec<&DemoCard> = deck
        .cards
        .iter()
        .zip(SWIPES)
        .enumerate()
        .filter(|(j, (_, play))| *play == Play::Add && done(*j))
        .map(|(_, (card, _))| card)
        .collect();
    let mut curve = BASE_CURVE;
    for card in &added {
        if let Some(slot) = curve.get_mut(card.curve_slot()) {
            *slot = slot.saturating_add(1);
        }
    }
    // The column of the card added last lights while that card is still the latest news.
    let latest = (0..SWIPES.len())
        .rev()
        .find(|j| SWIPES.get(*j) == Some(&Play::Add) && done(*j));
    let bump = latest
        .filter(|j| *j == at || j.saturating_add(1) == at)
        .and_then(|j| deck.cards.get(j))
        .map(DemoCard::curve_slot);
    let tallest = curve.iter().copied().max().unwrap_or(1).max(1);
    let columns: Vec<(String, u32, bool)> = curve
        .iter()
        .enumerate()
        .map(|(slot, height)| {
            let label = if slot.saturating_add(1) == CURVE_SLOTS {
                "7+".to_owned()
            } else {
                slot.to_string()
            };
            let pct = height.saturating_mul(100).checked_div(tallest).unwrap_or(0);
            (label, pct, bump == Some(slot))
        })
        .collect();
    let count = BASE_COUNT.saturating_add(added.len());
    let price = BASE_PRICE + added.iter().map(|card| card.price()).sum::<f64>();
    let bars = color_bars(&deck.commander, &added);
    let top_at = if ended {
        SWIPES.len()
    } else {
        at.saturating_add(usize::from(next_up))
    }
    .min(deck.cards.len().saturating_sub(1));
    // The role beat's card: the deck's first card with a role the dictionary defines. The
    // details panel shows the same card for the whole beat.
    let featured = deck.cards.iter().enumerate().find_map(|(place, card)| {
        ROLE_DEFINITIONS
            .iter()
            .find(|(role, _)| *role == card.role)
            .map(|(_, definition)| (place, card.clone(), *definition))
    });
    let top_at = match (&featured, beat) {
        (Some((place, _, _)), 2) => *place,
        _ => top_at,
    };
    let top = deck.cards.get(top_at).cloned();
    let rank = top_at.saturating_add(1);
    let short = deck
        .commander
        .name
        .split(',')
        .next()
        .unwrap_or_default()
        .to_owned();
    let step = if ended {
        format!("{} swipes, {count} / 100", SWIPES.len())
    } else {
        format!("Swipe {} of {}", at.saturating_add(1), SWIPES.len())
    };
    let cards = deck.cards.clone();
    let commander = deck.commander.clone();
    let line = BEAT_LINES.get(beat).copied().unwrap_or_default();

    rsx! {
        section {
            class: "home-demo",
            "data-still": still().then_some("true"),
            "data-played": played.then_some("true"),
            "aria-label": "How swiping builds a deck",
            div { class: "home-demo-stage", "data-beat": "{beat}",
                h2 { class: "home-demo-line", "{line}" }
                div { class: "home-demo-grid",
                    div { class: "panel-card home-demo-deck",
                        h3 { class: "panel-title", "Deck" }
                        div { class: "home-demo-commander",
                            img { src: commander.art(), alt: "" }
                            div {
                                b { "{commander.name}" }
                                span { "Commander" }
                            }
                        }
                        div {
                            p { class: "home-demo-label", "Cards" }
                            div { class: "home-demo-count",
                                b { "{count}" }
                                span { "/ 100" }
                            }
                            div { class: "home-demo-meter",
                                i { style: "width: {count}%;" }
                            }
                        }
                        div {
                            p { class: "home-demo-label", "Curve" }
                            div { class: "home-demo-curve",
                                for (label , pct , lit) in columns {
                                    span { key: "{label}", class: if lit { "bump" } else { "" },
                                        i { style: "height: {pct}%;" }
                                        "{label}"
                                    }
                                }
                            }
                        }
                        div { class: "home-demo-colors",
                            p { class: "home-demo-label", "Colors" }
                            ColorBars { bars }
                        }
                        div { class: "home-demo-price-w",
                            p { class: "home-demo-label", "Price" }
                            div { class: "home-demo-price", "${price:.2}" }
                        }
                    }
                    div { class: "home-demo-center",
                        div { class: "home-demo-beat home-demo-beat-swipe",
                            div { class: "home-demo-pile",
                                for (layer , card) in cards.iter().rev().enumerate().collect::<Vec<_>>().into_iter().rev() {
                                    div {
                                        key: "{card.name}",
                                        class: "home-demo-card",
                                        style: "z-index: {layer};",
                                        img { src: "{card.img}", alt: "{card.name}", draggable: false }
                                        span { class: "home-demo-stamp", "aria-hidden": "true" }
                                    }
                                }
                            }
                            span { class: "home-demo-step", "{step}" }
                            p { class: "home-demo-sum", "{count} / 100 cards, ${price:.0}" }
                        }
                        div { class: "home-demo-beat home-demo-beat-synergy",
                            ol { class: "home-demo-ranked",
                                for (place , card) in cards.iter().enumerate() {
                                    li { key: "{card.name}", style: "--k: {place};",
                                        span { class: "home-demo-place", {place.saturating_add(1).to_string()} }
                                        img { src: card.art(), alt: "" }
                                        span { class: "home-demo-ranked-name", "{card.name}" }
                                        span { class: "tag", "{card.role}" }
                                    }
                                }
                            }
                        }
                        div { class: "home-demo-beat home-demo-beat-tags",
                            if let Some((_, card, definition)) = featured {
                                img { class: "home-demo-tag-card", src: "{card.img}", alt: "{card.name}" }
                                div { class: "home-demo-tag-chips",
                                    span { class: "tag home-demo-role", "{card.role}" }
                                }
                                p { class: "home-demo-definition", "{definition}" }
                            }
                        }
                    }
                    div { class: "home-demo-side",
                        if let Some(card) = top {
                            div { class: "panel-card home-demo-details",
                                h3 { class: "panel-title", "Card details" }
                                div { class: "home-demo-name",
                                    b { "{card.name}" }
                                    OracleText { text: card.cost.clone(), class: "home-demo-cost".to_owned() }
                                }
                                p { class: "home-demo-type", "{card.type_line}" }
                                OracleText { text: card.text.clone(), class: "home-demo-text".to_owned() }
                                div { class: "home-demo-tags",
                                    span { class: "tag home-demo-role", "{card.role}" }
                                    span { class: "tag", "#{rank} synergy for {short}" }
                                }
                                div { class: "home-demo-meta",
                                    span { "Price " b { "${card.price():.2}" } }
                                    span { "Mana value " b { "{card.cmc}" } }
                                }
                            }
                        }
                    }
                }
                div { class: "home-demo-foot",
                    button {
                        class: "btn-action home-demo-replay",
                        r#type: "button",
                        onclick: move |_| {
                            if let Some(play) = script() {
                                // A closed script means the demo can't move, so the button does
                                // nothing.
                                let _ = play.send("replay");
                            }
                        },
                        "Replay"
                    }
                }
            }
        }
    }
}

/// The deck's color bars: the commander's colors and colorless, each starting from a deck's
/// worth and growing with every card added in it.
fn color_bars(commander: &DemoCard, added: &[&DemoCard]) -> Vec<Bar> {
    let colors: Vec<Color> = commander
        .colors
        .iter()
        .filter_map(|letter| Color::try_from(letter.as_str()).ok())
        .collect();
    let mut rows: Vec<(Option<Color>, u32)> = [
        Color::White,
        Color::Blue,
        Color::Black,
        Color::Red,
        Color::Green,
    ]
    .into_iter()
    .filter(|color| colors.contains(color))
    .map(|color| (Some(color), 24))
    .chain([(None, 14)])
    .collect();
    for card in added {
        let shades: Vec<Option<Color>> = if card.colors.is_empty() {
            vec![None]
        } else {
            card.colors
                .iter()
                .filter_map(|letter| Color::try_from(letter.as_str()).ok())
                .map(Some)
                .collect()
        };
        for shade in shades {
            if let Some(row) = rows.iter_mut().find(|(color, _)| *color == shade) {
                row.1 = row.1.saturating_add(1);
            }
        }
    }
    let largest = rows
        .iter()
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(1)
        .max(1);
    rows.into_iter()
        .map(|(color, count)| Bar {
            color,
            count,
            pct: count.saturating_mul(100) / largest,
        })
        .collect()
}
