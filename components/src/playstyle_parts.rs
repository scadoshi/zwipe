//! Playstyle's pieces, the same on the web and in the app: an identity as its name and pips, the
//! Summary rows, the Card roles and Oracle tags tables, and the Staples list's Type and Color
//! rows.

use std::iter;

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::{Color, identity_name};
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::playstyle::{
    BarColumns, ProfileBars, ProfileRow, ProfileSummary, StapleColor, SummaryValue, TAG_TABLE_ROWS,
    identity_label,
};
use zwipe_ui::screens::playstyle as model;

use crate::hint::HintButton;
use crate::{
    Chip, ChipGhostItem, ChipRowGhost, ColorBarsGhost, DataBar, DataBarGhost, GhostText, OtagDef,
    RoleTags,
};

/// A chip's stable key: the identity's codes, `C` for colorless.
#[must_use]
pub fn identity_key(identity: &[Color]) -> String {
    if identity.is_empty() {
        "C".to_string()
    } else {
        identity.iter().map(Color::to_short_name).collect()
    }
}

/// An identity's name, then its pips in the deck list's group-header grammar, then `count` when
/// given. A single color is its pip alone; colorless is the name alone. The pips are hidden from
/// a screen reader, which reads the name in their place when it isn't shown.
#[component]
pub fn IdentityName(
    identity: Vec<Color>,
    #[props(default)] count: Option<String>,
    /// Leads with the identity's name; off where the host sets the name apart.
    #[props(default = true)]
    show_name: bool,
) -> Element {
    let name = identity_label(&identity).filter(|_| show_name);
    let spoken = spoken(&identity, show_name);
    rsx! {
        span { class: "identity-pips",
            if let Some(name) = name {
                span { "{name}" }
            } else if let Some(spoken) = spoken {
                span { class: "sr-only", "{spoken}" }
            }
            for color in identity.iter() {
                i {
                    key: "{color.to_short_name()}",
                    class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                    "aria-hidden": "true",
                }
            }
            if let Some(count) = count {
                span { "{count}" }
            }
        }
    }
}

/// What screen readers hear for `identity` where no name shows: its name (Mono-red for a single
/// color), or nothing when a name shows.
fn spoken(identity: &[Color], show_name: bool) -> Option<String> {
    let shown = show_name && identity_label(identity).is_some();
    (!shown && !identity.is_empty()).then(|| identity_name(identity).to_string())
}

