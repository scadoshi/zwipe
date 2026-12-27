//! A pick in the deck form's Deck tags and Oracle tags pickers stays where it sits in the list and
//! lights there, as a format does, and nothing over the chips changes height as it lands.

#![expect(
    clippy::unwrap_used,
    reason = "a test: markup or a sheet it cannot read fails it"
)]

use components::{DeckFormPickers, use_dialog_host, use_overlay_back_stack};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_core::domain::card::oracle_tag::OracleTag;
use zwipe_core::domain::deck::DeckTagView;
use zwipe_ui::deck::pickers::{Picker, TagPicker};
use zwipe_ui::screens::deck_form::{Action, Open, State};

const BASE: &str = include_str!("../assets/screens/base.css");

const TAGS: [&str; 3] = ["aggro", "burn", "ramp"];

fn deck_tag(slug: &str) -> DeckTagView {
    DeckTagView {
        slug: slug.to_owned(),
        display_name: slug.to_owned(),
        description: format!("{slug} decks"),
        seed_otags: Vec::new(),
    }
}

fn oracle_tag(slug: &str) -> OracleTag {
    OracleTag {
        slug: slug.to_owned(),
        label: slug.to_owned(),
        description: Some(format!("{slug} cards")),
        parent_slugs: Vec::new(),
        curated: true,
    }
}

/// Each chip of `picker`'s open drawer in order, with whether it is lit, after `tapped` is.
fn chips(picker: TagPicker, tapped: Option<&'static str>) -> Vec<(String, bool)> {
    let mut dom = VirtualDom::new_with_props(
        |(picker, pick): (TagPicker, Option<&'static str>)| {
            let stack = use_overlay_back_stack();
            use_context_provider(|| stack);
            let dialogs = use_dialog_host();
            use_context_provider(|| dialogs);
            let model = use_signal(|| {
                let mut state = State::new();
                let _ = state.update(Action::Load(Open::Create { seed: None }));
                let _ = state.update(Action::OpenPicker(Picker::from(picker)));
                if let Some(slug) = pick {
                    let slug = slug.to_owned();
                    let _ = state.update(Action::ToggleTag { picker, slug });
                }
                state
            });
            rsx! {
                DeckFormPickers {
                    model,
                    deck_tags: Some(TAGS.map(deck_tag).to_vec()),
                    oracle_tags: Some(TAGS.map(oracle_tag).to_vec()),
                    on_action: |_| {},
                    on_dictionary: |()| {},
                }
            }
        },
        (picker, tapped),
    );
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    let html = dioxus_ssr::render(&dom);
    html.split("class=\"tag-chip")
        .filter(|chip| chip.starts_with('"') || chip.starts_with(" picked"))
        .map(|chip| {
            let lit = chip.starts_with(" picked");
            let label = TAGS.iter().find(|tag| {
                chip.split("</button>")
                    .next()
                    .is_some_and(|c| c.to_lowercase().contains(*tag))
            });
            ((*label.unwrap()).to_owned(), lit)
        })
        .collect()
}

#[test]
fn a_picked_tag_lights_where_it_sits() {
    for picker in [TagPicker::DeckTags, TagPicker::OracleTags] {
        let lit = |pick: Option<&str>| TAGS.map(|t| (t.to_owned(), pick == Some(t))).to_vec();
        assert_eq!(chips(picker, None), lit(None), "{picker:?} as it opens");
        assert_eq!(chips(picker, Some("ramp")), lit(Some("ramp")), "{picker:?}");
    }
}

/// The body of the first rule for exactly `selector`.
fn rule(selector: &str) -> &'static str {
    let start = BASE.find(&format!("\n{selector} {{")).unwrap();
    BASE.get(start..).unwrap().split("\n}").next().unwrap()
}

#[test]
fn what_sits_over_the_chips_holds_its_height() {
    assert!(
        rule(".tag-selector-head").contains("min-height: 2.25rem;"),
        "the count's row is as tall before Clear joins it"
    );
    assert!(
        rule(".tag-definition-held").contains("min-height:"),
        "a tag's meaning has its room before one is picked"
    );
}

#[test]
fn a_long_meaning_ends_in_an_ellipsis_inside_its_room() {
    let held = rule(".tag-definition-held");
    assert!(held.contains("min-height: calc(3 * "), "{held}");
    let meaning = rule(".tag-definition-held > .tag-definition");
    for part in [
        "display: -webkit-box;",
        "-webkit-line-clamp: 3;",
        "overflow: hidden;",
    ] {
        assert!(meaning.contains(part), "{part} in {meaning}");
    }
}

#[test]
fn a_tag_field_leaves_its_picks_to_their_own_remove_buttons() {
    let touch = BASE.split("@media (pointer: coarse) {").nth(1).unwrap();
    let field = touch
        .split_once(".form-field > .tag-field::after {")
        .map(|(_, rest)| rest.split('}').next().unwrap());
    assert_eq!(
        field.map(str::trim),
        Some("content: none;"),
        "the field's tap box lies over the × of every pick in it"
    );
}
