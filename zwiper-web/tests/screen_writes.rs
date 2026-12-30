//! Every server write on the deck and commander screens (Add, Remove, the commander swipes,
//! the deck editor, Quick add, the deck view, Playstyle, the suggested commanders both Playstyle and
//! Commanders show, and Commanders' Maybeboard) runs in
//! `spawn_write`, never in a task that ends with the screen, so leaving mid-write or
//! mid-undo never drops one. Such a task outlives the screen's own signals, so it reads none of
//! them before it checks that the screen is still there.

/// The screens' sources.
const SCREENS: [(&str, &str); 9] = [
    (
        "Add",
        include_str!("../src/lib/inbound/screens/deck/cards/add.rs"),
    ),
    (
        "Remove",
        include_str!("../src/lib/inbound/screens/deck/cards/remove.rs"),
    ),
    (
        "commander swipes",
        include_str!("../src/lib/inbound/cards/swipe_select.rs"),
    ),
    (
        "deck editor",
        include_str!("../src/lib/inbound/screens/deck/cards/editor.rs"),
    ),
    (
        "Quick add",
        include_str!("../src/lib/inbound/screens/deck/cards/quick_add.rs"),
    ),
    (
        "deck view",
        include_str!("../src/lib/inbound/screens/deck/view/mod.rs"),
    ),
    (
        "Playstyle",
        include_str!("../src/lib/inbound/screens/playstyle/mod.rs"),
    ),
    (
        "Commanders' Maybeboard",
        include_str!("../src/lib/inbound/screens/commanders/maybeboard.rs"),
    ),
    (
        "suggested commanders",
        include_str!("../src/lib/inbound/screens/playstyle/suggestions.rs"),
    ),
];

/// The client calls that write to the server.
const WRITES: [&str; 13] = [
    ".create_deck_card(",
    ".delete_deck_card(",
    ".delete_undone_deck_card(",
    ".update_deck_card(",
    ".skip_deck_card(",
    ".unskip_deck_card(",
    ".dismiss_commander(",
    ".undismiss_commander(",
    ".add_commander_maybeboard_card(",
    ".remove_commander_maybeboard_card(",
    ".clear_commander_maybeboard(",
    ".update_deck_profile(",
    ".clear_commander_dismissals(",
];

/// What `text`, from its first `{`, holds up to the `}` that closes it.
fn block(text: &str) -> &str {
    let mut depth = 0_u32;
    for (i, ch) in text.char_indices() {
        match ch {
            '{' => depth = depth.saturating_add(1),
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return text.get(..i).unwrap_or(text);
                }
            }
            _ => {}
        }
    }
    text
}

/// Each `async move { .. }` block in `src` with the call it is handed to: `spawn` for a task that
/// ends with its screen, `spawn_write` and the like for one that runs in the root.
fn tasks(src: &str) -> Vec<(&str, &str)> {
    src.match_indices("async move {")
        .filter_map(|(at, _)| {
            let (head, tail) = (src.get(..at)?, src.get(at..)?);
            let statement = head.rsplit([';', '{', '}']).next()?;
            let call = statement
                .split(|c: char| c != '_' && !c.is_alphanumeric())
                .rfind(|word| word.starts_with("spawn"))?;
            Some((call, block(tail)))
        })
        .collect()
}

/// Each `spawn(async move { .. })` block in `src`: a task that ends with its screen.
fn screen_tasks(src: &str) -> Vec<&str> {
    tasks(src)
        .into_iter()
        .filter(|(call, _)| *call == "spawn")
        .map(|(_, task)| task)
        .collect()
}

/// The names `src` binds to a signal of the screen's own.
fn own_signals(src: &str) -> Vec<&str> {
    src.split("let ")
        .skip(1)
        .filter(|binding| {
            binding
                .split(';')
                .next()
                .is_some_and(|line| line.contains("= use_signal(") || line.contains("= use_kept("))
        })
        .filter_map(|binding| binding.trim_start_matches("mut ").split([':', ' ']).next())
        .collect()
}

/// What a root task in `src` takes hold of before it asks whether the screen is still there: a
/// signal of the screen's own, or its model through `self.dispatch`. Either ends the page once the
/// screen is gone. A task given to `RootModel::write` holds its model, so it isn't one of these.
fn unchecked_holds(src: &str) -> Vec<String> {
    let signals = own_signals(src);
    let mut found = Vec::new();
    for (_, task) in tasks(src).into_iter().filter(|(call, _)| *call != "spawn") {
        let start = task.split("mounted.get()").next().unwrap_or(task);
        if start.contains("self.dispatch(") {
            found.push("self.dispatch".to_owned());
        }
        for name in &signals {
            for call in ["peek()", "read()", "write()", "set("] {
                let held = format!("{name}.{call}");
                let own = start.match_indices(&held).any(|(at, _)| {
                    !start
                        .get(..at)
                        .and_then(|before| before.chars().next_back())
                        .is_some_and(|c| c == '_' || c == '.' || c.is_alphanumeric())
                });
                if own {
                    found.push(held);
                }
            }
        }
    }
    found
}

