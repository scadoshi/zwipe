//! The app's writes run through `RootModel`, or as tasks of the screen that makes them (`spawn`, or
//! `spawn_in_order` for one card's writes in order), never through a bare `spawn_write` or
//! `spawn_write_in_order`.

use std::fs;
use std::path::Path;

/// The root spawns no app file may call.
const ROOT_SPAWNS: [&str; 2] = ["spawn_write(", "spawn_write_in_order("];

#[test]
fn no_app_write_runs_in_the_root() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut offenders = Vec::new();
    visit(&root.join("src"), &mut |path| {
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        for (number, line) in text.lines().enumerate() {
            if ROOT_SPAWNS.iter().any(|spawn| line.contains(spawn)) {
                let rel = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
                offenders.push(format!("{rel}:{}", number.saturating_add(1)));
            }
        }
    });
    assert!(
        offenders.is_empty(),
        "writes spawned in the root (use spawn or spawn_in_order):\n  {}",
        offenders.join("\n  ")
    );
}

fn visit(dir: &Path, f: &mut dyn FnMut(&Path)) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            visit(&path, f);
        } else if path.extension().is_some_and(|e| e == "rs") {
            f(&path);
        }
    }
}

/// The deck cards screen never takes back the deck it wrote for the other screens: the effect that
/// watches that deck can run after a later edit, which the older deck would undo on the page.
#[test]
fn the_cards_never_reload_from_their_own_write() {
    let source = include_str!("../src/lib/inbound/screens/deck/card/view.rs");
    let (before, _) = source
        .split_once("let (taken, _) = seeded_state(")
        .expect("the screen takes a deck changed elsewhere");
    let (_, guard) = before
        .rsplit_once("use_effect(move || {")
        .expect("in an effect");
    assert!(
        guard.contains("if synced.peek().as_ref() == Some(&deck) {\n            return;"),
        "the screen would load its own older deck again:\n{guard}"
    );
}

/// A deck read elsewhere can be older than a change still out here, which loading it would drop.
#[test]
fn the_cards_take_no_deck_while_a_change_is_out() {
    let source = include_str!("../src/lib/inbound/screens/deck/card/view.rs");
    let (_, after) = source
        .split_once("let (taken, _) = seeded_state(")
        .expect("the screen takes a deck changed elsewhere");
    let (guard, _) = after.split_once("Action::Load {").expect("and loads it");
    assert!(
        guard.contains("changes_out()") && guard.contains("owed.set(true)"),
        "the screen would load a deck over its own change:\n{guard}"
    );
}

/// Leaving the deck page ends the tasks it spawned, so no change to a card may sit in one: not the
/// write, not the printings a Quick add waits on, not the wait before a change that moves cards.
#[test]
fn the_deck_cards_writes_outlive_the_screen() {
    const WRITES: [&str; 8] = [
        "create_deck_card(",
        "update_deck_card(",
        "delete_deck_card(",
        "delete_undone_deck_card(",
        "update_deck_profile(",
        "fetch_printings(",
        "watched()",
        "self.apply(",
    ];
    let source = include_str!("../src/lib/inbound/screens/deck/card/view.rs");
    let mut tasks = 0_usize;
    for (at, opening) in source.match_indices(" spawn(async move {") {
        tasks = tasks.saturating_add(1);
        let rest = source.get(at..).unwrap_or_default();
        let mut depth = 0_i32;
        let body: String = rest
            .chars()
            .skip(opening.len().saturating_sub(1))
            .take_while(|c| {
                depth = depth.saturating_add(match c {
                    '{' => 1,
                    '}' => -1,
                    _ => 0,
                });
                depth > 0
            })
            .collect();
        for write in WRITES {
            assert!(
                !body.contains(write),
                "{write} ends with the page (send it through root.write):\n{body}"
            );
        }
    }
    assert!(tasks > 0, "the page's reads are its own tasks");
}

/// Each task `src` spawns on its screen, up to its closing brace.
fn screen_tasks(src: &str) -> Vec<&str> {
    src.match_indices(" spawn(async move {")
        .map(|(at, _)| {
            let tail = src.get(at..).unwrap_or_default();
            let mut depth = 0_u32;
            let end = tail.char_indices().find_map(|(i, ch)| {
                match ch {
                    '{' => depth = depth.saturating_add(1),
                    '}' => depth = depth.saturating_sub(1),
                    _ => return None,
                }
                (depth == 0).then_some(i)
            });
            tail.get(..end.unwrap_or(tail.len())).unwrap_or(tail)
        })
        .collect()
}

