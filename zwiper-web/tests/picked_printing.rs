//! A card's picked printing outlives Back in the app and a failed load in both clients.

/// The app's card page.
const APP: &str = include_str!("../../zwiper/src/lib/inbound/screens/card/mod.rs");

/// The web's card page.
const WEB: &str = include_str!("../src/lib/inbound/screens/card/mod.rs");

#[test]
fn the_app_keeps_the_picked_printing_for_back() {
    assert!(APP.contains(r#"picked: components::use_kept("card printing", || None),"#));
    assert!(APP.contains("picked.set(printing_of(&to));"));
    assert!(APP.contains("printing: *driver.picked.peek(),"));
    assert!(!APP.contains("printing: None,"));
}

#[test]
fn only_a_missing_printing_falls_back_to_the_card() {
    for source in [APP, WEB] {
        assert!(
            source.contains("Err(ClientError::NotFound(_)) => Action::PrintingUnknown { ticket },")
        );
        assert!(source.contains("Err(_) => Action::PrintingFailed { ticket },"));
    }
}
