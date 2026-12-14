//! Dependency-direction check (multiplayer.md §2 crate table, ADR-0003
//! rev. 3): `chess-models` has **no internal dependencies** and only the
//! allowed external crates.
//!
//! - `[dependencies]` ⊆ { `serde`, `uuid` } (§2 crate table).
//! - `[dev-dependencies]` ⊆ { `serde_json`, `trybuild` } (test-only;
//!   never shipped).
//! - Forbidden: **chess-core** (`ChessGame`/`Position`/FEN types), DB or
//!   transport types (§2 crate table).
//!
//! The manifest is parsed with plain string handling — the crate has no
//! TOML dependency, by the rule above.

use std::collections::BTreeSet;

fn manifest() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    std::fs::read_to_string(path).expect("read Cargo.toml")
}

/// Names of the dependencies in the given `[section]` of the manifest.
fn deps_in(section: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut in_section = false;
    for line in manifest().lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == format!("[{section}]");
            continue;
        }
        if !in_section || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(name) = trimmed.split('=').next() {
            let name = name.trim().to_string();
            if !name.is_empty() {
                names.insert(name);
            }
        }
    }
    names
}

#[test]
fn runtime_dependencies_are_in_the_allow_list() {
    let allowed: &[&str] = &["serde", "uuid"];
    for name in deps_in("dependencies") {
        assert!(
            allowed.contains(&name.as_str()),
            "chess-models [dependencies] `{name}` is not in the §2 \
             allow-list {allowed:?}"
        );
    }
}

#[test]
fn dev_dependencies_are_test_only() {
    let allowed: &[&str] = &["serde_json", "trybuild"];
    for name in deps_in("dev-dependencies") {
        assert!(
            allowed.contains(&name.as_str()),
            "chess-models [dev-dependencies] `{name}` is not in the \
             allow-list {allowed:?} (test-only, never shipped)"
        );
    }
}

#[test]
fn no_internal_dependencies_anywhere() {
    for section in ["dependencies", "build-dependencies", "dev-dependencies"] {
        for name in deps_in(section) {
            assert!(
                name != "chess-core" && name != "chess-models" && name != "chess-protocol",
                "chess-models [{section}] must have no internal \
                 dependencies, found `{name}` (§2, ADR-0003 rev. 3)"
            );
        }
    }
}
