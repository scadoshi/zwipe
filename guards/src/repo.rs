//! Finding and reading the repo's files.

use std::path::Path;
use std::{fs, io};

use crate::source::Source;

/// Directory names never walked: build output, VCS data and scratch space,
/// none of it tracked.
const SKIPPED_DIRS: &[&str] = &[
    "target",
    ".git",
    "node_modules",
    "worktrees",
    "_scratch",
    "__pycache__",
    "_staging",
];

/// The repo root, the folder above this crate.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// A file or folder that could not be read.
#[derive(Debug, thiserror::Error)]
#[error("reading {path}")]
pub struct ReadError {
    /// The root-relative path.
    pub path: String,
    /// What went wrong.
    #[source]
    pub source: io::Error,
}

/// A `Cargo.toml` that could not be read or parsed.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    /// The file could not be read.
    #[error(transparent)]
    Read(#[from] ReadError),
    /// The file is not valid TOML.
    #[error("parsing {path}")]
    Parse {
        /// The root-relative path.
        path: String,
        /// The parser's complaint.
        #[source]
        source: toml::de::Error,
    },
    /// The root manifest has no `workspace.members` list.
    #[error("the root Cargo.toml lists no workspace members")]
    NoMembers,
}

/// A Rust file of the repo, split into spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    /// The root-relative path, with `/` separators.
    pub path: String,
    /// The file's text and spans.
    pub source: Source,
}

impl SourceFile {
    /// Reads and splits the root-relative Rust file `path`.
    ///
    /// # Errors
    ///
    /// [`ReadError`] if the file can't be read as UTF-8.
    pub fn read(path: &str) -> Result<Self, ReadError> {
        Ok(Self {
            path: path.to_string(),
            source: Source::new(read(path)?),
        })
    }

    /// Whether the file is test-only: under a `tests/` folder or a `tests.rs`.
    #[must_use]
    pub fn is_test_file(&self) -> bool {
        self.path.split('/').any(|part| part == "tests") || self.path.ends_with("/tests.rs")
    }
}

/// The repo root.
#[must_use]
pub fn root() -> &'static Path {
    Path::new(ROOT)
}

/// Every file under `dir` (root-relative, `""` for the root) whose extension
/// is one of `extensions`, as sorted root-relative paths with `/` separators.
///
/// # Errors
///
/// [`ReadError`] if `dir` or a folder under it can't be listed, so a check
/// pointed at a folder that moved fails instead of passing on nothing.
pub fn files(dir: &str, extensions: &[&str]) -> Result<Vec<String>, ReadError> {
    let root = root();
    let mut found = Vec::new();
    let mut pending = vec![root.join(dir)];
    while let Some(next) = pending.pop() {
        let unreadable = |source| ReadError {
            path: relative(root, &next),
            source,
        };
        for entry in fs::read_dir(&next).map_err(unreadable)? {
            let path = entry.map_err(unreadable)?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path.is_dir() {
                if !SKIPPED_DIRS.contains(&name.as_ref()) {
                    pending.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|ext| extensions.iter().any(|want| ext == *want))
            {
                found.push(relative(root, &path));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// `path` relative to `root`, with `/` separators.
fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// The text of a root-relative file.
///
/// # Errors
///
/// [`ReadError`] if the file can't be read as UTF-8.
pub fn read(path: &str) -> Result<String, ReadError> {
    fs::read_to_string(root().join(path)).map_err(|source| ReadError {
        path: path.to_string(),
        source,
    })
}

/// The parsed `Cargo.toml` in `dir` (root-relative, `""` for the root).
///
/// # Errors
///
/// [`ManifestError`] if the manifest can't be read or parsed.
pub fn manifest(dir: &str) -> Result<toml::Table, ManifestError> {
    let path = if dir.is_empty() {
        "Cargo.toml".to_string()
    } else {
        format!("{dir}/Cargo.toml")
    };
    read(&path)?
        .parse()
        .map_err(|source| ManifestError::Parse { path, source })
}

/// The workspace members from the root `Cargo.toml`.
///
/// # Errors
///
/// [`ManifestError`] if the root manifest can't be read or parsed, or lists
/// no members.
pub fn members() -> Result<Vec<String>, ManifestError> {
    let members: Vec<String> = manifest("")?
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(toml::Value::as_array)
        .ok_or(ManifestError::NoMembers)?
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_string)
        .collect();
    if members.is_empty() {
        return Err(ManifestError::NoMembers);
    }
    Ok(members)
}
