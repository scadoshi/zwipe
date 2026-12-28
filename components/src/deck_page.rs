//! The deck page the web's deck view draws, for the owner's deck and a
//! shared deck alike: [`DeckHead`] with the name and its facts across the
//! top, then on a wide window the cards in a main column (the featured
//! cards, [`DeckControls`], each group as a [`DeckBand`] with its rows in
//! columns) beside a side column of the profile's panels as [`DeckFold`]s,
//! all inside [`DeckPage`]. Narrower, [`DeckViewSwitch`] moves between the
//! Cards and the Profile. The hosts hold the state, fetch the cards and draw
//! the rows; this module lays them out.

use std::collections::{HashMap, HashSet};

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::group_cards::GroupByOption;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::deck::{Board, Format, PowerLevel, deck_tag_label};
use zwipe_ui::deck::command_zone::Slot;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::deck::{count_toward_size, warnings_label};
use zwipe_ui::deck_cards::Display;
use zwipe_ui::deck_cards::stacks::{CardsView, VIEW_LABEL};
use zwipe_ui::screens::deck_cards;

use crate::card_face_buttons::use_label_flip;
use crate::icons::{DockIcon, FOLD, UNFOLD};
use crate::{
    Chip, ChipGhostItem, ChipRowGhost, FlipControls, FlippableCardImage, GroupTitle, HeadingLevel,
    ScreenHintButton,
};

/// The line under an empty card list.
pub const NO_CARDS: &str = "No cards found";

/// The line where an empty card list would be: `line` alone, or, when a filter emptied the
/// list, the filter's no-match line with Clear filters calling `on_clear`, as the set page offers.
#[component]
pub fn DeckEmpty(
    #[props(default = NO_CARDS)] line: &'static str,
    #[props(default)] on_clear: Option<EventHandler<()>>,
) -> Element {
    match on_clear {
        Some(on_clear) => rsx! {
            crate::NoMatch { message: zwipe_ui::stack::NO_CARDS_MATCH, on_clear, class: "deck-empty" }
        },
        None => rsx! {
            p { class: "deck-empty",
                span { class: "chip-note", {line} }
            }
        },
    }
}

/// What the head says about the deck under its name, as chips.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DeckFacts {
    /// Every card in the deck, the command zone included.
    pub cards: i64,
    /// Whether the count is outside the format's deck size.
    pub off_size: bool,
    /// The format, if one is set.
    pub format: Option<Format>,
    /// The power level, if one is set.
    pub power_level: Option<PowerLevel>,
    /// The command zone's card names in slot order.
    pub zone_names: Vec<String>,
    /// The deck tags' labels.
    pub tags: Vec<String>,
    /// The other tags' labels.
    pub other_tags: Vec<String>,
    /// The deck's price, formatted, when it has one.
    pub price: Option<String>,
    /// How many entries the deck's Warnings panel holds; a chip after the price shows the count
    /// while it is above zero.
    pub warnings: usize,
}

impl DeckFacts {
    /// These facts with the Warnings panel's `count`, for the head's warnings chip.
    #[must_use]
    pub fn with_warnings(self, count: usize) -> Self {
        Self {
            warnings: count,
            ..self
        }
    }

    /// The facts of the owner's deck `p`, its count and price read from `metrics` when they are
    /// in, the price in `currency`.
    #[must_use]
    pub fn of_profile(
        p: &DeckProfile,
        metrics: Option<&DeckMetrics>,
        currency: PriceCurrency,
    ) -> Self {
        let price = metrics.and_then(|m| match currency {
            PriceCurrency::Eur => m.total_price_eur,
            PriceCurrency::Tix => m.total_price_tix,
            PriceCurrency::Usd => m.total_price_usd,
        });
        let cards =
            i64::try_from(zwipe_ui::deck::profile::card_count(p, metrics)).unwrap_or(p.card_count);
        Self {
            cards,
            off_size: !zwipe_ui::deck::count_fits(p, cards),
            format: p.format,
            power_level: p.power_level,
            zone_names: [
                p.commander_name.clone(),
                p.partner_commander_name.clone(),
                p.background_name.clone(),
                p.signature_spell_name.clone(),
            ]
            .into_iter()
            .flatten()
            .collect(),
            tags: p.tags.iter().map(|t| deck_tag_label(t)).collect(),
            other_tags: p
                .other_tags
                .iter()
                .map(|t| t.display_name().to_owned())
                .collect(),
            price: price
                .filter(|v| *v > 0.0)
                .map(|v| currency.format_amount(v)),
            warnings: 0,
        }
    }
}

/// One card group of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckSection {
    /// The fold key, unique across the list: a color group's pips rather
    /// than its count, which two groups can share.
    pub key: String,
    /// The header: the name with the count, or the bare count for a color
    /// group, which shows pips instead.
    pub title: String,
    /// The pips before the title, for a color group.
    pub pips: Option<Vec<Color>>,
    /// The group's cards.
    pub cards: Vec<Card>,
}

impl DeckSection {
    fn titled(title: String, cards: Vec<Card>) -> Self {
        Self {
            key: title.clone(),
            title,
            pips: None,
            cards,
        }
    }

    /// A command zone group: keyed by its `header`, titled with its count as every group is.
    fn zone(header: &str, cards: Vec<Card>) -> Self {
        Self {
            key: header.to_owned(),
            title: format!("{header} ({})", cards.len()),
            pips: None,
            cards,
        }
    }
}

