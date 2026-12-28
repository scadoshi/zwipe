//! Playstyle's pieces, the same on the web and in the app: an identity as its name and pips, the
//! Summary rows, the Colors bar, the Card roles and Oracle tags tables, and the Staples list's Type and Color
//! rows.

use std::iter;

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::{Color, identity_name};
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_ui::colors::ColorCounts;
use zwipe_ui::playstyle::{
    BarColumns, ProfileBars, ProfileRow, ProfileSummary, StapleColor, SummaryValue, TAG_TABLE_ROWS,
    identity_label,
};
use zwipe_ui::screens::playstyle as model;

use crate::deck_colors::card_segments;
use crate::segment_bar::{SegmentBar, Values};
use crate::{
    Chip, ChipGhostItem, ChipRowGhost, ChipTable, ChipTableGhost, ChipTableGhostRow, ChipTableRow,
    DataBar, DataBarGhost, GhostText, OtagDef, PipChipFace, RoleTags, chip_table,
};

/// A chip's stable key: the identity's codes, `C` for colorless.
#[must_use]
fn identity_key(identity: &[Color]) -> String {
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
/// deck counts, "6 decks".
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

/// A profile section's body while Playstyle loads: Colors' bar, Summary's rows, the Card roles
/// table or the Oracle tags table.
#[component]
pub fn ProfileSectionGhost(section: model::Section) -> Element {
    match section {
        model::Section::Colors => rsx! { ProfileColorsGhost {} },
        model::Section::Summary => rsx! { SummaryGhost {} },
        model::Section::Roles => rsx! { RoleTableGhost {} },
        model::Section::Tags => rsx! { TagTableGhost {} },
    }
}

/// The cards in all the user's decks by color, colorless last: one bar, a deck's Colors' own.
#[component]
pub fn ProfileColors(counts: ColorCounts) -> Element {
    rsx! {
        div { class: "profile-colors",
            SegmentBar {
                segments: card_segments(counts),
                values: Values::Inside,
                label: model::Section::Colors.title(),
            }
        }
    }
}

/// [`ProfileColors`] while Playstyle loads, the loaded bar's size.
#[component]
fn ProfileColorsGhost() -> Element {
    rsx! {
        div { class: "profile-colors",
            div { class: "skeleton-bar segments-ghost" }
        }
    }
}

/// [`SummaryRows`] while Playstyle loads, each label above its value: the deck count, then the
/// top identity and the top color, each one neutral pip before the count.
#[component]
pub fn SummaryGhost() -> Element {
    rsx! {
        div { class: "flex-col summary-figures", "aria-hidden": "true",
            div { class: "settings-row info-row-stacked",
                span { class: "settings-row-label", {label_ghost(model::SUMMARY_DECKS)} }
                span { class: "info-row-value", GhostText { chars: 2 } }
            }
            for label in [model::SUMMARY_TOP_COLORS, model::SUMMARY_TOP_COLOR] {
                div { key: "{label}", class: "settings-row info-row-stacked",
                    span { class: "settings-row-label", {label_ghost(label)} }
                    span { class: "info-row-value identity-pips",
                        // One neutral pip: the colors aren't known until they load.
                        span { class: "ghost-box identity-pip-ghost" }
                        GhostText { chars: 2 }
                    }
                }
            }
        }
    }
}

/// A Summary label's ghost, as wide as `label` drawn: its characters plus the page's 0.1em
/// letter spacing after each, which a plain `ch` width leaves out.
fn label_ghost(label: &str) -> Element {
    let chars = chip_table::ghost_width(label);
    rsx! {
        span { class: "skeleton-bar ghost-text", style: "width: calc({chars} * (1ch + 0.1em));" }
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

/// The top oracle tags as a table: Tag, Decks, Cards and Impact.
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
            reveal,
        }
    }
}

/// The card roles as the same table as [`TagTable`]: Role, then the bar columns `columns` names.
/// Tapping a role eases its oracle tags (from `role_tags`) open under its row
/// as [`RoleTags`], one role at a time; tapping the open role closes it. A role with no tags to
/// show opens a [`NoRoleTags`] note.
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
            reveal,
        }
    }
}

