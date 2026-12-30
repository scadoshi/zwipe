//! The deck dialogs' Stop sharing and Delete on the web run in the root, so leaving the deck right
//! after either never drops it. Such a task outlives the page's own signals, so it touches none of
//! them before it checks that the page is still there.

/// The dialogs' code, without its tests.
fn dialogs() -> &'static str {
    let source = include_str!("../src/lib/inbound/screens/deck/view/dialogs.rs");
    source.split("\n#[cfg(test)]").next().unwrap_or(source)
}

/// The handler `name`, up to the end of its `use_callback`; empty when the dialogs have none, which
/// fails every test here.
fn handler(name: &str) -> &'static str {
    dialogs()
        .split_once(&format!("let {name} = use_callback("))
        .and_then(|(_, rest)| rest.split_once("\n    });"))
        .map_or("", |(handler, _)| handler)
}

#[test]
fn stop_sharing_and_delete_outlive_the_page() {
    for (name, request) in [
        ("stop_share", ".unshare_deck("),
        ("delete", ".delete_deck("),
    ] {
        let handler = handler(name);
        let (before, _) = handler.split_once(request).expect("its request");
        assert!(before.contains("spawn_deck_write(deck_id, "), "{handler}");
        assert!(!before.contains(" spawn(async"), "{handler}");
    }
}

#[test]
fn neither_touches_the_page_once_it_has_gone() {
    for (name, own) in [
        ("stop_share", "share_token."),
        ("delete", "overlay_wait.then("),
    ] {
        let handler = handler(name);
        let (_, task) = handler
            .split_once("spawn_deck_write(")
            .expect("its root task");
        let (before, _) = task.split_once(own).expect("what it changes on the page");
        assert!(before.contains("if mounted.get()"), "{handler}");
    }
}

#[test]
fn a_finished_delete_tells_the_lists_whether_or_not_the_page_is_up() {
    let handler = handler("delete");
    let (before, _) = handler
        .split_once("known_decks::note_deleted()")
        .expect("the lists hear of it");
    assert!(!before.contains("mounted.get()"), "{handler}");
}

#[test]
fn a_finished_delete_moves_only_off_its_own_deck() {
    let handler = handler("leave_deleted");
    let (before, _) = handler
        .split_once("replace_deck_views(")
        .expect("the move to Decks");
    assert!(before.contains("is_deck_page("), "{handler}");
}

#[test]
fn a_wide_deck_page_counts_no_layer_under_its_dialogs() {
    let page = include_str!("../src/lib/inbound/screens/deck/view/mod.rs");
    let (before, _) = page
        .split_once("use_overlay_wait(usize::from(cards_over))")
        .expect("the page's own layers");
    let (_, over) = before
        .rsplit_once("let cards_over =")
        .expect("what lies over the Profile");
    assert!(over.contains("!side_fits()"), "{over}");
}