/// The list's sections in order: the command zone's groups, the tokens
/// when shown, the groups of the pass, and the lands last. Counts sum the
/// quantities in `qty`, one for a card it lacks.
#[must_use]
pub fn sections(
    display: &Display,
    format: Option<Format>,
    tokens: Option<&[Card]>,
    qty: &HashMap<Uuid, i32, impl std::hash::BuildHasher>,
) -> Vec<DeckSection> {
    let count = |cards: &[Card]| -> i64 {
        cards
            .iter()
            .map(|c| i64::from(qty.get(&c.scryfall_data.id).copied().unwrap_or(1)))
            .fold(0, i64::saturating_add)
    };
    let mut out = Vec::new();
    if let Some(tokens) = tokens.filter(|t| !t.is_empty()) {
        out.push(DeckSection::titled(
            format!("Tokens ({})", tokens.len()),
            tokens.to_vec(),
        ));
    }
    let has_partner = display.zone.iter().any(|(slot, _)| *slot == Slot::Partner);
    let mut commanders: Vec<Card> = Vec::new();
    for (slot, card) in &display.zone {
        match slot {
            Slot::Commander | Slot::Partner => commanders.push(card.clone()),
            Slot::Background | Slot::SignatureSpell => {
                out.push(DeckSection::zone(
                    slot.group_header(format, has_partner),
                    vec![card.clone()],
                ));
            }
        }
    }
    if !commanders.is_empty() {
        out.insert(
            usize::from(tokens.is_some_and(|t| !t.is_empty())),
            DeckSection::zone(
                Slot::Commander.group_header(format, has_partner),
                commanders,
            ),
        );
    }
    for group in &display.groups {
        let n = count(&group.cards);
        let title = if group.label.is_empty() {
            format!("({n})")
        } else {
            format!("{} ({n})", group.label)
        };
        out.push(DeckSection {
            key: group.key.clone(),
            title,
            pips: group.pips.clone(),
            cards: group.cards.clone(),
        });
    }
    if !display.lands.is_empty() {
        let n = count(&display.lands);
        out.push(DeckSection::titled(
            format!("Lands ({n})"),
            display.lands.clone(),
        ));
    }
    out
}

/// The page. On a wide window the `head` (the name and its facts) runs across the top, over two
/// columns a gap apart: the main column holds the `featured` cards, the `controls` and the
/// `bands` (with [`NO_CARDS`] over them when `empty`), and the side column the host's `side`
/// panels, which stays in view under the nav as the cards scroll.
///
/// With `split`, below the page's side column breakpoint, the page is the deck's profile alone:
/// the `head`, then the host's `profile` panels. The host draws the cards in a layer of its own,
/// and passes no `featured`, `controls` or `bands`.
#[component]
pub fn DeckPage(
    head: Element,
    #[props(default)] featured: Option<Element>,
    #[props(default)] controls: Option<Element>,
    /// Draws [`NO_CARDS`] over the bands.
    #[props(default)]
    empty: bool,
    /// When a filter emptied the list, offers Clear filters in place of [`NO_CARDS`].
    #[props(default)]
    on_clear_filter: Option<EventHandler<()>>,
    #[props(default)] bands: Option<Element>,
    #[props(default)] side: Option<Element>,
    #[props(default)] profile: Option<Element>,
    #[props(default)] split: bool,
) -> Element {
    if split {
        return rsx! {
            // The whole page settles (`settle`): its panels ease into place when one moves them.
            div { class: "deck-page deck-page-split", "data-settle-scope": "",
                {head}
                {profile}
            }
        };
    }
    rsx! {
        // The whole page settles (`settle`): its groups, rows, head cards and
        // side panels ease into place when a control moves them.
        div { class: "deck-page", "data-settle-scope": "",
            {head}
            div { class: "deck-columns",
                div { class: "deck-main",
                    {featured}
                    if let Some(controls) = controls {
                        div { class: "deck-controls", "data-settle-key": "controls", {controls} }
                    }
                    if empty {
                        DeckEmpty { on_clear: on_clear_filter }
                    }
                    div { class: "deck-bands", {bands} }
                }
                div { class: "deck-side", {side} }
            }
        }
    }
}

/// Puts focus on the picked view's chip in the switch now in front, once it is: each view draws
/// its own switch, so the pressed chip leaves with the view it named. A switch counts while it is
/// drawn, not leaving and not under an inert or hidden view. `__LABEL__` is the picked chip's
/// label. Tries each frame for about half a second and stops once the chip has held focus three frames.
const SWITCH_FOCUS_JS: &str = r"(() => {
    const want = __LABEL__;
    let tries = 0;
    let held = 0;
    const go = () => {
        const shown = [...document.querySelectorAll('.deck-page-switch')].filter((s) => s.offsetParent
            && !s.closest('.leaving, [inert]') && getComputedStyle(s).visibility !== 'hidden');
        const host = shown[shown.length - 1];
        const chip = host && [...host.querySelectorAll('button.chip.selected')].find((b) => b.textContent.trim() === want);
        if (chip && document.activeElement === chip) {
            held += 1;
            if (held >= 3) return;
        } else if (chip) {
            chip.focus({ preventScroll: true });
        }
        tries += 1;
        if (tries < 30) requestAnimationFrame(go);
    };
    requestAnimationFrame(go);
})()";

