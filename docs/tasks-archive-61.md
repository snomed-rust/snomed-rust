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
