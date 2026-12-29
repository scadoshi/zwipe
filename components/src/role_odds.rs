//! A deck's Card roles: its lands, then its top roles, each with its card count and the chance
//! of drawing one by a turn, which the stepper over the rows picks from the opening hand on. A
//! role's name opens its Oracle tags under its row. A role that comes or goes grows its row in or
//! shrinks it out ([`EntryEase`]), so what sits under it slides.

use dioxus::prelude::*;
use zwipe_core::domain::card::card_role;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::draw_odds;

use crate::GhostText;
use crate::charts::{ChartLabel, bar_delay};
use crate::entry_ease::{EntryEase, use_entries};
use crate::kept::{KeptChips, use_kept_if};
use crate::role_tags::RoleTags;
use crate::step_glyph::{StepGlyph, StepSign};

/// The last turn the stepper reaches.
const MAX_TURN: u32 = 20;

/// The cards in an opening hand, which turn 0 draws.
const OPENING_HAND: u32 = 7;

/// The lands' row.
const LAND: &str = "Land";

/// The rows the list shows, the lands' and the top roles'.
const ROWS: usize = 8;

/// One row, as the deck last had it.
#[derive(Debug, Clone, PartialEq)]
struct RoleRow {
    /// The role's short name; none is the lands' row.
    role: Option<&'static str>,
    count: u32,
    /// Whether its tags show.
    open: bool,
    /// The tags of the open role, and of the last one opened while it shuts.
    tags: Option<Vec<String>>,
}

/// The turn one step from `turn`, held between the opening hand and [`MAX_TURN`].
fn stepped_turn(turn: u32, sign: StepSign) -> u32 {
    match sign {
        StepSign::Minus => turn.saturating_sub(1),
        StepSign::Plus => turn.saturating_add(1).min(MAX_TURN),
    }
}

/// What the rows' percents are at `turn`.
fn odds_line(turn: u32) -> String {
    match turn {
        0 => "Odds of \u{2265}1 in opening hand".to_owned(),
        turn => format!("Odds of \u{2265}1 by turn {turn}"),
    }
}

