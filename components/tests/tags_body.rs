//! The Tags panel's body is a stat body like Distributions' and Mana's, so its first row sits
//! under the rule at the same distance as theirs: the stat body's padding gives way to a row that
//! opens it.

use components::TagsBody;
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::deck::view::StatsProfile;

const MAGIC: &str = include_str!("../assets/magic.css");

/// Renders `app` once.
fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

#[test]
fn the_tags_body_is_a_stat_body_its_first_row_opens() {
    let html = render(|| {
        let profile = StatsProfile {
            tags: vec!["blink".to_owned()],
            oracle_tags: vec!["clone".to_owned()],
            ..StatsProfile::default()
        };
        rsx! { TagsBody { profile } }
    });
    assert!(
        html.starts_with(
            r#"<div class="deck-stat-body"><div class="settings-row info-row-stacked">"#
        ),
        "a stat body opened by the Deck tags row: {html}"
    );
    assert!(
        MAGIC
            .contains(".deck-stat-body:has(> .settings-row:first-child) {\n    padding-top: 0;\n}"),
        "a stat body opened by a row gives up its top padding"
    );
    assert!(
        MAGIC.contains(".deck-stat-body > .settings-row:last-child {\n    padding-bottom: 0;\n}"),
        "a row that ends a stat body gives up its bottom padding, so the foot matches a chart's"
    );
}
