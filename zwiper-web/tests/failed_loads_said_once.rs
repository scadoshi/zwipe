//! A load whose place on the page says it failed, with a Retry, raises no notice as well: the
//! app's Settings, Send to with no decks held, a tag's example cards and the web's printings.

/// Each load that its own place reports: the source that runs it and its telemetry name.
const LOADS: [(&str, &str, &str); 5] = [
    (
        "examples on the web",
        include_str!("../src/lib/inbound/screens/oracle_tag_examples.rs"),
        "\"load_examples\"",
    ),
    (
        "examples in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/oracle_tag_examples.rs"),
        "\"load_examples\"",
    ),
    (
        "printings on the web",
        include_str!("../src/lib/inbound/cards/printing_sheet.rs"),
        "\"load_printings\"",
    ),
    (
        "Send to on the web",
        include_str!("../src/lib/inbound/cards/send_to.rs"),
        "\"send_to_decks\"",
    ),
    (
        "Send to in the app",
        include_str!("../../zwiper/src/lib/inbound/components/send_to.rs"),
        "\"send_to_decks\"",
    ),
];

#[test]
fn a_failure_its_own_place_says_raises_no_notice() {
    for (load, source, name) in LOADS {
        assert!(source.contains(name), "{load} still loads as {name}");
        assert!(source.contains(".try_run_load"), "{load}");
        for toasting in [".run(", ".run_at("] {
            assert!(!source.contains(toasting), "{load} toasts its failure too");
        }
    }
}

#[test]
fn the_app_s_settings_offer_retry_over_the_lists() {
    let source = include_str!("../../zwiper/src/lib/inbound/screens/config/mod.rs");
    let failed = source.find("message: model::LOAD_FAILED");
    let lists = source.find("SettingsLists {");
    assert!(
        failed.zip(lists).is_some_and(|(f, l)| f < l),
        "the failure sits over the lists"
    );
    assert!(source.contains("on_retry: move |()| driver.dispatch(Action::Load)"));
}
