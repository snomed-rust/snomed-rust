# Tasks

Execution checklist; phases and rationale live in `plan.md`. Keep this file
current: check items off in the same change that completes them.

Entries from before 2026-08-27 (the standing spec-citation guard through
0.10.0's documentation audit, and the whole 2026-08-26 sitting — releases
0.11.0-0.11.3, the trademark notice work, the professionalization spec, the
outreach research and root document set), plus the 2026-08-27 commit/tag
signing setup, the whole 2026-08-28 sitting (CI runner-headroom,
forge-verification, funding, Trusted Publishing, and Phase 10's
retirement), Dependabot plus release 0.12.0 (2026-08-29/30), the
2026-08-30 documentation-harmonization audit plus
`spec/llms-json-and-llms-txt/`, the 2026-08-31 sitting
(`spec/node-current-version/`, `spec/monorepo-github-pages/`, `make
github-pages`), the ECL `{{ M ... }}` member filter constraint's first
three shared-column kinds plus the AI-release-authority governance work
that followed (2026-09-01/02), releases 0.13.0/0.14.0 plus the `^R`
extension between them (2026-09-02), `memberFieldFilter`'s `mapTarget`
column plus release 0.15.0, `memberFieldFilter`'s `correlationId`
column plus release 0.16.0, the 2026-09-03 documentation-harmonization
audit, the two Claude Code skills (`snomed-skill`,
`snomed-rust-maintainer-skill`), `memberFieldFilter`'s `mapGroup`
column plus release 0.17.0 (2026-09-03), the repository restructuring
that moved every crate out of `crates/<name>/` to `<name>/`,
`memberFieldFilter`'s `mapPriority` column plus release 0.18.0
(2026-09-04), release 0.19.0, `memberFieldFilter`'s `mapRule`
column, release 0.20.0, the `ecl_parse` fuzz-caught stack overflow,
`memberFieldFilter`'s `mapAdvice` column (2026-09-04), release 0.21.0,
`memberFieldFilter`'s `mapCategoryId` column (2026-09-05), release
0.22.0, `memberFieldFilter`'s `targetComponentId` column (2026-09-05),
release 0.23.0, `memberFieldFilter`'s `valueId` column, release 0.24.0,
`memberFieldFilter`'s `owlExpression` column, release 0.25.0,
`memberFieldFilter`'s `order` column, release 0.26.0,
`memberFieldFilter`'s `targetComponentId`/`order` extending to
`OrderedAssociation`, release 0.27.0, `memberFieldFilter`'s
`mrcmRuleRefsetId` column (2026-09-06), release 0.28.0,
`memberFieldFilter`'s `attributeDescription` column (2026-09-06),
release 0.29.0, `memberFieldFilter`'s `attributeType` column
(2026-09-06), release 0.30.0, `memberFieldFilter`'s
`attributeOrder` column (2026-09-06/07), release 0.31.0,
`memberFieldFilter`'s `descriptionFormat` column (2026-09-07),
release 0.32.0, `memberFieldFilter`'s `descriptionLength` column
(2026-09-07), release 0.33.0, `memberFieldFilter`'s
`domainConstraint` column (2026-09-07), release 0.34.0,
`memberFieldFilter`'s `parentDomain` column (2026-09-07),
`memberFieldFilter`'s `proximalPrimitiveRefinement` column
(2026-09-07), the GitLab SSH outage that spanned releases
0.30.0-0.34.0 (resolved 2026-09-07), release 0.37.0,
`memberFieldFilter`'s `domainTemplateForPrecoordination` column
(2026-09-08), release 0.36.0, `memberFieldFilter`'s
`domainTemplateForPostcoordination` column (2026-09-08),
`memberFieldFilter`'s `guideURL` column, completing
`MrcmDomainRefsetMember`'s column coverage, release 0.38.0
(2026-09-08), release 0.39.0, `memberFieldFilter`'s `domainId`
column, the first on `MrcmAttributeDomainRefsetMember`, release
0.40.0, `memberFieldFilter`'s `ruleStrengthId` column, release
0.41.0, `memberFieldFilter`'s `contentTypeId` column
(2026-09-09), release 0.42.0, `memberFieldFilter`'s `grouped`
column, the first boolean-shape column (2026-09-09), release 0.43.0,
`memberFieldFilter`'s `attributeCardinality` column
(2026-09-10), release 0.44.0, `memberFieldFilter`'s
`attributeInGroupCardinality` column, completing
`MrcmAttributeDomainRefsetMember`'s column coverage, release
0.45.0, `memberFieldFilter`'s `sourceEffectiveTime` column, the time
shape's first implemented column, release 0.46.0,
`memberFieldFilter`'s `targetEffectiveTime` column, completing
`ModuleDependencyRefsetMember`'s column coverage, release 0.47.0,
`memberFieldFilter`'s `ruleStrengthId`/`contentTypeId` extending to
`MrcmAttributeRangeRefsetMember`, release 0.48.0,
`memberFieldFilter`'s `rangeConstraint` column, release 0.49.0,
`memberFieldFilter`'s `attributeRule` column, completing
`MrcmAttributeRangeRefsetMember`'s column coverage, the second
`spec/10` split (`spec/10-ecl-member-filters.md`), release 0.50.0,
`memberFieldFilter`'s `languageDialectCode` column, release 0.51.0,
`memberFieldFilter`'s `languageDialectCode` extending to
`MemberAnnotationRefsetMember`, release 0.52.0,
`memberFieldFilter`'s `typeId` column, release 0.53.0,
`memberFieldFilter`'s `value` column, completing
`ComponentAnnotationRefsetMember`'s column coverage, release 0.54.0,
`memberFieldFilter`'s `typeId` extending to
`MemberAnnotationRefsetMember`, and release 0.55.0,
live in
[`docs/tasks-archive.md`](docs/tasks-archive.md), archived verbatim through
2026-09-13 for the 40 KB budget. Search both files for earlier work.

