//! Dependency-direction check (multiplayer.md §2 crate table, ADR-0003
//! rev. 3): `chess-protocol` has **no internal dependencies** and only
//! the allowed external crates.
//!
//! - `[dependencies]` ⊆ { `prost` } (ADR-0003: "prost only — no internal
//!   dependencies").
//! - `[build-dependencies]` ⊆ { `prost-build` } (build-time code
//!   generation only).
//! - Forbidden: any `chess-core` / `chess-models` / `chess-protocol`
//!   internal dependency, and any dev-dependency shipping to consumers.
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

fn assert_subset(actual: &BTreeSet<String>, allowed: &[&str], section: &str) {
    for name in actual {
        assert!(
            allowed.contains(&name.as_str()),
            "chess-protocol [{section}] dependency `{name}` is not in the \
             §2 allow-list {allowed:?} (no internal deps; prost only)"
        );
    }
}

#[test]
fn runtime_dependencies_are_prost_only() {
    let deps = deps_in("dependencies");
    assert_subset(&deps, &["prost"], "dependencies");
}

#[test]
fn build_dependencies_are_prost_build_only() {
    let deps = deps_in("build-dependencies");
    assert_subset(&deps, &["prost-build"], "build-dependencies");
}

#[test]
fn no_internal_dependencies_anywhere() {
    for section in ["dependencies", "build-dependencies", "dev-dependencies"] {
        for name in deps_in(section) {
            assert!(
                name != "chess-core" && name != "chess-models" && name != "chess-protocol",
                "chess-protocol [{section}] must have no internal \
                 dependencies, found `{name}` (§2, ADR-0003 rev. 3)"
            );
        }
    }
}

#[test]
fn no_dev_dependencies() {
    assert!(
        deps_in("dev-dependencies").is_empty(),
        "chess-protocol has no dev-dependencies"
    );
}
