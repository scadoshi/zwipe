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