#[test]
fn no_screen_writes_from_a_task_that_ends_with_it() {
    for (screen, src) in SCREENS {
        for task in screen_tasks(src) {
            for write in WRITES {
                assert!(
                    !task.contains(write),
                    "{screen} calls {write} in a screen task; use spawn_write:\n{task}"
                );
            }
        }
    }
}

#[test]
fn the_check_finds_a_write_in_a_screen_task() {
    let src = "fn undo() { spawn(async move { c.delete_deck_card(id).await; }); spawn_write(async move { c.create_deck_card(id).await; }); }";
    let tasks = screen_tasks(src);
    assert_eq!(tasks.len(), 1, "{tasks:?}");
    assert!(tasks.iter().any(|t| t.contains(".delete_deck_card(")));
}

#[test]
fn the_check_reads_the_call_nearest_its_block() {
    let src = "// Not spawn_write: ends with the page.\n spawn(async move { c.skip_deck_card(id).await; }); \
        let spawned = spawn(async move { c.delete_deck_card(id).await; });";
    assert_eq!(screen_tasks(src).len(), 2);
}

#[test]
fn no_root_task_takes_what_its_screen_may_have_dropped() {
    for (screen, src) in SCREENS {
        let found = unchecked_holds(src);
        assert!(found.is_empty(), "{screen}: {found:?}");
    }
}

#[test]
fn the_check_finds_a_signal_taken_after_its_screen() {
    let src = "let mut kept: Signal<Ids> = use_signal(Ids::new); \
        let undo = move || { spawn_write_in_order(id, async move { if kept.peek().has(id) { return; } }); \
        spawn_write(async move { save().await; if mounted.get() { kept.write().add(id); } }); };";
    assert_eq!(unchecked_holds(src), ["kept.peek()"]);
    let src = "spawn_write(async move { save().await; self.dispatch(Action::Landed); }); \
        spawn_write(async move { save().await; if self.mounted.get() { self.dispatch(Action::Landed); } });";
    assert_eq!(unchecked_holds(src), ["self.dispatch"]);
}

/// Each block `open` starts in `src`, up to its closing brace.
fn blocks<'a>(src: &'a str, open: &str) -> Vec<&'a str> {
    src.match_indices(open)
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

/// A card's count, star, flag, move, add back and undone add wait for its earlier ones, and count
/// as the deck's saves out.
#[test]
fn a_card_s_edits_go_out_in_order() {
    const EDITOR: &str = include_str!("../src/lib/inbound/screens/deck/cards/editor.rs");
    const QUICK_ADD: &str = include_str!("../src/lib/inbound/screens/deck/cards/quick_add.rs");
    for task in blocks(EDITOR, "spawn_write(async move {") {
        for write in [
            ".update_deck_card(deck_id, card_id,",
            ".delete_deck_card(",
            ".delete_undone_deck_card(",
            ".create_deck_card(",
        ] {
            assert!(
                !task.contains(write),
                "{write} can pass the card's earlier one; use spawn_deck_write:\n{task}"
            );
        }
    }
    assert!(
        !EDITOR.contains("spawn_write_in_order("),
        "a save the deck doesn't count"
    );
    assert!(
        !QUICK_ADD.contains("spawn_write("),
        "a Quick add its card's next change can pass"
    );
}

/// A printing change, the command zone's and a Send to's undo count as saves out too, so a read of
/// the deck waits for them.
#[test]
fn every_editor_save_counts_for_its_deck() {
    let editor = include_str!("../src/lib/inbound/screens/deck/cards/editor.rs");
    assert!(!editor.contains(" spawn_write("), "use spawn_deck_write");
    assert!(
        editor.contains("spawn_deck_write(target, "),
        "a Send to's undo changes the deck it went to"
    );
}

