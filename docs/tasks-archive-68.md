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

- [x] Refresh the Fedora 45 multi-architecture pin, local Cargo resolutions,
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
      test exact smoke results, and verify host blocks and cleanup.
- [x] P1 (9–10). Check the coverage inventory and require full CI tools.
- [x] P1 (11–12). Report malformed export names and qualify benchmark ratios.
- [x] P2. Expire exceptions on the stated date, load quick-start edges,
      correct generator counts and options, cap refset trials, stream stdout,
      validate benchmark inputs, and correct the release inventory.

### Production readiness audit follow-ups (2026-11-26)

- [x] **Exact coverage gate restored.** CI's exact-coverage job was already
      red at `043e3c0` (17 regions: unreachable `?` branches from the
      checked-arithmetic work, the module-dependency `validate` output, an
      error `Display`). Covered by tests or removed by restructuring
      (`semantic_tag` splits instead of index arithmetic; NNF numbering is
      injectable). 100.00% regions/functions/lines, 644 tests.

Assessed from the external audit at `043e3c0` (since deleted). All six
findings were source-verified; each is a real defect.

- [x] **ECL numeric comparison loses precision.** (Done.) `numeric_matches`
      and `field_numeric_matches` (`snomed-ecl/src/eval.rs`) parsed both
      sides as `f64`, so `#9007199254740993 = #9007199254740992` held and
      `>` failed. Now an exact digit-wise `compare_decimal` (sign, leading
      and trailing zeros normalized; non-grammar spellings never match).
      spec/10-ecl-refinements.md "Concrete value comparisons" updated.
- [x] **Classifier drops required premises (unsound).** (Done: interned
      opaque atoms on both sides; spec/13 updated.) `normalize.rs`
      drops a `DataHasValue` conjunct on the *left* of an inclusion, so
      `EquivalentClasses(:A ObjectIntersectionOf(:B DataHasValue(...)))`
      yields `B ⊑ A`. Dropping a conclusion is sound (incomplete); dropping
      a premise is not. Replace a left-side `DataHasValue` with an atom
      nothing else derives (interned per attribute + literal), at the top
      level and inside fillers. Tests: the equivalence above does not make
      `B ⊑ A`; `A ⊑ B` still holds; the construct is still reported skipped.
- [x] **NNF nondeterministic for equivalent concepts.** Two equivalent
      concepts are each other's proximal parent, so `groups_for`'s
      `in_progress` guard returns an empty set for whichever is reached
      second and caches it; which one loses inherited attributes depends on
      `HashSet` order (13/30 runs in the audit). (Done: groups are computed
      per equivalence class, cached for every member; the now-unreachable
      in-progress guard is gone; spec/14 rule 3 rewritten. The test repeats
      30 runs and checks both equivalents carry the attribute.)
- [x] **`validate` exits 0 with findings or no content.** (Done: a typed
      `ValidationFailed` carries the report; the binary prints it and exits 1.) `cmd_validate`
      returns `Ok` when issues are found, and an empty directory reports
      "no issues found (0 concepts checked)". Exit non-zero when the report
      is not clean or nothing was loaded; keep the report on stdout.
- [x] **Directory export overwrites colliding outputs.** (Done: refused
      before any write, naming both inputs.) `cmd_export_dir`
      writes `<file_stem>.ndjson`; two inputs with the same stem (e.g. the
      same file in two subdirectories) both count as exported while one
      file survives. Detect a repeated output path and fail (or skip with a
      reason) before writing; the count must equal files written.
- [x] **FHIR `$expand` of the all-refsets form emits unresolved codes.**
      (Done: spec/11 rule 6 covers the bare `refset` form.)
      `ImplicitValueSet::AllRefsets` returns `store.refset_ids()` unfiltered,
      so a refset id with no concept row is emitted with `inactive: true`.
      Extend spec/11 rule 6 to this form and drop non-concepts before
      `total` and paging.

- [x] Raised exact production region, function, and line coverage to 100% and
      raised CI. The pinned-nightly metric excludes test source while running
      all 623 tests and unions only identical source coordinates across LLVM's
      separately compiled unit/integration objects. Raw duplicate-object
      summary: 99.60%/100.00%/99.84%; exact source coverage: 100% throughout.
