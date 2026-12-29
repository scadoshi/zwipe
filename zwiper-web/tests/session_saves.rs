//! A changed session is written to the browser in the same step that shows it, so a reload never
//! shows the one before. Every `session.set(..)` under `inbound` follows a `SessionStore` save in
//! its own block, or is one of the sign outs in [`SIGN_OUTS`], which delete the stored copy.

use std::path::{Path, PathBuf};
use std::{fs, io};

/// The files that end a session, with how many times each one does. Only a `session.set(None)`
/// that follows a delete of the stored copy counts as one.
const SIGN_OUTS: [(&str, usize); 2] = [
    // A rejected refresh, and a session past its expiry.
    ("session/ensure_fresh.rs", 2),
    // Log out.
    ("session/logout.rs", 1),
];

/// The calls that write the changed session to the browser. `change_stored` is `change_session`'s
/// own and private to it.
const SAVES: [&str; 2] = [".infallible_save(", "change_stored("];

/// The ways to change the session in memory that hide what is stored; [`stray_sets`] refuses them.
const SIDE_DOORS: [&str; 4] = [".write()", ".with_mut(", ".take()", ".replace("];

/// `src` without its line comments or whitespace, so a call rustfmt split over lines reads as one.
fn squeezed(src: &str) -> String {
    src.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The code before `end` in the block that holds it, nested blocks included.
fn block_before(src: &str, end: usize) -> &str {
    let head = src.get(..end).unwrap_or_default();
    let mut depth = 0_u32;
    for (at, c) in head.char_indices().rev() {
        match c {
            '}' => depth = depth.saturating_add(1),
            '{' if depth == 0 => return head.get(at..).unwrap_or_default(),
            '{' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    head
}

/// Where `call` is made on a signal named `session` in `code`, not on a longer name.
fn calls(code: &str, call: &str) -> Vec<usize> {
    let whole = format!("session{call}");
    code.match_indices(&whole)
        .map(|(at, _)| at)
        .filter(|at| {
            let before = code.get(..*at).and_then(|head| head.chars().next_back());
            !before.is_some_and(|c| c == '_' || c.is_alphanumeric())
        })
        .collect()
}

/// The sets in `src` that leave the stored session behind, and how many sign outs it holds.
fn stray_sets(src: &str) -> (Vec<String>, usize) {
    let code = squeezed(src);
    let mut strays = Vec::new();
    let mut sign_outs = 0_usize;
    for at in calls(&code, ".set(") {
        let block = block_before(&code, at);
        let set = code.get(at..).unwrap_or_default();
        if set.starts_with("session.set(None)") && block.contains(".infallible_delete()") {
            sign_outs = sign_outs.saturating_add(1);
        } else if set.starts_with("session.set(None)")
            || !SAVES.iter().any(|save| block.contains(save))
        {
            strays.push(set.chars().take(60).collect());
        }
    }
    for door in SIDE_DOORS {
        for at in calls(&code, door) {
            strays.push(
                code.get(at..)
                    .unwrap_or_default()
                    .chars()
                    .take(60)
                    .collect(),
            );
        }
    }
    (strays, sign_outs)
}

/// Every Rust file under `dir`.
fn rust_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
    Ok(found)
}

#[test]
fn a_changed_session_is_stored_as_it_is_set() {
    let inbound = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib/inbound");
    let mut sign_outs = Vec::new();
    let mut strays = Vec::new();
    for path in rust_files(&inbound).expect("the folder reads") {
        let name = path
            .strip_prefix(&inbound)
            .expect("the file is under inbound")
            .to_string_lossy()
            .replace('\\', "/");
        let (found, ended) = stray_sets(&fs::read_to_string(&path).expect("the file reads"));
        strays.extend(found.into_iter().map(|set| format!("{name}: {set}")));
        if ended > 0 {
            sign_outs.push((name, ended));
        }
    }
    assert!(
        strays.is_empty(),
        "the session changes without being stored; use change_session:\n{}",
        strays.join("\n")
    );
    sign_outs.sort();
    let named = SIGN_OUTS.map(|(name, count)| (name.to_string(), count));
    assert_eq!(sign_outs, named, "the files that sign out");
}

#[test]
fn the_check_finds_a_set_that_is_not_stored() {
    let bare =
        "if let Some(mut latest) = latest { latest.user = user; session.set(Some(latest)); }";
    assert_eq!(stray_sets(bare).0.len(), 1);
    let split = "fn f() {\n    session\n        .set(Some(latest));\n}";
    assert_eq!(stray_sets(split).0.len(), 1);
    let elsewhere = "fn a() { store.infallible_save(&s); } fn b() { session.set(Some(s)); }";
    assert_eq!(stray_sets(elsewhere).0.len(), 1);
    let commented = "fn f() {\n    // store.infallible_save(&s);\n    session.set(Some(s));\n}";
    assert_eq!(stray_sets(commented).0.len(), 1);
    let cleared = "fn f() { session.set(None); }";
    assert_eq!(stray_sets(cleared).0.len(), 1);
    for door in SIDE_DOORS {
        let src = format!("fn f() {{ store.infallible_save(&s); self.session{door}; }}");
        assert_eq!(stray_sets(&src).0.len(), 1, "{door}");
    }
}

#[test]
fn the_check_passes_a_stored_set_and_a_sign_out() {
    let stored = "fn f() { store.infallible_save(&s); if x { log(); } session.set(Some(s)); }";
    assert_eq!(stray_sets(stored), (Vec::new(), 0));
    let ended = "fn f() { store.infallible_delete(); session.set(None); }";
    assert_eq!(stray_sets(ended), (Vec::new(), 1));
    let other = "fn f() { old_session.set(Some(s)); session.peek(); }";
    assert_eq!(stray_sets(other), (Vec::new(), 0));
}

#[test]
fn signing_in_leaves_no_login_page_behind_it() {
    let login = include_str!("../src/lib/inbound/screens/auth/login.rs");
    let squeezed = squeezed(login);
    assert!(
        squeezed.contains(".replace(return_to::take()"),
        "a sign-in replaces Login in the history, or Back after it shows Home again"
    );
}
