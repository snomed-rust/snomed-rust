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
[`docs/tasks-archive-60.md`](docs/tasks-archive-60.md).

## Next up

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
- [ ] Move `benches/src/lib.rs` and the synthetic-benchmark examples in
      `snomed-store`/`snomed-classify` onto `snomed-random`.
- [ ] `fuzz/` target for `snomed_random::generate` over arbitrary options
      (no panic; determinism; validate clean).
- [ ] `snomed-random`: Full/Delta views with history (inactivations,
      several `effectiveTime`s) for `HistoryStore`.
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

### Release 0.62.1 and project update (2026-12-20)

- [x] Assessed `spec/` (all 46 files), manifests, docs, skills, Dependabot
      alerts (0 open), PRs (0 open), GitHub notifications for `snomed-rust/*`
      (0), and private vulnerability reporting (`enabled: true` on both the
      main and Pages repos). Confirmed `docs/audits/` does not exist,
      `CC-BY-SA-4.0` is already in place, no Postgres/`mimalloc`/`chrono`/
      `ring`/`cron`/`tarpaulin` are used, and `cargo-llvm-cov` and
      single-binary integration tests are already configured.
- [x] Refreshed local gitignored `benches/Cargo.lock` and `fuzz/Cargo.lock`
      (syncing `fuzz/` crates to `0.62.1`); verified
      `cargo +1.98 check --all-targets`,
      `cargo +1.99 check --all-targets`, `cargo +1.100.1 check --all-targets`,
      `cargo +1.98 clippy --all-targets -- -D warnings`, and
      `make ci-minimum-supported-rust-version`.
- [x] Updated `snomed-rust.github.io/`: upgraded `packageManager` to
      `pnpm@12.30.1` and refreshed npm dependencies (keeping TypeScript at
      `^6.0.3` because `svelte-check` 4.8.1 requires experimental content
      mappers for TS 7.1), extended `scripts/gen-crates.js` to emit
      `src/lib/generated/workspace.json`, added `SoftwareSourceCode` and
      `FAQPage` Schema.org JSON-LD (`src/lib/schema.ts`) with a matching
      visible FAQ section and header link, and verified `pnpm run check`
      (0 errors, 0 warnings) and `pnpm run build`.
- [x] Harmonized project-policy counts and local CI commands across
      `README.md`, `index.md`, `CLAUDE.md`,
      `skills/snomed-rust-maintainer-skill/SKILL.md`, and `plan.md`;
      archived the 2026-09-03..2026-11-19 `memberFieldFilter` narrative
      verbatim into [`docs/plan-archive-3.md`](docs/plan-archive-3.md) so
      `plan.md` stays within the 40 KB budget.
- [x] Ran `cargo sweep --recursive --installed` and `--time 14`; verified
      formatting and Clippy across workspace, `benches/`, and `fuzz/`, all
      725 workspace tests (719 unit/integration + 6 doctests, 1 ignored),
      `make test-coverage` (99.20% lines), exact production coverage
      (`8435/8435` regions, `842/842` functions, `7506/7506` lines, and
      `986/986` branches — 100.00% each), all 13 libFuzzer target builds,
      `bin/check-docs`, `bin/check-trademarks`, `bin/test-ci-local`,
      `bin/ci-local --fast` (10 steps), and `make test-benchmarks` (all
      seven Criterion benchmark files, exit 0; `BENCHMARKS.md` baseline
      untouched per `spec/rust-bench.md` rule 9).
