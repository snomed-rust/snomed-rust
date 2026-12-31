//! Repository rules the compiler cannot see: actions pinned by commit hash
//! (`spec/dependabot/index.md` rule 3), a license in every published crate
//! (`spec/licenses/index.md` rule 5), seeds for every fuzz target
//! (`spec/rust-fuzz.md` rule 1), and Debian APT packages, winget manifests,
//! and a Homebrew formula that match the release archives
//! (`spec/release-binaries/index.md` rules 8, 9, and 10).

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

#[cfg(unix)]
#[test]
fn chocolatey_package_names_the_release_archives() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let workflow = fs::read_to_string(root.join(".github/workflows/release.yml")).unwrap();
    let out = std::env::temp_dir().join(format!("snomed-choco-{}", std::process::id()));
    fs::create_dir_all(&out).unwrap();
    let sums = out.join("SHA256SUMS");
    let write = |lines: &str| {
        fs::write(&sums, lines).unwrap();
        Command::new(root.join("packaging/chocolatey/write-package"))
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
    let pkg_dir = out.join("snomed");

    let missing = write(&line(&archives[0]));
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("aarch64-pc-windows-msvc.zip"));
    assert!(
        !pkg_dir.exists(),
        "wrote Chocolatey package without a checksum"
    );

    let written = write(&archives.iter().map(line).collect::<String>());
    assert!(written.status.success(), "{written:?}");
    let nuspec = fs::read_to_string(pkg_dir.join("snomed.nuspec")).unwrap();
    assert!(nuspec.contains("<id>snomed</id>"));
    assert!(nuspec.contains("<version>1.2.3</version>"));
    assert!(nuspec.contains("SNOMED®"));
    let install_ps1 = fs::read_to_string(pkg_dir.join("tools/chocolateyinstall.ps1")).unwrap();
    let uninstall_ps1 = fs::read_to_string(pkg_dir.join("tools/chocolateyuninstall.ps1")).unwrap();
    let verification = fs::read_to_string(pkg_dir.join("tools/VERIFICATION.txt")).unwrap();
    assert!(uninstall_ps1.contains("snomed-*"));
    for (target, sum) in &archives {
        assert!(workflow.contains(&format!("target: {target},")), "{target}");
        let url = format!("/releases/download/v1.2.3/snomed-1.2.3-{target}.zip");
        assert!(install_ps1.contains(&url), "{install_ps1}");
        assert!(install_ps1.contains(sum), "{install_ps1}");
        assert!(verification.contains(&url), "{verification}");
        assert!(verification.contains(sum), "{verification}");
    }
    fs::remove_dir_all(&out).unwrap();
}

