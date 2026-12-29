---
name: snomed-rust-maintainer-skill
description: Maintain the snomed-rust workspace - spec-driven rules (spec/ is source of truth), the zero-dependency and no-unsafe constraints, per-crate role playbooks in agents/, build/test/clippy/fuzz/bench/coverage commands, doc and trademark gates, CHANGELOG and shared-version release process with AI release authority, and pitfalls. Use when changing code, specs, or docs in this repo, reviewing a change, or cutting a release. For using the crates or snomed-cli, see snomed-rust-skill.
---

# snomed-rust-maintainer-skill - changing this repository

Canonical guidance: `AGENTS.md` and `CLAUDE.md` (same rules, CLAUDE.md adds commands/layout), then the matching
`agents/*.md` role playbook. **`spec/` is the source of truth**: read it before touching parsing or store
semantics; where a file disagrees with the spec, fix the file or change the spec on purpose in the same commit.

## Layout (every crate is a top-level directory; no `crates/`)

`snomed/` (facade + end-to-end tests), `snomed-core`, `snomed-rf2`, `snomed-store`, `snomed-ecl`, `snomed-fhir`,
`snomed-owl`, `snomed-classify`, `snomed-fake`, `snomed-cli` (installs the `snomed` binary). Outside the workspace on purpose: `fuzz/` (libFuzzer, 14 targets,
nightly) and `benches/` (criterion) so published crates keep zero dependencies. Also `spec/` (numbered RF2/ECL/FHIR/OWL
specs plus policy dirs such as rust-msrv-n-minus-2, rust-no-unsafe, rust-checked-arithmetic, rust-coverage.md, ai-release-authority, trusted-publishing,
docs-budget-and-links, professionalization, tests/optimizations, release-binaries, containerization-with-podman, cargo-dist), `agents/` (spec-librarian, rf2-, store-, ecl-, fhir-, owl-, classify-,
fake-, cli-engineer, qa-reviewer), `docs/` (tutorial, troubleshooting, cryptography.md, many `*-archive*.md`), `bin/`, `plan.md`, `tasks.md`,
`CHANGELOG.md`, `snomed-rust.github.io/`, `Makefile`. Toolchain pinned in `rust-toolchain.toml` (1.101.0); workspace
`rust-version` 1.99 (current stable minus two; move the CI `msrv` pin in the same change).

## Ground rules (AGENTS.md)

1. Spec first; code and docs cite rules as `spec/NN rule M`. `snomed/tests/spec_citations/mod.rs` fails on a citation to a
   nonexistent rule, so renumbering means fixing citations in the same change (ECL rule numbers all live in `10-ecl.md`).
2. No new dependencies, dev-dependencies included, without a `plan.md` entry; the one exception is `snomed-cli` -> `clap` (builder API, default features off). Hand-rolled error enums, no `thiserror`.
3. `#![forbid(unsafe_code)]` in every crate root; never lift it.
4. Never add SNOMED CT release data beyond trivial hand-written fixtures; `.gitignore` blocks `sct2_*`, `der2_*`, `data/`.
5. No panics on public API input; typed errors. New public error enums are `#[non_exhaustive]`, grammar/AST enums are not (`spec/rust-api-stability.md`).
6. Results deterministic across processes: sort anything built from a `HashMap` iteration.
7. Update `tasks.md` (and `plan.md` when direction changes) in the same change. Public items carry doc comments citing a spec section.

## Commands

```sh
bin/ci-local --smoke                       # fast local gate (or: make smoke); also --changed, --fast, --full
cargo build && cargo test                  # all crates + integration + doctests
cargo clippy --all-targets                 # warnings are errors in CI
cargo fmt --check
cargo test -p snomed-core                  # one crate
# integration tests: one binary per crate (tests/main.rs + tests/<name>/mod.rs)
cargo run -p snomed-cli -- sctid 22298006
bin/check-docs                             # every tracked .md <= 40 KB; relative links resolve (spec/docs-budget-and-links)
bin/check-trademarks                       # SNOMED(R) notices (professionalization rule 5)
bin/check-production-coverage coverage.json  # exact 100% production coverage gate (CI `coverage` job, nightly + cargo-llvm-cov)
bin/make-ci-minimum-supported-rust-version
make test-coverage                         # cargo-llvm-cov line coverage, 95% floor
make test-benchmarks                       # criterion, measured
cargo bench --manifest-path benches/Cargo.toml -- --test    # smoke run
cd fuzz && cargo +nightly fuzz run <target> corpus/<target> seeds/<target>
make github-pages | make publish           # push the site subtree (snomed-rust.github.io/)
```

CI (`.github/workflows/ci.yml`): fmt + clippy + test, exact coverage, trademarks, docs budget/links, MSRV, plus fuzz and bench smoke.
Changing a parser or algorithm: also check `fuzz/fuzz_targets/` for the properties it asserts and add the new one there.
When a doc grows past the 40 KB budget, archive history into `docs/*-archive*.md` (as tasks/plan/changelog already are).

## Release (spec/ai-release-authority, GOVERNANCE.md, MAINTAINERS.md)

All ten crates share one version and publish together in dependency order (`snomed-core` -> `snomed-rf2` -> `snomed-owl` ->
`snomed-store` -> `snomed-classify` -> `snomed-ecl` -> `snomed-fake` -> `snomed-fhir` -> `snomed-cli` -> `snomed`); never a subset. Pre-1.0: a minor bump may
break. An agent may judge a release ready only if: CI green on the exact pushed commit; `CHANGELOG.md` `[Unreleased]` accurate against the
diff with the version computed from it; no new dependency, no release content, no unrecorded `plan.md` open-decision resolved; scoped to the
full ten. Then tag and `cargo publish` in order, stopping at the first failure; yanking and other undo stays with the maintainer. Update
Homebrew (`packaging/homebrew/write-formula`), the signed APT repository (`packaging/debian/write-apt-repo`, published to `snomed-rust/apt`),
and winget (`packaging/winget/write-manifests`) after the release workflow finishes. Validate `cargo-dist` planning with `bin/check-dist` (`dist-workspace.toml`, `spec/cargo-dist/index.md`). Trusted
publishing: `spec/trusted-publishing`. The current version is in `Cargo.toml`; unreleased changes are in `CHANGELOG.md` `[Unreleased]`. A bump also touches `SECURITY.md`, `CITATION.cff`, `INSTALL.md`, `NEWS.md`, and `skills/snomed-rust-skill`.

## Pitfalls

- Hand-typed "real-looking" SCTIDs in tests fail Verhoeff; use `SctId::compose` with item >= 1000.
- Adding a spec rule without the test that enforces it; renumbering rules without fixing citations.
- Letting a tracked `.md` exceed 40 KB or leaving a broken relative link (`bin/check-docs` fails CI).
- Assuming a local green run equals CI green (it has disagreed before).
- Other sessions leave uncommitted work here: branch before editing, no bare stash.
- A Cargo `global-min-publish-age` setting blocks publishing a crate whose sibling was just published. Stop and ask the
  maintainer; do not override it unasked.
