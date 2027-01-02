//! The Zwipe logo is drawn, never set as text: outside zwipe-core, which holds the art and
//! prints it for the command line, only the piece that draws it reads the Z and ZWIPE art.

#![expect(
    clippy::expect_used,
    reason = "a test: a folder that cannot be read fails it"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// Where the art may be read.
const ALLOWED: [&str; 2] = ["zwipe-core/", "components/src/logo_art.rs"];

/// Every Rust source under `dir`, build output aside.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("the folder reads").flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "target" && !name.to_string_lossy().starts_with('.') {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Whether `source` names the Z or ZWIPE art: `logo::Z`, or a `use` of it from `logo`.
fn reads_the_art(source: &str) -> bool {
    source.split("logo::").skip(1).any(|rest| {
        let names = rest
            .strip_prefix('{')
            .and_then(|list| list.split_once('}'))
            .map_or(rest, |(list, _)| list);
        let listed = names.len() != rest.len();
        names
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .take(if listed { usize::MAX } else { 1 })
            .any(|name| matches!(name, "Z" | "ZWIPE"))
    })
}

#[test]
fn only_the_drawing_reads_the_logo_s_art() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the workspace folder");
    let mut files = Vec::new();
    sources(root, &mut files);
    assert!(files.len() > 100, "found only {} sources", files.len());
    let text: Vec<String> = files
        .iter()
        .filter_map(|path| {
            let name = path.strip_prefix(root).ok()?.to_string_lossy().into_owned();
            let allowed = ALLOWED.iter().any(|at| name.starts_with(at))
                || name == "components/tests/logo_drawn.rs";
            let source = fs::read_to_string(path).expect("the source reads");
            (!allowed && reads_the_art(&source)).then_some(name)
        })
        .collect();
    assert!(
        text.is_empty(),
        "{text:?} read the logo's characters; draw it with LogoArt or LogoDecode"
    );
}

#[test]
fn the_check_knows_the_art_by_every_path() {
    for source in [
        "{logo::ZWIPE}",
        "use zwipe_core::domain::logo::Z;",
        "use zwipe_core::domain::logo::{Zwiper, Z};",
    ] {
        assert!(reads_the_art(source), "{source}");
    }
    for source in ["logo::Zwiper::print()", "logo::ZWIPER", "logo::{Zerver}; Z"] {
        assert!(!reads_the_art(source), "{source}");
    }
}