#[cfg(unix)]
#[test]
fn scoop_manifest_names_the_release_archives() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let workflow = fs::read_to_string(root.join(".github/workflows/release.yml")).unwrap();
    let out = std::env::temp_dir().join(format!("snomed-scoop-{}", std::process::id()));
    fs::create_dir_all(&out).unwrap();
    let sums = out.join("SHA256SUMS");
    let write = |lines: &str| {
        fs::write(&sums, lines).unwrap();
        Command::new(root.join("packaging/scoop/write-manifest"))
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
    let manifest_path = out.join("bucket/snomed.json");

    let missing = write(&line(&archives[0]));
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("aarch64-pc-windows-msvc.zip"));
    assert!(
        !manifest_path.exists(),
        "wrote Scoop manifest without a checksum"
    );

    let written = write(&archives.iter().map(line).collect::<String>());
    assert!(written.status.success(), "{written:?}");
    let manifest = fs::read_to_string(&manifest_path).unwrap();
    assert!(manifest.contains(r#""version": "1.2.3""#));
    assert!(manifest.contains(r#""bin": "snomed.exe""#));
    assert!(manifest.contains("SNOMED®"));
    for (target, sum) in &archives {
        assert!(workflow.contains(&format!("target: {target},")), "{target}");
        let url = format!("/releases/download/v1.2.3/snomed-1.2.3-{target}.zip");
        let extract_dir = format!(r#""extract_dir": "snomed-1.2.3-{target}""#);
        assert!(manifest.contains(&url), "{manifest}");
        assert!(manifest.contains(sum), "{manifest}");
        assert!(manifest.contains(&extract_dir), "{manifest}");
    }
    let json_check = Command::new("python3")
        .args(["-m", "json.tool"])
        .arg(&manifest_path)
        .output()
        .unwrap();
    assert!(json_check.status.success(), "invalid JSON: {json_check:?}");
    fs::remove_dir_all(&out).unwrap();
}

/// The standard output of a command that must succeed.
#[cfg(unix)]
#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn run(command: &mut std::process::Command) -> String {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[cfg(unix)]
#[test]
fn homebrew_bottles_hold_the_release_binaries() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let work = std::env::temp_dir().join(format!("snomed-homebrew-{}", std::process::id()));
    let dist = work.join("dist");
    let out = work.join("out");
    let bottles = [
        ("arm64_big_sur", "aarch64-apple-darwin"),
        ("big_sur", "x86_64-apple-darwin"),
        ("arm64_linux", "aarch64-unknown-linux-musl"),
        ("x86_64_linux", "x86_64-unknown-linux-musl"),
    ];
    let mut sums = String::new();
    for (_, target) in bottles {
        let name = format!("snomed-1.2.3-{target}");
        fs::create_dir_all(dist.join(&name)).unwrap();
        fs::write(dist.join(&name).join("snomed"), target).unwrap();
        fs::write(dist.join(&name).join("LICENSE.md"), "license").unwrap();
        let archive = format!("{name}.tar.gz");
        run(Command::new("tar")
            .current_dir(&dist)
            .args(["-czf", &archive, &name]));
        sums += &run(Command::new("shasum")
            .current_dir(&dist)
            .args(["-a", "256", &archive]));
    }
    let write = || {
        Command::new(root.join("packaging/homebrew/write-formula"))
            .arg("1.2.3")
            .args([&dist, &out])
            .output()
            .unwrap()
    };

    // The last archive is not the published one.
    let last = sums.trim_end().rfind('\n').unwrap();
    let wrong = format!(
        "{}\n{}  snomed-1.2.3-x86_64-unknown-linux-musl.tar.gz\n",
        sums.get(..last).unwrap(),
        "0".repeat(64)
    );
    fs::write(dist.join("SHA256SUMS"), wrong).unwrap();
    let refused = write();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("does not match"));
    assert!(!out.exists(), "wrote a formula for an unpublished archive");

    fs::write(dist.join("SHA256SUMS"), &sums).unwrap();
    let written = write();
    assert!(written.status.success(), "{written:?}");
    let formula = fs::read_to_string(out.join("snomed.rb")).unwrap();
    assert!(formula.contains("/homebrew-tap/releases/download/snomed-1.2.3\""));
    for (tag, target) in bottles {
        assert!(formula.contains(&format!("/v1.2.3/snomed-1.2.3-{target}.tar.gz\"")));
        let bottle = out.join(format!("bottles/snomed-1.2.3.{tag}.bottle.tar.gz"));
        let sum = run(Command::new("shasum").args(["-a", "256"]).arg(&bottle));
        let sum = sum.split_whitespace().next().unwrap();
        let named = formula
            .lines()
            .any(|line| line.contains(&format!(" {tag}: ")) && line.contains(sum));
        assert!(named, "{tag}: {formula}");
        let binary = run(Command::new("tar")
            .arg("-xzOf")
            .arg(&bottle)
            .arg("snomed/1.2.3/bin/snomed"));
        assert_eq!(binary, target);
        let files = run(Command::new("tar").arg("-tzf").arg(&bottle));
        assert!(files.contains("snomed/1.2.3/.brew/snomed.rb\n"), "{files}");
        assert!(files.contains("snomed/1.2.3/LICENSE.md\n"), "{files}");
        assert!(!files.contains("/._"), "{files}");
    }
    assert!(!write().status.success(), "replaced existing bottles");
    fs::remove_dir_all(&work).unwrap();
}

#[cfg(unix)]
#[test]
fn debian_apt_repo_holds_the_release_binaries_and_keyring() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let script = root.join("packaging/debian/write-apt-repo");
    let selftest = Command::new(&script).arg("--self-test").output().unwrap();
    assert!(
        selftest.status.success(),
        "write-apt-repo --self-test failed: stdout={} stderr={}",
        String::from_utf8_lossy(&selftest.stdout),
        String::from_utf8_lossy(&selftest.stderr)
    );

    let work = std::env::temp_dir().join(format!("snomed-debian-apt-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    let dist = work.join("dist");
    let out = work.join("out");

    // Minimal valid 64-bit little-endian static ELF executable header (no PT_INTERP).
    let make_elf = |e_machine: u16| -> Vec<u8> {
        let mut buf = Vec::with_capacity(120);
        buf.extend_from_slice(b"\x7fELF\x02\x01\x01");
        buf.resize(16, 0);
        buf.extend_from_slice(&2_u16.to_le_bytes()); // ET_EXEC
        buf.extend_from_slice(&e_machine.to_le_bytes());
        buf.extend_from_slice(&1_u32.to_le_bytes()); // EV_CURRENT
        buf.extend_from_slice(&0x40_0000_u64.to_le_bytes()); // e_entry
        buf.extend_from_slice(&64_u64.to_le_bytes()); // e_phoff
        buf.extend_from_slice(&0_u64.to_le_bytes()); // e_shoff
        buf.extend_from_slice(&0_u32.to_le_bytes()); // e_flags
        buf.extend_from_slice(&64_u16.to_le_bytes()); // e_ehsize
        buf.extend_from_slice(&56_u16.to_le_bytes()); // e_phentsize
        buf.extend_from_slice(&1_u16.to_le_bytes()); // e_phnum
        buf.extend_from_slice(&0_u16.to_le_bytes()); // e_shentsize
        buf.extend_from_slice(&0_u16.to_le_bytes()); // e_shnum
        buf.extend_from_slice(&0_u16.to_le_bytes()); // e_shstrndx
                                                     // PT_LOAD program header (p_type = 1)
        buf.extend_from_slice(&1_u32.to_le_bytes());
        buf.extend_from_slice(&5_u32.to_le_bytes()); // PF_R | PF_X
        buf.extend_from_slice(&0_u64.to_le_bytes());
        buf.extend_from_slice(&0x40_0000_u64.to_le_bytes());
        buf.extend_from_slice(&0x40_0000_u64.to_le_bytes());
        buf.extend_from_slice(&120_u64.to_le_bytes());
        buf.extend_from_slice(&120_u64.to_le_bytes());
        buf.extend_from_slice(&0x1000_u64.to_le_bytes());
        buf
    };

    let targets = [
        ("amd64", "x86_64-unknown-linux-musl", 62_u16),
        ("arm64", "aarch64-unknown-linux-musl", 183_u16),
    ];
    let mut sums = String::new();
    for (_, target, machine) in targets {
        let name = format!("snomed-1.2.3-{target}");
        let pkg_dir = dist.join(&name);
        fs::create_dir_all(pkg_dir.join("LICENSES")).unwrap();
        fs::create_dir_all(pkg_dir.join("THIRD-PARTY")).unwrap();
        fs::write(pkg_dir.join("snomed"), make_elf(machine)).unwrap();
        fs::write(pkg_dir.join("README.md"), "# snomed\n").unwrap();
        fs::write(pkg_dir.join("LICENSE.md"), "license\n").unwrap();
        fs::write(pkg_dir.join("LICENSES/MIT.txt"), "MIT\n").unwrap();
        fs::write(pkg_dir.join("THIRD-PARTY/clap.txt"), "clap\n").unwrap();
        let archive = format!("{name}.tar.gz");
        run(Command::new("tar")
            .current_dir(&dist)
            .args(["-czf", &archive, &name]));
        sums += &run(Command::new("shasum")
            .current_dir(&dist)
            .args(["-a", "256", &archive]));
    }

    let write = || {
        Command::new(&script)
            .args(["1.2.3"])
            .args([&dist, &out])
            .args(["--unsigned", "--date", "1700000000"])
            .output()
            .unwrap()
    };

    // Tampered checksum must fail without creating the output directory.
    let last = sums.trim_end().rfind('\n').unwrap();
    let wrong = format!(
        "{}\n{}  snomed-1.2.3-aarch64-unknown-linux-musl.tar.gz\n",
        sums.get(..last).unwrap(),
        "0".repeat(64)
    );
    fs::write(dist.join("SHA256SUMS"), wrong).unwrap();
    let refused = write();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("does not match"));
    assert!(!out.exists(), "wrote APT repo for an unpublished archive");

    // Valid checksums build the repo, pool packages, and matching keyring.
    fs::write(dist.join("SHA256SUMS"), &sums).unwrap();
    let written = write();
    assert!(
        written.status.success(),
        "write-apt-repo failed: {}",
        String::from_utf8_lossy(&written.stderr)
    );
    for (arch, _, _) in targets {
        let deb = out.join(format!("pool/main/s/snomed/snomed_1.2.3_{arch}.deb"));
        assert!(deb.is_file(), "missing {}", deb.display());
        let packages =
            fs::read_to_string(out.join(format!("dists/stable/main/binary-{arch}/Packages")))
                .unwrap();
        assert!(packages.contains("Package: snomed\n"), "{packages}");
        assert!(packages.contains("Version: 1.2.3\n"), "{packages}");
        assert!(
            packages.contains(&format!("Architecture: {arch}\n")),
            "{packages}"
        );
        assert!(
            packages.contains(&format!(
                "Filename: pool/main/s/snomed/snomed_1.2.3_{arch}.deb\n"
            )),
            "{packages}"
        );
    }
    let release = fs::read_to_string(out.join("dists/stable/Release")).unwrap();
    assert!(release.contains("Acquire-By-Hash: yes\n"), "{release}");
    assert!(
        release.contains("Architectures: amd64 arm64\n"),
        "{release}"
    );
    let expected_asc =
        fs::read_to_string(root.join("packaging/debian/snomed-rust-archive-keyring.asc")).unwrap();
    let actual_asc = fs::read_to_string(out.join("snomed-rust-archive-keyring.asc")).unwrap();
    assert_eq!(actual_asc, expected_asc);
    assert!(out.join("snomed-rust-archive-keyring.gpg").is_file());
    assert!(out.join("snomed-rust.sources").is_file());

    // Refuses replacing an existing version.
    assert!(!write().status.success(), "replaced existing .deb");
    fs::remove_dir_all(&work).unwrap();
}

#[test]
fn containerfile_is_digest_pinned_scratch_non_root_and_independent() {
    let Some(root) = root() else { return };
    assert!(
        !root.join("Dockerfile").exists(),
        "use Containerfile, not Dockerfile (spec/containerization-with-podman)"
    );
    assert!(
        root.join(".containerignore").is_file(),
        ".containerignore is missing"
    );
    let text = fs::read_to_string(root.join("Containerfile")).unwrap();
    let mut from_stages: Vec<&str> = Vec::new();
    let mut user_line: Option<&str> = None;
    let mut entrypoint_line: Option<&str> = None;
    let mut has_expose = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("FROM ") {
            let image = rest.split_whitespace().next().unwrap_or("");
            from_stages.push(image);
            if image != "scratch" && !image.starts_with("${") {
                let (registry, _) = image.split_once('/').expect("fully qualified image");
                assert!(registry.contains('.'), "unqualified base image: {image}");
                assert!(
                    !registry.ends_with("docker.io")
                        && !registry.ends_with("gcr.io")
                        && !registry.ends_with("pkg.dev"),
                    "forbidden Docker/Google base image: {image}"
                );
                let (_, digest) = image
                    .split_once("@sha256:")
                    .expect("external FROM must be pinned by @sha256:<64 hex>");
                assert_eq!(digest.len(), 64_usize, "bad sha256 digest in {image}");
                assert!(
                    digest.bytes().all(|b| b.is_ascii_hexdigit()),
                    "non-hex digest in {image}"
                );
            }
        } else if let Some(rest) = line.strip_prefix("USER ") {
            user_line = Some(rest.trim());
        } else if let Some(rest) = line.strip_prefix("ENTRYPOINT ") {
            entrypoint_line = Some(rest.trim());
        } else if line.starts_with("EXPOSE ") {
            has_expose = true;
        }
    }
    assert_eq!(
        from_stages.last().copied(),
        Some("scratch"),
        "final stage must be FROM scratch"
    );
    let user = user_line.expect("Containerfile must set non-root numeric USER uid:gid");
    let (uid, gid) = user.split_once(':').expect("USER must be uid:gid");
    let uid_num: u32 = uid.parse().expect("USER uid must be numeric");
    let gid_num: u32 = gid.parse().expect("USER gid must be numeric");
    assert!(uid_num > 0_u32 && gid_num > 0_u32, "USER must be non-root");
    assert_eq!(
        entrypoint_line,
        Some("[\"/usr/bin/snomed\"]"),
        "ENTRYPOINT must be executable JSON-array form"
    );
    assert!(!has_expose, "CLI image must not expose ports");
}

// spec/ai-release-authority/index.md section 5: nothing is published for a commit
// that the CI workflow has not passed.
#[cfg(unix)]
#[test]
fn release_ci_check_self_test_passes() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let output = Command::new(root.join("bin/check-release-ci"))
        .arg("--self-test")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "check-release-ci --self-test failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn release_authority_requires_the_ci_check_before_publishing() {
    let Some(root) = root() else { return };
    let text = fs::read_to_string(root.join("spec/ai-release-authority/index.md")).unwrap();
    let (_, rest) = text.split_once("\n## §5. Execute\n").unwrap();
    let section = rest.split("\n## ").next().unwrap();
    let check = section
        .find("bin/check-release-ci")
        .expect("section 5 must require bin/check-release-ci");
    let publish = section.find("cargo publish").unwrap();
    assert!(
        check < publish,
        "the CI check comes after the first publish"
    );
}

