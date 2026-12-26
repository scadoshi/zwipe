//! A reset leaves the same `zerver/.env` settings a setup does, so the server starts after either.

use std::collections::BTreeSet;
use std::error::Error;

use guards::read;

/// The systems with a setup and a reset script.
const SYSTEMS: &[&str] = &["macos", "omarchy", "ubuntu"];

/// The names `script` writes to `zerver/.env`.
fn zerver_settings(script: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let text = read(script)?;
    let mut lines = text.lines();
    let end = lines
        .find_map(|line| line.strip_prefix("cat > zerver/.env << "))
        .ok_or_else(|| format!("{script} writes no zerver/.env"))?;
    Ok(lines
        .take_while(|line| *line != end)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(name, _)| name.to_owned())
        .collect())
}

#[test]
fn a_reset_writes_every_setting_a_setup_does() -> Result<(), Box<dyn Error>> {
    let mut short = Vec::new();
    for system in SYSTEMS {
        let setup = zerver_settings(&format!("zcripts/development/setup_{system}.sh"))?;
        let reset = zerver_settings(&format!("zcripts/development/reset_{system}.sh"))?;
        let missing: Vec<&String> = setup.difference(&reset).collect();
        if !missing.is_empty() {
            short.push(format!("reset_{system}.sh lacks {missing:?}"));
        }
    }
    if short.is_empty() {
        Ok(())
    } else {
        Err(short.join("; ").into())
    }
}