/// The switch between a deck's two views below the page's side column breakpoint: a chip row of
/// Cards and Profile with no label, `shown` selected. A tap on the other chip calls `on_pick`
/// with its view, and focus stays on that chip in the view it opens; the selected one does
/// nothing.
#[component]
pub fn DeckViewSwitch(shown: DeckView, on_pick: EventHandler<DeckView>) -> Element {
    rsx! {
        div { class: "chip-row deck-page-switch",
            for choice in DeckView::ALL {
                Chip {
                    key: "{choice}",
                    selected: shown == choice,
                    onclick: move |_| {
                        if shown != choice {
                            on_pick.call(choice);
                            let label = format!("{:?}", choice.label());
                            document::eval(&SWITCH_FOCUS_JS.replace("__LABEL__", &label));
                        }
                    },
                    {choice.label()}
                }
            }
        }
    }
}

/// [`DeckViewSwitch`] while the deck loads, `shown` selected. Nothing in it works.
#[component]
pub fn DeckViewSwitchGhost(shown: DeckView) -> Element {
    rsx! {
        ChipRowGhost {
            chips: DeckView::ALL.map(|choice| ChipGhostItem::words(choice.label(), shown == choice)).to_vec(),
            class: "deck-page-switch",
        }
    }
}

/// Marks a deck head's name `data-tail-wrapped` while its `?` and dots sit on a line of their
/// own under the name, so the sheet can give them the regular gap below the words. Installed
/// once per document: it watches each `.deck-head-name` for size changes and new nodes.
pub(crate) const TAIL_WRAP_JS: &str = r"
(() => {
  if (window.__zwHeadWrap) return;
  window.__zwHeadWrap = true;
  const fit = (name) => {
    const title = name.querySelector(':scope > .deck-head-title');
    const tail = name.querySelector(':scope > .deck-head-name-tail');
    if (!title || !tail) return;
    const lines = [...title.getClientRects()];
    if (!lines.length) return;
    const bottom = Math.max(...lines.map((r) => r.bottom));
    name.toggleAttribute('data-tail-wrapped', tail.getBoundingClientRect().top >= bottom - 8);
  };
  const sizes = new ResizeObserver((entries) => { for (const e of entries) fit(e.target.closest('.deck-head-name') || e.target); });
  const watch = (root) => {
    const names = root.matches && root.matches('.deck-head-name') ? [root] : [];
    if (root.querySelectorAll) names.push(...root.querySelectorAll('.deck-head-name'));
    for (const n of names) {
      sizes.observe(n);
      const title = n.querySelector(':scope > .deck-head-title');
      if (title) sizes.observe(title);
      fit(n);
    }
  };
  watch(document.body);
  new MutationObserver((records) => {
    for (const r of records) for (const n of r.addedNodes) if (n instanceof Element) watch(n);
  }).observe(document.body, { childList: true, subtree: true });
})();
";

/// Installs [`TAIL_WRAP_JS`] for every deck head on the page, once per document.
pub(crate) fn use_deck_head_tail_wrap() {
    use_hook(|| {
        document::eval(TAIL_WRAP_JS);
    });
}

/// The head: the `name` across its row, its `?` and its `menu` (a [`crate::MoreMenu`]) trailing
/// the name's last word as one unit, over the facts as chips: `byline` first as a `by <byline>`
/// chip when given, the warnings chip last while the deck has any. The host's `actions` sit at
/// the name's right end, then the featured cards (`children`, [`FeaturedCard`]s) in a row under
/// them when `has_featured`. Without a name or actions the head opens on the chips, for a host
/// that names the deck and holds its actions elsewhere. `featured_class` joins the featured row's
/// classes, for a host's entrance.
#[component]
pub fn DeckHead(
    #[props(default)] name: Option<String>,
    #[props(default)] byline: Option<String>,
    facts: DeckFacts,
    #[props(default)] menu: Option<Element>,
    #[props(default)] actions: Option<Element>,
    #[props(default)] featured_class: Option<String>,
    #[props(default)] has_featured: bool,
    children: Element,
) -> Element {
    use_deck_head_tail_wrap();
    rsx! {
        div { class: "deck-head",
            div { class: "deck-head-text",
                if name.is_some() || actions.is_some() {
                    div { class: "deck-head-title-row",
                        if let Some(name) = name {
                            // The name flows as text; the buttons after it are one box, so they
                            // wrap together and never split.
                            div { class: "deck-head-name",
                                h1 { class: "deck-head-title", "{name}" }
                                wbr {}
                                div { class: "deck-head-name-tail",
                                    ScreenHintButton {}
                                    {menu}
                                }
                            }
                        }
                        if let Some(actions) = actions {
                            div { class: "deck-head-actions", {actions} }
                        }
                    }
                }
                div { class: "deck-head-meta",
                    if let Some(owner) = byline {
                        span { class: "stat-chip deck-head-byline", "by {owner}" }
                    }
                    span {
                        class: crate::deck_entry::count_class(facts.off_size),
                        {count_toward_size(facts.format, facts.cards)}
                    }
                    if let Some(format) = facts.format {
                        span { class: "stat-chip stat-chip-muted", "{format.display_name()}" }
                    }
                    if let Some(power) = facts.power_level {
                        span { class: "stat-chip stat-chip-muted", "{power.display_name()}" }
                    }
                    for name in facts.zone_names.iter() {
                        span { key: "{name}", class: "stat-chip stat-chip-zone", "{name}" }
                    }
                    for tag in facts.tags.iter() {
                        span { key: "{tag}", class: "stat-chip stat-chip-muted", "{tag}" }
                    }
                    for tag in facts.other_tags.iter() {
                        span { key: "{tag}", class: "stat-chip", "{tag}" }
                    }
                    if let Some(price) = facts.price {
                        span { class: "stat-chip stat-chip-money", "{price}" }
                    }
                    if let Some(warnings) = warnings_label(facts.warnings) {
                        span { class: "stat-chip stat-chip-warning", "{warnings}" }
                    }
                }
            }
            if has_featured {
                DeckFeatured { featured_class, {children} }
            }
        }
    }
}