/// A read of the deck that leaves before its saves land shows it as it was before them.
#[test]
fn a_deck_read_waits_for_the_deck_s_saves() {
    for (screen, src, expected) in [
        (
            "deck page",
            include_str!("../src/lib/inbound/screens/deck/view.rs"),
            2,
        ),
        (
            "Cards",
            include_str!("../src/lib/inbound/screens/deck/card/view.rs"),
            1,
        ),
        (
            "Add",
            include_str!("../src/lib/inbound/screens/deck/card/add.rs"),
            2,
        ),
        (
            "piles",
            include_str!("../src/lib/inbound/screens/deck/card/pile.rs"),
            1,
        ),
    ] {
        let mut reads = 0_usize;
        for task in screen_tasks(src) {
            let read = task
                .find("c.fetch_deck(deck_id,")
                .or_else(|| task.find("c.fetch_deck_profile(deck_id,"));
            if let Some(read) = read {
                reads = reads.saturating_add(1);
                assert!(
                    task.find("writes_settled(").is_some_and(|wait| wait < read),
                    "{screen} reads the deck without waiting for its saves:\n{task}"
                );
            }
        }
        assert_eq!(reads, expected, "{screen}'s reads of the deck");
    }
}

/// A Cards save with no line isn't one its deck's reads wait for.
#[test]
fn every_cards_save_counts_for_its_deck() {
    let source = include_str!("../src/lib/inbound/screens/deck/card/view.rs");
    assert!(!source.contains("root.write(None"), "give it a line");
}

/// Leaving a page ends the tasks it spawned, so no save to the commander maybeboard may sit in one.
#[test]
fn the_commander_saves_outlive_the_screen() {
    let board = include_str!("../src/lib/inbound/screens/commanders/mod.rs");
    let suggested = include_str!("../src/lib/inbound/screens/commanders/suggested.rs");
    let swipe = include_str!("../src/lib/inbound/screens/deck/components/swipe_select.rs");
    let (_, edit) = board.split_once("fn edit<Fut>(").expect("the list's edits");
    let (edit, _) = edit.split_once("\n    }\n").expect("their end");
    assert!(edit.contains("self.root.write("), "{edit}");
    let calls = |src: &str| src.split_whitespace().collect::<String>();
    assert_eq!(
        calls(suggested).matches("self.root.write(").count(),
        3,
        "a row's save, its skip and Clear skips"
    );
    assert_eq!(
        calls(swipe).matches("self.saved.write(").count(),
        4,
        "a swipe's save, its skip and the undo of each"
    );
    for (screen, src) in [("list", board), ("Suggested", suggested), ("swipe", swipe)] {
        assert!(
            !src.contains("spawn_in_order("),
            "{screen}: a save ends with the page"
        );
        for task in screen_tasks(src) {
            for write in [
                "_commander_maybeboard_card(",
                "dismiss_commander(",
                ".clear_commander_",
            ] {
                assert!(
                    !task.contains(write),
                    "{screen}: {write} ends with the page:\n{task}"
                );
            }
        }
    }
}

/// A refused save, or an undo with nothing to take back, answers the pile even once its page has
/// gone, so the pile Back finds knows what isn't saved.
#[test]
fn a_swipe_s_save_answers_the_pile_after_the_page_goes() {
    let swipe = include_str!("../src/lib/inbound/screens/deck/components/swipe_select.rs");
    let body = |from: &str| {
        let (_, tail) = swipe.split_once(from).expect(from);
        tail.split_once("\n    }\n").expect("its end").0
    };
    assert!(body("fn answer(self").contains(".tell(action)"));
    for from in ["fn perform(self", "fn add_maybeboard_card(self"] {
        let body = body(from);
        assert!(body.contains("self.answer(Action::Failed { ticket })"));
        assert!(
            !body.contains("self.dispatch("),
            "{from}: an answer that ends with the page"
        );
    }
}

/// A read of the list, or a deal that leaves out what it holds, that goes ahead of a save still out
/// shows the page as it was before it.
#[test]
fn the_maybeboard_is_read_after_the_saves_still_out() {
    for (read, src, from, call) in [
        (
            "the list",
            include_str!("../src/lib/inbound/screens/commanders/mod.rs"),
            "fn fetch_maybeboard(",
            ".fetch_commander_maybeboard(",
        ),
        (
            "Suggested",
            include_str!("../src/lib/inbound/screens/commanders/suggested.rs"),
            "Effect::Deal {",
            ".deal_commanders(",
        ),
        (
            "a new deck's Swipe",
            include_str!("../src/lib/inbound/screens/deck/components/swipe_select.rs"),
            "async fn saved_commanders(",
            ".fetch_commander_maybeboard(",
        ),
    ] {
        let (_, after) = src.split_once(from).expect(read);
        let (before, _) = after.split_once(call).expect(read);
        assert!(before.contains("writes_settled("), "{read}:\n{before}");
    }
}

/// The link exists once the server made it, so its copy can't end with the page that asked for it.
#[test]
fn the_share_link_outlives_the_page() {
    let source = include_str!("../src/lib/inbound/screens/deck/view.rs");
    let (_, share) = source.split_once("fn share(self").expect("Create link");
    let (share, _) = share.split_once("\n    }\n").expect("its end");
    assert!(
        share.contains("self.root.write("),
        "it ends with the page:\n{share}"
    );
    assert!(share.contains("self.mounted.get()"), "{share}");
}