Completed work from 2026-11-19 onward through release 0.56.0 is in
[`docs/tasks-archive-58.md`](docs/tasks-archive-58.md); the completed ECL
`memberFieldFilter` column coverage map through 0.57.0 is in
[`docs/tasks-archive-59.md`](docs/tasks-archive-59.md). Completed sections
from 2026-11-25 through release 0.59.0 are in
[`docs/tasks-archive-60.md`](docs/tasks-archive-60.md). Some later completed
sections are in [`docs/tasks-archive-61.md`](docs/tasks-archive-61.md).

## Next up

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

- [x] [Audit of 0.66.1 and the changes through `98a0c5a`](docs/audits/2026-12-25.md),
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

### Audit findings (from 2026-12-23)

From [the 2026-12-22 audit](docs/audits/2026-12-22.md), in its suggested order.

- [x] A1-A3: edition-tagged file names, the older Identifier column order and
      the US annotation header load (spec/01, spec/07-identifier-file, spec/08)
- [x] A12-A14: `ci-local --changed` fails when its classifier does; gates pick
      their toolchain with `bin/with-toolchain`; `bin/test-ci-local` needs no
      signing key and runs in CI
- [x] Restore `docs/changelog-archive.md` (0.11.1-0.35.0), emptied by
      `043e3c0`; `bin/check-docs` rejects empty documents
- [x] A4 and A17: a chain never removes an attribute whose witness leads back
      to its subject (spec/14 rule 6); `snomed-classify/tests/oracle` checks
      classification and normal forms against a slow independent reasoner
- [x] A5, A6: incomplete normal forms are marked and `$lookup` refuses them
      (spec/14 rule 8, spec/11); the command line's promises (spec/16)
- [x] A9, A10: member rows without spare capacity; repeated history rows are
      one version (spec/09)
- [x] A7: chained `{{ M }}` blocks filter the same rows (spec/10 rule 18), as
      the code already did; now specified and tested
- [x] A8: attribute concepts get IS-A parents from the attribute hierarchy
      (spec/14 rule 9)
- [x] A11: linear conjunction lookup, `!!>`/`!!<`, and duplicate removal
- [x] A18: the smaller defects, each with a test or a sentence of
      documentation
- [x] A15: CI tests macOS and Windows as well as Linux; `INSTALL.md` claims no
      more than that
- [x] A16, in the repository: actions pinned by commit hash, a release only from
      a commit that passed CI, build provenance, a weekly `cargo audit`
- [ ] A16, on GitHub (maintainer): protect `main` and `v*` tags, turn on
      secret-scanning push protection and immutable releases
- [x] A19: licenses, fuzz seeds, and documentation corrected; rules that could
      drift again are tested in `snomed/tests/workflows`

### winget package (2026-12-23)

- [x] Windows archives in the release workflow (spec/release-binaries rules 2
      and 4); `packaging/winget/write-manifests` (rule 8). CI builds the
      Windows archive on every push
