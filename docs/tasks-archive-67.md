# Tasks archive 67 — releases 0.67.0 and 0.67.1 and container packaging

Archived from `tasks.md` on 2026-12-27 and 2026-12-28 for the 40 KB budget. Relative
links have been adjusted.

### Release 0.67.1 (2026-12-26)

- [x] Prepare maintenance and containerization release 0.67.1 (no Rust API
      changes): update version metadata, docs, and website install and FAQ
      entries for rootless Podman OCI containers.
- [x] All 13 CI jobs passed on `859fa51` (run `51944488983`). Signed `v0.67.1`
      and pushed to GitHub, GitLab, and Codefloe. Published all ten crates at
      `0.67.1` on crates.io (with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`
      after `snomed-core`); verified all ten sparse-index checksums and
      `.cargo_vcs_info.json` commit `859fa51`. Verified all 19 GitHub Release
      assets (`release.yml` run `51947483099`: 6 binary archives, 2 `.oci.tar`
      OCI images, SBOMs, SLSA provenance, `.verify.json`, `.digest`, and
      `SHA256SUMS`) and all 8 build provenance attestations. Uploaded four
      Homebrew bottles, updated `snomed-rust/homebrew-tap` at `ba09789`, and
      verified `brew install snomed-rust/tap/snomed` pours `0.67.1` in
      `ghcr.io/homebrew/brew`. Deployed website at `65bf429` (Pages run
      `51947559142`) and verified live HTML, JSON-LD, `llms.*`, and release
      links. Validated winget manifests on `windows-2022` and `windows-11-arm`
      (`winget.yml` run `51986645054`) and submitted
      [winget-pkgs 518233](https://github.com/microsoft/winget-pkgs/pull/518233).

### Containerization with Podman (2026-12-25)

- [x] Registered [`spec/containerization-with-podman/`](../spec/containerization-with-podman/index.md)
      (`README.md -> index.md` symlink and `spec/README.md` table entry).
- [x] Added root `Containerfile` (pinned Fedora 45 multi-arch OCI digest,
      static musl build with `cargo-auditable 0.7.8`, `strip --strip-debug`
      preserving `.dep-v0`, `readelf` linkage/metadata checks, minimal
      `FROM scratch` runtime as `USER 65532:65532` with exec-form
      `ENTRYPOINT ["/usr/bin/snomed"]`) and `.containerignore`.
- [x] Added `packaging/container/` (`registries-independent.conf`,
      `registries-offline.conf`, `vulnerability-exceptions.json`, `cache/`,
      `README.md`) and `bin/` scripts (`install-trivy`, `container-build`,
      `container-run`, `container-scan`, `container-release`,
      `container-verify-release`, `container-publish`, `container-verify`,
      `container-test-independence`).
- [x] Wired `bin/ci-changes`, `bin/test-ci-local`, `Makefile`,
      `.github/dependabot.yml` (`package-ecosystem: "docker"`), CI
      (`container` and `container-transfer` matrix jobs), `release.yml`,
      `audit.yml` (`container-rescan`), and `snomed/tests/workflows/mod.rs`.
- [x] Documented supply-chain inventory, `mmdebstrap` alternative, privilege
      limits, zot publishing/restore, and independence testing in
      [`docs/containers.md`](containers.md); updated packaging, root,
      skill, `llms.*`, and `plan.md` docs.
- [x] Verified end-to-end `bin/container-test-independence` (2026-12-26,
      `linux/arm64` via rootless Podman + Trivy `0.77.0` with PID-scoped
      `-indep-$$` tag): `FROM scratch` image `3,258,232` bytes
      (`sha256:92b378960b77d2f2cc7d4fab3e348683d4ed22a68433c3477c949907ad144eae`,
      archive SHA-256 `10b5f74384bd02597333bc73b9d6dd135923e3d9bc1b3f67cd485df81c2fd7e8`),
      0 `Containerfile` misconfigurations, 12 Rust packages enumerated from
      `.dep-v0` (including `snomed-cli` and `clap`), 0 active exceptions,
      offline `--no-cache --network=none` rebuild + `--offline-scan` passed,
      detached OpenSSH Ed25519 signature + provenance verification passed after
      destroying the private key, and hardened `bin/container-run` smoke tests
      passed. Skipped on macOS `podman-remote`: client-side registry block test
      and `--block-hosts` `/etc/hosts` sinkhole (enabled on Linux CI).
- [x] Hardening fixes (2026-12-26): excluded `packaging/container/cache`
      (plus `benches` and `fuzz`) in root `Cargo.toml` and pruned `vendor` in
      `bin/make-ci-minimum-supported-rust-version` (fixing `SC2337` too); gated
      `Containerfile` Stage 2's vendored cache strictly on `CARGO_OFFLINE=1`;
      kept `.github/workflows/audit.yml`'s `container-rescan` fallback on the
      current checkout instead of detaching onto a pre-containerization tag;
      enforced exact `0.77.0` version checks and cache hits in
      `bin/install-trivy`; and cleared all `shellcheck` warnings across
      `bin/container-*`. Committed signed `174fd84`, merged to `main` as
      `f10fea2`, and pushed to GitHub, GitLab, and Codefloe (2026-12-26).
- [x] Cleanup (2026-12-25): deleted all 26 merged local git branches (`-d`,
      only `main` remains), pruned worktree metadata (`git worktree prune -v`),
      removed obsolete `random_generate` fuzz corpus/artifacts, `fuzz/target/`,
      `target/`, leftover `snomed-*` temp mutant dirs, and unused
      `[profile.mutants]` sections from `fuzz/Cargo.toml` and `benches/Cargo.toml`.

### Release 0.67.0 (2026-12-25)

- [x] Prepare the minor release for the new store and fake APIs. Link
      the website to the release and changelog using the workspace version.
- [x] All nine CI jobs passed on `4f3ebd0`. Signed `v0.67.0` and published
      all ten crates with the same per-command publish-age override as
      0.66.1. Verified every registry checksum and source commit, all six
      archive attestations and checksums, and the four Homebrew bottles.
      Updated the tap at `ee2fffa` and verified the live site links after
      the Pages deployment of `bdbb8f9`.

### Audit follow-up (2026-12-25)

- [x] [Audit of 0.66.1 and the changes through `98a0c5a`](audits/2026-12-25.md),
      including mixed role groups, release directories, ECL, local checks,
      and both coverage reports.
- [x] Preserve grouped and direct restrictions together (B1). Check
      250 mixed cases alongside the 250 original cases, inherited and
      general inclusion attributes, and all 4,096 four-node implication graphs.
- [x] Check every requested fake view recursively before writing (B2).
      Resolve snapshot UUIDs globally and report cross-type conflicts (B3).
- [x] Report export skips on stderr and name both paths on error (B4).
      Require separators after ECL word operators (B5). Key changed-mode
      passes by resolved base (B6). Reject malformed LLVM records (B7).
- [x] Deduplicate groups and reduce by strongly connected component.
      Scan all views once and index protected input files (B8).
      Compared release binaries at `69691cc` and with fixes on Apple
      Silicon. Outputs matched. Median elapsed time over 31 runs per
      build, alternating order after warm-up, includes CLI startup.

| Synthetic fixture | Before | After |
|---|---:|---:|
| `nnf` on 200 copies of a single role group | 71.28 ms | 7.45 ms |
| `nnf` on `fake --concepts 500 --seed 3` | 10.43 ms | 10.45 ms |
| Export 100 one-row Concept files from 300 across three views | 89.89 ms | 20.67 ms |

### Correctness and speed (2026-12-24)

- [x] Linear work per answer for transitive attributes (spec/13 rule 4); fewer
      comparisons in normal forms; equal results on 6,000 random axiom sets
- [x] `snomed-ecl/tests/oracle`: random ECL queries against an independent
      evaluator; it found that `: (a OR b) = x` did not parse (fixed)