/// The featured cards' row (`children`, [`FeaturedCard`]s), under the head or atop a wide page's
/// main column. `featured_class` joins the row's classes, for a host's entrance.
#[component]
pub fn DeckFeatured(
    #[props(default)] featured_class: Option<String>,
    children: Element,
) -> Element {
    let class = match featured_class {
        Some(extra) => format!("deck-head-featured {extra}"),
        None => "deck-head-featured".to_owned(),
    };
    rsx! {
        div { class, {children} }
    }
}

/// One featured card: its image over its role chip, the card's name in the image's alt text. A
/// card with no image, or whose image fails to load, draws its text there, name first. A click on
/// it fires `on_select` with the card's id, for the host to open its details as the same card in
/// the list does, else `on_open` with the card and the face shown; `on_load` fires once the image
/// has its bytes, or at once when the card has none. The image carries the card's `data-row`, so
/// the deck page's hover keys act on it as on a stack card, and is a stop of the keyboard cursor,
/// Enter opening it as a click does.
#[component]
pub fn FeaturedCard(
    card: Card,
    role: String,
    #[props(default)] on_open: Option<Callback<(ScryfallData, usize)>>,
    #[props(default)] on_select: Option<Callback<Uuid>>,
    #[props(default)] on_load: Option<Callback<()>>,
    #[props(default)] faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> Element {
    let name = card.scryfall_data.name.clone();
    let sd = card.scryfall_data;
    let id = sd.id;
    let has_image = sd.primary_image_url(ImageSize::Normal).is_some();
    // The face the flip control shows, so a click opens that one. Flip and Meld follow the role
    // chip under the image, not over it.
    let flip = use_label_flip(&sd, faces);
    let face = flip.face();
    let sd_open = sd.clone();
    let sd_key = sd.clone();
    // A press past the slop is a drag, so its click opens nothing.
    let press = crate::press_slop::use_press_slop();
    // A mouse over the image leans it toward the pointer, as a stack card does.
    crate::card_tilt::use_card_tilt();
    let role_class = if role == "MVP" {
        "stat-chip deck-head-card-role-mvp"
    } else {
        "stat-chip deck-head-card-role-zone"
    };
    rsx! {
        div { class: "deck-head-card", "data-settle-key": "head:{name}",
            // The flip control stops its click, so flipping never opens.
            div {
                class: "deck-head-card-image floatable float-on-hover",
                "data-row": "{id}",
                // The settle animator keys this by its own name, read before `data-row`, so
                // a star that adds or takes the card here never slides the card's stack slot
                // from up here.
                "data-settle-key": "head-card:{id}",
                // Opens the card's details: they crossfade from an open card's.
                "data-swap": "card",
                // A stop of the keyboard cursor, the row above the cards; Enter opens it as a
                // click does.
                tabindex: "0",
                role: "button",
                "aria-label": "{name}",
                onkeydown: move |event: KeyboardEvent| {
                    if event.key() == Key::Enter {
                        event.prevent_default();
                        if let Some(select) = on_select {
                            select.call(id);
                        } else if let Some(open) = on_open {
                            open.call((sd_key.clone(), face()));
                        }
                    }
                },
                onpointerdown: move |e: Event<PointerData>| {
                    let p = e.client_coordinates();
                    press.down((p.x, p.y));
                },
                onpointermove: move |e: Event<PointerData>| {
                    let p = e.client_coordinates();
                    press.moved((p.x, p.y));
                },
                onpointerup: move |_| press.up(),
                onpointercancel: move |_| press.up(),
                // The click stops at the card, so a page's tap-off never closes what it opens.
                onclick: move |event: MouseEvent| {
                    event.stop_propagation();
                    if press.dragged() {
                        return;
                    }
                    if let Some(select) = on_select {
                        select.call(id);
                    } else if let Some(open) = on_open {
                        open.call((sd_open.clone(), face()));
                    }
                },
                FlippableCardImage {
                    sd,
                    size: ImageSize::Normal,
                    draggable: false,
                    face: Some(face),
                    on_face_change: flip.on_face_change(),
                    controls: FlipControls::Host,
                    on_load: move |()| {
                        if let Some(on_load) = on_load {
                            on_load.call(());
                        }
                    },
                }
            }
            div { class: "deck-head-card-chips",
                div { class: "featured-label",
                    if !role.is_empty() {
                        span { class: "{role_class}", "{role}" }
                    }
                    if has_image {
                        {flip.buttons()}
                    }
                }
            }
        }
    }
}

