//! Stylesheets load outside packages at a fixed version, so a new release can't change a shipped
//! look.

use std::error::Error;

use guards::{files, read};

/// Every folder that holds stylesheets the clients serve.
const SHEET_DIRS: &[&str] = &["components/assets", "zite/assets", "zwiper-web/assets"];

#[test]
fn no_stylesheet_loads_the_latest_version_of_a_package() -> Result<(), Box<dyn Error>> {
    let mut floating = Vec::new();
    let mut seen = 0usize;
    for dir in SHEET_DIRS {
        for path in files(dir, &["css"])? {
            seen = seen.saturating_add(1);
            if read(&path)?.contains("@latest") {
                floating.push(path);
            }
        }
    }
    if seen == 0 {
        return Err(format!("no stylesheets found in {SHEET_DIRS:?}").into());
    }
    if floating.is_empty() {
        Ok(())
    } else {
        Err(format!("pin the version in {floating:?}").into())
    }
}