- [x] Committed signed `Release 0.62.1` (`ec3cb46`), pushed `main` to
      GitHub, GitLab, and Codefloe (Codeberg still returned
      repository-not-found), and observed all seven
      [CI jobs](https://github.com/snomed-rust/snomed-rust/actions/runs/50596988497)
      green on `ec3cb46`.
- [x] Pushed signed tag `v0.62.1` to GitHub, GitLab, and Codefloe (Codeberg
      still returned repository-not-found),
      [redeployed Pages](https://github.com/snomed-rust/snomed-rust.github.io/actions/runs/50608298654)
      from signed subtree commit `774b45c` without rewriting its history,
      and published all nine crates to crates.io in dependency order
      (`snomed-core` through `snomed`; after `snomed-core`, the remaining
      eight used maintainer-approved
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` to clear the local
      2-day `global-min-publish-age` setting).

### Release 0.62.0 (2026-12-15)

- [x] Bumped all nine crates and release documentation to 0.62.0 for
      GCI-entailed normal-form attributes (`spec/14` rule 7), stricter ECL
      dialect/acceptability-set parsing (`spec/10`), and OWL nesting-limit
      error precedence (`spec/12` rule 5).
- [x] All seven [CI jobs](https://github.com/snomed-rust/snomed-rust/actions/runs/49680982156)
      passed on `9297030`. Pushed signed tag `v0.62.0` to GitHub, GitLab,
      and Codefloe (Codeberg still returned repository-not-found).
      [Redeployed Pages](https://github.com/snomed-rust/snomed-rust.github.io/actions/runs/49686991478)
      from signed subtree commit `ceac52f` without rewriting its history.
- [x] Published all nine crates to crates.io in dependency order (`snomed-core`
      through `snomed`); after `snomed-core`, the remaining eight needed
      maintainer-approved `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` to
      clear the local 2-day `global-min-publish-age` setting.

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
- [ ] Restore the Codeberg mirror when the configured repository is
      available again. Verify `main` and signed tag `v0.61.0` there.

### Review and verification, 15 December 2026

- [x] Reviewed the changes from `08227bf` through `be73f5d`. Extended the
      ECL separator fix to quoted dates and concrete strings in sets.
      Corrected the builder API names in the changelog, stale ECL history
      guidance, and a duplicated normal-form paragraph.
- [x] Workspace tests passed (717 plus the opt-in corpus run separately).
      Checked formatting, Clippy, Rust 1.98, benchmark smoke tests, and the
      exact production coverage gate (100% of regions, functions, lines,
      and branches). Ten-second fuzz runs passed for `ecl_parse`,
      `ecl_evaluate`, and `fhir_value_set_url`.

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

### Release 0.60.0 (2026-12-10)

- [x] Bumped all nine crates to 0.60.0 (the 7 December audit fixes,
      module-version validation, OWL refset constants); updated the site's
      SvelteKit/Vite and the fuzz and bench lockfiles; checked on Rust 1.98,
      1.99, and 1.100.1.
- [x] Published all nine crates at 0.60.0 on 2026-12-10 from signed tag
      `v0.60.0` (CI green on `9b5173e`). `snomed-core` went first; the
      other eight needed `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`
      (maintainer-approved) to get past the 2-day `global-min-publish-age`.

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
- [ ] **High: smoke-test fuzz targets two at a time.** The sequential loop
      over 13 targets × 20 s takes ~278 s; two workers need seven waves
      (~150 s). Build once, then give each target its own writable corpus,
      seeds, artifact directory, and log; wait for both workers and fail on
      any failure; keep discovering targets from the same list, plus the
      existing timeout and 4 GiB RSS limit (observed 480–593 MB). Confirm on
      the hosted runner that all 13 finish and executions per target hold up.
- [ ] **High: reclaim disk only when a job needs it.** Four jobs delete SDKs
      and prune Docker before checkout (median 393 runner-seconds per run;
      fuzz 44–128 s, then 109 GiB free). Log free space before cleanup and
      through cache restore, build, test, and cache save on warm and cold runs;
      set each job's cleanup threshold to its observed peak plus a reserve.
      Trial stable and MSRV first, then bench and fuzz. Removing the step
      alone replays to a 6 min 10 s median.
- [ ] **Medium: one toolchain per job.** Install the `rust-toolchain.toml`
      pin once in the stable and bench jobs; in MSRV use the toolchain its
      setup step installed and assert `rustc`'s major.minor matches
      `Cargo.toml` `rust-version`; keep `rustc -Vv` in the logs.
- [ ] **Verify** each change separately on the same revision and runner
      class: five runs per configuration plus one cold run, recording cache
      hits, first-job-start to last-job-finish, summed job seconds, per-target
      fuzz executions, the stable test count, all 13 fuzz exits, bench smoke,
      the MSRV compiler version, and all four exact coverage metrics.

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