/// The rows over the cards: the host's `leading` row, the host's `view` row
/// (List or Stacks), Group by, the host's `boards` row and Show, in the app's
/// order. The host holds every signal; `show_tokens`
/// is `None` for a list with no tokens, `show_zone` is `None` for a deck
/// with no command zone, `show_flagged` (the toggle and how many cards are
/// flagged; grayed out with none) is `None` where the viewer isn't the owner, and `on_change` fires when a row
/// changes what the list shows. With `on_fold_all` the Show row ends in the
/// fold-all button, which shuts every group, or opens every group once
/// `all_folded`. `art_disabled` grays out the Art chip and keeps its state,
/// for a view that always shows art (the Stacks).
#[component]
pub fn DeckControls(
    mut group_by: Signal<GroupByOption>,
    #[props(default)] all_folded: bool,
    #[props(default)] on_fold_all: Option<Callback<()>>,
    #[props(default)] show_tokens: Option<Signal<bool>>,
    #[props(default)] show_zone: Option<Signal<bool>>,
    #[props(default)] show_flagged: Option<(Signal<bool>, usize)>,
    mut show_art: Signal<bool>,
    #[props(default)] art_disabled: bool,
    #[props(default)] on_change: Option<Callback<()>>,
    #[props(default)] leading: Option<Element>,
    #[props(default)] view: Option<Element>,
    #[props(default)] boards: Option<Element>,
) -> Element {
    let changed = move || {
        if let Some(on_change) = on_change {
            on_change.call(());
        }
    };
    rsx! {
        if let Some(leading) = leading {
            {leading}
        }
        if let Some(view) = view {
            {view}
        }
        // `data-settle`: a regrouping eases the cards into their new groups
        // where the host installs it.
        div { class: "chip-row", "data-settle": "",
            span { class: "chip-row-label", "Group" }
            for option in GroupByOption::all() {
                Chip {
                    key: "{option}",
                    selected: group_by() == option,
                    onclick: move |_| {
                        group_by.set(option);
                        changed();
                    },
                    "{option}"
                }
            }
        }
        if let Some(boards) = boards {
            {boards}
        }
        div { class: "chip-row", "data-settle": "",
            span { class: "chip-row-label", "Show" }
            if let Some(mut tokens) = show_tokens {
                Chip {
                    selected: tokens(),
                    onclick: move |_| tokens.toggle(),
                    "Tokens"
                }
            }
            if let Some(mut zone) = show_zone {
                Chip {
                    selected: zone(),
                    onclick: move |_| zone.toggle(),
                    "Command zone"
                }
            }
            Chip {
                selected: show_art(),
                disabled: art_disabled,
                onclick: move |_| show_art.toggle(),
                "Art"
            }
            if let Some((mut flagged_only, count)) = show_flagged {
                Chip {
                    selected: flagged_only(),
                    disabled: count == 0,
                    onclick: move |_| {
                        flagged_only.toggle();
                        changed();
                    },
                    {zwipe_ui::deck_cards::FLAGGED}
                }
            }
            if let Some(on_fold_all) = on_fold_all {
                // Icon only, so its name is also its hover title, as the dock's buttons are.
                button {
                    r#type: "button",
                    class: "btn-action btn-icon deck-fold-all",
                    title: if all_folded { "Open every group" } else { "Shut every group" },
                    "aria-label": if all_folded { "Open every group" } else { "Shut every group" },
                    onclick: move |_| on_fold_all.call(()),
                    DockIcon { path: if all_folded { UNFOLD } else { FOLD } }
                }
            }
        }
    }
}

/// [`DeckControls`] while the deck loads: Quick add where the page has it (`quick_add`; a shared
/// deck has none), View with `view` picked, Group by with
/// `group_by`, Boards with `main`, `maybe` and `side`, then Show with each chip the screen offers
/// as it stands, and the fold-all button. A Show chip left `None` is one the screen does not
/// offer, so its ghost is left out. Nothing in it works.
#[component]
pub fn DeckControlsGhost(
    view: CardsView,
    group_by: GroupByOption,
    main: bool,
    maybe: bool,
    side: bool,
    #[props(default)] tokens: Option<bool>,
    #[props(default)] command_zone: Option<bool>,
    art: bool,
    #[props(default)] flagged: Option<bool>,
    #[props(default = true)] quick_add: bool,
) -> Element {
    let show = [
        tokens.map(|on| (deck_cards::TOKENS, on)),
        command_zone.map(|on| (deck_cards::COMMAND_ZONE, on)),
        Some((deck_cards::ART, art)),
        flagged.map(|on| (zwipe_ui::deck_cards::FLAGGED, on)),
    ];
    rsx! {
        if quick_add {
            crate::QuickAddGhost {}
        }
        ChipRowGhost {
            label: VIEW_LABEL,
            chips: [CardsView::List, CardsView::Stacks].map(|choice| ChipGhostItem::words(choice.label(), view == choice)).to_vec(),
            class: "deck-view-switch",
        }
        ChipRowGhost {
            label: deck_cards::GROUP_BY,
            chips: GroupByOption::all().into_iter().map(|option| ChipGhostItem::words(option.to_string(), group_by == option)).collect::<Vec<_>>(),
        }
        ChipRowGhost {
            label: deck_cards::BOARDS,
            chips: [(Board::Deck, main), (Board::Maybeboard, maybe), (Board::Sideboard, side)]
                .map(|(board, on)| ChipGhostItem::words(deck_cards::board_label(board), on))
                .to_vec(),
        }
        ChipRowGhost {
            label: deck_cards::SHOW,
            chips: show.into_iter().flatten().map(|(words, on)| ChipGhostItem::words(words, on)).collect::<Vec<_>>(),
            trailing: rsx! {
                crate::IconButtonGhost { class: "deck-fold-all" }
            },
        }
    }
}

