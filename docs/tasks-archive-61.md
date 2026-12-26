# Tasks archive 61 — completed sections up to release 0.62.1

Archived verbatim from `tasks.md` on 2026-12-22 for the 40 KB budget (relative
links adjusted).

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
      verbatim into [`docs/plan-archive-3.md`](plan-archive-3.md) so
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

### Release 0.60.0 (2026-12-10)

- [x] Bumped all nine crates to 0.60.0 (the 7 December audit fixes,
      module-version validation, OWL refset constants); updated the site's
      SvelteKit/Vite and the fuzz and bench lockfiles; checked on Rust 1.98,
      1.99, and 1.100.1.
- [x] Published all nine crates at 0.60.0 on 2026-12-10 from signed tag
      `v0.60.0` (CI green on `9b5173e`). `snomed-core` went first; the
      other eight needed `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`
      (maintainer-approved) to get past the 2-day `global-min-publish-age`.

### Release 0.64.1: audit fixes (2026-12-23)

- [x] ECL depth limit covers the evaluated tree, across parentheses (spec/10
      rule 19); `evaluate` split per operator to use less stack.
- [x] Identical nested expressions share one fresh name in classification
      (spec/13 rule 2), with a `classify_shared_value` benchmark.
- [x] Normal-form group inheritance walks the hierarchy without recursion
      (spec/14 rule 3).
- [x] Release 0.64.1: CI green on `0d16a9e`; signed tag `v0.64.1`; ten crates
      on crates.io (with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`, as
      before); four archives on the GitHub release, after requeues for lack of a
      macOS ARM runner. Codeberg still returns repository-not-found.
- [x] Homebrew formula in `packaging/homebrew/` at 0.64.1
- [x] Copy the formula to `snomed-rust/homebrew-tap`

### Release 0.65.0 (2026-12-23)

- [x] CI green on `9f1800f`, macOS and Windows included; signed tag `v0.65.0`;
      ten crates on crates.io (publish-age override as before); six attested
      archives on the GitHub release; Homebrew formula and tap at 0.65.0

### Release 0.65.1 (2026-12-24)

- [x] CI green on `55c5540`, all nine jobs; signed tag `v0.65.1`; ten crates
      on crates.io (publish-age override approved for this release); six
      attested archives on the GitHub release; Homebrew formula and tap at
      0.65.1

### Release 0.65.2 (2026-12-24)

- [x] CI green on `26c3723`, all nine jobs; signed tag `v0.65.2`; ten crates
      on crates.io (publish-age override approved for this release); six
      attested archives on the GitHub release; Homebrew formula and tap at
      0.65.2

### Release 0.66.0 (2026-12-24)

- [x] CI green on `8825b12`, all nine jobs; signed tag `v0.66.0`; ten crates
      on crates.io (publish-age override, as before); six attested archives on the
      GitHub release; Homebrew formula and tap at 0.66.0

### Classification worst case (found by CI fuzzing, 2026-12-23)

- [x] `fake_generate` timed out on 184 concepts, all defined through one
      attribute type; the input is a seed
- [x] Completion no longer repeats links (spec/13 rule 3), so that shape costs
      about as much as its answer is large; `classify_one_attribute` benchmark;
      the fuzz target is back to at most 199 concepts

### Random seeds and a faster classifier (2026-12-24)

- [x] `snomed fake` picks a random seed and prints it; `--seed` repeats a run
      (spec/15 rule 10)
- [x] Completion numbers its ids and looks up fewer rules, with equal results

### Release 0.66.1 (2026-12-24)

- [x] CI green on `5a98c2d`, all nine jobs; signed tag `v0.66.1`; ten crates
      on crates.io (publish-age override, as before); six attested archives on the
      GitHub release; Homebrew formula and tap at 0.66.1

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
