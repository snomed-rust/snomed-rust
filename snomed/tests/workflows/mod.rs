//! Repository rules the compiler cannot see: actions pinned by commit hash
//! (`spec/dependabot/index.md` rule 3), a license in every published crate
//! (`spec/licenses/index.md` rule 5), and seeds for every fuzz target
//! (`spec/rust-fuzz.md` rule 1).

use std::fs;
use std::path::{Path, PathBuf};

/// The repository root, or `None` in a packaged crate.
fn root() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    root.join("spec").is_dir().then_some(root)
}

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

/// `owner/action@<40 hex digits> # version`.
fn is_pinned(uses: &str) -> bool {
    let Some((_, reference)) = uses.split_once('@') else {
        return false;
    };
    let Some((hash, version)) = reference.split_once(" # ") else {
        return false;
    };
    hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !version.trim().is_empty()
}

#[test]
fn every_action_is_pinned_to_a_commit_hash() {
    let Some(root) = root() else { return };
    let mut seen = 0;
    for dir in [
        ".github/workflows",
        "snomed-rust.github.io/.github/workflows",
    ] {
        for path in entries(&root.join(dir)) {
            for line in fs::read_to_string(&path).unwrap().lines() {
                let line = line.trim_start().trim_start_matches("- ");
                if let Some(uses) = line.strip_prefix("uses: ") {
                    assert!(is_pinned(uses), "{}: {uses}", path.display());
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 10, "found only {seen} actions");
    assert!(!is_pinned("actions/checkout@v7"));
    assert!(!is_pinned("actions/checkout@v7 # v7"));
}

#[test]
fn every_published_crate_carries_its_licenses() {
    let Some(root) = root() else { return };
    let mut crates = 0;
    for path in entries(&root) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let published = name == "snomed" || name.starts_with("snomed-");
        if published && path.join("Cargo.toml").is_file() {
            for license in ["LICENSE-MIT", "LICENSE-APACHE"] {
                // A checkout without symbolic links has the target path here.
                assert!(path.join(license).is_file(), "{name}/{license}");
            }
            crates += 1;
        }
    }
    assert_eq!(crates, 10);
}

#[test]
fn every_fuzz_target_has_seeds() {
    let Some(root) = root() else { return };
    for target in entries(&root.join("fuzz/fuzz_targets")) {
        let seeds = root.join("fuzz/seeds").join(target.file_stem().unwrap());
        assert!(
            seeds.is_dir() && !entries(&seeds).is_empty(),
            "{}",
            seeds.display()
        );
    }
}