/// A folding panel: a heading (`level`) holding the fold's toggle, with the disclosure arrow,
/// the `pips` and the `title` with its count (`count`, else the one `title` ends with) muted, then the host's `accessory` as separate
/// blocks, over a body that eases shut and is inert while shut. `open` is the host's state and
/// `on_toggle` asks to flip it. `class` joins the panel's own classes. A `ghost` panel is the
/// [`crate::DeckFoldGhost`] in its place, its title a bar at the title's length.
#[component]
pub fn GroupFold(
    title: String,
    open: bool,
    on_toggle: EventHandler,
    #[props(default)] ghost: bool,
    #[props(default)] pips: Option<Vec<Color>>,
    #[props(default)] count: Option<usize>,
    #[props(default)] accessory: Option<Element>,
    #[props(default)] level: HeadingLevel,
    #[props(default, into)] class: String,
    #[props(default)] fold_key: Option<String>,
    children: Element,
) -> Element {
    if ghost {
        return rsx! {
            crate::DeckFoldGhost {
                chars: title.chars().count(),
                class,
                hint: false,
                folded: !open,
                accessory,
                level,
                {children}
            }
        };
    }
    let shape = if open {
        "deck-fold"
    } else {
        "deck-fold folded"
    };
    let classes = if class.is_empty() {
        shape.to_owned()
    } else {
        format!("{shape} {class}")
    };
    let toggle = rsx! {
        span {
            class: "deck-fold-toggle",
            role: "button",
            tabindex: "0",
            "aria-expanded": "{open}",
            onkeydown: move |evt: KeyboardEvent| {
                if evt.key() == Key::Enter || evt.key() == Key::Character(" ".into()) {
                    evt.prevent_default();
                    on_toggle(());
                }
            },
            GroupTitle { title, pips, count }
        }
    };
    rsx! {
        div {
            class: classes,
            "data-fold": fold_key,
            div {
                class: if level == HeadingLevel::Sub { "deck-fold-head" } else { "deck-fold-head group-head" },
                onclick: move |_| on_toggle(()),
                if level == HeadingLevel::Sub {
                    h3 { class: "group-heading", {toggle} }
                } else {
                    h2 { class: "group-heading", {toggle} }
                }
                if let Some(accessory) = accessory {
                    div {
                        class: "deck-fold-accessory",
                        onclick: move |evt| evt.stop_propagation(),
                        {accessory}
                    }
                }
            }
            div { class: "deck-fold-body", inert: (!open).then_some(true),
                div { class: "deck-fold-inner", {children} }
            }
        }
    }
}

/// A [`GroupFold`] that keeps its state in the page's `folded`, the keys of the shut panels, under
/// `fold_key`.
#[component]
pub fn DeckFold(
    fold_key: String,
    title: String,
    #[props(default)] ghost: bool,
    #[props(default)] pips: Option<Vec<Color>>,
    #[props(default)] accessory: Option<Element>,
    #[props(default)] level: HeadingLevel,
    folded: Signal<HashSet<String>>,
    children: Element,
) -> Element {
    let open = !folded().contains(&fold_key);
    let key = fold_key.clone();
    rsx! {
        GroupFold {
            title,
            open,
            on_toggle: move |()| {
                let opening = folded.peek().contains(&key);
                flip(folded, &key);
                if opening {
                    document::eval(&SIDE_FOLD_INTO_VIEW_JS.replace("__KEY__", &format!("{key:?}")));
                }
            },
            ghost,
            pips,
            accessory,
            level,
            fold_key,
            {children}
        }
    }
}

/// Scrolls a fold just opened in the wide page's side column (which scrolls on its own) up until
/// its body clears the floating dock, keeping its heading in view, once the body has grown (its
/// 0.36s open). `__KEY__` is the fold's key as a JS string. A fold anywhere else, or one already
/// in view, stays put.
const SIDE_FOLD_INTO_VIEW_JS: &str = "setTimeout(() => { const fold = [...document.querySelectorAll('.deck-side [data-fold]')].find(f => f.getAttribute('data-fold') === __KEY__); const side = fold && fold.closest('.deck-side'); if (!side || side.scrollHeight <= side.clientHeight) return; const room = parseFloat(getComputedStyle(side).paddingBottom) || 0; const s = side.getBoundingClientRect(); const f = fold.getBoundingClientRect(); const down = Math.min(f.bottom - (s.bottom - room), f.top - s.top); if (down > 0) side.scrollBy({ top: down, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }); }, 380);";

/// Shuts the panel under `fold_key` when it is open, or opens it.
fn flip(mut folded: Signal<HashSet<String>>, fold_key: &str) {
    let mut set = folded.write();
    if !set.remove(fold_key) {
        set.insert(fold_key.to_owned());
    }
}