/// The Summary figures side by side on one line, wrapping when they run out of room, each label
/// above its value: the deck count, then the top identity and the top color as pips with their
/// bare deck counts.
#[component]
pub fn SummaryRows(summary: ProfileSummary) -> Element {
    rsx! {
        div { class: "flex-col summary-figures",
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

/// The Card roles table ghost's role widths, as wide as the roles' labels, one per row it
/// typically holds.
const ROLE_GHOST_CHARS: [u16; 10] = [4, 14, 7, 9, 5, 12, 4, 8, 6, 10];

/// A profile section's body while Playstyle loads: Colors' bars, Summary's rows, the Card roles
/// table or the Oracle tags table.
#[component]
pub fn ProfileSectionGhost(section: model::Section) -> Element {
    match section {
        model::Section::Colors => rsx! { ColorBarsGhost {} },
        model::Section::Summary => rsx! { SummaryGhost {} },
        model::Section::Roles => rsx! { RoleTableGhost {} },
        model::Section::Tags => rsx! { TagTableGhost {} },
    }
}

/// How many characters wide `words` draw, for a ghost bar standing in for them.
fn width(words: &str) -> u16 {
    u16::try_from(words.chars().count()).unwrap_or(u16::MAX)
}

/// [`SummaryRows`] while Playstyle loads, each label above its value: the deck count, then a
/// two-color top identity and a top color, their pips faint in their colors before the count.
#[component]
pub fn SummaryGhost() -> Element {
    rsx! {
        div { class: "flex-col summary-figures", "aria-hidden": "true",
            div { class: "settings-row info-row-stacked",
                span { class: "settings-row-label", GhostText { chars: width(model::SUMMARY_DECKS) } }
                span { class: "info-row-value", GhostText { chars: 2 } }
            }
            for (label, pips) in [
                (model::SUMMARY_TOP_COLORS, &[Color::White, Color::Blue][..]),
                (model::SUMMARY_TOP_COLOR, &[Color::White][..]),
            ] {
                div { key: "{label}", class: "settings-row info-row-stacked",
                    span { class: "settings-row-label", GhostText { chars: width(label) } }
                    span { class: "info-row-value identity-pips",
                        for &color in pips {
                            span { key: "{color:?}", class: "ghost-box",
                                i { class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost" }
                            }
                        }
                        GhostText { chars: 2 }
                    }
                }
            }
        }
    }
}

/// A Summary row whose value is an identity: the label, then under it the pips and the deck
/// count. Colorless draws no pip, so it shows its name.
#[component]
fn SummaryIdentityRow(label: &'static str, value: SummaryValue) -> Element {
    let show_name = value.pips.is_empty();
    rsx! {
        div { class: "settings-row info-row-stacked",
            span { class: "settings-row-label", "{label}" }
            span { class: "info-row-value identity-pips",
                IdentityName { identity: value.pips, count: value.count, show_name }
            }
        }
    }
}

/// The `?` topics of a profile table's Decks, Cards and Impact columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ColumnHints {
    decks: HintTopic,
    cards: HintTopic,
    impact: HintTopic,
}

/// The top oracle tags as a table: Tag, Decks, Cards and Impact, each number column with its `?`.
/// Tapping a tag eases its description (`describe_tag`) and Examples (`on_examples`) open under
/// its row, one at a time; tapping the open tag closes it.
#[component]
pub fn TagTable(
    rows: Vec<ProfileRow>,
    describe_tag: Option<Callback<String, Option<String>>>,
    on_examples: Option<Callback<String>>,
) -> Element {
    let reveal = use_callback(move |slug: String| {
        rsx! {
            OtagDef { slug, describe_tag, on_examples }
        }
    });
    rsx! {
        ProfileTable {
            name: model::TAG_COLUMN,
            rows,
            hints: ColumnHints {
                decks: HintTopic::SuggestionTagDecks,
                cards: HintTopic::SuggestionTagCards,
                impact: HintTopic::SuggestionTagImpact,
            },
            reveal,
        }
    }
}

/// The card roles as the same table as [`TagTable`]: Role, then the bar columns `columns` names,
/// each with its `?`. Tapping a role eases its oracle tags (from `role_tags`) open under its row
/// as [`RoleTags`], one role at a time; tapping the open role closes it. A role with no tags to
/// show is a muted chip that takes no tap.
#[component]
pub fn RoleTable(
    rows: Vec<ProfileRow>,
    #[props(default)] columns: BarColumns,
    role_tags: Callback<String, Vec<String>>,
    describe_tag: Option<Callback<String, Option<String>>>,
    on_examples: Option<Callback<String>>,
) -> Element {
    let reveal = use_callback(move |role: String| {
        let tags = role_tags.call(role);
        rsx! {
            RoleTags { tags, describe_tag, on_examples }
        }
    });
    rsx! {
        ProfileTable {
            name: model::ROLE_COLUMN,
            rows,
            columns,
            hints: ColumnHints {
                decks: HintTopic::SuggestionRoleDecks,
                cards: HintTopic::SuggestionRoleCards,
                impact: HintTopic::SuggestionRoleImpact,
            },
            reveal,
        }
    }
}

/// The table behind [`TagTable`] and [`RoleTable`]: a column named `name` of chips, then a Decks,
/// a Cards and an Impact bar column (Decks alone under [`BarColumns::DecksOnly`]), each with its
/// `?` from `hints`. Tapping a chip eases `reveal`'s content for its row open under it, one row
/// at a time; tapping the open chip closes it.
#[component]
fn ProfileTable(
    name: &'static str,
    rows: Vec<ProfileRow>,
    #[props(default)] columns: BarColumns,
    hints: ColumnHints,
    reveal: Callback<String, Element>,
) -> Element {
    let mut open_key: Signal<Option<String>> = use_signal(|| None);
    // The last opened row, kept through a close so what it revealed eases out.
    let mut shown_key: Signal<Option<String>> = use_signal(|| None);
    let open = open_key();
    let shown = shown_key();
    let is_open = |key: &str| open.as_deref() == Some(key);
    let bars = ProfileBars::of(&rows);
    let all_bars = columns == BarColumns::All;
    let (class, span) = if all_bars {
        ("data-table tag-data-table", "4")
    } else {
        ("data-table tag-data-table data-table-one-bar", "2")
    };
    let tap = move |key: String| {
        move |evt: MouseEvent| {
            evt.stop_propagation();
            if open_key().as_deref() == Some(key.as_str()) {
                open_key.set(None);
            } else {
                open_key.set(Some(key.clone()));
                shown_key.set(Some(key.clone()));
            }
        }
    };
    rsx! {
        table { class,
            thead {
                tr {
                    th { scope: "col", {name} }
                    th { scope: "col", class: "data-table-bar",
                        {model::DECKS_COLUMN}
                        HintButton { topic: hints.decks }
                    }
                    if all_bars {
                        th { scope: "col", class: "data-table-bar",
                            {model::CARDS_COLUMN}
                            HintButton { topic: hints.cards }
                        }
                        th { scope: "col", class: "data-table-bar",
                            {model::IMPACT_COLUMN}
                            HintButton { topic: hints.impact }
                        }
                    }
                }
            }
            tbody {
                for (i , row) in rows.iter().enumerate() {
                    Fragment { key: "{row.key}",
                        tr {
                            th { scope: "row",
                                if row.revealable {
                                    button {
                                        class: if is_open(&row.key) { "chip selected" } else { "chip" },
                                        onclick: tap(row.key.clone()),
                                        "{row.label}"
                                    }
                                } else {
                                    span { class: "stat-chip stat-chip-muted", "{row.label}" }
                                }
                            }
                            td { class: "data-table-bar",
                                DataBar { percent: bars.decks(row), tone: "p3", value: row.decks.to_string(), index: i }
                            }
                            if all_bars {
                                td { class: "data-table-bar",
                                    DataBar { percent: bars.cards(row), tone: "p5", value: row.cards.to_string(), index: i }
                                }
                                td { class: "data-table-bar",
                                    if let (Some(impact), Some(percent)) = (row.impact, bars.impact(row)) {
                                        DataBar { percent, tone: "p2", value: impact.to_string(), index: i }
                                    }
                                }
                            }
                        }
                        // Mounted shut under every row so opening one is a class change the
                        // reveal can ease, not a fresh node.
                        tr { class: "data-table-detail",
                            td { colspan: span,
                                div { class: if is_open(&row.key) { "keyword-reveal open" } else { "keyword-reveal" },
                                    div { class: "keyword-reveal-inner",
                                        if shown.as_deref() == Some(row.key.as_str()) {
                                            {reveal.call(row.key.clone())}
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

/// The Staples Type row: the plain label, All, then each card type in `types`. One pick at a time,
/// `None` being All; a tap on the lit type goes back to All.
#[component]
pub fn StapleTypeChips(
    picked: Option<CardType>,
    types: Vec<CardType>,
    on_pick: EventHandler<Option<CardType>>,
) -> Element {
    rsx! {
        div { class: "chip-row", "data-settle": "",
            span { class: "chip-row-label", {model::TYPE} }
            Chip { selected: picked.is_none(), onclick: move |_| on_pick.call(None), {model::ALL} }
            for card_type in types {
                Chip {
                    key: "{card_type}",
                    selected: picked == Some(card_type),
                    onclick: move |_| on_pick.call(model::toggled(picked.as_ref(), card_type)),
                    "{card_type}"
                }
            }
        }
    }
}

/// The Staples Color row: the plain label, All, then each entry in `colors`, a color as its pip and
/// colorless by name. One pick at a time, as the Type row.
#[component]
pub fn StapleColorChips(
    picked: Option<StapleColor>,
    colors: Vec<StapleColor>,
    on_pick: EventHandler<Option<StapleColor>>,
) -> Element {
    rsx! {
        div { class: "chip-row", "data-settle": "",
            span { class: "chip-row-label", {model::COLOR} }
            Chip { selected: picked.is_none(), onclick: move |_| on_pick.call(None), {model::ALL} }
            for chip in colors {
                Chip {
                    key: "{identity_key(&chip.pips())}",
                    selected: picked == Some(chip),
                    onclick: move |_| on_pick.call(model::toggled(picked.as_ref(), chip)),
                    IdentityName { identity: chip.pips() }
                }
            }
        }
    }
}

/// The Staples Type and Color rows while Playstyle loads, All picked in each: the types most
/// staples lists hold and a typical three-color list, so the rows wrap where loaded rows do.
#[component]
pub fn StaplesControlsGhost() -> Element {
    rsx! {
        ChipRowGhost {
            label: model::TYPE,
            chips: iter::once(ChipGhostItem::words(model::ALL, true))
                .chain(
                    ["Creature", "Artifact", "Enchantment", "Sorcery", "Land"]
                        .map(|name| ChipGhostItem::words(name, false)),
                )
                .collect::<Vec<_>>(),
        }
        ChipRowGhost {
            label: model::COLOR,
            chips: iter::once(ChipGhostItem::words(model::ALL, true))
                .chain([Color::White, Color::Blue, Color::Black].map(ChipGhostItem::Pip))
                .collect::<Vec<_>>(),
        }
    }
}

/// The Oracle tags table ghost's tag widths, as wide as typical tag slugs.
const TAG_GHOST_CHARS: [u16; 5] = [6, 9, 12, 8, 15];

/// The Oracle tags table, all ghost: its four column names (three with their `?`), then a tag
/// and three bars per row, each bar in its column's color, in the shared data table's rows and
/// columns.
#[component]
pub fn TagTableGhost() -> Element {
    rsx! {
        ProfileTableGhost {
            name: model::TAG_COLUMN,
            labels: TAG_GHOST_CHARS.iter().copied().cycle().take(TAG_TABLE_ROWS).collect::<Vec<u16>>(),
        }
    }
}

/// The Card roles table, all ghost, in [`TagTableGhost`]'s shape with a role as wide as a role's
/// label in each row.
#[component]
pub fn RoleTableGhost() -> Element {
    rsx! {
        ProfileTableGhost { name: model::ROLE_COLUMN, labels: ROLE_GHOST_CHARS.to_vec() }
    }
}

/// A profile table, all ghost: the first column's `name` and the three bar columns' names (each
/// with its `?`) as bars, then per entry of `labels` a row whose label is that many characters
/// wide before its three bars.
#[component]
fn ProfileTableGhost(name: &'static str, labels: Vec<u16>) -> Element {
    let columns = [
        model::DECKS_COLUMN,
        model::CARDS_COLUMN,
        model::IMPACT_COLUMN,
    ];
    rsx! {
        table { class: "data-table tag-data-table",
            thead {
                tr {
                    th { scope: "col", {table_ghost(width(name))} }
                    for column in columns {
                        th { scope: "col", class: "data-table-bar",
                            {table_ghost(width(column))}
                            span { class: "info-button ghost-box", "?" }
                        }
                    }
                }
            }
            tbody {
                for (i, chars) in labels.into_iter().enumerate() {
                    tr { key: "{i}",
                        th { scope: "row", {table_ghost(chars)} }
                        for (tone, percent) in ghost_bars(i) {
                            td { class: "data-table-bar",
                                DataBarGhost { percent, tone }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Row `i`'s three ghost bars, each in its column's color, shortening down the table as the
/// loaded bars do.
fn ghost_bars(i: usize) -> [(&'static str, u32); 3] {
    let step = u32::try_from(i).unwrap_or(0).saturating_mul(7);
    [
        ("p3", 90_u32.saturating_sub(step).max(20)),
        ("p5", 80_u32.saturating_sub(step).max(15)),
        ("p2", 100_u32.saturating_sub(step).max(25)),
    ]
}

/// A data table cell's ghost, `chars` characters wide.
fn table_ghost(chars: u16) -> Element {
    rsx! {
        span { class: "skeleton-bar data-table-ghost", style: "width: {chars}ch;" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_color_speaks_its_name_and_a_shown_name_speaks_nothing_more() {
        assert_eq!(spoken(&[Color::Red], true).as_deref(), Some("Mono-red"));
        assert_eq!(spoken(&[Color::Red, Color::White], true), None);
    }

    #[test]
    fn each_summary_row_stacks_its_label_over_pips_and_a_bare_count() {
        use Color::{Blue, Red, White};
        let mut dom = VirtualDom::new(|| {
            rsx! {
                SummaryRows {
                    summary: ProfileSummary {
                        decks: "11".to_owned(),
                        color_set: Some(SummaryValue { pips: vec![White, Blue, Red], count: "4".to_owned() }),
                        color: Some(SummaryValue { pips: vec![Blue], count: "9".to_owned() }),
                    },
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches("settings-row info-row-stacked").count(),
            3,
            "{html}"
        );
        assert_eq!(
            html.matches("ms-cost").count(),
            4,
            "Jeskai's three pips and Blue's one"
        );
        assert!(
            html.contains(r#"<span class="sr-only">Jeskai</span>"#),
            "{html}"
        );
        assert!(
            html.contains("<span>4</span>") && html.contains("<span>9</span>"),
            "bare counts: {html}"
        );
        assert!(
            !html.contains("<span>Jeskai</span>"),
            "no visible name: {html}"
        );
        let label = html.find(model::SUMMARY_TOP_COLORS);
        let value = html.find("sr-only");
        assert!(
            label.is_some() && label < value,
            "label above value: {html}"
        );
    }

    #[test]
    fn the_type_row_label_is_plain_text_not_a_chip() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                StapleTypeChips { picked: None, types: vec![CardType::Creature], on_pick: |_| {} }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<span class="chip-row-label">Type</span>"#),
            "{html}"
        );
        assert!(!html.contains("stat-chip"), "{html}");
    }

    #[test]
    fn the_tag_table_ghosts_every_bar_in_its_own_color_and_no_chips() {
        let mut dom = VirtualDom::new(|| rsx! { TagTableGhost {} });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<table class="data-table tag-data-table">"#),
            "{html}"
        );
        for tone in ["p3", "p5", "p2"] {
            assert_eq!(
                html.matches(&format!("data-bar data-bar-{tone} data-bar-ghost"))
                    .count(),
                TAG_TABLE_ROWS,
                "a {tone} ghost bar in every row: {html}"
            );
        }
        assert!(!html.contains("stat-chip"), "no chip ghosts: {html}");
    }

    fn row(
        key: &str,
        label: &str,
        figures: (u32, u32, Option<u32>),
        revealable: bool,
    ) -> ProfileRow {
        let (decks, cards, impact) = figures;
        ProfileRow {
            key: key.to_owned(),
            label: label.to_owned(),
            decks,
            cards,
            impact,
            revealable,
        }
    }

    fn render_roles(rows: Vec<ProfileRow>, columns: BarColumns) -> String {
        let mut dom = VirtualDom::new_with_props(
            move |(rows, columns): (Vec<ProfileRow>, BarColumns)| {
                // The column `?`s post their topic to the host's hint signal.
                use_context_provider(|| Signal::new(None::<HintTopic>));
                let role_tags = use_callback(|_role: String| vec!["mana-rock".to_owned()]);
                rsx! {
                    RoleTable { rows, columns, role_tags, describe_tag: None, on_examples: None }
                }
            },
            (rows, columns),
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_role_table_draws_the_tag_table_s_three_bar_columns() {
        let rows = vec![
            row("ramp", "Ramp", (6, 40, Some(100)), true),
            row("removal", "Removal", (3, 10, Some(25)), false),
        ];
        let html = render_roles(rows, BarColumns::All);
        assert!(
            html.contains(r#"<table class="data-table tag-data-table">"#),
            "{html}"
        );
        for column in [
            model::ROLE_COLUMN,
            model::DECKS_COLUMN,
            model::CARDS_COLUMN,
            model::IMPACT_COLUMN,
        ] {
            assert!(html.contains(column), "{column}: {html}");
        }
        for tone in ["p3", "p5", "p2"] {
            assert_eq!(
                html.matches(&format!("data-bar data-bar-{tone}")).count(),
                2,
                "a {tone} bar in each row: {html}"
            );
        }
        assert_eq!(html.matches(r#"<button class="chip""#).count(), 1, "{html}");
        assert!(
            html.contains(r#"<span class="stat-chip stat-chip-muted">Removal</span>"#),
            "a role with no tags takes no tap: {html}"
        );
        assert_eq!(html.matches(r#"colspan="4""#).count(), 2, "{html}");
        assert!(!html.contains("keyword-reveal open"), "starts shut: {html}");
        assert!(
            !html.contains("otag-reveal-block"),
            "no tags until a tap: {html}"
        );
    }

    #[test]
    fn the_role_table_from_an_older_server_draws_decks_alone() {
        let rows = vec![
            row("ramp", "Ramp", (6, 0, None), true),
            row("removal", "Removal", (3, 0, None), true),
        ];
        let html = render_roles(rows, BarColumns::DecksOnly);
        assert!(html.contains("data-table-one-bar"), "{html}");
        assert_eq!(html.matches("data-bar data-bar-p3").count(), 2, "{html}");
        assert!(!html.contains("data-bar-p5"), "no Cards bars: {html}");
        assert!(!html.contains("data-bar-p2"), "no Impact bars: {html}");
        assert!(!html.contains(model::CARDS_COLUMN), "{html}");
        assert!(!html.contains(model::IMPACT_COLUMN), "{html}");
        assert_eq!(html.matches(r#"colspan="2""#).count(), 2, "{html}");
    }

    #[test]
    fn the_tag_table_names_its_tags_and_draws_all_three_columns() {
        let mut dom = VirtualDom::new(|| {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! {
                TagTable {
                    rows: vec![row("mana-rock", "Mana rock", (6, 40, Some(100)), true)],
                    describe_tag: None,
                    on_examples: None,
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<table class="data-table tag-data-table">"#),
            "{html}"
        );
        assert!(html.contains(model::TAG_COLUMN), "{html}");
        assert!(html.contains("Mana rock"), "{html}");
        for tone in ["p3", "p5", "p2"] {
            assert!(
                html.contains(&format!("data-bar data-bar-{tone}")),
                "{html}"
            );
        }
        assert_eq!(html.matches(r#"colspan="4""#).count(), 1, "{html}");
    }

    #[test]
    fn the_summary_ghost_stacks_its_rows_as_the_loaded_summary_does() {
        let mut dom = VirtualDom::new(|| rsx! { SummaryGhost {} });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches("settings-row info-row-stacked").count(),
            3,
            "{html}"
        );
        assert_eq!(html.matches("identity-pips").count(), 2, "{html}");
        assert_eq!(html.matches("ms-cost").count(), 3, "{html}");
        assert!(!html.contains(model::SUMMARY_DECKS), "no words: {html}");
    }

    #[test]
    fn each_profile_section_ghosts_its_own_body() {
        let render = |section: model::Section| {
            let mut dom = VirtualDom::new_with_props(
                ProfileSectionGhost,
                ProfileSectionGhostProps { section },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        assert!(render(model::Section::Summary).contains("info-row-stacked"));
        let roles = render(model::Section::Roles);
        assert!(
            roles.contains(r#"<table class="data-table tag-data-table">"#),
            "{roles}"
        );
        for tone in ["p3", "p5", "p2"] {
            assert_eq!(
                roles
                    .matches(&format!("data-bar data-bar-{tone} data-bar-ghost"))
                    .count(),
                ROLE_GHOST_CHARS.len(),
                "a {tone} ghost bar in every role row: {roles}"
            );
        }
        assert!(!roles.contains("chart-track"), "no chip chart: {roles}");
        assert!(!render(model::Section::Colors).contains("info-row-stacked"));
    }
}