/// The deck's Card roles. `describe_tag` and `on_examples` go to the opened role's tags.
#[component]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "keyboard_types::Key is a foreign enum of every key; only the keys handled act"
)]
pub fn RoleOdds(
    metrics: DeckMetrics,
    /// "?" beside the label.
    #[props(default)]
    hint: Option<Element>,
    /// Steps the turn with ← and → while one of the stepper's buttons has focus. Off beside a
    /// swiped card, whose own keys they are.
    #[props(default)]
    arrow_keys: bool,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    let mut turn = use_signal(|| 0u32);
    // After the first step the bars ease to their new odds instead of growing in again.
    let mut stepped = use_signal(|| false);
    let mut step = move |sign: StepSign| {
        let next = stepped_turn(turn(), sign);
        if next != turn() {
            turn.set(next);
            stepped.set(true);
        }
    };
    // A screen that provides [`KeptChips`] gets its open role and role tag back on Back.
    let chips = try_use_context::<KeptChips>();
    let mut selected: Signal<Option<String>> =
        use_kept_if(chips.map(|c| c.slot("charts role")), || None);
    // The last opened role, kept through a close so its tags ease out with it.
    let mut shown: Signal<Option<String>> = use_signal(|| selected.peek().clone());

    let (deck_size, rows) = metrics.draw_groups(ROWS);
    let draws = turn().saturating_add(OPENING_HAND);
    let order: Vec<Option<&'static str>> = rows.iter().map(|(role, _)| *role).collect();
    let first_order = use_hook(|| order.clone());
    // A row that changes places would play its bar's entrance again, so once the rows have changed
    // the bars only ease.
    let mut changed = use_hook(|| CopyValue::new(false));
    if order != first_order {
        changed.set(true);
    }
    let entrance = !stepped() && !*changed.peek();
    let items = rows.into_iter().map(|(role, count)| {
        let open = role.is_some() && selected().as_deref() == role;
        let tags = role
            .filter(|role| shown().as_deref() == Some(*role))
            .map(|role| {
                metrics
                    .card_role_tags
                    .get(role)
                    .cloned()
                    .unwrap_or_default()
            });
        let row = RoleRow {
            role,
            count,
            open,
            tags,
        };
        (role.unwrap_or(LAND).to_owned(), row)
    });
    let rows = use_entries(items.collect())
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let pct = whole_percent(draw_odds::p_at_least_one(
                deck_size,
                entry.item.count,
                draws,
            ));
            let (fill, delay) = odds_fill(entrance.then_some(index));
            (entry.key, entry.phase, entry.item, pct, fill, delay)
        });
    rsx! {
        div { class: "chart-block",
            ChartLabel { text: "Card roles", hint }
            div {
                class: "odds-stepper",
                onkeydown: move |event: Event<KeyboardData>| {
                    if !arrow_keys {
                        return;
                    }
                    let sign = match event.key() {
                        Key::ArrowLeft => StepSign::Minus,
                        Key::ArrowRight => StepSign::Plus,
                        _ => return,
                    };
                    event.prevent_default();
                    step(sign);
                },
                button {
                    class: "stepper-btn",
                    disabled: turn() == 0,
                    onclick: move |_| step(StepSign::Minus),
                    "aria-label": "Earlier turn",
                    StepGlyph { sign: StepSign::Minus }
                }
                span { class: "odds-line", {odds_line(turn())} }
                button {
                    class: "stepper-btn",
                    disabled: turn() >= MAX_TURN,
                    onclick: move |_| step(StepSign::Plus),
                    "aria-label": "Later turn",
                    StepGlyph { sign: StepSign::Plus }
                }
            }
            div { class: "chart-rows chart-chip-grid odds-rows",
                for (key , phase , RoleRow { role, count, open, tags }, pct, fill, delay) in rows {
                    EntryEase { key: "{key}", phase,
                        div { class: "chart-row",
                            div { class: "chart-chip-label",
                                if let Some(role) = role {
                                    button {
                                        class: if open { "chip selected" } else { "chip" },
                                        title: card_role::label_for_short_name(role),
                                        onclick: move |event: MouseEvent| {
                                            event.stop_propagation();
                                            shown.set(Some(role.to_owned()));
                                            selected.set((!open).then(|| role.to_owned()));
                                        },
                                        {card_role::label_for_short_name(role)}
                                    }
                                } else {
                                    span { class: "chart-row-label", {LAND} }
                                }
                            }
                            span { class: "chart-row-count", "{count}" }
                            div { class: "chart-track",
                                div { class: fill, style: "width:{pct}%;{delay}" }
                            }
                            span { class: "chart-row-count", "{pct}%" }
                        }
                        div { class: if open { "keyword-reveal open" } else { "keyword-reveal" },
                            div { class: "keyword-reveal-inner",
                                if let Some((role, tags)) = role.zip(tags) {
                                    RoleTags {
                                        key: "{role}",
                                        tags,
                                        describe_tag,
                                        on_examples,
                                        kept: chips.map(|c| c.slot(&format!("charts {role} tag"))),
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

/// [`RoleOdds`]' stepper and rows while the deck loads, each the loaded one's size.
#[component]
pub(crate) fn RoleOddsGhost() -> Element {
    rsx! {
        div { class: "odds-stepper",
            span { class: "stepper-btn ghost-box" }
            span { class: "odds-line", GhostText { chars: 26 } }
            span { class: "stepper-btn ghost-box" }
        }
        div { class: "chart-rows odds-rows",
            for (i, chars) in [4u16, 14, 7, 6, 8, 5, 8, 4].into_iter().enumerate() {
                div { key: "{i}", class: "chart-row",
                    div { class: "chart-chip-label",
                        if i == 0 {
                            span { class: "chart-row-label", GhostText { chars } }
                        } else {
                            span { class: "chip ghost-box", GhostText { chars } }
                        }
                    }
                    span { class: "chart-row-count", GhostText { chars: 2 } }
                    div { class: "skeleton-bar chart-track" }
                    span { class: "chart-row-count", GhostText { chars: 3 } }
                }
            }
        }
    }
}

/// An odds bar's class and inline delay: it grows in at its place in the stagger, and after a
/// step it eases from its last width instead.
fn odds_fill(entrance: Option<usize>) -> (&'static str, String) {
    match entrance {
        Some(index) => ("chart-fill chart-bar", bar_delay(index)),
        None => ("chart-fill chart-fill-step", String::new()),
    }
}

/// `probability`, from 0 to 1, as a whole percent rounded half away from
/// zero. NaN and anything below 0 read 0; anything above 1 reads 100.
fn whole_percent(probability: f64) -> u32 {
    let rounded = (probability * 100.0).round();
    (0..=100)
        .rev()
        .find(|&percent| f64::from(percent) <= rounded)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_stays_between_the_opening_hand_and_the_last_turn() {
        assert_eq!(stepped_turn(0, StepSign::Minus), 0);
        assert_eq!(stepped_turn(0, StepSign::Plus), 1);
        assert_eq!(stepped_turn(MAX_TURN, StepSign::Plus), MAX_TURN);
        assert_eq!(odds_line(0), "Odds of \u{2265}1 in opening hand");
        assert_eq!(odds_line(3), "Odds of \u{2265}1 by turn 3");
    }

    #[test]
    fn the_lands_lead_the_top_seven_roles_with_their_counts_and_odds() {
        let html = crate::test_render::render(|| {
            let mut metrics = DeckMetrics::from_entries(&[]);
            metrics.land_count = 36;
            metrics.nonland_count = 63;
            metrics.card_role_counts = vec![
                ("ramp", 12),
                ("draw", 10),
                ("remov", 8),
                ("wipe", 4),
                ("tutor", 3),
                ("recur", 2),
                ("stax", 1),
                ("hate", 1),
            ];
            rsx! { RoleOdds { metrics } }
        });
        assert_eq!(html.matches(r#"class="chart-row""#).count(), 8, "{html}");
        assert!(
            html.contains(r#"<span class="chart-row-label">Land</span>"#),
            "{html}"
        );
        let at = |text: &str| html.find(&format!(">{text}<")).expect(text);
        assert!(at("Land") < at("Ramp") && at("Ramp") < at("Stax"), "{html}");
        assert!(
            !html.contains(">Hate<"),
            "the eighth role is left out: {html}"
        );
        assert!(!html.contains("Show more"), "{html}");
        // 36 lands in 99 cards: a hand of seven holds one 96% of the time.
        assert!(html.contains(">36<") && html.contains(">96%<"), "{html}");
        assert!(html.contains("width:96%;"), "{html}");
    }

    #[test]
    fn a_stepped_odds_bar_eases_instead_of_growing_in() {
        let (class, delay) = odds_fill(Some(2));
        assert!(
            class.contains("chart-bar"),
            "the first render grows in: {class}"
        );
        assert_eq!(delay, bar_delay(2));
        let (class, delay) = odds_fill(None);
        assert!(class.contains("chart-fill-step"), "a step eases: {class}");
        assert!(
            !class.contains("chart-bar"),
            "a step never grows in again: {class}"
        );
        assert_eq!(delay, "");
    }

    #[test]
    fn whole_percent_rounds_probabilities() {
        let cases = [
            (0.0, 0),
            (1.0, 100),
            (0.5, 50),
            (0.125, 13),
            (0.004, 0),
            (0.996, 100),
            (0.334, 33),
            (f64::NAN, 0),
            (-0.2, 0),
        ];
        for (probability, want) in cases {
            assert_eq!(
                whole_percent(probability),
                want,
                "probability {probability}"
            );
        }
    }
}