/// One card group as a band the page's width: a [`DeckFold`] over its rows
/// (`children`), with `accessory` at the right end of its header when given.
#[component]
pub fn DeckBand(
    section: DeckSection,
    folded: Signal<HashSet<String>>,
    #[props(default)] accessory: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        DeckFold {
            fold_key: section.key,
            title: section.title,
            pips: section.pips,
            folded,
            accessory,
            div { class: "deck-band-rows", {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::deck_cards::Group;

    use super::*;

    /// zwipe-ui's fixture card, renamed, with a fresh printing id.
    fn card(name: &str) -> Card {
        let json = include_str!("../../zwipe-ui/src/test_support/card.json");
        let mut card: Card = serde_json::from_str(json).expect("the fixture card parses");
        card.scryfall_data.id = Uuid::new_v4();
        card.scryfall_data.name = name.to_owned();
        card
    }

    /// A transform card with an image per face, as Delver of Secrets is served.
    fn two_faced() -> Card {
        let json = include_str!("../../zwipe-ui/src/test_support/card.json");
        let mut card: serde_json::Value =
            serde_json::from_str(json).expect("the fixture card parses");
        let sd = card.get_mut("scryfall_data").expect("its data");
        let front = sd["image_uris"].clone();
        sd["image_uris"] = serde_json::Value::Null;
        sd["oracle_text"] = serde_json::Value::Null;
        sd["card_faces"] = serde_json::json!([
            { "object": "card_face", "name": "Delver of Secrets", "mana_cost": "{U}",
              "type_line": "Creature — Human Wizard", "oracle_text": "Upkeep.", "image_uris": front },
            { "object": "card_face", "name": "Insectile Aberration", "mana_cost": "",
              "type_line": "Creature — Human Insect", "oracle_text": "Flying", "image_uris": front }
        ]);
        serde_json::from_value(card).expect("the two-faced card parses")
    }

    #[test]
    fn a_featured_card_shows_the_face_its_screen_shares() {
        fn app() -> Element {
            let card = two_faced();
            let faces = use_signal(|| HashMap::from([(card.scryfall_data.id, 1_usize)]));
            rsx! {
                FeaturedCard { card, role: "MVP".to_owned(), faces }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"alt="Insectile Aberration""#), "{html}");
        assert!(
            html.contains(r#"style="--flip-turns: 1""#),
            "turned over to the back: {html}"
        );
    }

    #[test]
    fn a_double_faced_featured_card_puts_flip_after_its_role_under_the_name() {
        fn app() -> Element {
            rsx! {
                FeaturedCard { card: two_faced(), role: "MVP".to_owned() }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (image, chips) = html
            .split_once(r#"class="deck-head-card-chips""#)
            .expect("the label row");
        assert!(
            !image.contains(r#"data-action="flip""#),
            "nothing over the image: {image}"
        );
        // The name has its line to itself; the role and then Flip share the line under it.
        let (name, line) = chips
            .split_once(r#"class="featured-label""#)
            .expect("the line under the name");
        assert!(
            name.contains("deck-head-card-name"),
            "the name first: {chips}"
        );
        assert!(!name.contains(r#"data-action="flip""#), "{name}");
        let role = line.find("deck-head-card-role").expect("the role chip");
        let flip = line
            .find(r#"data-action="flip""#)
            .expect("Flip on the line");
        assert!(role < flip, "the role, then Flip: {line}");
    }

    /// A card with no image has nothing else to say which card it is, so its text stands in the
    /// image's place, its name first.
    #[test]
    fn a_featured_card_with_no_image_shows_its_name_in_the_image_s_place() {
        fn app() -> Element {
            let json = include_str!("../../zwipe-ui/src/test_support/card.json");
            let mut card: Card = serde_json::from_str(json).expect("the fixture card parses");
            card.scryfall_data.image_uris = None;
            card.scryfall_data.name = "Atraxa".to_owned();
            rsx! {
                FeaturedCard { card, role: "MVP".to_owned() }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<span class="card-proxy-name">Atraxa</span>"#),
            "{html}"
        );
    }

    #[test]
    fn a_featured_card_is_a_stop_the_keyboard_cursor_can_focus() {
        fn app() -> Element {
            rsx! {
                FeaturedCard { card: card("Atraxa"), role: "Commander".to_owned() }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, image) = html
            .split_once(r#"class="deck-head-card-image"#)
            .expect("the featured image");
        let (image, _) = image.split_once('>').expect("its tag");
        assert!(image.contains(r#"tabindex="0""#), "{image}");
        assert!(image.contains(r#"role="button""#), "{image}");
        assert!(image.contains(r#"aria-label="Atraxa""#), "{image}");
        assert!(
            crate::deck_cursor::HEAD_SELECTOR.contains(".deck-head-card-image[data-row]"),
            "the cursor stops on it"
        );
    }

    #[test]
    fn a_featured_card_marks_itself_as_opening_another_card() {
        fn app() -> Element {
            rsx! {
                FeaturedCard { card: card("Atraxa"), role: "MVP".to_owned() }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, image) = html
            .split_once(r#"class="deck-head-card-image"#)
            .expect("the featured image");
        let (image, _) = image.split_once('>').expect("its tag");
        assert!(
            image.contains(r#"data-swap="card""#),
            "the details crossfade on its click: {image}"
        );
    }

    #[test]
    fn a_featured_card_names_its_card_for_the_hover_keys() {
        thread_local! {
            static SHOWN: std::cell::RefCell<Option<Card>> = const { std::cell::RefCell::new(None) };
        }
        fn app() -> Element {
            let card = SHOWN
                .with(|shown| shown.borrow().clone())
                .expect("a card to show");
            rsx! {
                FeaturedCard { card, role: "Commander".to_owned() }
            }
        }
        let shown = card("Atraxa");
        let id = shown.scryfall_data.id;
        SHOWN.with(|slot| *slot.borrow_mut() = Some(shown));
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(&format!(
                r#"class="deck-head-card-image floatable float-on-hover" data-row="{id}""#
            )),
            "{html}"
        );
    }

    #[test]
    fn a_featured_card_settles_by_its_own_key_never_its_stack_card_s() {
        thread_local! {
            static SHOWN: std::cell::RefCell<Option<Card>> = const { std::cell::RefCell::new(None) };
        }
        fn app() -> Element {
            let card = SHOWN
                .with(|shown| shown.borrow().clone())
                .expect("a card to show");
            rsx! {
                FeaturedCard { card, role: "Commander".to_owned() }
            }
        }
        let shown = card("Atraxa");
        let id = shown.scryfall_data.id;
        SHOWN.with(|slot| *slot.borrow_mut() = Some(shown));
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, image) = html
            .split_once(r#"class="deck-head-card-image"#)
            .expect("the head image");
        let (image, _) = image.split_once('>').expect("its tag");
        // The settle animator reads data-settle-key before data-row, so the head image and the
        // same card's stack slot are two things to it, never one.
        assert!(
            image.contains(&format!(r#"data-settle-key="head-card:{id}""#)),
            "{image}"
        );
    }

    /// The head over `facts`, rendered once.
    fn head_with(facts: DeckFacts) -> String {
        #[component]
        fn Host(facts: DeckFacts) -> Element {
            rsx! {
                DeckHead { facts }
            }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { facts });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_shared_deck_s_author_opens_the_facts_and_the_name_keeps_its_row() {
        #[component]
        fn Host() -> Element {
            rsx! {
                DeckHead {
                    name: "Krenko".to_owned(),
                    byline: "scotty".to_owned(),
                    facts: DeckFacts { cards: 99, ..DeckFacts::default() },
                }
            }
        }
        let mut dom = VirtualDom::new(Host);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (title_row, meta) = html
            .split_once(r#"class="deck-head-meta""#)
            .expect("the facts row");
        assert!(
            !title_row.contains("by scotty"),
            "no author beside the name: {html}"
        );
        assert!(
            title_row.contains(r#"<h1 class="deck-head-title">Krenko</h1>"#)
                && title_row.contains(r#"class="deck-head-name-tail""#),
            "the name, then its buttons' box: {html}"
        );
        let author = meta.find(r#"class="stat-chip deck-head-byline">by scotty<"#);
        let count = meta.find(&zwipe_ui::deck::cards_label(99));
        assert!(
            author.zip(count).is_some_and(|(a, c)| a < c),
            "the author chip comes before the card count: {html}"
        );
    }

    #[test]
    fn the_head_counts_warnings_in_a_warning_chip_after_the_price_and_none_at_zero() {
        let priced = DeckFacts {
            cards: 99,
            price: Some("$12.00".to_owned()),
            ..DeckFacts::default()
        };
        let calm = head_with(priced.clone());
        assert!(
            !calm.contains("stat-chip-warning"),
            "no chip at zero: {calm}"
        );
        let warned = head_with(priced.with_warnings(3));
        let price = warned.find("$12.00").expect("the price chip");
        let chip = warned
            .find(r#"<span class="stat-chip stat-chip-warning">3 warnings</span>"#)
            .expect("the warnings chip, a plain span");
        assert!(price < chip, "after the price: {warned}");
    }

    #[test]
    fn the_view_switch_is_a_bare_chip_row_with_the_shown_view_selected() {
        fn app() -> Element {
            rsx! {
                DeckViewSwitch { shown: DeckView::Profile, on_pick: move |_| {} }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.starts_with(r#"<div class="chip-row deck-page-switch""#),
            "{html}"
        );
        assert!(!html.contains("chip-row-label"), "no row label: {html}");
        let cards = html.find(">Cards<").expect("Cards");
        let profile = html.find(">Profile<").expect("Profile");
        assert!(cards < profile, "{html}");
        assert_eq!(
            html.matches("selected").count(),
            1,
            "one chip selected: {html}"
        );
        let (before_profile, _) = html.split_at(profile);
        let last_chip = before_profile.rfind("<button").expect("the Profile chip");
        assert!(
            before_profile
                .get(last_chip..)
                .is_some_and(|tag| tag.contains("selected")),
            "Profile is the selected chip: {html}"
        );
    }

    #[test]
    fn sections_run_zone_then_groups_then_lands() {
        let display = Display {
            groups: vec![Group {
                label: "Creatures".to_owned(),
                pips: None,
                cards: vec![card("Bear")],
                key: "Creatures".to_owned(),
            }],
            lands: vec![card("Forest")],
            maybe: vec![],
            side: vec![],
            zone: vec![(Slot::Commander, card("Atraxa"))],
        };
        let titles: Vec<String> = sections(&display, None, None, &HashMap::new())
            .into_iter()
            .map(|s| s.title)
            .collect();
        assert_eq!(titles, ["Commander (1)", "Creatures (1)", "Lands (1)"]);
    }

    #[test]
    fn sections_sum_quantities() {
        let bear = card("Bear");
        let qty = HashMap::from([(bear.scryfall_data.id, 4)]);
        let display = Display {
            groups: vec![Group {
                label: "Creatures".to_owned(),
                pips: None,
                cards: vec![bear],
                key: "Creatures".to_owned(),
            }],
            ..Display::default()
        };
        let out = sections(&display, None, None, &qty);
        assert_eq!(out.first().map(|s| s.title.as_str()), Some("Creatures (4)"));
    }
}