/// The table behind [`TagTable`] and [`RoleTable`]: a [`ChipTable`] with a column named `name`,
/// then a Decks, a Cards and an Impact bar column (Decks alone under [`BarColumns::DecksOnly`]).
/// Tapping a chip eases `reveal`'s content for its row open under it, one row at a time; tapping
/// the open chip closes it.
#[component]
fn ProfileTable(
    name: &'static str,
    rows: Vec<ProfileRow>,
    #[props(default)] columns: BarColumns,
    reveal: Callback<String, Element>,
) -> Element {
    let bars = ProfileBars::of(&rows);
    let all_bars = columns == BarColumns::All;
    let (class, columns) = if all_bars {
        (
            "",
            vec![
                model::DECKS_COLUMN,
                model::CARDS_COLUMN,
                model::IMPACT_COLUMN,
            ],
        )
    } else {
        ("data-table-one-bar", vec![model::DECKS_COLUMN])
    };
    let rows: Vec<ChipTableRow> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut cells = vec![Some(rsx! {
                DataBar { percent: bars.decks(row), tone: "p3", value: row.decks.to_string(), index: i }
            })];
            if all_bars {
                cells.push(Some(rsx! {
                    DataBar { percent: bars.cards(row), tone: "p5", value: row.cards.to_string(), index: i }
                }));
                cells.push(row.impact.zip(bars.impact(row)).map(|(impact, percent)| {
                    rsx! {
                        DataBar { percent, tone: "p2", value: impact.to_string(), index: i }
                    }
                }));
            }
            ChipTableRow {
                key: row.key.clone(),
                label: row.label.clone(),
                revealable: row.revealable,
                cells,
            }
        })
        .collect();
    rsx! {
        ChipTable { name, columns, class, rows, reveal }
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
/// colorless as its {C} pip. One pick at a time, as the Type row.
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
                    if chip == StapleColor::Colorless {
                        PipChipFace { symbol: "c", name: "Colorless" }
                    } else {
                        IdentityName { identity: chip.pips() }
                    }
                }
            }
        }
    }
}

/// The Staples Type and Color rows while Playstyle loads, All picked in each: the types most
/// staples lists hold and a typical four-color list, so the rows wrap where loaded rows do.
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
                .chain([Color::White, Color::Blue, Color::Black, Color::Red].map(ChipGhostItem::Pip))
                .collect::<Vec<_>>(),
        }
    }
}

/// The Oracle tags table ghost's tag widths, as wide as typical tag slugs.
const TAG_GHOST_CHARS: [u16; 5] = [6, 9, 12, 8, 15];

/// The Oracle tags table, all ghost: its four column names, then a tag and three bars per row,
/// each bar in its column's color, in the shared data table's rows and columns.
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

/// A profile table, all ghost: the first column's `name` and the three bar columns' names as bars,
/// then per entry of `labels` a row whose label is that many characters wide before its three bars.
#[component]
fn ProfileTableGhost(name: &'static str, labels: Vec<u16>) -> Element {
    let columns = vec![
        model::DECKS_COLUMN,
        model::CARDS_COLUMN,
        model::IMPACT_COLUMN,
    ];
    let rows: Vec<ChipTableGhostRow> = labels
        .into_iter()
        .enumerate()
        .map(|(i, chars)| ChipTableGhostRow {
            chars,
            cells: ghost_bars(i)
                .into_iter()
                .map(|(tone, percent)| rsx! { DataBarGhost { percent, tone } })
                .collect(),
        })
        .collect();
    rsx! {
        ChipTableGhost { name, columns, rows }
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
    fn the_tag_table_ghosts_every_bar_in_its_own_color_and_each_name_as_a_chip() {
        let mut dom = VirtualDom::new(|| rsx! { TagTableGhost {} });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<table class="data-table tag-data-table" style="--name-chars: 15;">"#),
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
        assert_eq!(
            html.matches(r#"class="chip ghost-box""#).count(),
            TAG_TABLE_ROWS,
            "each tag's name ghosts as its chip: {html}"
        );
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
            html.contains(r#"<table class="data-table tag-data-table" style="--name-chars: 7;">"#),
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
            html.contains(
                r#"<span class="stat-chip stat-chip-muted" title="Removal">Removal</span>"#
            ),
            "a role with no tags takes no tap: {html}"
        );
        assert_eq!(html.matches(r#"colspan="4""#).count(), 2, "{html}");
        assert!(!html.contains("info-button"), "no `?` in the head: {html}");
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
            html.contains(r#"<table class="data-table tag-data-table" style="--name-chars: 9;">"#),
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
        assert!(!html.contains("info-button"), "no `?` in the head: {html}");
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
        assert_eq!(
            html.matches("identity-pip-ghost").count(),
            2,
            "one neutral pip a row: {html}"
        );
        assert!(!html.contains("ms-cost"), "no colored pip: {html}");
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
            roles
                .contains(r#"<table class="data-table tag-data-table" style="--name-chars: 14;">"#),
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
