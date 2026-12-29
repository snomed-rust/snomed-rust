# Tasks archive 68 — December 2026 audit and maintenance

Archived from `tasks.md` on 2026-12-29 for the 40 KB budget.

### Agent review and maintenance (2026-12-28)

- [x] Checked the CLI release profile from `88ca520` on `origin/main`.
      The packaged manifest keeps overflow checks. The workspace profile
      notice did not fail strict Clippy or Rustdoc in run `52370272311`.
      Check both manifests in `bin/check-dist`.
- [x] Rebuilt the published 0.68.0 packages on macOS and Linux. Both
      architectures matched byte for byte. Verified the downloaded ARM64
      package before installing from the APT cache on Ubuntu 26.10.
      Preserve the preceding by-hash indexes and publish SHA-512 as well as
      SHA-256. Refuse an unsigned update over a signed suite.
- [x] Reviewed `3ab0d59` and verified the proposed Fedora 45 digest
      against the registry for both architectures. Use a patch artifact
      and job summary for weekly proposals after GitHub denied workflow
      PR creation in run `52312336463`. No repository write access needed.
- [x] Move the development and container toolchains to Rust 1.101.0 and
      MSRV to 1.99. Check the two-minor gap in the workflow test.
- [x] Reproduced a Rustdoc output collision on `target/doc/snomed`.
      Omit only the binary wrapper and verify the facade prelude and
      CLI library pages after the strict workspace documentation build.
- [x] Verified 853 workspace tests plus the opt-in pinned ECL corpus,
      exact production coverage (100% on all four metrics), Clippy on
      1.99.1 and 1.101.0, benchmark smoke, snapshot fuzzing, 69 helper
      assertions, and a rootless ARM64 build and smoke test on the new base.

### Dependencies (2026-12-27)

- [x] Refresh the Fedora 45 multi-architecture pin, local Cargo resolutions
      and website packages. TypeScript 7 checks Svelte via its content mapper.

### Review of Claude-assisted changes (2026-12-27)

- [x] Reserve and emit both case significance concepts. Test missing and
      colliding IDs in generated history (finding 2, `296c53f`).
- [x] Check Cargo's resolved dependency graph. A separate anstyle table
      on snomed-core now fails the check (`50c2c24`).
- [x] Index classifier links by role and benchmark shared and distinct
      roles (`3306045`). Test per-role target ordering.
- [x] Render CLI help on demand and reuse the command (`50c2c24`).

### Code audit (2026-12-26)

- [x] [Audit of 0.67.1 at `52901f4`](audits/2026-12-26.md), including
      published OCI artifacts, workflow logs, synthetic releases, and test gates.
- [x] P0 (finding 1, 2026-12-27). Require a validated CISA KEV catalog for
      release scans, rescans, and offline verification. Covered missing and
      invalid inputs, failed refresh, and a listed MEDIUM finding with an
      exception. Rescanned both published 0.67.1 images online and offline
      with the 2026-12-23 catalog (1,867 unique IDs).
- [x] P1 (3–4). Bind provenance to the archive. Stage a draft for local
      signing and transfer the CI trust anchor separately.
- [x] P1 (5–8). Fail on incomplete rescans, check both Fedora platforms,
      test exact smoke results and verify host blocks and cleanup.
- [x] P1 (9–10). Check the coverage inventory and require full CI tools.
- [x] P1 (11–12). Report malformed export names and qualify benchmark ratios.
- [x] P2. Expire exceptions on the stated date, load quick-start edges,
      correct generator counts and options, cap refset trials, stream stdout,
      validate benchmark inputs and correct the release inventory.
