//! The app's Tags section body is a stat body like Distributions' and Mana's, so the section
//! drops its top padding for it and its first row sits under the rule as theirs do.

#[test]
fn the_app_s_tags_body_is_a_stat_body() {
    let src = include_str!("../src/lib/inbound/screens/deck/components/deck_tags_section.rs");
    let (_, body) = src
        .split_once("rsx! {")
        .unwrap_or_else(|| panic!("the section renders"));
    assert!(
        body.trim_start()
            .starts_with(r#"div { class: "deck-stat-body","#),
        "the rows sit in a stat body: {body}"
    );
}