/// A read of the deck that leaves before its saves land shows it as it was before them.
#[test]
fn a_deck_read_waits_for_the_deck_s_saves() {
    for (screen, src) in [
        (
            "deck editor",
            include_str!("../src/lib/inbound/screens/deck/cards/editor.rs"),
        ),
        (
            "Add",
            include_str!("../src/lib/inbound/screens/deck/cards/add.rs"),
        ),
        (
            "piles",
            include_str!("../src/lib/inbound/screens/deck/cards/pile.rs"),
        ),
    ] {
        let mut reads = 0_usize;
        for task in blocks(src, " spawn(async move {") {
            if let Some((before, _)) = task.split_once(".fetch_deck(deck_id,") {
                reads = reads.saturating_add(1);
                assert!(
                    before.contains("writes_settled("),
                    "{screen} reads the deck without waiting for its saves:\n{task}"
                );
            }
        }
        assert!(reads > 0, "{screen} reads the deck");
    }
}

/// A deck read that went ahead of a slow save goes out again once the save is in, and drops a
/// reply that a change made here overtook.
#[test]
fn a_deck_read_ahead_of_a_save_is_read_again() {
    let src = include_str!("../src/lib/inbound/screens/deck/cards/editor.rs");
    let task = blocks(src, " spawn(async move {")
        .into_iter()
        .find(|task| task.contains(".fetch_deck(deck_id,"))
        .expect("the editor reads its deck");
    let (before, after) = task.split_once(".fetch_deck(deck_id,").unwrap();
    assert!(before.contains("loop {"), "{task}");
    assert!(
        before.contains("let early = components::writes_out(deck_id)"),
        "{task}"
    );
    let (checked, taken) = after
        .split_once("entries.set(")
        .expect("the reply is taken");
    assert!(checked.contains("writes_begun() != begun"), "{task}");
    assert!(taken.contains("again = true"), "{task}");
}

/// An add, an undone add, a Send to and a Warnings fix count as saves out of the deck they
/// change, so a read of it waits for them.
#[test]
fn every_add_send_and_fix_counts_for_its_deck() {
    let add = include_str!("../src/lib/inbound/screens/deck/cards/add.rs");
    let send = include_str!("../src/lib/inbound/cards/send_to.rs");
    let fixes = include_str!("../src/lib/inbound/screens/deck/view/mod.rs");
    assert!(!add.contains("self.write(None"), "an add the deck misses");
    for (screen, src) in [("Add", add), ("Send to", send), ("Warnings", fixes)] {
        assert!(
            !src.contains(" spawn_write("),
            "{screen}: use spawn_deck_write"
        );
    }
    assert!(
        send.contains("spawn_deck_write(target.id,"),
        "a send changes the deck it goes to"
    );
}

/// The deck page's profile, the edit form and Export show the deck as its saves leave it.
#[test]
fn the_profile_form_and_export_wait_for_the_deck_s_saves() {
    for (screen, src, read) in [
        (
            "profile",
            include_str!("../src/lib/inbound/screens/deck/view/mod.rs"),
            "c.fetch_deck_profile(deck_id,",
        ),
        (
            "edit form",
            include_str!("../src/lib/inbound/screens/deck/form.rs"),
            "c.fetch_deck(deck_id,",
        ),
        (
            "Export",
            include_str!("../src/lib/inbound/screens/deck/export.rs"),
            "c.fetch_deck(deck_id,",
        ),
    ] {
        let parts: Vec<&str> = src.split(read).collect();
        let [before, _] = parts.as_slice() else {
            panic!("{screen} reads the deck once");
        };
        let (before, _) = before.rsplit_once(".try_run_on_page(").expect(screen);
        let (_, task) = before.rsplit_once("async move {\n").expect(screen);
        assert!(task.contains("writes_settled("), "{screen}:\n{task}");
    }
}

/// Clear lands after every add, removal and undo made before it: every edit of the commander
/// maybeboard waits its turn in one line.
#[test]
fn the_maybeboard_s_edits_go_in_one_line() {
    const EDITS: [&str; 3] = [
        ".add_commander_maybeboard_card(",
        ".remove_commander_maybeboard_card(",
        ".clear_commander_maybeboard(",
    ];
    for (screen, src, sends) in [
        (
            "list",
            include_str!("../src/lib/inbound/screens/commanders/maybeboard.rs"),
            3,
        ),
        (
            "Suggested",
            include_str!("../src/lib/inbound/screens/playstyle/suggestions.rs"),
            1,
        ),
        (
            "swipe",
            include_str!("../src/lib/inbound/cards/swipe_select.rs"),
            2,
        ),
    ] {
        let src: String = src.split_whitespace().collect();
        let mut found = 0;
        for (at, _) in EDITS.iter().flat_map(|edit| src.match_indices(edit)) {
            let before = &src[..at];
            let line = before
                .rsplit("spawn_write")
                .next()
                .expect("the write it is in");
            assert!(
                line.starts_with("_in_order(MAYBEBOARD,"),
                "{screen}: an edit out of the line"
            );
            found += 1;
        }
        assert_eq!(found, sends, "{screen}");
    }
}
