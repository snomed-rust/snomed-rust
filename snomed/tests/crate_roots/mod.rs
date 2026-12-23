//! Every crate root in the repository carries `#![forbid(unsafe_code)]`
//! (`spec/rust-no-unsafe/index.md` rule 1).
//!
//! The compiler rejects `unsafe` in a crate that carries the attribute,
//! but it cannot notice a crate root that lacks it: three integration-test
//! roots did, until 2026-12-15. This finds every root — library, binary,
//! integration-test, example, fuzz target, and benchmark — and checks.

use std::fs;
use std::path::{Path, PathBuf};

const ATTRIBUTE: &str = "#![forbid(unsafe_code)]";

/// The `.rs` files directly inside `dir` (not its subdirectories, which
/// hold a test binary's modules rather than further roots).
fn rust_files_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("rs"))
        .collect()
}

/// Every crate root in the repository: for each package directory, its
/// `src/lib.rs`, `src/main.rs`, and the top-level files of `tests/`,
/// `examples/`, `benches/`, and `fuzz_targets/`.
fn crate_roots(root: &Path) -> Vec<PathBuf> {
    let mut packages: Vec<PathBuf> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    packages.sort();
    let mut roots = Vec::new();
    for package in &packages {
        for file in ["src/lib.rs", "src/main.rs"] {
            let path = package.join(file);
            if path.is_file() {
                roots.push(path);
            }
        }
        for dir in ["tests", "examples", "benches", "fuzz_targets"] {
            roots.extend(rust_files_in(&package.join(dir)));
        }
    }
    roots.sort();
    roots
}

#[test]
fn every_crate_root_forbids_unsafe_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    if !root.join("spec").is_dir() {
        return; // A packaged crate has no repository around it.
    }
    let roots = crate_roots(&root);
    let shown = |path: &Path| {
        path.strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string()
    };
    // The packages this must reach, including the two outside the
    // workspace: a walk that silently found nothing would pass.
    for expected in [
        "snomed/src/lib.rs",
        "snomed/tests/main.rs",
        "snomed-cli/src/main.rs",
        "fuzz/src/lib.rs",
        "fuzz/fuzz_targets/owl_parse.rs",
        "benches/src/lib.rs",
    ] {
        assert!(
            // Compared as paths: Windows separates with a backslash.
            roots.contains(&root.join(expected)),
            "crate root {expected} not found among {:?}",
            roots.iter().map(|p| shown(p)).collect::<Vec<_>>()
        );
    }
    let missing: Vec<String> = roots
        .iter()
        .filter(|path| !fs::read_to_string(path).unwrap().contains(ATTRIBUTE))
        .map(|path| shown(path))
        .collect();
    assert!(
        missing.is_empty(),
        "crate roots without {ATTRIBUTE} (spec/rust-no-unsafe/index.md rule 1):\n{}",
        missing.join("\n")
    );
}
