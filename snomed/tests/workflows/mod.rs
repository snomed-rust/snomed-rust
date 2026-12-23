//! Repository rules the compiler cannot see: actions pinned by commit hash
//! (`spec/dependabot/index.md` rule 3), a license in every published crate
//! (`spec/licenses/index.md` rule 5), seeds for every fuzz target
//! (`spec/rust-fuzz.md` rule 1), and winget manifests that match the release
//! archives (`spec/release-binaries/index.md` rule 8).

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
    let mut seen = 0_i32;
    for dir in [
        ".github/workflows",
        "snomed-rust.github.io/.github/workflows",
    ] {
        for path in entries(&root.join(dir)) {
            for line in fs::read_to_string(&path).unwrap().lines() {
                let line = line.trim_start().trim_start_matches("- ");
                if let Some(uses) = line.strip_prefix("uses: ") {
                    assert!(is_pinned(uses), "{}: {uses}", path.display());
                    seen += 1_i32;
                }
            }
        }
    }
    assert!(seen > 10_i32, "found only {seen} actions");
    assert!(!is_pinned("actions/checkout@v7"));
    assert!(!is_pinned("actions/checkout@v7 # v7"));
}

#[test]
fn every_published_crate_carries_its_licenses() {
    let Some(root) = root() else { return };
    let mut crates = 0_i32;
    for path in entries(&root) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let published = name == "snomed" || name.starts_with("snomed-");
        if published && path.join("Cargo.toml").is_file() {
            for license in ["LICENSE-MIT", "LICENSE-APACHE"] {
                // A checkout without symbolic links has the target path here.
                assert!(path.join(license).is_file(), "{name}/{license}");
            }
            crates += 1_i32;
        }
    }
    assert_eq!(crates, 10_i32);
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

#[cfg(unix)]
#[test]
fn winget_manifests_name_the_release_archives() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let workflow = fs::read_to_string(root.join(".github/workflows/release.yml")).unwrap();
    let out = std::env::temp_dir().join(format!("snomed-winget-{}", std::process::id()));
    fs::create_dir_all(&out).unwrap();
    let sums = out.join("SHA256SUMS");
    let write = |lines: &str| {
        fs::write(&sums, lines).unwrap();
        Command::new(root.join("packaging/winget/write-manifests"))
            .arg("1.2.3")
            .args([&sums, &out])
            .output()
            .unwrap()
    };
    let archives = [
        ("x86_64-pc-windows-msvc", "a".repeat(64)),
        ("aarch64-pc-windows-msvc", "b".repeat(64)),
    ];
    let line = |(target, sum): &(&str, String)| format!("{sum}  snomed-1.2.3-{target}.zip\n");
    let manifests = out.join("manifests/s/snomed-rust/snomed/1.2.3");

    let missing = write(&line(&archives[0]));
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("aarch64-pc-windows-msvc.zip"));
    assert!(!manifests.exists(), "wrote manifests without a checksum");

    let written = write(&archives.iter().map(line).collect::<String>());
    assert!(written.status.success(), "{written:?}");
    let installer =
        fs::read_to_string(manifests.join("snomed-rust.snomed.installer.yaml")).unwrap();
    for (target, sum) in &archives {
        assert!(workflow.contains(&format!("target: {target},")), "{target}");
        let url = format!("/releases/download/v1.2.3/snomed-1.2.3-{target}.zip\n");
        let checksum = format!("  InstallerSha256: {}\n", sum.to_uppercase());
        assert!(
            installer.contains(&format!("{url}{checksum}")),
            "{installer}"
        );
        let binary = format!("RelativeFilePath: snomed-1.2.3-{target}/snomed.exe\n");
        assert!(installer.contains(&binary), "{installer}");
    }
    assert_eq!(entries(&manifests).len(), 3);
    fs::remove_dir_all(&out).unwrap();
}
