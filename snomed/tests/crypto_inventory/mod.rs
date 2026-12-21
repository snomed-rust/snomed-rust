//! The cryptography inventory in `docs/cryptography.md` cannot go stale
//! (spec/post-quantum-cryptography rule 11).
//!
//! The published library crates have no external dependency, so a
//! manifest of one that names a package from outside this workspace fails.
//! `snomed-cli` has exactly one, `clap` (plan.md, Phase 10). It, fuzzing,
//! benchmarks, and the website do have dependencies; there a known
//! cryptographic package fails unless the inventory has a row for it. The fuzzing and benchmark
//! lockfiles are not committed, so their manifests are always read and their
//! lockfiles (which add the indirect dependencies) only where present.

use std::fs;
use std::path::Path;

/// Package names, matched whole. A list like this cannot be complete.
const NAMES: &[&str] = &[
    "aes",
    "aes-gcm",
    "boring",
    "chacha20",
    "chacha20poly1305",
    "crypto-js",
    "curve25519-dalek",
    "ed25519",
    "ed25519-dalek",
    "hmac",
    "jose",
    "jsonwebtoken",
    "jsrsasign",
    "md-5",
    "ml-dsa",
    "ml-kem",
    "native-tls",
    "node-forge",
    "oqs",
    "orion",
    "p256",
    "p384",
    "ring",
    "rsa",
    "sha1",
    "sha2",
    "sha3",
    "sodiumoxide",
    "x25519-dalek",
];

/// Families of packages, matched by prefix.
const PREFIXES: &[&str] = &[
    "@hpke/", "@noble/", "aws-lc-", "blake", "libcrux", "openssl", "pqcrypto", "rustls",
];

fn is_cryptographic(name: &str) -> bool {
    NAMES.contains(&name) || PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

fn cargo_packages(lockfile: &str) -> Vec<&str> {
    lockfile
        .lines()
        .filter_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'))
        .collect()
}

/// The names declared in any `dependencies` table of a manifest.
fn manifest_dependencies(manifest: &str) -> Vec<&str> {
    let mut in_table = false;
    let mut names = Vec::new();
    for line in manifest.lines() {
        if line.starts_with('[') {
            in_table = line.ends_with("dependencies]");
        } else if in_table && !line.starts_with('#') {
            if let Some((name, _)) = line.split_once('=') {
                names.push(name.trim());
            }
        }
    }
    names
}

/// Keys such as `  jose@6.2.0:` and `  '@noble/hashes@2.0.0':`.
fn pnpm_packages(lockfile: &str) -> Vec<&str> {
    lockfile
        .lines()
        .filter_map(|line| {
            let key = line.strip_prefix("  ")?.strip_suffix(':')?;
            let key = key.trim_matches('\'');
            let (name, _version) = key.rsplit_once('@')?;
            (!name.is_empty() && !name.starts_with(' ')).then_some(name)
        })
        .collect()
}

fn unlisted<'a>(packages: &[&'a str], inventory: &str) -> Vec<&'a str> {
    packages
        .iter()
        .copied()
        .filter(|name| is_cryptographic(name))
        .filter(|name| !inventory.contains(&format!("\n| `{name}` |")))
        .collect()
}

#[test]
fn only_the_cli_has_an_external_dependency_and_all_are_inventoried() {
    // A packaged crate has no repository around it, so nothing to check.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    if !root.join("spec").is_dir() {
        return;
    }
    let read = |path: &str| {
        let text = fs::read_to_string(root.join(path));
        assert!(text.is_ok(), "cannot read {path}");
        text.unwrap_or_default()
    };
    let inventory = read("docs/cryptography.md");

    let is_external = |name: &&str| *name != "snomed" && !name.starts_with("snomed-");
    let workspace_manifest = read("Cargo.toml");
    let members: Vec<&str> = workspace_manifest
        .split_once("members = [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(list, _)| list.split('"').skip(1).step_by(2).collect())
        .unwrap();
    assert!(
        members.contains(&"snomed-cli"),
        "members not read: {members:?}"
    );
    for member in members {
        let manifest = read(&format!("{member}/Cargo.toml"));
        let external: Vec<&str> = manifest_dependencies(&manifest)
            .into_iter()
            .filter(is_external)
            .collect();
        let allowed: &[&str] = if member == "snomed-cli" {
            &["clap"]
        } else {
            &[]
        };
        assert_eq!(external, allowed, "{member}: external dependencies");
    }

    let workspace = read("Cargo.lock");
    let external: Vec<&str> = cargo_packages(&workspace)
        .into_iter()
        .filter(is_external)
        .collect();
    assert!(
        external.contains(&"clap"),
        "no packages read from Cargo.lock"
    );
    let found = unlisted(&external, &inventory);
    assert!(
        found.is_empty(),
        "Cargo.lock: add to docs/cryptography.md: {found:?}"
    );

    for package in ["fuzz", "benches"] {
        let manifest = read(&format!("{package}/Cargo.toml"));
        let mut packages = manifest_dependencies(&manifest);
        assert!(!packages.is_empty(), "no dependencies read for {package}");
        let lockfile =
            fs::read_to_string(root.join(package).join("Cargo.lock")).unwrap_or_default();
        packages.extend(cargo_packages(&lockfile));
        let found = unlisted(&packages, &inventory);
        assert!(
            found.is_empty(),
            "{package}: add to docs/cryptography.md: {found:?}"
        );
    }

    let path = "snomed-rust.github.io/pnpm-lock.yaml";
    let text = read(path);
    let packages = pnpm_packages(&text);
    assert!(packages.contains(&"vite"), "no packages read from {path}");
    let found = unlisted(&packages, &inventory);
    assert!(
        found.is_empty(),
        "{path}: add to docs/cryptography.md: {found:?}"
    );
}

#[test]
fn an_unlisted_cryptographic_package_is_reported() {
    let cargo = "name = \"ring\"\nname = \"rustls-pki-types\"\nname = \"serde\"\n";
    let pnpm = "packages:\n\n  '@noble/hashes@2.0.0':\n\n  vite@8.3.8:\n";
    assert_eq!(
        unlisted(&cargo_packages(cargo), ""),
        ["ring", "rustls-pki-types"]
    );
    assert_eq!(unlisted(&pnpm_packages(pnpm), ""), ["@noble/hashes"]);
    let manifest = "[package]\nname = \"x\"\n[dev-dependencies]\nsha2 = \"0.11\"\n";
    assert_eq!(manifest_dependencies(manifest), ["sha2"]);
    assert_eq!(
        unlisted(&cargo_packages(cargo), "\n| `ring` | why | what |"),
        ["rustls-pki-types"]
    );
}
