//! Crate edges, zwipe-core purity and zerver's hexagonal layering, read from
//! the manifests and source.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;

use guards::{Hit, Kind, SourceFile, clean, files, known, manifest, matches, members, none, root};
use regex::Regex;

/// Crates zwipe-core may depend on: ones both the server and the clients use.
const CORE_DEPENDENCIES: &[&str] = &[
    "chrono",
    "email_address",
    "hex",
    "rand",
    "regex",
    "serde",
    "serde_json",
    "serde_with",
    "sha2",
    "thiserror",
    "uuid",
];

/// Every dependency key in a manifest, from `[dependencies]`,
/// `[dev-dependencies]`, `[build-dependencies]` and their `[target.*]` forms,
/// with the table it came from.
fn dependencies(manifest: &toml::Table) -> Vec<(String, String)> {
    const TABLES: &[&str] = &["dependencies", "dev-dependencies", "build-dependencies"];
    let mut tables: Vec<(String, &toml::Table)> = Vec::new();
    for name in TABLES {
        if let Some(table) = manifest.get(*name).and_then(toml::Value::as_table) {
            tables.push(((*name).to_string(), table));
        }
    }
    let targets = manifest.get("target").and_then(toml::Value::as_table);
    for (target, inner) in targets.into_iter().flatten() {
        for name in TABLES {
            if let Some(table) = inner.get(*name).and_then(toml::Value::as_table) {
                tables.push((format!("target.{target}.{name}"), table));
            }
        }
    }
    tables
        .into_iter()
        .flat_map(|(table, deps)| deps.keys().map(move |key| (table.clone(), key.clone())))
        .collect()
}

#[test]
fn zwipe_core_stays_pure() -> Result<(), Box<dyn Error>> {
    let manifest = manifest("zwipe-core")?;
    let features: Vec<String> = manifest
        .get("features")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|table| table.keys().cloned())
        .collect();
    none(
        "zwipe-core/Cargo.toml has no [features]; it builds the same for server and clients:",
        &features,
    )?;
    let extra: Vec<String> = dependencies(&manifest)
        .into_iter()
        .filter(|(_, key)| !CORE_DEPENDENCIES.contains(&key.as_str()))
        .map(|(table, key)| format!("[{table}] {key}"))
        .collect();
    none(
        &format!(
            "zwipe-core/Cargo.toml depends only on {CORE_DEPENDENCIES:?}, crates both server and clients use; server-only code goes in zerver:"
        ),
        &extra,
    )?;
    let feature = Regex::new(r"cfg\s*\([^\]]*\bfeature\b")?;
    let mut hits = Vec::new();
    for path in files("zwipe-core/src", &["rs"])? {
        let file = SourceFile::read(&path)?;
        hits.extend(matches(&feature, &path, &file.source.only(&[Kind::Code])));
    }
    clean(
        "zwipe-core has no feature flags, so no cfg(feature = ..) anywhere in its source:",
        hits,
    )?;
    Ok(())
}

#[test]
fn crates_depend_only_along_the_graph() -> Result<(), Box<dyn Error>> {
    let mut broken = Vec::new();
    for member in members()? {
        let banned: &[&str] = match member.as_str() {
            "zwipe-ui" => &["dioxus", "web-sys", "zwipe-client", "components", "orangui"],
            "zwipe-client" => &["dioxus", "keyring", "jni", "components", "zwipe-ui"],
            _ => &[],
        };
        for (table, key) in dependencies(&manifest(&member)?) {
            let is_zerver = key == "zerver" && member != "zerver";
            let is_banned = banned
                .iter()
                .any(|ban| key == *ban || (key.starts_with(ban) && *ban != "orangui"));
            if is_zerver || is_banned {
                broken.push(format!("{member}/Cargo.toml [{table}] {key}"));
            }
        }
    }
    none(
        "No crate depends on zerver; zwipe-ui takes no Dioxus, web-sys, zwipe-client, components or full orangui (orangui-core is fine); zwipe-client takes no Dioxus, keyring, jni, components or zwipe-ui. Move the code to the crate that owns it:",
        &broken,
    )?;
    Ok(())
}

#[test]
fn zerver_inbound_never_names_sqlx() -> Result<(), Box<dyn Error>> {
    let sqlx = Regex::new(r"\bsqlx\b")?;
    let mut hits = Vec::new();
    for path in files("zerver/src/lib/inbound", &["rs"])? {
        let file = SourceFile::read(&path)?;
        hits.extend(matches(&sqlx, &path, &file.source.only(&[Kind::Code])));
    }
    clean(
        "zerver's inbound layer never names sqlx; go through a domain service:",
        hits,
    )?;
    Ok(())
}

