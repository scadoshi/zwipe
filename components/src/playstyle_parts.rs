//! Playstyle's pieces, the same on the web and in the app: an identity as its name and pips, the
//! Summary rows, the oracle tags table, and the Staples list's Type and Color rows.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::{Color, identity_name};
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::playstyle::{
    ProfileSummary, StapleColor, SummaryValue, TagBars, TagRow, identity_label,
};
use zwipe_ui::screens::playstyle as model;

use crate::hint::HintButton;
use crate::{Chip, DataBar, OtagDef};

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

/// The Summary rows, each label above its value: the deck count, then the top identity and the
/// top color as pips with their bare deck counts.
#[component]
pub fn SummaryRows(summary: ProfileSummary) -> Element {
    rsx! {
        div { class: "flex-col",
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

/// The top oracle tags as a table: Tag, Decks, Cards and Impact, each number column with its `?`.
/// Tapping a tag eases its description (`describe_tag`) and Examples (`on_examples`) open under
/// its row, one at a time; tapping the open tag closes it.
#[component]
pub fn TagTable(
    rows: Vec<TagRow>,
    describe_tag: Option<Callback<String, Option<String>>>,
    on_examples: Option<Callback<String>>,
) -> Element {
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
                        HintButton { topic: HintTopic::SuggestionTagDecks }
                    }
                    th { scope: "col", class: "data-table-bar",
                        {model::CARDS_COLUMN}
                        HintButton { topic: HintTopic::SuggestionTagCards }
                    }
                    th { scope: "col", class: "data-table-bar",
                        {model::IMPACT_COLUMN}
                        HintButton { topic: HintTopic::SuggestionTagImpact }
                    }
                }
            }
            tbody {
                for (i , row) in rows.iter().enumerate() {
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
                        // Mounted shut under every row so opening one is a class change the
                        // reveal can ease, not a fresh node.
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

/// What a tap on `tapped` picks when `picked` is lit: it, or All (`None`) when it is lit already.
fn toggled<T: Copy + PartialEq>(picked: Option<T>, tapped: Option<T>) -> Option<T> {
    if picked == tapped { None } else { tapped }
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
                    onclick: move |_| on_pick.call(toggled(picked, Some(card_type))),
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
                    onclick: move |_| on_pick.call(toggled(picked, Some(chip))),
                    IdentityName { identity: chip.pips() }
                }
            }
        }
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
            "{html}"
        );
    }

    #[test]
    fn a_tap_on_the_lit_chip_goes_back_to_all() {
        assert_eq!(toggled(Some(1), Some(1)), None);
        assert_eq!(toggled(Some(1), Some(2)), Some(2));
        assert_eq!(toggled(None, Some(2)), Some(2));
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
}
