# AGENTS.md

Guidance for AI coding agents working in this repository.

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

A Rust cargo workspace implementing SNOMED CT tooling: RF2 release file
parsing (`snomed-rf2`), core identifier/component types (`snomed-core`), an
in-memory snapshot store with hierarchy queries (`snomed-store`), an
Expression Constraint Language parser/evaluator (`snomed-ecl`), FHIR
terminology service building blocks (`snomed-fhir`), an OWL axiom parser
(`snomed-owl`), an EL-profile subsumption classifier plus necessary normal form
generation (`snomed-classify`), fake fictional release generation
(`snomed-fake`), the `snomed` command-line binary (`snomed-cli`), and a
facade crate (`snomed`). Two development-tool packages — `fuzz/`
(libFuzzer targets) and `benches/` (criterion benchmarks) — sit outside
the workspace so the library crates keep zero dependencies by default. Inside
it, the external dependencies are `snomed-cli`'s `clap` and `snomed-ecl`'s
optional `regex`, behind the opt-in `regex` feature.

## Ground rules

1. Read the relevant `spec/*.md` before touching parsing or store semantics —
   the specs are normative for this codebase. Change spec and code together.
2. Run `cargo test` and `cargo clippy --all-targets` before declaring work
   done; both must be clean.
3. No new external dependencies — dev-dependencies included — without an
   entry in `plan.md` explaining why. The library crates have none by
   default; the recorded exceptions are `snomed-cli`'s `clap` (builder API,
   default features off) and `snomed-ecl`'s optional `regex` (opt-in
   `regex` feature). The two tools that genuinely need
   external crates live in their own packages outside the workspace
   (`fuzz/`, `benches/`).
4. Every crate root carries `#![forbid(unsafe_code)]`
   (`spec/rust-no-unsafe/index.md`); a new one gets it too. Do not write
   `unsafe` — the build will refuse it, and the answer is never to lift the
   attribute.
5. Never add SNOMED CT release data (RF2 rows beyond trivial hand-written
   fixtures) to the repo or tests — it is licensed content.
6. Update `tasks.md` (and `plan.md` when direction changes) in the same
   change as the work itself.
7. Public API items carry doc comments citing their spec section; follow the
   existing error-enum style (hand-rolled `Display` + `std::error::Error`,
   no `thiserror`).
8. The MSRV is the current stable Rust release minus two
   (`spec/rust-msrv-n-minus-2/index.md`). Don't use a feature newer than that;
   when you raise `rust-version`, move the CI `msrv` job's pin in the
   same change and re-run clippy — MSRV-gated lints change with it.
9. **No panics on public API input.** A parser returns a typed error; an
   accessor on a type whose constructor doesn't validate (`SctId::
   new_unchecked`, a hand-built `snomed_owl::Axiom`) returns a "no
   answer" value instead of indexing out of bounds. `spec/04` rule 5 and
   `spec/13` rule 1 state this; the `fuzz/` targets enforce it.
10. A new public **error** enum is `#[non_exhaustive]`; a new public
   **grammar/AST** enum is not — `spec/rust-api-stability.md` has the
   reasoning and the current membership list, and any exception is
   recorded there in the same change.
11. **Results are deterministic across processes**, not merely
   order-independent in content: anything built by iterating a `HashMap`
   gets sorted before it is exposed (`spec/09` rules 5–6).
12. Cite rules as `spec/NN rule M`.
   `snomed/tests/spec_citations/mod.rs` walks the repository and fails
   if a citation names a rule that doesn't exist, so inserting or
   renumbering a rule means fixing its citations in the same change.
   `spec/10` is split across six files for size; every ECL rule number
   lives in `10-ecl.md` regardless of which file holds the prose.

## Role playbooks

Specialized instructions live in `agents/` — lowercase, per
`spec/agents-directory-name-is-lowercase/index.md`; the `AGENTS.md` file beside
it keeps its uppercase name, which is the file-level convention:

- `agents/spec-librarian.md` — maintaining `spec/*.md` against the official
  specification.
- `agents/rf2-engineer.md` — extending parsers and record types.
- `agents/store-engineer.md` — snapshot/hierarchy/query work.
- `agents/ecl-engineer.md` — extending the ECL lexer/parser/evaluator.
- `agents/fhir-engineer.md` — extending `snomed-fhir`'s terminology
  operations.
- `agents/owl-engineer.md` — extending the OWL axiom lexer/parser.
- `agents/classify-engineer.md` — extending the EL subsumption
  classifier.
- `agents/cli-engineer.md` — extending the `snomed` binary (`snomed-cli`).
- `agents/fake-engineer.md` — `snomed-fake`'s generator (spec/15).
- `agents/qa-reviewer.md` — review and verification checklist.

`snomed-core` has no dedicated playbook: extending its component structs
and constants is covered by `agents/rf2-engineer.md`. `snomed` (the
facade) has no domain logic of its own — it only re-exports, one feature per crate, the other
crates and their `prelude` — so it needs none either.

## Quick commands

```sh
bin/ci-local --smoke          # default fast gate: docs, trademarks, helper tests, fmt, clippy, lib tests
bin/ci-local --changed        # scoped checks via bin/ci-changes (0 Cargo runs on docs/site-only edits)
bin/ci-local --fast           # smoke + integration tests + doctests + benchmark smoke checks
bin/install-hooks             # point git core.hooksPath at .githooks/ (multi-mirror pre-push deduplication)
make smoke                    # alias for bin/ci-local --smoke (also test-changed, ci-fast, test-ci-local, install-hooks)
cargo test                    # all crates + integration + doctests
cargo clippy --all-targets    # must be warning-free
cargo fmt                     # before finishing
make test-coverage            # cargo-llvm-cov line coverage, 95% floor
make test-benchmarks          # criterion, measured
make container-build          # rootless Podman FROM scratch OCI build (see docs/containers.md)
make container-verify         # hardened runtime checks + Trivy coverage/policy scan + SBOMs
make container-test-independence  # 4-step Docker/Google independence test
# Integration tests are one binary per crate: tests/main.rs + tests/<name>/mod.rs.

# Outside the workspace — see spec/rust-fuzz.md and spec/rust-bench.md.
cd fuzz && cargo +nightly fuzz run <target> corpus/<target> seeds/<target>
cargo bench --manifest-path benches/Cargo.toml -- --test   # smoke run
```

See `spec/tests/optimizations/index.md` for local CI modes, clean-room runner sanitization (`CI_KEEP_CACHE=1`), `CARGO_NEXTEST=0`, and `.githooks/pre-push` overrides (`CI_PRE_PUSH_MODE`, `CI_PRE_PUSH_NO_CACHE`, `CI_PRE_PUSH_DRY_RUN`).

Changing a parser or an algorithm? Check `fuzz/fuzz_targets/` for the
properties a target already asserts about it, and add the new one there
alongside the unit test.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
