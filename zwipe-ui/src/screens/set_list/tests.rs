use chrono::NaiveDate;

use super::*;

fn set(code: &str, date: Option<(i32, u32, u32)>, count: u32, previewing: bool) -> CatalogSet {
    CatalogSet {
        code: code.to_owned(),
        name: format!("Set {code}"),
        set_type: "expansion".to_owned(),
        released_at: date.and_then(|(y, m, d)| NaiveDate::from_ymd_opt(y, m, d)),
        card_count: count,
        icon_svg_uri: format!("https://svgs.scryfall.io/sets/{code}.svg"),
        parent_set_code: None,
        digital: false,
        previewing,
    }
}

#[test]
fn the_copy_matches_the_app() {
    assert_eq!(TITLE, "Sets");
    assert_eq!(PREVIEWS, "Previews");
    assert_eq!(LOAD_FAILED, "Couldn't load sets");
    assert_eq!(card_count(1), "1 card");
    assert_eq!(card_count(286), "286 cards");
}

#[test]
fn load_and_retry_warm_the_catalog_and_a_row_opens_its_set() {
    let mut state = State::new();
    assert_eq!(state.update(Action::Load), [Effect::EnsureCatalog]);
    assert_eq!(state.update(Action::Retry), [Effect::EnsureCatalog]);
    assert_eq!(
        state.update(Action::Open("dsk".to_owned())),
        [Effect::Navigate(Destination::Set("dsk".to_owned()))]
    );
    assert!(matches!(
        state.update(Action::CatalogFailed)[..],
        [Effect::Toast(_)]
    ));
}

#[test]
fn the_body_follows_the_catalog() {
    let state = State::new();
    assert_eq!(state.body(Catalog::Loading), Body::Loading);
    assert_eq!(state.body(Catalog::Failed), Body::Failed(LOAD_FAILED));
    assert_eq!(state.body(Catalog::Loaded(&[])), Body::Empty(EMPTY));
}

#[test]
fn sets_group_by_year_in_the_catalogs_order_with_previews_on_top() {
    let sets = [
        set("tla", Some((2027, 1, 23)), 40, true),
        set("ecl", Some((2026, 12, 12)), 12, true),
        set("fdn", Some((2026, 11, 15)), 517, false),
        set("dsk", Some((2024, 9, 27)), 286, false),
        set("old", None, 1, false),
    ];
    let Body::Years(years) = State::new().body(Catalog::Loaded(&sets)) else {
        panic!("years");
    };
    let headings: Vec<&str> = years.iter().map(|y| y.heading.as_str()).collect();
    assert_eq!(headings, ["2027", "2026", "2024", UNDATED]);
    let in_2026: Vec<(&str, bool)> = years[1]
        .rows
        .iter()
        .map(|r| (r.code.as_str(), r.previewing))
        .collect();
    assert_eq!(
        in_2026,
        [("ecl", true), ("fdn", false)],
        "the preview leads its year"
    );
    let dsk = &years[2].rows[0];
    assert_eq!(dsk.code_label, "DSK");
    assert_eq!(dsk.date.as_deref(), Some("Sep 27, 2024"));
    assert_eq!(dsk.count, "286 cards");
    assert_eq!(years[3].rows[0].date, None);
}

#[test]
fn a_year_folds_and_opens_again() {
    let sets = [set("dsk", Some((2024, 9, 27)), 286, false)];
    let mut state = State::new();
    assert_eq!(state.update(Action::Toggle("2024".to_owned())), []);
    let Body::Years(years) = state.body(Catalog::Loaded(&sets)) else {
        panic!("years")
    };
    assert!(!years[0].expanded);
    let _ = state.update(Action::Toggle("2024".to_owned()));
    let Body::Years(years) = state.body(Catalog::Loaded(&sets)) else {
        panic!("years")
    };
    assert!(years[0].expanded);
}
