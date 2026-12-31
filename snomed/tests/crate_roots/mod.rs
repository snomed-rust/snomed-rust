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

/// Whether `source` carries the attribute on a line of its own, outside any
/// comment.
fn forbids_unsafe(source: &str) -> bool {
    let mut in_block_comment = false;
    source.lines().map(str::trim).any(|line| {
        if in_block_comment || line.starts_with("/*") {
            in_block_comment = !line.contains("*/");
            return false;
        }
        line == ATTRIBUTE
    })
}

/// Every crate root in the repository: for each package directory, its
/// `src/lib.rs`, `src/main.rs`, the files of `src/bin/`, `tests/`,
/// `examples/`, `benches/`, and `fuzz_targets/`, and the `main.rs` of
/// each of their subdirectories.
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
        for dir in ["src/bin", "tests", "examples", "benches", "fuzz_targets"] {
            let dir = package.join(dir);
            roots.extend(rust_files_in(&dir));
            roots.extend(
                fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path().join("main.rs"))
                    .filter(|path| path.is_file()),
            );
        }
    }
    roots.sort();
    roots
}

#[test]
fn only_a_live_attribute_line_counts() {
    assert!(forbids_unsafe("//! Docs.\n\n#![forbid(unsafe_code)]\n"));
    assert!(forbids_unsafe(
        "/* one line */\n  #![forbid(unsafe_code)]\n"
    ));
    assert!(forbids_unsafe(
        "//! Every tests/*.rs.\n#![forbid(unsafe_code)]\n"
    ));
    assert!(!forbids_unsafe("// #![forbid(unsafe_code)]\n"));
    assert!(!forbids_unsafe("//! #![forbid(unsafe_code)]\n"));
    assert!(!forbids_unsafe("/*\n#![forbid(unsafe_code)]\n*/\n"));
    assert!(!forbids_unsafe(
        "const A: &str = \"#![forbid(unsafe_code)]\";\n"
    ));
}

#[test]
fn binaries_under_src_bin_and_directory_targets_are_crate_roots() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("snomed-crate-roots-{}-{nanos}", std::process::id()));
    let files = [
        "p/Cargo.toml",
        "p/src/bin/tool.rs",
        "p/src/bin/big/main.rs",
        "p/src/bin/big/helper.rs",
        "p/tests/suite/main.rs",
        "p/tests/suite/mod.rs",
    ];
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    let found = crate_roots(&root);
    let _ = fs::remove_dir_all(&root);
    let expected = [
        "p/src/bin/big/main.rs",
        "p/src/bin/tool.rs",
        "p/tests/suite/main.rs",
    ]
    .map(|file| root.join(file));
    assert_eq!(found, expected);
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
        .filter(|path| !forbids_unsafe(&fs::read_to_string(path).unwrap()))
        .map(|path| shown(path))
        .collect();
    assert!(
        missing.is_empty(),
        "crate roots without {ATTRIBUTE} (spec/rust-no-unsafe/index.md rule 1):\n{}",
        missing.join("\n")
    );
}
