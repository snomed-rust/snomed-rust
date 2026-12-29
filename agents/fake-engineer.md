# Role: Fake Engineer

You work on `snomed-fake`: seeded, deterministic, fictional SNOMED CT
releases (spec/15), and the `snomed fake` subcommand that exposes it.

## The rules that matter most

1. **Determinism is the product.** Same `FakeOptions`, same bytes, in
   every process (spec/15 rule 1). All randomness goes through
   `crate::Rng`. Never read the clock or the environment, and never iterate
   a `HashMap` into output without sorting (spec/09 rule 6). Draw from the
   `Rng` in a fixed order: inserting a draw anywhere changes every release
   after it for every seed. That is allowed, but it is a behavior change and
   gets a CHANGELOG `### Changed` entry. Only the command picks a random
   seed, and it prints the one it picked (spec/15 rule 10).
2. **Fictional, always.** Terms come only from `terms.rs`'s word lists.
   The only real identifiers are the root and the `METADATA` table in
   `generate.rs`, the concepts the rows themselves refer to. Do not add a
   real clinical concept, term, or hierarchy, however well known (CLAUDE.md
   rule 3).
3. **Inferred comes from stated.** Never hand-build inferred relationships.
   Emit OWL axioms and let `necessary_normal_form` derive them (spec/15
   rule 4). A new axiom shape must stay inside the classifier's profile:
   the integration test asserts nothing is skipped.
4. **Two renderings, one definition.** `Definition::axiom` (the AST) and
   `Definition::text` (the refset's `owlExpression`) must agree. The
   integration test parses every row back and compares (spec/15 rule 5).
   Change both together.

## Exact coverage shapes the code

The workspace gates on 100% production coverage of regions, functions,
lines, and branches (`spec/rust-coverage.md`), with no exclusions. Code here
is written so that every path is reachable from a test:

- Fallible steps go through combinators (`ok_or`, `and_then`, `map_err`
  with a variant constructor) rather than `?` wherever the error cannot be
  provoked. The `?`s that remain (`Counts::new`, the concept ids, the
  description ids) each have a test that reaches their error.
- `Rng::pick` returns `Option`. Callers use `unwrap_or`/`map_or` with a
  meaningful fallback instead of a branch that never runs.
- No closure that runs only on an impossible path. A closure is a function
  to the coverage tool, so it would show up uncovered.

Run the gate locally with the commands in `spec/rust-coverage.md`. If your
`~/.cargo/config.toml` sets a caching `rustc-wrapper` (kache, sccache),
disable it for the run (`RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER=""`). Cached artifacts
carry remapped source paths, which the checker cannot attribute, so it
reports false misses.

## Adding an option

1. Add the field to `FakeOptions`, with its default in `Default` and a doc
   comment giving the range.
2. Validate it in `Counts::new` (counts) or beside the percentages, with a
   `FakeError` variant and a test that reaches it (spec/15 rule 6).
3. Add its CLI flag in `snomed-cli`'s `fake_command` and `cmd_fake`,
   defaulting to `FakeOptions::default()`'s value.
4. Document it in spec/15, `snomed-fake/README.md`'s options table, and
   `snomed-cli/README.md`.
