//! Playstyle screen: what the user builds, read from every deck they own in
//! any format. Sections in the deck profile's grammar sum it up: a bar per
//! color of the cards, a Summary table (the deck count, the top colors and the
//! top single color), a chart of the card roles and a table of the Oracle tags
//! across the decks, sharing one accordion with Colors open on entry. Below
//! them, the staples (up to 100 cards in the most decks) show as the shared
//! card rows in the list grammar, the first 10 that match their own Type and
//! Color chip rows. With no deck that has cards to read from, the screen shows
//! a single line instead. The suggested commanders live on the Commanders
//! screen; `SuggestionRow` and `SuggestionReasons` draw them there.
//!
//! What the screen knows and does is `zwipe_ui::screens::playstyle`; this
//! file draws its state and performs its effects.

use std::iter;

use components::{
    Bar, BarChart, BarOrientation, CardListFold, CardListFoldHeaderGhost, CardRoleChips,
    CardRowGhost, Chip, ColorBars, DataBar, LoadFailed, OtagDef, RoleTags, ScreenTitle,
    StapleDecksChip, Toasts, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::suggestions::{
    HttpCommanderSuggestion, HttpStaple, HttpSuggestionReasons,
};
use zwipe_ui::colors::ColorCounts;
use zwipe_ui::generation::Ticket;
use zwipe_ui::playstyle::{
    self, ProfileSummary, StapleColor, StapleDeck, SummaryValue, TagBars, TagRow, identity_label,
};
use zwipe_ui::screens::playstyle::{
    self as model, Action, Destination, Effect, Section, State, Status,
};

use super::components::collapsible_section::CollapsibleSection;
use super::components::skeletons::{BuilderProfileSkeleton, ChipGhost, ChipRowGhost};
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::hint_host::HintTopic;
use crate::inbound::components::home_play_style::ColorsEmpty;
use crate::inbound::components::info_button::InfoButton;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::vocabulary::{Screen, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::card_row::{
    CardRow, OtagDescribe, OtagExamplesOpen, ShowRowArt,
};
use crate::inbound::screens::deck::card::components::image_preview::ImagePreview;
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;
use crate::inbound::screens::deck::create::CreateDeckCommanderSeed;
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;

/// A chip's stable key: the identity's codes, `C` for colorless.
fn identity_key(identity: &[Color]) -> String {
    if identity.is_empty() {
        "C".to_string()
    } else {
        identity.iter().map(Color::to_short_name).collect()
    }
}

/// An identity's name, then its pips in the deck list's group-header
/// grammar, then `count` when given. A single color is its pip alone, since a
/// pip already says which color it is; colorless is the name alone.
#[component]
pub(crate) fn IdentityPips(
    identity: Vec<Color>,
    count: Option<String>,
    /// Leads with the identity's name; off where the host sets the name apart.
    #[props(default = true)]
    show_name: bool,
) -> Element {
    let name = identity_label(&identity).filter(|_| show_name);
    rsx! {
        span { class: "identity-pips",
            if let Some(name) = name {
                span { "{name}" }
            }
            for color in identity.iter() {
                i {
                    key: "{color.to_short_name()}",
                    class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                }
            }
            if let Some(count) = count {
                span { "{count}" }
            }
        }
    }
}

/// The oracle tags as a table in the shared data table style: a header row of column names,
/// each number column with its "?", then one row per tag with its chip and its Decks, Cards and
/// Impact. A tapped chip eases its description and Examples open
/// directly under its row in the deck charts' chip grammar, one row at a
/// time; tapping the open chip closes it.
#[component]
fn TagTable(rows: Vec<TagRow>) -> Element {
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let mut open_tag: Signal<Option<String>> = use_signal(|| None);
    // The last opened tag, kept through a close so its description eases out.
    let mut shown_tag: Signal<Option<String>> = use_signal(|| None);
    let open = open_tag();
    let shown = shown_tag();
    let is_open = |slug: &str| open.as_deref() == Some(slug);
    let bars = TagBars::of(&rows);
    let tap = move |slug: String| {
        move |evt: MouseEvent| {
            evt.stop_propagation();
            if open_tag().as_deref() == Some(slug.as_str()) {
                open_tag.set(None);
            } else {
                open_tag.set(Some(slug.clone()));
                shown_tag.set(Some(slug.clone()));
            }
        }
    };
    rsx! {
        table { class: "data-table tag-data-table",
            thead {
                tr {
                    th { scope: "col", {model::TAG_COLUMN} }
                    th { scope: "col", class: "data-table-bar",
                        {model::DECKS_COLUMN}
                        InfoButton { topic: HintTopic::SuggestionTagDecks }
                    }
                    th { scope: "col", class: "data-table-bar",
                        {model::CARDS_COLUMN}
                        InfoButton { topic: HintTopic::SuggestionTagCards }
                    }
                    th { scope: "col", class: "data-table-bar",
                        {model::IMPACT_COLUMN}
                        InfoButton { topic: HintTopic::SuggestionTagImpact }
                    }
                }
            }
            tbody {
                for (i, row) in rows.iter().enumerate() {
                    Fragment { key: "{row.slug}",
                        tr {
                            th { scope: "row",
                                button {
                                    class: if is_open(&row.slug) { "chip selected" } else { "chip" },
                                    onclick: tap(row.slug.clone()),
                                    "{row.slug}"
                                }
                            }
                            td { class: "data-table-bar",
                                DataBar { percent: bars.decks(row), tone: "p3", value: row.decks.to_string(), index: i }
                            }
                            td { class: "data-table-bar",
                                DataBar { percent: bars.cards(row), tone: "p5", value: row.cards.to_string(), index: i }
                            }
                            td { class: "data-table-bar",
                                if let (Some(impact), Some(percent)) = (row.impact, bars.impact(row)) {
                                    DataBar { percent, tone: "p2", value: impact.to_string(), index: i }
                                }
                            }
                        }
                        // Mounted shut under every row so opening one is a class
                        // change the reveal can ease, not a fresh node.
                        tr { class: "data-table-detail",
                            td { colspan: "4",
                                div { class: if is_open(&row.slug) { "keyword-reveal open" } else { "keyword-reveal" },
                                    div { class: "keyword-reveal-inner",
                                        if shown.as_deref() == Some(row.slug.as_str()) {
                                            OtagDef { slug: row.slug.clone(), describe_tag, on_examples }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The Summary rows, each label above its value: the deck count, then the
/// top identity and the top color as pips with their bare deck counts.
#[component]
fn SummaryRows(summary: ProfileSummary) -> Element {
    rsx! {
        div { style: "display:flex;flex-direction:column;",
            div { class: "settings-row info-row-stacked",
                span { class: "settings-row-label", {model::SUMMARY_DECKS} }
                span { class: "info-row-value", "{summary.decks}" }
            }
            if let Some(value) = summary.color_set {
                SummaryIdentityRow { label: model::SUMMARY_TOP_COLORS, value }
            }
            if let Some(value) = summary.color {
                SummaryIdentityRow { label: model::SUMMARY_TOP_COLOR, value }
            }
        }
    }
}

/// A Summary row whose value is an identity: the label, then under it the
/// pips and the deck count. Colorless draws no pip, so it shows its name.
#[component]
fn SummaryIdentityRow(label: &'static str, value: SummaryValue) -> Element {
    let show_name = value.pips.is_empty();
    rsx! {
        div { class: "settings-row info-row-stacked",
            span { class: "settings-row-label", "{label}" }
            span { class: "info-row-value identity-pips",
                IdentityPips { identity: value.pips, count: value.count, show_name }
            }
        }
    }
}

/// One staple: the shared expandable card row with its percent of the user's
/// decks as a tag where a deck list puts copies, and the deck count under its
/// roles when expanded, a chip that lists `in_decks`, each opening its deck
/// through `on_open_deck`. No other actions beyond the row's own Printing.
#[component]
fn StapleRow(
    staple: HttpStaple,
    deck_count: u32,
    in_decks: Vec<StapleDeck>,
    on_open_deck: EventHandler<Uuid>,
    expanded_card: Signal<Option<Uuid>>,
    preview_card: Signal<Option<(ScryfallData, usize)>>,
    on_printing: EventHandler<Card>,
) -> Element {
    let decks_label = playstyle::staple_decks(staple.decks, deck_count);
    rsx! {
        CardRow {
            card: staple.card,
            qty: i32::try_from(staple.decks).unwrap_or(i32::MAX),
            qty_tags: playstyle::staple_percent(staple.decks, deck_count).into_iter().collect::<Vec<String>>(),
            expanded_card,
            preview_card,
            on_printing: move |c: Card| on_printing.call(c),
            footer: rsx! {
                StapleDecksChip { label: decks_label, decks: in_decks, on_open: on_open_deck }
            },
        }
    }
}

/// The Staples Type row in the Show row's grammar: the label, All, then one
/// chip per type in `types`. Single select over `active_type`, `None` being
/// All; a tap reports the chip, `None` for All.
#[component]
fn StapleTypeChips(
    active_type: Option<CardType>,
    types: Vec<CardType>,
    on_pick: EventHandler<Option<CardType>>,
) -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label", {model::TYPE} }
            Chip {
                selected: active_type.is_none(),
                onclick: move |_| on_pick.call(None),
                {model::ALL}
            }
            for card_type in types {
                Chip {
                    key: "{card_type}",
                    selected: active_type == Some(card_type),
                    onclick: move |_| on_pick.call(Some(card_type)),
                    "{card_type}"
                }
            }
        }
    }
}

/// The Staples Color row in the Show row's grammar: the label, All, then one
/// chip per entry in `colors`, a color as its pip and colorless by name.
/// Single select over `active_color`, `None` being All; a tap reports the
/// chip, `None` for All.
#[component]
fn StapleColorChips(
    active_color: Option<StapleColor>,
    colors: Vec<StapleColor>,
    on_pick: EventHandler<Option<StapleColor>>,
) -> Element {
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label", {model::COLOR} }
            Chip {
                selected: active_color.is_none(),
                onclick: move |_| on_pick.call(None),
                {model::ALL}
            }
            for chip in colors {
                Chip {
                    key: "{identity_key(&chip.pips())}",
                    selected: active_color == Some(chip),
                    onclick: move |_| on_pick.call(Some(chip)),
                    IdentityPips { identity: chip.pips() }
                }
            }
        }
    }
}

/// How many rows the Staples list ghosts while Playstyle loads, as the web's does.
const STAPLE_GHOST_ROWS: usize = 6;
/// The Color row ghost's pips: a typical three-color staples list, as the web's.
const STAPLE_GHOST_PIPS: usize = 3;

/// [`StaplesPanel`] while Playstyle loads: the Type and Color rows with All selected, then the
/// list's header and rows, each a ghost in its own box.
#[component]
fn StaplesGhost() -> Element {
    rsx! {
        div {
            ChipRowGhost {
                label: model::TYPE,
                // The types most staples lists hold, so the row wraps where the loaded row does.
                chips: iter::once(ChipGhost::Selected(model::ALL.to_owned()))
                    .chain(
                        ["Creature", "Artifact", "Enchantment", "Sorcery", "Land"]
                            .map(|name| ChipGhost::Text(name.to_owned())),
                    )
                    .collect::<Vec<_>>(),
            }
            ChipRowGhost {
                label: model::COLOR,
                // A typical three-color list, which fits one line on a phone; a five-color one wraps.
                chips: iter::once(ChipGhost::Selected(model::ALL.to_owned()))
                    .chain(Color::all().into_iter().take(STAPLE_GHOST_PIPS).map(ChipGhost::Pip))
                    .collect::<Vec<_>>(),
            }
        }
        div { class: "maybeboard-list card-group row-enter",
            CardListFoldHeaderGhost { chars: model::STAPLES_TITLE.len(), hint: true }
            for i in 0..STAPLE_GHOST_ROWS {
                CardRowGhost { key: "{i}" }
            }
        }
    }
}

/// The staples under the suggestions list: the Type and Color rows, then
/// `rows`, the staples they match, as [`StapleRow`]s in a group headed like
/// the list's, or `message` when none match.
#[component]
fn StaplesPanel(
    rows: Vec<HttpStaple>,
    message: Option<&'static str>,
    types: Vec<CardType>,
    colors: Vec<StapleColor>,
    active_type: Option<CardType>,
    active_color: Option<StapleColor>,
    deck_count: u32,
    /// The user's decks, which name each staple's deck chips.
    decks: Vec<StapleDeck>,
    expanded_card: Signal<Option<Uuid>>,
    preview_card: Signal<Option<(ScryfallData, usize)>>,
    on_printing: EventHandler<Card>,
    on_action: EventHandler<Action>,
) -> Element {
    rsx! {
        // One block, so the two rows stack at the chip rows' own spacing
        // instead of the screen column's panel gap.
        div {
            StapleTypeChips {
                active_type,
                types,
                on_pick: move |picked: Option<CardType>| {
                    on_action.call(picked.map_or(Action::TypeAll, Action::ToggleType));
                },
            }
            StapleColorChips {
                active_color,
                colors,
                on_pick: move |picked: Option<StapleColor>| {
                    on_action.call(picked.map_or(Action::ColorAll, Action::ToggleColor));
                },
            }
        }
        if let Some(message) = message {
            div { class: "message-empty",
                span { class: "chip-note", {message} }
            }
        } else {
            CardListFold {
                title: model::STAPLES_TITLE,
                hint: rsx! {
                    InfoButton { topic: HintTopic::SuggestionStaples }
                },
                for staple in rows {
                    StapleRow {
                        key: "{staple.card.scryfall_data.id}",
                        in_decks: playstyle::named_staple_decks(&staple.deck_ids, &decks),
                        staple,
                        deck_count,
                        expanded_card,
                        preview_card,
                        on_printing,
                        on_open_deck: move |deck_id: Uuid| on_action.call(Action::OpenDeck(deck_id)),
                    }
                }
            }
        }
    }
}

/// What the user builds, as sections over the suggestions list in the deck
/// profile's grammar: Home's [`ColorBars`], then a
/// Summary table (the deck count, the most common color set and color) in
/// the Budget section's rows, a chart and a table. The four share one
/// accordion with Colors open on entry. Colors are a bar per color, or
/// Home's empty line when no deck has a card; card roles are rows like the deck
/// profile's role chart with chip labels, a tapped role revealing its oracle
/// tags (from `role_tags`) under its row; oracle tags are a [`TagTable`].
/// `sections` says which draw.
#[component]
pub(crate) fn BuilderProfileSections(
    sections: Vec<Section>,
    color_counts: Option<ColorCounts>,
    summary: ProfileSummary,
    roles: Vec<Bar>,
    tags: Vec<TagRow>,
    role_tags: Callback<String, Vec<String>>,
) -> Element {
    let mut selected_role: Signal<Option<String>> = use_signal(|| None);
    let open_section: Signal<Option<String>> = use_signal(|| {
        Section::ALL
            .into_iter()
            .find(|section| section.opens_on_entry())
            .map(|section| section.title().to_string())
    });
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let role_reveal = use_callback(move |role: String| {
        let tags = role_tags.call(role);
        rsx! {
            RoleTags { tags, describe_tag, on_examples }
        }
    });
    let toggle_role = use_callback(move |key: String| {
        if selected_role().as_deref() == Some(key.as_str()) {
            selected_role.set(None);
        } else {
            selected_role.set(Some(key));
        }
    });
    rsx! {
        if sections.contains(&Section::Colors) {
            CollapsibleSection {
                title: Section::Colors.title(),
                open_section,
                header_accessory: rsx! {
                    InfoButton { topic: HintTopic::Colors }
                },
                if let Some(counts) = color_counts {
                    ColorBars { bars: counts.bars() }
                } else {
                    ColorsEmpty {}
                }
            }
        }
        if sections.contains(&Section::Summary) {
            CollapsibleSection { title: Section::Summary.title(), open_section,
                SummaryRows { summary }
            }
        }
        if sections.contains(&Section::Roles) {
            CollapsibleSection {
                title: Section::Roles.title(),
                open_section,
                header_accessory: rsx! {
                    InfoButton { topic: HintTopic::SuggestionRoleChart }
                },
                BarChart {
                    bars: roles,
                    orientation: BarOrientation::Horizontal,
                    on_bar: toggle_role,
                    selected: selected_role(),
                    reveal: role_reveal,
                }
            }
        }
        if sections.contains(&Section::Tags) {
            CollapsibleSection {
                title: Section::Tags.title(),
                open_section,
                header_accessory: rsx! {
                    InfoButton { topic: HintTopic::SuggestionTagChart }
                },
                TagTable { rows: tags }
            }
        }
    }
}

/// The "Why this commander?" block under a suggestion's details, folded under
/// its chip in a list row and in the swipe's card details alike, closed on
/// mount, over the shared oracle tags grouped by card role (the card's own
/// role-chip grammar) and one bullet per shared color, each omitted when empty. Renders nothing
/// at all when both are. A tapped tag shows its description and its examples
/// button through `describe_tag` and `on_examples`; a host that leaves them
/// unset gets the `OtagDescribe` and `OtagExamplesOpen` contexts the card rows
/// read, which resolve only inside the screen's own subtree.
#[component]
pub(crate) fn SuggestionReasons(
    reasons: HttpSuggestionReasons,
    deck_count: u32,
    /// Resolves a shared tag's description; falls back to the `OtagDescribe` context.
    #[props(default)]
    describe_tag: Option<Callback<String, Option<String>>>,
    /// Opens a shared tag's examples; falls back to the `OtagExamplesOpen` context.
    #[props(default)]
    on_examples: Option<Callback<String>>,
) -> Element {
    let mut reasons_open = use_signal(|| false);
    let context_describe = try_use_context::<OtagDescribe>().map(|d| d.0);
    let context_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let Some(model::Reasons { tags, colors }) = model::reasons(&reasons, deck_count) else {
        return rsx! {};
    };
    let describe_tag = describe_tag.or(context_describe);
    let on_examples = on_examples.or(context_examples);
    let bullets = rsx! {
        ul { class: "card-detail-bullets",
            if let Some(tags) = tags {
                li {
                    {model::SHARES_TAGS}
                    CardRoleChips {
                        roles: tags.roles,
                        tags_by_role: tags.by_role,
                        other_tags: tags.other,
                        describe_tag,
                        on_examples,
                        show_label: false,
                    }
                }
            }
            for line in colors {
                li { key: "{line}", "{line}" }
            }
        }
    };
    rsx! {
        div { class: "card-detail-footer",
            Chip {
                selected: reasons_open(),
                onclick: move |evt: MouseEvent| {
                    evt.stop_propagation();
                    reasons_open.set(!reasons_open());
                },
                // The card rows' disclosure arrow at the left, as on every
                // fold: sideways folded, down open.
                span {
                    class: if reasons_open() { "chip-fold-arrow expanded" } else { "chip-fold-arrow" },
                    "\u{25B8}"
                }
                {model::WHY}
            }
            // The bullets stay mounted and ease open and closed under the chip.
            div { class: if reasons_open() { "collapsible open" } else { "collapsible" },
                div { class: "collapsible-inner", {bullets} }
            }
        }
    }
}

/// One suggestion: the shared expandable card row with the reasons block in
/// its footer and this screen's three actions on its action bar.
#[component]
pub(crate) fn SuggestionRow(
    suggestion: HttpCommanderSuggestion,
    deck_count: u32,
    expanded_card: Signal<Option<Uuid>>,
    preview_card: Signal<Option<(ScryfallData, usize)>>,
    on_start: EventHandler<Card>,
    on_maybe: EventHandler<Uuid>,
    on_dismiss: EventHandler<Uuid>,
    on_printing: EventHandler<Card>,
) -> Element {
    let card = suggestion.card;
    let oracle_id = card.scryfall_data.oracle_id;
    let card_for_start = card.clone();
    rsx! {
        CardRow {
            card,
            qty: 1,
            expanded_card,
            preview_card,
            on_printing: move |c: Card| on_printing.call(c),
            footer: rsx! {
                SuggestionReasons { reasons: suggestion.reasons, deck_count }
            },
            extra_actions: rsx! {
                button {
                    class: "card-action-btn",
                    onclick: move |evt| {
                        evt.stop_propagation();
                        on_start.call(card_for_start.clone());
                    },
                    {model::CREATE_DECK}
                }
                if let Some(oid) = oracle_id {
                    button {
                        class: "card-action-btn",
                        onclick: move |evt| {
                            evt.stop_propagation();
                            on_maybe.call(oid);
                        },
                        {model::MAYBEBOARD}
                    }
                    button {
                        class: "card-action-btn",
                        onclick: move |evt| {
                            evt.stop_propagation();
                            on_dismiss.call(oid);
                        },
                        {model::REMOVE}
                    }
                }
            },
        }
    }
}

/// Playstyle's model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
    seed: CreateDeckCommanderSeed,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let authed = self.authed;
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
            }
            Effect::FetchSuggestions(ticket) => {
                spawn(async move {
                    // try_run reports a failure and raises its error toast.
                    let reply = authed
                        .try_run("load_suggestions", |c, s| async move {
                            c.commander_suggestions(model::HELD_SIZE, &s).await
                        })
                        .await;
                    self.dispatch(match reply {
                        Ok(found) => Action::Loaded {
                            ticket,
                            found: Box::new(found),
                        },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::FetchDeckProfiles => {
                spawn(async move {
                    // Quiet: backs the create gate only; a failure leaves the
                    // gate open and telemetry records it.
                    let found = authed
                        .run_quiet("load_deck_profiles", |c, s| async move {
                            c.fetch_deck_profiles(&s).await
                        })
                        .await;
                    if let Some(profiles) = found {
                        self.dispatch(Action::DeckProfilesLoaded {
                            decks: profiles.iter().map(StapleDeck::from).collect(),
                        });
                    }
                });
            }
            Effect::AddToMaybeboard { ticket, oracle_id } => self.edit(
                "add_commander_maybeboard",
                ticket,
                Action::Saved { ticket },
                move |c, s| async move { c.add_commander_maybeboard_card(oracle_id, &s).await },
            ),
            Effect::DismissCommander { ticket, oracle_id } => self.edit(
                "dismiss_commander",
                ticket,
                Action::Dismissed { ticket },
                move |c, s| async move { c.dismiss_commander(oracle_id, &s).await },
            ),
            Effect::ClearDismissals(ticket) => self.edit(
                "clear_commander_dismissals",
                ticket,
                Action::Cleared { ticket },
                |c, s| async move { c.clear_commander_dismissals(&s).await },
            ),
            Effect::SeedCommander(card) => {
                let mut slot = self.seed.0;
                slot.set(Some(*card));
            }
            Effect::Navigate(destination) => match destination {
                // Back to wherever it opened from: Home's panel or the Decks
                // screen's More menu.
                Destination::Previous => self.navigator.go_back(),
                Destination::CreateDeck => {
                    self.navigator.push(Router::CreateDeck);
                }
                Destination::Deck(deck_id) => {
                    self.navigator.push(Router::ViewDeck {
                        deck_id,
                        view: None,
                    });
                }
            },
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
        }
    }

    /// Runs the ranking edit `call`, reported under `op`, and answers with
    /// `done`, or with [`Action::Failed`] carrying `ticket` once the runner
    /// has raised its error toast.
    fn edit<T, Fut>(
        self,
        op: &'static str,
        ticket: Ticket,
        done: Action,
        call: impl FnOnce(ZwipeClient, Session) -> Fut + 'static,
    ) where
        T: 'static,
        Fut: Future<Output = Result<T, ClientError>> + 'static,
    {
        let authed = self.authed;
        spawn(async move {
            let reply = authed.run(op, call).await;
            self.dispatch(match reply {
                Some(_) => done,
                None => Action::Failed { ticket },
            });
        });
    }
}

/// Screen summing up the user's playstyle: the profile sections, then the staples.
#[component]
pub fn SuggestedCommanders() -> Element {
    let driver = Driver {
        model: use_signal(State::new),
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(Screen::SuggestedCommanders),
        session: use_context(),
        client: use_context(),
        hint_open: use_signal(|| false),
        seed: use_context(),
    };
    let auth_client = driver.client;
    // Auto-opens once per account, reopenable from the header "?".
    let mut hint_open = driver.hint_open;
    // Offers the hint and fetches the ranking and the decks once per mount,
    // while the screen first draws, so the hint opens with the screen.
    use_hook(move || driver.dispatch(Action::Load));
    // Art-crop thumbnails on by default; the Show row's Art chip toggles
    // them, as on the commander maybeboard.
    let show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));

    // Oracle-tag reveal inside expanded rows, wired the same way as the
    // commander maybeboard.
    let cache: CatalogCache = use_context();
    use_effect(move || {
        cache.ensure_oracle_tags(auth_client);
    });
    let describe_tag = use_callback(move |slug: String| cache.describe(&slug));
    let mut otag_examples_open = components::use_kept("otag-examples open", || false);
    let mut otag_examples_slug = components::use_kept("otag-examples slug", String::new);
    let open_examples = use_callback(move |slug: String| {
        otag_examples_slug.set(slug);
        otag_examples_open.set(true);
    });
    use_context_provider(|| OtagDescribe(describe_tag));
    use_context_provider(|| OtagExamplesOpen(open_examples));

    let expanded_card: Signal<Option<Uuid>> = use_signal(|| None);
    let preview_card: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let preview_dismissing = use_signal(|| false);
    let mut printing_card: Signal<Option<Card>> = use_signal(|| None);
    let mut printing_open = use_signal(|| false);

    // The tags a role bar reveals, read from the profile the model holds.
    let role_tags = use_callback(move |role: String| driver.model.read().role_tags(&role));

    let on_action = move |action: Action| driver.dispatch(action);

    let state = driver.model.read();
    let status = state.status();
    let message = state.message();
    let deck_count = state.deck_count();
    let sections = state.sections();
    let color_counts = state.colors();
    let summary = state.summary();
    let role_bars = state.role_bars();
    let tag_rows = state.tag_rows();
    let shows_staples = state.shows_staples();
    let staple_rows = state.matching_staples();
    let staples_message = state.staples_message();
    let staple_types = state.staple_types();
    let staple_colors = state.staple_colors();
    let staple_type = state.staple_type();
    let staple_color = state.staple_color();
    let decks = state.decks().to_vec();
    let picks_printing = printing_card
        .read()
        .as_ref()
        .is_some_and(|card| state.picks_printing(card));
    drop(state);

    rsx! {
        div { class: "screen",
            ScreenHeader { back: move |()| driver.dispatch(Action::Back) }

            OneTimeHintDialog { open: hint_open, hint: OneTimeHint::SuggestedCommanders }

            div { class: "screen-content",
                ScreenTitle { title: model::TITLE, on_hint: move |()| hint_open.set(true) }
                // Bounded like the commander maybeboard: screen-content centers
                // its children, so an unbounded column would grow to content
                // width and overflow the viewport on long rows.
                div {
                    class: "flex-col",
                    style: "max-width: 40rem; width: 100%; padding: 0 var(--space-4);",
                    if status == Status::Loading {
                        // First load only: a refetch keeps the data in place.
                        // The profile ghosts as its five sections, Summary open
                        // on three rows, then the Show row and the list, its
                        // header title a bar.
                        div { style: "width:100%;display:flex;flex-direction:column;gap:var(--panel-gap);",
                            BuilderProfileSkeleton {}
                            StaplesGhost {}
                        }
                    } else if status == Status::Failed {
                        LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Load) }
                    } else if let Some(message) = message {
                        div { class: "message-empty",
                            span { class: "chip-note", {message} }
                        }
                    } else {
                        // The deck view's column of sibling sections.
                        div { style: "width:100%;display:flex;flex-direction:column;gap:var(--panel-gap);",
                            if let Some(summary) = summary {
                                BuilderProfileSections {
                                    sections,
                                    color_counts,
                                    summary,
                                    roles: role_bars,
                                    tags: tag_rows,
                                    role_tags,
                                }
                            }
                            // Below the list in its group grammar, outside the
                            // Show filter, with its own Type and Color rows.
                            if shows_staples {
                                StaplesPanel {
                                    rows: staple_rows,
                                    message: staples_message,
                                    types: staple_types,
                                    colors: staple_colors,
                                    active_type: staple_type,
                                    active_color: staple_color,
                                    deck_count,
                                    decks,
                                    expanded_card,
                                    preview_card,
                                    on_printing: move |c: Card| {
                                        printing_card.set(Some(c));
                                        printing_open.set(true);
                                    },
                                    on_action,
                                }
                            }
                        }
                    }
                }
            }

            // A suggestion's printing swaps into its row, so Create deck carries
            // it, and the row stays expanded under the new scryfall id. A
            // staple's printings are only to look.
            if let Some(card) = printing_card() {
                PrintingSheet {
                    on_save: picks_printing.then_some(EventHandler::new(move |new_card: Card| {
                        if new_card.scryfall_data.oracle_id.is_some() {
                            let mut expanded = expanded_card;
                            expanded.set(Some(new_card.scryfall_data.id));
                        }
                        driver.dispatch(Action::PickPrinting(Box::new(new_card)));
                    })),
                    card,
                    open: printing_open,
                    host_screen: screen::SUGGESTED_COMMANDERS,
                }
            }

            if otag_examples_open() {
                OracleTagExamples { open: otag_examples_open, slug: otag_examples_slug() }
            }

            ImagePreview { card: preview_card, dismissing: preview_dismissing }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::scryfall_data::colors::Color::{Blue, Red, White};

    use super::*;

    fn summary_html() -> String {
        fn app() -> Element {
            rsx! {
                SummaryRows {
                    summary: ProfileSummary {
                        decks: "11".to_owned(),
                        color_set: Some(SummaryValue { pips: vec![White, Blue, Red], count: "4".to_owned() }),
                        color: Some(SummaryValue { pips: vec![Blue], count: "9".to_owned() }),
                    },
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn each_summary_row_stacks_its_label_over_pips_and_a_bare_count() {
        let html = summary_html();
        assert_eq!(
            html.matches("settings-row info-row-stacked").count(),
            3,
            "{html}"
        );
        for label in [
            model::SUMMARY_DECKS,
            model::SUMMARY_TOP_COLORS,
            model::SUMMARY_TOP_COLOR,
        ] {
            let row = html.find(label).expect("each label shows");
            assert!(
                html.get(row..)
                    .is_some_and(|rest| rest.contains("info-row-value")),
                "{label} sits above its value"
            );
        }
        assert_eq!(
            html.matches("ms-cost").count(),
            4,
            "Jeskai's three pips and Blue's one"
        );
        assert!(
            !html.contains("Jeskai") && !html.contains(">Blue<"),
            "the pips name the colors: {html}"
        );
        assert!(
            !html.contains("deck<") && !html.contains("decks<"),
            "the counts are bare: {html}"
        );
        assert!(
            html.contains("<span>4</span>") && html.contains("<span>9</span>"),
            "{html}"
        );
    }
}
