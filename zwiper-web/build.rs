//! Bakes `BACKEND_URL` into the build from the process env or this crate's
//! `.env`, failing the build on a malformed one. Unset, the build keeps the
//! site default in `config.rs`. Also bakes in `ZWIPER_BUILD`, the commit the
//! deploy builds and writes to `/version.json`, which the fresh-build check
//! compares against; unset, the check never runs. Writes the build's year for
//! the footer. Copies zwipe.net's guide screenshots into
//! `public/guide-images/`, so the web app serves its own.

#![expect(
    clippy::panic,
    reason = "a build script fails the build by panicking on a bad variable"
)]

use std::fs;
use std::path::Path;

use chrono::Datelike;

const BACKEND_URL_KEY: &str = "BACKEND_URL";

const BUILD_KEY: &str = "ZWIPER_BUILD";

/// The build's year, a bare number `frame.rs` includes as `BUILT_YEAR`.
const YEAR_FILE: &str = "built_year.rs";

/// zwipe.net's guide screenshots, the one copy in the repo.
const GUIDE_IMAGES_FROM: &str = "../zite/public/guide-images";

/// Where the web app serves them: dx ships `public/` as is. Gitignored. A
/// symlink here is skipped by dx, so the files are copied.
const GUIDE_IMAGES_TO: &str = "public/guide-images";

fn main() {
    // No .env is fine: the variable may come from the process env, or not at all.
    dotenvy::dotenv().ok();

    if let Ok(backend_url) = std::env::var(BACKEND_URL_KEY) {
        let rest = backend_url
            .strip_prefix("https://")
            .or_else(|| backend_url.strip_prefix("http://"))
            .unwrap_or_else(|| {
                panic!("{BACKEND_URL_KEY} must start with http:// or https://, got {backend_url:?}")
            });
        assert!(
            !rest.is_empty() && !rest.starts_with('/'),
            "{BACKEND_URL_KEY} has no host: {backend_url:?}"
        );
        // A release build sends bearer tokens to this URL from every browser.
        let release = std::env::var("PROFILE").is_ok_and(|p| p == "release");
        assert!(
            !release || backend_url.starts_with("https://"),
            "{BACKEND_URL_KEY} must be https:// in a release build, got {backend_url:?}"
        );
        println!("cargo:rustc-env={BACKEND_URL_KEY}={backend_url}");
        println!("cargo:info=setting {BACKEND_URL_KEY} to {backend_url}");
    }

    if let Ok(build) = std::env::var(BUILD_KEY) {
        assert!(
            !build.trim().is_empty() && build.chars().all(|c| c.is_ascii_alphanumeric()),
            "{BUILD_KEY} must be a commit hash, got {build:?}"
        );
        println!("cargo:rustc-env={BUILD_KEY}={build}");
    }

    let out = std::env::var("OUT_DIR").unwrap_or_else(|e| panic!("OUT_DIR: {e}"));
    let year = chrono::Local::now().year();
    fs::write(Path::new(&out).join(YEAR_FILE), year.to_string())
        .unwrap_or_else(|e| panic!("writing {YEAR_FILE}: {e}"));

    copy_changed(Path::new(GUIDE_IMAGES_FROM), Path::new(GUIDE_IMAGES_TO));

    println!("cargo:rerun-if-changed={GUIDE_IMAGES_FROM}");
    println!("cargo:rerun-if-changed=.env");
    println!("cargo:rerun-if-env-changed={BUILD_KEY}");
    println!("cargo:rerun-if-env-changed={BACKEND_URL_KEY}");
}

/// Copies every file under `from` into `to`, keeping the folders, and writes
/// only a file whose bytes differ, so an unchanged copy never wakes dx's
/// watcher.
fn copy_changed(from: &Path, to: &Path) {
    let entries = fs::read_dir(from).unwrap_or_else(|e| panic!("reading {}: {e}", from.display()));
    fs::create_dir_all(to).unwrap_or_else(|e| panic!("creating {}: {e}", to.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| panic!("reading {}: {e}", from.display()));
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            copy_changed(&source, &target);
            continue;
        }
        let bytes =
            fs::read(&source).unwrap_or_else(|e| panic!("reading {}: {e}", source.display()));
        if fs::read(&target).ok().as_deref() != Some(bytes.as_slice()) {
            fs::write(&target, &bytes)
                .unwrap_or_else(|e| panic!("writing {}: {e}", target.display()));
        }
    }
}