/// The lines of one job in `ci.yml`, joined back into one string.
#[expect(clippy::expect_used, reason = "RCA-EXC-5: integration test helper")]
fn ci_job(workflow: &str, job: &str) -> String {
    let (_, rest) = workflow
        .split_once(&format!("\n  {job}:\n"))
        .expect("job in .github/workflows/ci.yml");
    rest.lines()
        .take_while(|line| line.is_empty() || line.starts_with("    "))
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

// spec/10: the upstream examples are checked by an ignored test, which only
// a step that checks them out can run.
#[test]
fn ci_runs_the_official_ecl_examples_at_the_pinned_revision() {
    let Some(root) = root() else { return };
    let workflow = fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    let source = fs::read_to_string(root.join("snomed/tests/ecl/official_examples.rs")).unwrap();
    let revision = quoted_value(&source.replace(';', ""), "const REVISION: &str = ")
        .unwrap()
        .to_string();
    let job = ci_job(&workflow, "test");
    for needed in [
        "repository: IHTSDO/snomed-expression-constraint-language".to_string(),
        format!("ref: {revision}"),
        "path: ecl-grammar".to_string(),
        "ECL_GRAMMAR: ${{ github.workspace }}/ecl-grammar".to_string(),
        "cargo test -p snomed --test main -- --ignored official_ecl".to_string(),
    ] {
        assert!(job.contains(&needed), "the test job lacks `{needed}`");
    }
}

// spec/rust-coverage.md rule 6: code behind an opt-in feature is gated too.
#[test]
fn ci_gates_cover_the_regex_feature() {
    let Some(root) = root() else { return };
    let workflow = fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    let coverage = ci_job(&workflow, "coverage");
    for needed in [
        "--features snomed-ecl/regex --output-path coverage-regex.json",
        "bin/check-production-coverage coverage.json",
        "bin/check-production-coverage coverage-regex.json",
    ] {
        assert!(
            coverage.contains(needed),
            "the coverage job lacks `{needed}`"
        );
    }
    let msrv = ci_job(&workflow, "msrv");
    let check = "cargo check --all-targets --workspace --features snomed-ecl/regex";
    assert!(msrv.contains(check), "the msrv job lacks `{check}`");
}

#[cfg(unix)]
#[test]
fn local_ci_exercises_the_regex_feature() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let plan = run(Command::new(root.join("bin/ci-local"))
        .args(["--smoke", "--list"])
        .env("CARGO_NEXTEST", "0"));
    for needed in [
        "cargo clippy -p snomed-ecl --all-targets --features regex",
        "cargo test --lib -p snomed-ecl --features regex",
    ] {
        assert!(plan.contains(needed), "ci-local lacks `{needed}`: {plan}");
    }
}

