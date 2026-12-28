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
}

#[test]
fn the_body_follows_the_catalog() {
    let state = State::new();
    assert_eq!(state.body(Catalog::Loading, ""), Body::Loading);
    assert_eq!(state.body(Catalog::Failed, ""), Body::Failed(LOAD_FAILED));
    assert_eq!(state.body(Catalog::Loaded(&[]), ""), Body::Empty(EMPTY));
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
    let mut state = State::new();
    let _ = state.update(Action::AllYears);
    let Body::Years(Listing { years, .. }) = state.body(Catalog::Loaded(&sets), "") else {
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
    let Body::Years(Listing { years, .. }) = state.body(Catalog::Loaded(&sets), "") else {
        panic!("years")
    };
    assert!(!years[0].expanded);
    let _ = state.update(Action::Toggle("2024".to_owned()));
    let Body::Years(Listing { years, .. }) = state.body(Catalog::Loaded(&sets), "") else {
        panic!("years")
    };
    assert!(years[0].expanded);
}

/// Previews in 2027 and 2026 over a released 2026 set, then older years.
fn catalog() -> [CatalogSet; 5] {
    [
        set("tla", Some((2027, 1, 23)), 40, true),
        set("ecl", Some((2026, 12, 12)), 12, true),
        set("fdn", Some((2026, 11, 15)), 517, false),
        set("dsk", Some((2024, 9, 27)), 286, false),
        set("m19", Some((2019, 7, 13)), 280, false),
    ]
}

fn listing(state: &State, sets: &[CatalogSet], search: &str) -> Listing {
    let Body::Years(listing) = state.body(Catalog::Loaded(sets), search) else {
        panic!("years");
    };
    listing
}

fn headings(listing: &Listing) -> Vec<&str> {
    listing.years.iter().map(|y| y.heading.as_str()).collect()
}

#[test]
fn the_page_opens_on_the_newest_year_with_previews_above() {
    let sets = catalog();
    let page = listing(&State::new(), &sets, "");
    assert_eq!(headings(&page), ["2027", "2026"]);
    assert_eq!(page.picked, ["2027", "2026"]);
    assert!(!page.searching);
    let picked: Vec<(&str, bool)> = page
        .choices
        .iter()
        .map(|c| (c.heading.as_str(), c.picked))
        .collect();
    assert_eq!(
        picked,
        [
            ("2027", true),
            ("2026", true),
            ("2024", false),
            ("2019", false)
        ]
    );
}

#[test]
fn chips_toggle_years_on_and_off_and_none_left_shows_all() {
    let sets = catalog();
    let mut state = State::new();
    let _ = state.update(Action::PickYear("2019".to_owned()));
    let page = listing(&state, &sets, "");
    assert_eq!(headings(&page), ["2027", "2026", "2019"]);
    assert_eq!(page.picked, ["2027", "2026", "2019"]);
    let _ = state.update(Action::PickYear("2027".to_owned()));
    let _ = state.update(Action::PickYear("2026".to_owned()));
    assert_eq!(headings(&listing(&state, &sets, "")), ["2019"]);
    let _ = state.update(Action::PickYear("2019".to_owned()));
    let page = listing(&state, &sets, "");
    assert!(page.picked.is_empty(), "nothing picked shows every year");
    assert_eq!(page.years.len(), 4);
    assert!(page.choices.iter().all(|c| !c.picked));
}

#[test]
fn all_years_then_a_chip_shows_that_year_alone() {
    let sets = catalog();
    let mut state = State::new();
    let _ = state.update(Action::AllYears);
    let _ = state.update(Action::PickYear("2024".to_owned()));
    let page = listing(&state, &sets, "");
    assert_eq!(headings(&page), ["2024"]);
    assert_eq!(page.picked, ["2024"]);
    let _ = state.update(Action::PickYear("2024".to_owned()));
    assert_eq!(listing(&state, &sets, "").picked, Vec::<String>::new());
}

#[test]
fn the_search_finds_sets_by_name_or_code_in_every_year() {
    let sets = catalog();
    let state = State::new();
    let page = listing(&state, &sets, " 19 ");
    assert!(page.searching);
    assert_eq!(headings(&page), ["2019"], "past the picked years");
    let codes: Vec<&str> = page.years[0].rows.iter().map(|r| r.code.as_str()).collect();
    assert_eq!(codes, ["m19"], "the code holds 19");
    assert_eq!(page.picked, ["2027", "2026"], "the pick stays");

    let by_name = listing(&state, &sets, "SET DS");
    assert_eq!(headings(&by_name), ["2024"], "names match in any case");
    assert_eq!(listing(&state, &sets, "zzz").years, Vec::new());
}

#[test]
fn every_set_code_names_its_own_cursor_stop() {
    let codes = ["dsk", "dsk1", "pdsk", "h2r", "30a", "plst"];
    let ids: BTreeSet<Uuid> = codes.iter().filter_map(|code| stop_id(code)).collect();
    assert_eq!(ids.len(), codes.len(), "one stop per code: {ids:?}");
    assert_eq!(
        stop_id("dsk"),
        stop_id("dsk"),
        "the same code, the same stop"
    );
    assert_eq!(
        stop_id(&"x".repeat(17)),
        None,
        "a code past sixteen bytes is no stop"
    );
}

#[test]
fn the_pages_choices_come_back_from_their_parts() {
    let sets = catalog();
    let mut state = State::new();
    let _ = state.update(Action::PickYear("2019".to_owned()));
    let _ = state.update(Action::Toggle("2026".to_owned()));
    let back = State::from_parts(state.parts()).expect("its own parts read");
    assert_eq!(back, state);
    assert_eq!(listing(&back, &sets, "").picked, ["2027", "2026", "2019"]);

    let mut every = State::new();
    let _ = every.update(Action::AllYears);
    assert_eq!(State::from_parts(every.parts()), Some(every));

    assert_eq!(
        State::from_parts((vec![], "years".to_owned(), vec![])),
        None
    );
    assert_eq!(
        State::from_parts((vec![], "nonsense".to_owned(), vec![])),
        None
    );
}

#[test]
fn a_retry_that_is_out_ghosts_the_list_instead_of_keeping_the_failure() {
    let now = chrono::Utc::now();
    let mut cache = catalog::Catalog::default();
    assert_eq!(Catalog::from(&cache), Catalog::Loading);
    assert!(cache.set_catalog.claim(now));
    cache.set_catalog.settle(None, now);
    assert_eq!(Catalog::from(&cache), Catalog::Failed);
    assert!(cache.set_catalog.claim(now), "the Retry's fetch is out");
    assert_eq!(Catalog::from(&cache), Catalog::Loading);
}

#[test]
fn the_page_comes_back_from_its_address() {
    let mut state = State::new();
    assert_eq!(state.to_search(""), "", "the page as it opens");
    assert_eq!(State::from_route("/sets/"), (State::new(), String::new()));

    let _ = state.update(Action::PickYear("2027".to_owned()));
    let _ = state.update(Action::Toggle("2026".to_owned()));
    let query = state.to_search("neon & co");
    assert_eq!(query, "?show=newest.2027&folded=2026&q=neon+%26+co");
    assert_eq!(
        State::from_route(&format!("/sets/{query}#content")),
        (state, "neon & co".to_owned())
    );

    let mut every = State::new();
    let _ = every.update(Action::AllYears);
    assert_eq!(every.to_search(""), "?show=all");
    let back = State::from_route("/sets/?show=all");
    assert_eq!(back, (every.clone(), String::new()));
    let _ = every.update(Action::PickYear(UNDATED.to_owned()));
    assert_eq!(every.to_search(""), "?show=years.Undated");
    assert_eq!(State::from_route("/sets/?show=years.Undated").0, every);

    let odd = State::from_route("/sets/?show=nonsense&q=neon&x=1");
    assert_eq!(odd, (State::new(), "neon".to_owned()));
}