#[test]
fn no_sqlx_trait_impls_on_domain_types() -> Result<(), Box<dyn Error>> {
    let sqlx_impl = Regex::new(r"\bimpl\b[^{;]*\b(?:sqlx::)?(?:Type<\s*Postgres|Encode<|Decode<)")?;
    let mut hits = Vec::new();
    for path in [
        files("zerver/src", &["rs"])?,
        files("zwipe-core/src", &["rs"])?,
    ]
    .concat()
    {
        let file = SourceFile::read(&path)?;
        hits.extend(matches(&sqlx_impl, &path, &file.source.only(&[Kind::Code])));
    }
    clean(
        "No sqlx Type/Encode/Decode impls; persist through a Database* wrapper in zerver/src/lib/outbound/sqlx with primitive fields and TryFrom:",
        hits,
    )?;
    Ok(())
}

#[test]
fn zerver_dyn_traits_are_the_allowed_ones() -> Result<(), Box<dyn Error>> {
    const ALLOWED: &[&str] = &[
        "EmailSender",
        "DeckAdvisor",
        "Future",
        "Error",
        "Fn",
        "FnMut",
        "FnOnce",
        "Any",
        "Send",
        "Sync",
    ];
    let dyn_trait = Regex::new(r"\bdyn\s+((?:[A-Za-z_]\w*::)*[A-Za-z_]\w*)")?;
    let mut hits = Vec::new();
    for path in files("zerver/src/lib", &["rs"])? {
        let file = SourceFile::read(&path)?;
        let code = file.source.only(&[Kind::Code]);
        for found in dyn_trait.captures_iter(&code) {
            let Some(name) = found.get(1) else { continue };
            let last = name.as_str().rsplit("::").next().unwrap_or_default();
            if !ALLOWED.contains(&last) {
                hits.push(Hit::at(&path, &code, name.start(), name.as_str()));
            }
        }
    }
    clean(
        "Services and repositories are held as concrete types; dyn is only for EmailSender and std traits (Future, Error, Fn*, Any, Send, Sync):",
        hits,
    )?;
    Ok(())
}

#[test]
fn zerver_domain_never_names_adapters() -> Result<(), Box<dyn Error>> {
    const KNOWN: &[&str] = &[
        "zerver/src/lib/domain/auth/requests/change_password.rs",
        "zerver/src/lib/domain/card/ports.rs",
        "zerver/src/lib/domain/card/services.rs",
        "zerver/src/lib/domain/deck/models/deck/clone_deck.rs",
    ];
    let adapter = Regex::new(r"\bcrate::(?:inbound|outbound)\b|\bsqlx::")?;
    let mut hits = Vec::new();
    for path in files("zerver/src/lib/domain", &["rs"])? {
        let file = SourceFile::read(&path)?;
        hits.extend(matches(&adapter, &path, &file.source.only(&[Kind::Code])));
    }
    known(
        "zerver/src/lib/domain never names crate::inbound, crate::outbound or sqlx::; define a port in the domain and implement it in the adapter:",
        hits,
        KNOWN,
    )?;
    Ok(())
}

#[test]
fn no_crate_local_sqlx_dir() -> Result<(), Box<dyn Error>> {
    let mut local = Vec::new();
    for entry in fs::read_dir(root())? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if root().join(&name).join(".sqlx").is_dir() {
            local.push(format!("{name}/.sqlx"));
        }
    }
    none(
        "The workspace-root .sqlx/ is the only offline query data; delete these and run `cargo sqlx prepare --workspace` from the root:",
        &local,
    )?;
    Ok(())
}

#[test]
fn migration_prefixes_are_unique() -> Result<(), Box<dyn Error>> {
    let mut seen = BTreeSet::new();
    let mut repeats = Vec::new();
    for path in files("zerver/migrations", &["sql"])? {
        let name = path.rsplit('/').next().unwrap_or_default();
        let prefix = name.split('_').next().unwrap_or_default().to_string();
        if !seen.insert(prefix) {
            repeats.push(path);
        }
    }
    none(
        "Each migration in zerver/migrations has its own numeric prefix; rename these to a fresh timestamp:",
        &repeats,
    )?;
    Ok(())
}

#[test]
fn no_get_prefixed_functions() -> Result<(), Box<dyn Error>> {
    let getter = Regex::new(r"\bfn\s+get_(\w+)")?;
    let mut hits = Vec::new();
    for member in members()? {
        for path in files(&format!("{member}/src"), &["rs"])? {
            if path.starts_with("zerver/src/lib/inbound/http/handlers/") {
                continue;
            }
            let file = SourceFile::read(&path)?;
            let code = file.source.only(&[Kind::Code]);
            for found in getter.captures_iter(&code) {
                let (Some(all), Some(rest)) = (found.get(0), found.get(1)) else {
                    continue;
                };
                if rest.as_str() != "mut" && !rest.as_str().starts_with("or_") {
                    hits.push(Hit::at(&path, &code, all.start(), all.as_str()));
                }
            }
        }
    }
    clean(
        "No get_ functions: a field accessor is the bare field name, a lookup that does I/O starts with fetch_ (zerver's HTTP handlers are exempt):",
        hits,
    )?;
    Ok(())
}
