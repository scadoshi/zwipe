//! The deck page reads its deck again once the connection is back, when a reload failed with the
//! deck already on screen.

const EDITOR: &str = include_str!("../src/lib/inbound/screens/deck/cards/editor.rs");

#[test]
fn a_reload_that_failed_goes_again_back_online() {
    let (_, reload) = EDITOR
        .split_once("let reload = use_callback(")
        .expect("the editor's reload");
    let (failed, landed) = reload
        .split_once("let held = Zone::of_deck(&fetched);")
        .expect("the reply is taken");
    assert!(
        failed.contains("if *loaded.peek() {\n                        behind.set(true);"),
        "a failed reload is not remembered:\n{failed}"
    );
    let (landed, after) = landed
        .split_once("behind.set(false);")
        .expect("a landed read");
    assert!(landed.contains("loaded.set(true);"), "{landed}");
    let (_, online) = after
        .split_once("use_back_online(")
        .expect("the connection coming back");
    let (check, _) = online.split_once("reload.call(())").expect("the retry");
    assert!(check.contains("if *behind.peek()"), "{check}");
}

#[test]
fn a_change_made_during_a_reread_stays_on_screen() {
    let (_, reply) = EDITOR
        .split_once("let Some(fetched) = fetched else {")
        .expect("the deck's read");
    let (checked, _) = reply
        .split_once("entries.set(")
        .expect("the reply is taken");
    let (_, check) = checked
        .split_once("// A change made during the read may be missing from it")
        .expect("the check before it");
    let (guard, _) = check.split_once("continue;").expect("it reads again");
    assert!(
        guard.contains("if *loaded.peek()") && !guard.contains("if again"),
        "only a second read is checked:\n{guard}"
    );
    assert!(guard.contains("writes_begun() != begun"), "{guard}");
    assert!(guard.contains("bursts.peek().has_open()"), "{guard}");
    assert!(guard.contains("again = true;"), "{guard}");
}