/// A deck read that went ahead of a slow save goes out again once the save is in.
#[test]
fn a_deck_read_ahead_of_a_save_is_read_again() {
    let src = include_str!("../src/lib/inbound/screens/deck/view.rs");
    let task = screen_tasks(src)
        .into_iter()
        .find(|task| task.contains("c.fetch_deck(deck_id,"))
        .expect("the deck page reads its deck");
    let (before, after) = task.split_once("c.fetch_deck(deck_id,").unwrap();
    assert!(before.contains("writes_out(deck_id)"), "{task}");
    assert!(after.contains("owed.set(true)"), "{task}");
}

/// The edit form and Export show the deck as its saves leave it.
#[test]
fn the_form_and_export_wait_for_the_deck_s_saves() {
    for (screen, src) in [
        (
            "edit form",
            include_str!("../src/lib/inbound/screens/deck/components/deck_form.rs"),
        ),
        (
            "Export",
            include_str!("../src/lib/inbound/screens/deck/export.rs"),
        ),
    ] {
        let tasks = screen_tasks(src);
        let read = tasks
            .iter()
            .find_map(|task| task.split_once("c.fetch_deck(deck_id,"));
        let (before, _) = read.expect(screen);
        assert!(before.contains("writes_settled("), "{screen}:\n{before}");
    }
}

/// A Send to is a save out of the deck it goes to, and runs on when its screen goes.
#[test]
fn a_send_counts_for_the_deck_it_goes_to() {
    let send = include_str!("../src/lib/inbound/components/send_to.rs");
    let (_, task) = send
        .split_once("spawn_deck_write(target.id,")
        .expect("the send is the other deck's save");
    assert!(task.contains("c.create_deck_card(target.id,"), "{task}");
}

/// Clear lands after every add, removal and undo made before it: every edit of the commander
/// maybeboard waits its turn in one line.
#[test]
fn the_maybeboard_s_edits_go_in_one_line() {
    const LINE: &str = "Some(MAYBEBOARD_EDITS),";
    let flat = |src: &str| src.split_whitespace().collect::<String>();
    let board = flat(include_str!("../src/lib/inbound/screens/commanders/mod.rs"));
    let (_, edit) = board.split_once("fnedit<Fut>(").expect("the list's edits");
    let (_, write) = edit.split_once("self.root.write(").expect("their write");
    assert!(write.starts_with(LINE), "the list: an edit out of the line");
    for call in ["add_", "remove_", "clear_"] {
        let (before, _) = board
            .split_once(&format!("c.{call}commander_maybeboard"))
            .expect(call);
        let (_, sent) = before.rsplit_once("=>self.").expect(call);
        assert!(sent.starts_with("edit("), "the list: {call} skips the line");
    }
    for (screen, src, write, sends) in [
        (
            "Suggested",
            include_str!("../src/lib/inbound/screens/commanders/suggested.rs"),
            "self.root.write(",
            1,
        ),
        (
            "swipe",
            include_str!("../src/lib/inbound/screens/deck/components/swipe_select.rs"),
            "self.saved.write(",
            2,
        ),
    ] {
        let src = flat(src);
        let edits: Vec<&str> = src
            .split(write)
            .skip(1)
            .filter(|task| task.contains("_commander_maybeboard_card("))
            .collect();
        assert_eq!(edits.len(), sends, "{screen}");
        for edit in edits {
            assert!(edit.starts_with(LINE), "{screen}: an edit out of the line");
        }
    }
}

/// Leaving Add ends the tasks it spawned, so no swipe's write or its undo may sit in one.
#[test]
fn the_adds_writes_outlive_the_screen() {
    let source = include_str!("../src/lib/inbound/screens/deck/card/add.rs");
    assert!(!source.contains("spawn_in_order("), "it ends with the page");
    assert!(
        !source.contains("root.write(None"),
        "its deck wouldn't wait"
    );
    let tasks = screen_tasks(source);
    assert!(!tasks.is_empty(), "the page's reads are its own tasks");
    for task in tasks {
        for write in [
            "create_deck_card(",
            "update_deck_card(",
            "delete_undone_deck_card(",
            "skip_deck_card(",
        ] {
            assert!(!task.contains(write), "{write} ends with the page:\n{task}");
        }
    }
    for (from, sends) in [
        ("fn skip_card(", "self.write((deck_id, oracle_id),"),
        ("fn unskip_card(", "root.write(Some((deck_id, oracle_id)),"),
        ("fn add_card(", "self.write((deck_id, card_id),"),
        (
            "fn delete_undone_add(",
            "root.write(Some((deck_id, card_id)),",
        ),
        ("fn promote_card(", "self.write((deck_id, card_id),"),
        ("fn undo_add(", "self.undo_write("),
        ("fn undo_promote(", "self.undo_write("),
        ("fn undo_write<", "self.write(key,"),
    ] {
        let (_, body) = source.split_once(from).expect(from);
        let (body, _) = body.split_once("\n    }\n").expect("its end");
        assert!(body.contains(sends), "{from} ends with the page:\n{body}");
    }
}