- [x] Installed on Windows x86-64 and ARM by `.github/workflows/winget.yml`;
      submitted as [winget-pkgs 515268](https://github.com/microsoft/winget-pkgs/pull/515268)
- [ ] When a winget moderator has merged it, drop the not-available notes
      (`packaging/winget/README.md`)

### Release 0.64.0 (2026-12-22)

- [x] Release binaries workflow (spec/release-binaries); four archives on the
      v0.64.0 GitHub release; the Homebrew formula installs them
- [x] CI green on `4d8bb2f`; signed tag `v0.64.0`; website published; ten
      crates on crates.io, the first `snomed-fake` among them (after
      `snomed-core`, with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`, as
      before). Codeberg still returns repository-not-found.
- [x] Homebrew tap at 0.64.0; `.deb` packages built and tested (not hosted)
- [ ] Decide whether to yank `snomed-random` 0.63.0

### Facade features (2026-12-22)

- [x] One feature per crate in `snomed`, plus `cli` and `full`; CI builds each
- [ ] Decide whether to merge the logic crates into `snomed-core`

### Debian package (2026-12-21)

- [x] `packaging/debian/build-deb`; packages built for arm64 and amd64
- [ ] Decide on publishing: attach to GitHub releases, or host a signed APT
  repository (needed for a bare `apt install snomed`)

### Homebrew formula (2026-12-21)

- [x] `packaging/homebrew/snomed.rb` (first for 0.63.0); its build and test steps
  run by hand (not through `brew`)
- [x] Publish it to `snomed-rust/homebrew-tap`; add the command to INSTALL.md
- [x] Check `brew install snomed-rust/tap/snomed`, 2026-12-24: in the
  `homebrew/brew` container and in a temporary Homebrew on macOS ARM
- [x] Bottles, 2026-12-24 (`packaging/homebrew/write-formula`): without them the
  install fails on a Mac whose Command Line Tools are out of date
- [x] Point it at the first release that has `snomed fake` (0.64.0)

### Rename to `snomed-fake` and review of 0.63.0 (2026-12-21)

- [x] Renamed `snomed-random` to `snomed-fake` and `snomed random` to
      `snomed fake`, with the types, facade path, spec/15, playbook, and fuzz
      target. Entries below that predate this keep the old names.
- [x] Fixed: reserved ids from a low `first_item`, invalid `effective_time`,
      repeated CLI flags, and stale dependency, crate-count, and command text.
- [x] Enable the lints `spec/rust-checked-arithmetic` (RCA-ENF-1) lists that
      `Cargo.toml` lacked, 2026-12-23: `indexing_slicing`, `string_slice`, and
      `default_numeric_fallback`. `snomed/tests/checked_arithmetic` now compares
      the configuration with the spec.
- [x] `snomed` panicked on a closed stdout pipe (fixed in 0.65.0).
- [x] `snomed-fake` is published (0.64.0); the yank decision is above.

### Random releases and clap (2026-12-21)

- [x] `spec/15-random.md`: rules 1-8 (determinism, fictional content,
      structural validity, inferred = NNF of stated, refset text parses to
      the axioms, typed errors, no overwriting, names), each with its test.
- [x] `snomed-random` crate: `generate`, `RandomOptions`, `RandomRelease`
      (`files`, `write_snapshot`), `ReleaseFile`, `Rng`, `RandomError`;
      unit, integration (load, validate, classify, NNF equality, OWL
      round-trip), and doc tests; examples `random_release`, `random_ecl`;
      README; `agents/random-engineer.md`; `#![forbid(unsafe_code)]`.
- [x] `snomed-cli`: clap builder API (default features off), binary
      renamed to `snomed`, `random` subcommand, `UsageError`, `--version`,
      per-subcommand help; tests updated to clap's messages; cross-process
      byte-identity test for `random`; example `in_process`.
- [x] `snomed` facade re-exports `snomed_random` as `snomed::random`.
- [x] `crypto_inventory` test: library manifests have no external
      dependency, `snomed-cli` exactly `clap`, all of `Cargo.lock`
      checked against `docs/cryptography.md`.
- [x] Exact production coverage at 100% (regions, functions, lines,
      branches) with `nightly-2026-12-02`.
- [x] Docs: CLAUDE.md, AGENTS.md, README.md, `snomed-cli/README.md`,
      `agents/cli-engineer.md`, `spec/README.md`, `index.md`,
      `spec/rust-api-stability.md`, PHI.md, LICENSE.md,
      `docs/cryptography.md`, `docs/troubleshooting.md`, release-order and
      crate-count docs, skills, `llms.*`, CHANGELOG `[Unreleased]`.
- [ ] Move `benches/src/lib.rs` onto `snomed-fake`. It needs care: the
      benchmarks rely on a property chain, known attribute and refset ids,
      and match assertions (`spec/rust-bench.md` rule 2) that generated
      releases do not offer yet. The synthetic-benchmark examples in
      `snomed-store`/`snomed-classify` cannot move as things stand:
      `snomed-fake` depends on `snomed-classify` and dev-depends on
      `snomed-store`, so the reverse dev-dependency would be a publish cycle.
      Recommendation (2026-12-23): leave it. It would reset every baseline
      (`spec/rust-bench.md` rule 3), and later generator changes would alter
      what the benchmarks measure.
- [x] Run `cargo mutants` on every crate (audit advice, 2026-12-23) and test
      each gap it showed. What still survives changes no result: speed-only
      or equivalent code, and `same_file` off Unix, which only Windows runs.
- [x] `fuzz/` target `fake_generate` over arbitrary options (45 s local run
      before the rename, no findings).
- [x] Full, Snapshot, and Delta views with history (`releases`, spec/15
      rule 9).
- [x] Website: crate table (generated, `snomed-random` ordered after
      `snomed-classify`), hero copy, crate count, JSON-LD, `llms.*`;
      `pnpm run check` 0 errors, `pnpm run build` clean.
- [x] Release 0.63.0: version bump, CHANGELOG, NEWS, CITATION, INSTALL,
      SECURITY support table, skills, `spec/ai-release-authority` crate count.
- [x] Committed signed `50c2c24`, merged to `main` as `b52b396`, pushed to
      GitHub, GitLab, and Codefloe (Codeberg still returned
      repository-not-found), and observed all seven
      [CI jobs](https://github.com/snomed-rust/snomed-rust/actions/runs/50877630385)
      green on `b52b396`.
- [x] Pushed signed tag `v0.63.0` (same three mirrors), redeployed Pages via
      `make publish` (`7a1ef34`,
      [deploy](https://github.com/snomed-rust/snomed-rust.github.io/actions/runs/50879225483);
      a forced subtree push, replacing signed `774b45c`), and published all
      ten crates at 0.63.0, including the first `snomed-random`. After
      `snomed-core`, the rest used maintainer-approved
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`. The first attempt
      stopped at `snomed-random` because its dev-dependency `snomed-ecl` was
      not yet published. The order is now `snomed-ecl` before
      `snomed-random`, corrected in CHANGELOG and the maintainer skill.

### Post-0.61.0 review and GCI normal-form attributes, 15 December 2026

- [x] Reviewed recent commits (`08227bf`..`35483bd`) and fixed remaining issues:
      required `mws` separators between entries in `dialectIdSet`,
      `dialectAliasSet`, and concept-reference `acceptabilitySet` filters;
      stopped mixing acceptability tokens with concept references inside
      `acceptabilitySet` (`spec/10`); updated stale comments in `snomed-ecl`;
      fixed serial commas in `NEWS.md`, `BENCHMARKS.md`,
      `spec/lessons/ferrohealth/index.md`, and `tasks.md`; and updated the
      `benches/` summary, `plan.md` counts, and `fuzz/fuzz_targets/ecl_parse.rs`.
- [x] Implemented GCI-entailed attribute emission in `snomed-classify` (`Code
      audit, 3 December 2026` item `3 (rest)`, `spec/14` rule 7) using premise
      subsumption probes (`ConceptId::Probe` and `GciProfile`), with unit and
      `classify_axioms` fuzz assertions. Passed 719 workspace tests (plus the
      ignored opt-in corpus test), formatting, Clippy across all packages, Rust
      1.98/1.99 MSRV, benchmark smoke tests across all seven Criterion files,
      10 s fuzz smoke runs (`ecl_parse` and `classify_axioms`), `bin/check-trademarks`,
      `bin/check-docs`, and exact production coverage (100.00%: `8441/8441`
      regions, `842/842` functions, `7506/7506` lines, and `986/986` branches).
- [x] Second improvement pass (2026-12-15): preserved `OwlError::
      MaxNestingDepthExceeded` ahead of trailing lexical/SCTID errors (`spec/12`
      rule 5); removed heap allocation and string slicing from `MemberId::fmt`;
      added `#![forbid(unsafe_code)]` to the three integration-test crate roots
      plus `snomed/tests/crate_roots/` across all 41 crate roots; added
      `snomed/tests/checked_arithmetic/` enforcing `RCA-ENF-5` and `RCA-ENF-7`;
      strengthened property assertions in `sctid_parse`, `owl_parse`,
      `rf2_reader`, `store_snapshot`, `history_point_in_time`, and
      `spec/rust-fuzz.md`; synced `Cargo.toml` descriptions, crate `README.md`s,
      `agents/*.md`, `skills/*/SKILL.md`, root policy docs (`index.md`,
      `CODE_OF_CONDUCT.md`, `MAINTAINERS.md`, `SECURITY.md`, `NEWS.md`),
      `llms.{txt,json}`, and `snomed-rust.github.io/`. Passed 725 tests (1
      ignored), MSRV `1.98`/`1.99`, Criterion smoke benchmarks, 7 fuzz target
      smoke runs, website check/build, `bin/check-trademarks`, `bin/check-docs`,
      and exact production coverage (`8435/8435` regions, `842/842` functions,
      `7506/7506` lines, and `986/986` branches).

### Release 0.61.0 (2026-12-15)

- [x] Updated all nine crates and release documentation for the ECL
      and FHIR changes. The new `DescriptionFilterKind::Id` variant
      requires a minor version bump for exhaustive matches.
- [x] All seven [CI jobs](https://github.com/snomed-rust/snomed-rust/actions/runs/49438044105)
      passed on `84532ac`. Pushed signed tag `v0.61.0` to GitHub, GitLab,
      and Codefloe. [Redeployed Pages](https://github.com/snomed-rust/snomed-rust.github.io/actions/runs/49438096725)
      from the matching site tree without rewriting its history.
- [x] Published all nine crates in dependency order on 15 December.
      The first attempt stopped before any upload succeeded. Publication
      resumed at `snomed-core` after the credential issue was resolved.
      All nine crates.io checksums matched the local package archives.
- [x] Codefloe replaces the Codeberg mirror, whose repository is gone
      (2026-12-23).
- [ ] Maintainer: register the signing key and commit email on Codefloe, then
      check that its API reports commits as verified (`MAINTAINERS.md`).

### FerroTERM comparison, 8 December 2026

- [x] Reviewed a pinned FerroTERM revision and ran our parser over the
      121 official ECL 2.3 examples. The [assessment](spec/lessons/ferrohealth/index.md)
      records the 109 successes and identifies all 12 rejected cases.
- [x] Added `active` values `1` and `0` to spec/10 and the shared parser.
      Tested both operators across concept, description, and member rows.
      The parser fuzz target also checks that `grouped` stays word-only.
- [x] Checked the pinned grammar revision, example paths, and each result
      with the opt-in `official_ecl_examples` test. On 15 December, 113
      parsed and eight failed as expected. Added description `id` and
      unassigned time literals while keeping RF2 dates mandatory.
- [x] Documented and tested both refset URL forms (spec/11 rule 8).
      An active order-zero descriptor makes empty and inactive-only
      refsets discoverable. Active membership still suffices in a partial
      snapshot, and an individual expansion still needs active members.
- [ ] When a matching licensed edition and reference server are available,
      extend the rehearsal with display, subsumption, and full expansion
      comparisons. Record edition, dialect, versions, and divergence reasons.
- [x] Measured [repeated descendant queries](BENCHMARKS.md#repeated-descendant-queries)
      on 15 December using a seeded multi-parent hierarchy. Recorded build
      time, process peak RSS, query counts, and per-call intervals. Retain
      on-demand traversal pending a consumer workload.

### Test automation audit, 7 December 2026

- [x] Audited test automation on 7 December 2026 using five CI runs on
      `main` (4–5 December) and local timings. Median wait was 7 min 33 s,
      with fuzz finishing last every run; the audit estimated 4 min 01 s
      (range 3 min 42 s–4 min 05 s) with the two changes below. The audit
      file was folded into these tasks and deleted on 10 December 2026.
- [x] Reviewed recent agent commits (`2d893f4`..`416ae47`) and fixed stale
      documentation: removed the contradicting `**No percent-decoding.**`
      paragraph in `agents/fhir-engineer.md`, and updated
      `parse_member_filter_kind`'s field-count doc comment from `12` to `38` in
      `snomed-ecl/src/parser.rs`.
- [x] Excluded generated `fuzz/corpus/` and `fuzz/artifacts/` directories from
      the spec-citation walker in `snomed/tests/spec_citations/mod.rs`, and
      gated the CI `msrv`, `fuzz`, and `bench` post-build cleans on cache misses
      with each job's matching Rust toolchain.
- [x] **High: smoke-test fuzz targets several at a time**, 2026-12-24:
      `bin/fuzz-smoke` runs four at once. The step took 86 s instead of 299 s
      on the hosted runner; all 14 targets finished, most with 30-50% fewer
      executions each.
- [x] **High: reclaim disk only when a job needs it**, 2026-12-24:
      `bin/free-runner-disk`. Runners had 85 GB free and nothing was deleted.
      Fuzz took 177 s (was 495-541), stable 54 s (was 134-210), MSRV 17 s (was
      97-112), and bench 71 s (was 128-223).
- [ ] **Medium: one toolchain per job.** Install the `rust-toolchain.toml`
      pin once in the stable and bench jobs; in MSRV use the toolchain its
      setup step installed and assert `rustc`'s major.minor matches
      `Cargo.toml` `rust-version`; keep `rustc -Vv` in the logs.
- [ ] **Verify** over more runs: the times above are one run after the change
      against two before it, all with warm caches. Check a cold run too.

### Code audit, 7 December 2026

- [x] Reviewed 0.59.0 (`c0fed7b`) and recorded six findings, all fixed below
      (finding 6: the spec/14 overview named the wrong restriction as
      redundant). The audit file was deleted on 10 December 2026; it remains
      in git history at `416ae47`.
- [x] Protect every release view during directory export and detect output
      links that share a publication path (findings 1 and 3): updated
      `spec/02-release-types.md`, `snomed-cli` (`cmd_export_dir` and
      `publication_key`), and CLI integration tests so `Full`, `Snapshot`, and
      `Delta` inputs are protected and colliding resolved publication paths are
      rejected before creating directories or writing files.
- [x] Preserve a role-group restriction when property chains imply one
      another cyclically, and correct the redundancy overview (findings 2 and 6):
      updated `spec/14-necessary-normal-form.md`, `snomed-classify`
      (`reduce_by_implication`), unit tests, and
      `fuzz/fuzz_targets/classify_axioms.rs` to compute transitive implications
      and keep one representative group per mutual-implication cycle.
- [x] Distinguish unknown module versions during validation (finding 4) and
      enforce the separator between typed ECL search terms (finding 5): updated
      `spec/08-refset-files.md`, `snomed-store` (`add_module_version`,
      `add_module_versions`, `module_version`, `validate_with_module_versions`,
      `ValidationReport::unverified_module_dependencies`, and
      `examples/rehearse_release.rs`), `snomed-cli` (`validate
      --module-version`), `spec/10-ecl-filters.md`, `snomed-ecl`
      (`parse_typed_search_term_set`, parser, and eval tests),
      `fuzz/fuzz_targets/ecl_parse.rs`, and `CHANGELOG.md` (all gates green,
      exact production coverage 100% at `8295/8295` regions and `952/952`
      branches).

### Code audit, 3 December 2026 (closed)

A Codex audit of `2102319` (0.58.0). The report was assessed on 2026-12-04, turned
into these tasks, and removed. All eight findings match the current code. 1, 2,
4, and 5 were reproduced with the CLI; 3, 6, 7, and 8 were confirmed by reading
the code only, so reproduce each with a failing test first. Advised order: as
listed. 1–3 justify a patch release.

- [x] **1. High: `export` can destroy its input.** Fixed 2026-12-04: an output
      that is an input (path, symlink, or hard link) is refused, in both modes.
      Non-Unix builds do not detect a hard link; the rename keeps the content.
- [x] **2. High: a failed export replaces a good file with a prefix.** Fixed
      2026-12-04: temporary file, then rename (`spec/02`, "Exporting"). Not
      directory-wide. Not run on Windows.
- [x] **3 (first step). Report attributes that normal form drops.** Done
      2026-12-04: `SkippedConstruct::GeneralInclusionAttribute`, and `spec/14` no
      longer says this is not a gap.
- [x] **3 (rest). High for affected axioms: emit those attributes.** Fixed
      2026-12-15: premise subsumption probes (`ConceptId::Probe`) carry modeled
      ungrouped and `609096000` role-group GCI conclusions into Pass 1
      (including `NodeGraph` construction) and Pass 2 redundancy elimination
      (`spec/14` rule 7), while unmodeled GCI existential shapes keep
      reporting `SkippedConstruct::GeneralInclusionAttribute`.
- [x] **4. Medium: a symlink alias can hide a release file.** Fixed 2026-12-04:
      aliases are merged only after names are parsed and filtered, per resolved
      file, content type, and summary (`spec/02` rule 2).
- [x] **5. Medium: parentheses change ECL results on partial releases.** Fixed
      2026-12-04: an absent literal focus matches nothing, and `<op> *` is
      `<op> (*)` (`spec/10`, "Wildcard"). Changes results on partial data.
      `<op> *` is now a graph traversal, not a filter: not benchmarked.
- [x] **6. Medium: the coverage gate passes with no branch data.** Fixed
      2026-12-04, with a self-test; the gate passes at 878/878 branches.
- [x] **7. Low: ECL joins separated parts of a decimal.** Fixed 2026-12-04: no
      space or comment from `#` to the last digit. Can reject old queries.
- [x] **8. Low: equivalent fillers give order-dependent normal forms.** Fixed
      2026-12-04: own before inherited, then the smallest tuples (`spec/14`).

### Code audit, 30 November 2026 (what is left)

An Antigravity audit of `3ddb8e4` plus uncommitted work, assessed against the
current code on 2026-12-04, then removed. Its Critical, High, and most other
findings were fixed in `02fb81b`: spot checks found the fixes present and the
workspace tests pass. Not every finding was re-derived. Two of its fixes are
incomplete and are tracked above: the file-alias dedup (M4) causes finding 4 of
the 3 December audit, and the export rewrite (M13) left finding 2.

- [x] **High: ECL attribute `!=` (H12).** Decided and done 2026-12-05: the
      official per-row reading (`spec/10 rule 10`). Release it in a minor
      version, not a patch.
- [x] **Low: ECL accepts malformed input (L2).** Fixed 2026-12-04, checked
      against the official brief ABNF: `} }`, `^ R`, and a bare backslash are
      errors. `match : "x"` is valid there, so the audit was wrong about it.
- [x] **Low: a foreign `$expand` URL without `?` (L3).** Fixed 2026-12-04.
- [x] **Medium: ECL `\*` is not a literal asterisk** (found and fixed
      2026-12-04).
- [x] **Low: ECL accepts a leading zero** in a number (`#007`). Fixed
      2026-12-04.
- [ ] **Low, decision: an active concept whose only parent is inactive (M5)** is
      not in `rootless_concepts`. This follows `spec/07` rule 2 as written, which
      also says such concepts are the unreachable ones. Advice: report them
      separately rather than change what `rootless_concepts` means.
- [x] **Low: `Rf2Reader` has no line length limit (M6).** Fixed 2026-12-04:
      16 MiB, `Rf2Error::LineTooLong` (`spec/01`). Not checked against a real
      release's longest row.
- [ ] **Maintainer: review `AI_STATEMENT.md` (§13).** It is due at each minor
      release; Annex A ends at 1.4.0, 2026-09-02.
- [x] **Low: one name for the Pages remote.** 2026-12-05: `pages`, in both
      `Makefile` and `bin/make-github-pages`.
- [ ] **Maintainer: the sibling checkout `../snomed-rust.github.io`** last
      committed 2026-11-17; update or remove it with the site publishing
      decision below.

### Post-quantum cryptography (2026-12-04)

Per `spec/post-quantum-cryptography/`; record in `docs/cryptography.md`.

- [x] Inventory the uses, measure SSH and HTTPS key exchange, and add the
      unlisted-dependency test (`snomed/tests/crypto_inventory/`).
- [ ] `cargo publish` offers no hybrid group on the maintainer's Mac (system
      libcurl), while crates.io accepts one. Maintainer: try a `cargo` that links
      a TLS library with `X25519MLKEM768` and measure again, then consider
      rotating the crates.io token. Do not change publishing without measuring.
- [ ] github.com and api.github.com negotiated plain X25519. Nothing to change
      here; measure again at the yearly review (2027-12), with SSH and `cargo`.
- [ ] Revisit commit and tag signing (Ed25519) at the yearly review: check
      whether Git and the forges verify a post-quantum signature.

### Release 0.58.0 and maintenance (2026-12-03)

- [x] Commit the 2026-11-30 audit fixes (all gates green, exact coverage 100%).
- [x] Fold integration tests into one binary per crate; pin Rust 1.100.1;
      add `make test-coverage` (cargo-llvm-cov) and `make test-benchmarks`.
- [x] Raise the coverage pin to `nightly-2026-12-02` with cargo-llvm-cov 0.9.2
      (spec/rust-coverage.md rule 4).
- [x] Site: move to the `@lilydesignsystem/*` packages (the unscoped names are
      deprecated), update SvelteKit/Svelte/Vite and the deploy actions.
      TypeScript stays 6.x: `svelte-check` does not accept 7.
- [x] Enable private vulnerability reporting on the Pages repository.
- [x] Tag `v0.58.0`; publish the site (deploy green again).
- [x] **Finish publishing 0.58.0.** All nine crates are on crates.io. The
      machine's Cargo `global-min-publish-age = "2 days"` blocks each crate
      whose sibling was just published; the maintainer approved
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` for these publish
      commands.
- [x] Documentation pass, mechanical part (2026-12-05): code names and paths
      in 112 documents, tutorial output, `rust` blocks, counts and versions,
      `llms.txt`/`llms.json`.
- [x] Documentation pass, rest (2026-12-05): spec prose checked against the
      code. Stale text fixed; an OWL unknown keyword hidden by a lexical error
      and an export that replaced a dangling link fixed.
- [x] **Low: `classify` dropped an empty-intersection left side unreported.**
      (2026-12-05: `SkippedConstruct::EmptyIntersection`, also for fillers.)
- [x] **Low: unordered store iterators.** (2026-12-05: the five whole-store
      iterators and `refset_members` now ascend by id.)
- [x] **Low, check on real data:** whether `classify`/`nnf` report OWL
      Ontology refset rows as parse failures (they parse every OWL member).
      Added `constants::OWL_AXIOM_REFSET` (`733073007`) and
      `constants::OWL_ONTOLOGY_REFSET` (`762103008`), updated `spec/12-owl.md`
      and `spec/11-fhir.md`, and skipped `OWL_ONTOLOGY_REFSET` header rows in
      `snomed-cli` `classify` and `nnf` (verified on synthetic `Prefix` and
      `Ontology` header rows in `snomed-cli/tests/cli/mod.rs`, not a licensed
      release).
- [ ] Report upstream: Lily `CodeBlock` 0.13.1 indents the first line inside
      its `<pre>`. Reproduced 2026-12-05; maintainer to file the drafted issue.
- [ ] Decide how to publish the site next time: the Pages repository history
      has diverged from the subtree split, so `make publish` would force-push.
      On 2026-12-03 a normal commit with the split's tree was pushed instead.
- [x] Decide whether to keep the untracked `doc/audits/antigravity.md` in the
      directory above this repository. (2026-12-04: assessed, see below, and
      removed.)
- [ ] Refresh `BENCHMARKS.md` on an idle machine (the 2026-12-03 run was
      under heavy load, so its numbers were not recorded).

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
- [ ] Run the licensed base-plus-extension rehearsal. The tool and procedure
      are ready. Supply extracted directories for the extension and its
      matching base. Record edition identifiers, release dates, load and
      validation time, peak resident memory, and aggregate finding counts.
      The tool now prints platform plus sorted edition/date identities itself.
      A synthetic base/extension smoke run verifies that output and clean
      validation; only the licensed release-scale evidence remains.

### Open decisions and remaining gaps

- [ ] Decisions, not tasks — each needs a call before code:
      - **`$expand` inline `valueSet`** (`snomed-fhir`): shape already
        determined — a typed compose model the caller maps its JSON onto
        (spec/11). Needs a decision that the surface is wanted, not a
        design. `context` is permanently out of scope.
      - ~~**A `snomed-fhir` HTTP server crate**~~ — decided 2026-11-26:
        no crate here. The owner chose fhir-rust's `fhir-loco` server,
        which now serves `$lookup`/`$subsumes`/`$expand` by depending on
        the published `snomed` crates (its `SV2.20`). The dependency runs
        one way, so this workspace stays dependency-free.
- [ ] Remaining documented gaps, each awaiting external input or a surface
      decision: `regex:` search terms
      (an engine is a dependency); ECL alternate
      identifiers (the RF2/store substrate is complete, but alias→scheme-SCTID
      policy belongs to the caller);
      `^ [A, B]` field selection (blocked on what a non-id result type
      looks like, since `evaluate` returns `HashSet<SctId>`); the reverse
      flag inside `{ }` comparing unrelated group numbers
      (`spec/10-ecl-refinements.md`'s "Known limitation" — neither
      official ECL source defines what `R` inside an attribute group
      should mean, so this is a documented behavior awaiting a normative
      answer, not a bug to fix unilaterally);
      re-running the Phase 4/7 benchmarks
      against a real International Edition release if one becomes
      available. Dot notation came off this list on 2026-08-23 — it was
      the only entry that was a capability rather than a spelling.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