// SECURITY.md: only the newest version is supported, so its table names the
// minor version the workspace is on.
#[test]
fn security_policy_supports_the_current_minor_version() {
    let Some(root) = root() else { return };
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let policy = fs::read_to_string(root.join("SECURITY.md")).unwrap();
    let version = quoted_value(&manifest, "version = ").unwrap();
    let (minor, _) = version.rsplit_once('.').unwrap();
    let rows: Vec<&str> = policy
        .split_once("\n| Version | Supported |\n")
        .map(|(_, rest)| {
            rest.lines()
                .take_while(|line| line.starts_with('|'))
                .collect()
        })
        .unwrap();
    assert_eq!(
        rows,
        [
            "|---|---|".to_string(),
            format!("| {minor}.x | yes |"),
            format!("| < {minor} | no |"),
        ],
        "SECURITY.md's supported versions drift from Cargo.toml {version}"
    );
}

#[test]
fn every_fuzz_target_is_a_bin() {
    let Some(root) = root() else { return };
    let manifest = fs::read_to_string(root.join("fuzz/Cargo.toml")).unwrap();
    let bins: Vec<(Option<&str>, Option<&str>)> = manifest
        .split("\n[")
        .filter(|table| table.starts_with("[bin]]"))
        .map(|table| {
            (
                quoted_value(table, "name = "),
                quoted_value(table, "path = "),
            )
        })
        .collect();
    let mut targets = entries(&root.join("fuzz/fuzz_targets"));
    targets.sort();
    for target in &targets {
        let name = target.file_stem().unwrap().to_str().unwrap();
        let path = format!("fuzz_targets/{name}.rs");
        assert!(
            bins.contains(&(Some(name), Some(&path))),
            "fuzz/Cargo.toml has no [[bin]] for {path}"
        );
    }
    assert_eq!(bins.len(), targets.len(), "a [[bin]] without a target file");
}

