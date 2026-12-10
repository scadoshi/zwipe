//! UI copy rules, read from the string literals the clients show and the
//! stylesheets that draw them.

mod common;

use common::{
    Hit, Kind, RustFile, assert_clean, assert_known, files, matches, matches_in, read, regex,
};
use regex::Regex;

/// Source folders whose string literals reach a user.
const COPY_DIRS: &[&str] = &[
    "zwiper/src",
    "zwiper-web/src",
    "zite/src",
    "components/src",
    "zwipe-ui/src",
    "zwipe-core/src/content",
];

/// Every match of `pattern` in the non-test string literals under `dirs`.
fn in_copy(pattern: &Regex, dirs: &[&str]) -> Vec<Hit> {
    let mut hits = Vec::new();
    for dir in dirs {
        for path in files(dir, &["rs"]) {
            let file = RustFile::read(&path);
            if file.is_test_file() {
                continue;
            }
            let tests = file.test_ranges();
            let live = file
                .of(Kind::Str)
                .filter(|(span, _)| !tests.iter().any(|test| test.contains(&span.range.start)));
            hits.extend(matches_in(pattern, &file, live));
        }
    }
    hits
}

#[test]
fn no_middle_dot_separators() {
    let dot = regex(r"(?i)\x{b7}|\\u\{0*b7\}");
    assert_clean(
        "UI copy never joins parts with a middle dot; use words or a line break:",
        in_copy(&dot, COPY_DIRS),
    );
}

#[test]
fn hints_show_icons_not_words() {
    let word = regex(
        r"(?i)(?:\+|\b(?:plus|pencil|funnel|eye|cog|gear|trash|filter)) (?:button|icon)\b|\bquestion mark\b",
    );
    assert_clean(
        "Hint and guide copy shows an icon button as its icon token (a HintKey), never names it in words:",
        in_copy(
            &word,
            &["zwipe-ui/src/hint", "zwipe-core/src/content/guides"],
        ),
    );
}

#[test]
fn american_spelling() {
    const KNOWN: &[&str] = &["zwipe-core/src/content/changelog/releases/v1_17.rs"];
    let british = regex(
        r"(?i)\b(?:colour\w*|behaviour\w*|licence\w*|centre\w*|favourite\w*|grey\w*|organis(?:e|ed|es|ing|ation)|catalogue\w*|analys(?:e|ed|ing))\b",
    );
    let mut hits = in_copy(&british, COPY_DIRS);
    for path in files("", &["rs"]) {
        let file = RustFile::read(&path);
        hits.extend(matches_in(&british, &file, file.of(Kind::Comment)));
    }
    for path in files("", &["md"]) {
        if !path.starts_with("context/") {
            hits.extend(matches(&british, &path, &read(&path)));
        }
    }
    hits.sort();
    hits.dedup();
    assert_known(
        "Use American spelling (color, behavior, license, center, favorite, gray, organize, catalog, analyze) in UI copy, comments and docs; shipped changelog entries stay as written:",
        hits,
        KNOWN,
    );
}

#[test]
fn no_spinners() {
    const KNOWN: &[&str] = &[
        "components/assets/screens/screens-a.css",
        "zite/assets/style.css",
        "zite/src/pages/confirm_email.rs",
        "zite/src/pages/verify.rs",
        "zwiper-web/assets/sheets/07-screens.css",
        "zwiper-web/src/lib/inbound/screens/auth/forgot_password.rs",
        "zwiper/src/lib/inbound/screens/auth/forgot_password.rs",
    ];
    let class = regex(r#"class:\s*"spinner"#);
    let mut hits = Vec::new();
    for dir in COPY_DIRS.iter().filter(|dir| !dir.starts_with("zwipe-")) {
        for path in files(dir, &["rs"]) {
            let file = RustFile::read(&path);
            if !file.is_test_file() {
                let text = file.only(&[Kind::Code, Kind::Str]);
                hits.extend(matches(&class, &path, &text));
            }
        }
    }
    let rule = regex(r"\.spinner\b");
    let comment = regex(r"(?s)/\*.*?\*/");
    for path in files("", &["css"]) {
        let text = read(&path);
        let blanked = comment.replace_all(&text, |found: &regex::Captures<'_>| {
            found.get(0).map_or_else(String::new, |all| {
                all.as_str().replace(|c: char| c != '\n', " ")
            })
        });
        hits.extend(matches(&rule, &path, &blanked));
    }
    assert_known(
        "No spinners: a loading state is a skeleton of the content it waits for, or a disabled control with its label:",
        hits,
        KNOWN,
    );
}

#[test]
fn no_bare_monospace() {
    // A copy of orangui's site.css gallery that a zwiper-web test keeps
    // byte-identical to orangui: fix it there, then re-copy.
    const KNOWN: &[&str] = &["zwiper-web/assets/sheets/11-guides.css"];
    let bare = regex(r#"(?m)font-family:\s*monospace\s*(?:;|\}|"|$)"#);
    let mut hits = Vec::new();
    for path in files("", &["css", "rs"]) {
        hits.extend(matches(&bare, &path, &read(&path)));
    }
    assert_known(
        r#"Monospace text names the app font first: font-family: "JetBrains Mono", monospace;"#,
        hits,
        KNOWN,
    );
}

#[test]
fn theme_count_copy_matches_the_code() {
    let source = read("zwipe-core/src/domain/user/models/settings.rs");
    let list = source
        .split_once("pub const ALLOWED_THEMES: &[&str] = &[")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| list)
        .expect("zwipe-core's settings.rs declares ALLOWED_THEMES");
    let themes = list.matches('"').count() / 2;
    assert!(themes > 0, "ALLOWED_THEMES lists no themes");
    let count = regex(r"\b(\d+) themes\b");
    let mut hits = Vec::new();
    for path in ["README.md", "zwiper/README.md"] {
        let text = read(path);
        for found in count.captures_iter(&text) {
            let (Some(all), Some(number)) = (found.get(0), found.get(1)) else {
                continue;
            };
            if number.as_str().parse::<usize>().ok() != Some(themes) {
                hits.push(Hit::at(path, &text, all.start(), all.as_str()));
            }
        }
    }
    assert_clean(
        &format!(
            "Theme counts in the READMEs match ALLOWED_THEMES in zwipe-core/src/domain/user/models/settings.rs ({themes} themes):"
        ),
        hits,
    );
}
