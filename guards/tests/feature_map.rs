//! The feature map keeps up with the routers: every route has a screen
//! entry, and every id is used once across the map files.

use std::collections::BTreeMap;
use std::error::Error;

use guards::{files, none, read};
use regex::Regex;

/// The routers whose routes the map has to cover, with the enum each one
/// names its variants through.
const ROUTERS: &[(&str, &str)] = &[
    ("zwiper-web/src/lib/inbound/router/mod.rs", "Route"),
    ("zwiper/src/lib/inbound/router.rs", "Router"),
];

/// The folder that holds the map's files.
const MAP_DIR: &str = "context/feature_map";

/// The map files with entries, every markdown file in [`MAP_DIR`] but the
/// format README.
fn map_files() -> Result<Vec<String>, Box<dyn Error>> {
    let found: Vec<String> = files(MAP_DIR, &["md"])?
        .into_iter()
        .filter(|path| !path.ends_with("README.md"))
        .collect();
    if found.is_empty() {
        return Err(format!("no map files in {MAP_DIR}").into());
    }
    Ok(found)
}

/// A route's path without its query part: `/decks/:deck_id?:view` is
/// `/decks/:deck_id`.
fn path_of(route: &str) -> &str {
    route.split('?').next().unwrap_or(route)
}

#[test]
fn every_route_has_a_map_entry() -> Result<(), Box<dyn Error>> {
    let code = Regex::new(r"`([^`]+)`")?;
    let mut mentioned = Vec::new();
    for path in map_files()? {
        for line in read(&path)?
            .lines()
            .filter(|line| line.starts_with("Routes:"))
        {
            for found in code.captures_iter(line) {
                mentioned.push(path_of(&found[1]).to_string());
            }
        }
    }

    let route = Regex::new(r#"^\s*#\[route\("([^"]+)"\)\]"#)?;
    let variant = Regex::new(r"^\s*(\w+)\s*[{(]")?;
    let mut missing = Vec::new();
    for (router, enum_name) in ROUTERS {
        let text = read(router)?;
        let lines: Vec<&str> = text.lines().collect();
        let mut seen = 0;
        for (at, line) in lines.iter().enumerate() {
            let Some(found) = route.captures(line) else {
                continue;
            };
            seen += 1;
            let path = path_of(&found[1]).to_string();
            let name = lines
                .iter()
                .skip(at + 1)
                .find_map(|next| variant.captures(next).map(|v| v[1].to_string()))
                .unwrap_or_default();
            let by_name = format!("{enum_name}::{name}");
            if !mentioned.iter().any(|m| *m == path || *m == by_name) {
                missing.push(format!("{router}: {} ({by_name})", &found[1]));
            }
        }
        if seen == 0 {
            return Err(format!("no #[route] lines found in {router}").into());
        }
    }
    none(
        "every route needs a screen in context/feature_map whose Routes line names its path or its variant in backticks",
        &missing,
    )?;
    Ok(())
}

#[test]
fn map_ids_are_unique() -> Result<(), Box<dyn Error>> {
    let screen = Regex::new(r"^## .*`([a-z0-9.-]+)`\s*$")?;
    let row = Regex::new(r"^\| ([a-z0-9][a-z0-9.-]*) \|")?;
    let mut places: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in map_files()? {
        for (at, line) in read(&path)?.lines().enumerate() {
            let id = screen
                .captures(line)
                .or_else(|| row.captures(line))
                .map(|found| found[1].to_string());
            if let Some(id) = id.filter(|id| id != "id") {
                places
                    .entry(id)
                    .or_default()
                    .push(format!("{path}:{}", at + 1));
            }
        }
    }
    let repeated: Vec<String> = places
        .into_iter()
        .filter(|(_, at)| at.len() > 1)
        .map(|(id, at)| format!("{id} at {}", at.join(", ")))
        .collect();
    none("feature map ids are unique across its files", &repeated)?;
    Ok(())
}