#[test]
fn weekly_audit_checks_container_inputs() {
    let Some(root) = root() else { return };
    let text = fs::read_to_string(root.join(".github/workflows/audit.yml")).unwrap();
    assert!(!text.contains("contents: write"));
    for step in [
        "schedule:",
        "bin/container-base-digest --update",
        "git diff -- Containerfile > fedora.patch",
        "path: fedora.patch",
        "GITHUB_STEP_SUMMARY",
        "bin/container-rescan",
    ] {
        assert!(text.contains(step), "missing weekly step {step}");
    }
}

#[cfg(unix)]
#[test]
fn container_scan_and_release_self_tests_pass() {
    use std::process::Command;

    let Some(root) = root() else { return };
    for script in [
        "bin/container-scan",
        "bin/container-release",
        "bin/check-dist",
    ] {
        let output = Command::new(root.join(script))
            .arg("--self-test")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{script} --self-test failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[cfg(unix)]
#[test]
fn cargo_dist_configuration_is_valid() {
    use std::process::Command;

    let Some(root) = root() else { return };
    let output = Command::new(root.join("bin/check-dist")).output().unwrap();
    assert!(
        output.status.success(),
        "bin/check-dist failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn quoted_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let value = line.trim().strip_prefix(key)?;
        value.strip_prefix('"')?.strip_suffix('"')
    })
}

// spec/tests/optimizations, "Hosted CI timings". A fallback must stay
// within one job and compiler pin, even when the manifests change.
#[test]
fn timed_jobs_isolate_cargo_caches_and_skip_them_on_cold_runs() {
    let Some(root) = root() else { return };
    let workflow = fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    assert!(workflow.contains("\n  workflow_dispatch:\n    inputs:\n      cold_cache:\n"));
    let cleanup = "if: steps.cache.outcome == 'success' && steps.cache.outputs.cache-hit != 'true'";
    let stable = "${{ hashFiles('rust-toolchain.toml') }}-";
    for (job, compiler) in [
        ("test", stable),
        ("msrv", "${{ env.RUSTUP_TOOLCHAIN }}-"),
        ("bench", stable),
        ("fuzz", ""),
    ] {
        let (_, rest) = workflow.split_once(&format!("\n  {job}:\n")).unwrap();
        let job_lines: Vec<_> = rest
            .lines()
            .take_while(|line| line.is_empty() || line.starts_with("    "))
            .collect();
        let step = |name: &str| {
            job_lines
                .split(|line| line.starts_with("      - "))
                .find(|step| step.iter().any(|line| line.contains(name)))
                .expect("cache or cleanup step in timed job")
        };
        let cache = step("id: cache");
        let prefix = format!("{}-cargo-{job}-{compiler}", "${{ runner.os }}");
        let field = |name: &str| {
            cache
                .iter()
                .find_map(|line| line.trim().strip_prefix(name))
                .unwrap()
        };
        let key = field("key: ");
        assert!(
            key.strip_prefix(&prefix)
                .is_some_and(|suffix| suffix.starts_with("${{ hashFiles(")),
            "{job} cache key: {key}"
        );
        assert_eq!(field("restore-keys: "), prefix, "{job} restore prefix");
        assert!(
            cache
                .iter()
                .any(|line| line.trim() == "if: ${{ !inputs.cold_cache }}"),
            "{job} must skip its cache on cold runs"
        );
        assert!(
            step("clean --workspace")
                .iter()
                .any(|line| line.trim() == cleanup),
            "{job} must skip cache cleanup on cold runs and exact hits"
        );
    }
}

#[test]
fn toolchain_and_msrv_pins_stay_synchronized() {
    let Some(root) = root() else { return };

    let workspace_toml = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let benches_toml = fs::read_to_string(root.join("benches/Cargo.toml")).unwrap();
    let ci_yml = fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    let toolchain_toml = fs::read_to_string(root.join("rust-toolchain.toml")).unwrap();
    let containerfile = fs::read_to_string(root.join("Containerfile")).unwrap();

    let workspace_msrv = quoted_value(&workspace_toml, "rust-version = ").unwrap();
    let benches_msrv = quoted_value(&benches_toml, "rust-version = ").unwrap();
    assert_eq!(
        benches_msrv, workspace_msrv,
        "benches/Cargo.toml MSRV drift"
    );

    let msrv_block = ci_yml
        .split_once("\n  msrv:\n")
        .and_then(|(_, rest)| rest.split_once("\n  fuzz:\n"))
        .map(|(block, _)| block)
        .expect("msrv job block in .github/workflows/ci.yml");
    let ci_env_msrv = quoted_value(msrv_block, "RUSTUP_TOOLCHAIN: ").unwrap();
    let ci_toolchain_msrv = quoted_value(msrv_block, "toolchain: ").unwrap();
    assert_eq!(ci_env_msrv, workspace_msrv, "ci.yml RUSTUP_TOOLCHAIN drift");
    assert_eq!(ci_toolchain_msrv, workspace_msrv, "ci.yml toolchain drift");

    let pinned_rust = quoted_value(&toolchain_toml, "channel = ").unwrap();
    let minor = |version: &str| version.split('.').nth(1).unwrap().parse::<u32>().unwrap();
    assert_eq!(
        minor(pinned_rust).checked_sub(2),
        Some(minor(workspace_msrv))
    );
    let container_rust = containerfile
        .lines()
        .find_map(|line| line.trim().strip_prefix("ARG RUST_VERSION="))
        .expect("ARG RUST_VERSION in Containerfile");
    assert_eq!(
        container_rust, pinned_rust,
        "Containerfile RUST_VERSION drift vs rust-toolchain.toml"
    );

    let workspace_version = quoted_value(&workspace_toml, "version = ").unwrap();
    let container_version = containerfile
        .lines()
        .find_map(|line| line.trim().strip_prefix("ARG OCI_VERSION="))
        .expect("ARG OCI_VERSION in Containerfile");
    assert_eq!(
        container_version, workspace_version,
        "Containerfile OCI_VERSION drift vs Cargo.toml"
    );
}
