# Rust benchmarking

Performance claims about this workspace are measured, not asserted. The
benchmarks in `benches/` use [criterion](https://docs.rs/criterion), which
runs each case to a statistical confidence interval and compares it against
the previous run — so a change that costs 15% shows up as a regression
instead of as noise.

Like [rust-msrv-n-minus-2/](rust-msrv-n-minus-2/index.md) and
[rust-fuzz.md](rust-fuzz.md), this is a project policy, not a distillation of
an external specification.

## What is measured

| Bench | Covers | Why it matters |
|---|---|---|
| `sctid` | `SctId::parse`, `verhoeff::validate`, `SctId::compose`, the accessors | The Verhoeff check runs on every identifier in every row of a release |
| `rf2` | `Rf2Reader` over Concept / Description / Relationship file text | Row parsing throughput dominates load time |
| `release` | Load and index Snapshot, Full, or Delta over a previous Snapshot, then benchmark validation separately | Compare routes to the same current store using all six generated RF2 files |
| `store` | `SnapshotStoreBuilder::build`, `validate`, `ancestors`, `descendants`, `subsumes`, `fsn`, `preferred_term` | Index construction and structural validation are release-level costs. Hierarchy queries are a per-request cost |
| `hierarchy` | Index build and repeated `descendants` queries on a seeded multi-parent hierarchy | Compare a full traversal with a fixed small subtree. Measure process peak RSS on the standalone benchmark executable to exclude Cargo and rustc |
| `ecl` | `parse` and `evaluate` for each hierarchy operator, conjunction, disjunction, exclusion; `^ *` and `^R`; the refinements; the description filters (`term` in each search type, `type`, `language`, `dialectId`, and a conjunction); and dot notation beside the reverse-flag refinement it desugars to | An ECL query is a terminology server's hot path — and each family has a different cost profile: filters scale with description count rather than hierarchy depth, and the `ecl_dotted` pairing exists to check that the sugar and its expansion stay the same order of cost |
| `classify` | Classification and normal form at 500 / 2,000 / 8,000 concepts, plus classification with shared values, one attribute, distinct roles, and long transitive chains | Each shape exercises different completion rules. The normal form workload needs a property chain that affects the output. |
| `fhir` | `$lookup`, `$subsumes`, `$expand` (first page, and filtered) | The operations a FHIR terminology server exposes |

## Layout

```
benches/
  Cargo.toml     # its own package, deliberately outside the workspace
  src/lib.rs     # the synthetic release generator shared by all benches
  benches/*.rs   # one file per area above, `harness = false`
```

`benches/` is **not** a workspace member, for the same reason `fuzz/` is not:
criterion is an external dependency, and CLAUDE.md rule 2 keeps the published
crates free of those — including dev-dependencies, which every `cargo test`
would otherwise have to build. The package tracks the same MSRV as the
workspace ([rust-msrv-n-minus-2/](rust-msrv-n-minus-2/index.md)).

`snomed-store/examples/benchmark_synthetic_release.rs` predates these
benchmarks and stays: it writes a real ~370k-concept RF2 release to disk and
times `load_release_dir` end to end, which is a different question (whole-
release load, including filesystem) from criterion's per-operation timings,
and it needs no external dependency to answer it.

## Running

```sh
make test-benchmarks                                         # everything
cargo bench --manifest-path benches/Cargo.toml               # everything
cargo bench --manifest-path benches/Cargo.toml --bench ecl   # one area
cargo bench --manifest-path benches/Cargo.toml -- ancestors  # one case
cargo bench --manifest-path benches/Cargo.toml -- --test     # smoke test only
```

Criterion writes `benches/target/criterion/` and prints
`change: [-3.1% +0.4%]` against the previous run on the same machine.

## Rules that matter here

1. **Synthetic data only.** Benchmark fixtures obey CLAUDE.md rule 3 exactly
   as tests do: fictional concepts, generated SCTIDs, real column layouts.
   Real numbers on real content are the operator's job, not the repo's.
2. **A benchmark must exercise the thing it names.** The generator emits
   a property chain specifically so `necessary_normal_form`'s second pass
   runs; without one it is skipped and the benchmark reports a number for
   a feature that never executed. When adding a benchmark for a
   conditional code path, check that the fixture meets the condition —
   the failure is silent and the number looks plausible.

   Before timing the main classification fixture, compare its normal
   forms with those from the same axioms without the two-property chain.
   Both runs must produce complete forms for all concepts with no skipped
   constructs. Check how many concepts have fewer attributes with the
   chain against the counts in [BENCHMARKS.md](../BENCHMARKS.md#classification).

   Separately exercise transitive completion (spec/13 rule 4) on chains
   of 200 and 800 links. Use a general concept inclusion to identify nodes
   related to the last node. Without transitivity only one node qualifies.
   With transitivity every node except the last qualifies. Check both
   cases before timing classification with transitivity enabled.

   `benches/benches/ecl.rs` now asserts each expression matches something
   before timing it, which is cheaper than remembering. That assertion is
   what caught `^R <mid-concept>` selecting a concept in no refset, and
   `^R (<< <mid-concept>)` selecting a subtree with no members.

   Before timing either FHIR expansion, verify that the requested page
   contains 100 entries. Check the totals before paging as well. The
   per-operation store, RF2, ECL, FHIR, and hierarchy benchmarks now
   generate their fixture via `snomed-fake` (`seed: 42`, 5,000
   lower-level concepts, 8 top-level hierarchies, 4 attribute types, and
   2 simple refsets), resetting the pre-migration baselines per rule 3
   (spec/11 rule 6).

   The `release` benchmark uses `snomed-fake` with seed 71 and 1,500
   lower-level concepts. Use version four and its immediately preceding
   Snapshot (spec/15 rule 9). Before timing, check that the Delta changes
   active concepts, every view loads six files with no skips, and every
   route yields a clean store with the expected active concepts. Generate
   and write files outside the measurements. For Delta, also load the
   prior Snapshot outside the measurement. Include directory traversal,
   reading, parsing, and index construction. The filesystem cache can be warm.
3. **Changing the fixture resets the baseline.** Criterion's
   `change: [-x% +y%]` compares against the previous run *on this
   machine*, and is only meaningful when the input is identical. After
   editing the generator, the first run's percentages compare two
   different workloads and mean nothing — say so rather than reporting
   them as a regression or an improvement.
4. **Deterministic input.** The generator is seeded (a fixed xorshift64\*),
   so two runs benchmark byte-identical data and criterion's comparison
   means something. Never introduce time-, thread-, or hash-order-dependent
   input.
5. **Measure the operation, not the setup.** Build fixtures outside the
   `iter` closure, or with `iter_batched` when the operation consumes them
   (as `store_build` does).
6. **`black_box` the inputs and the results**, so the optimizer cannot delete
   the work being timed.
7. **A benchmark is not a test.** Correctness invariants belong in unit tests
   and fuzz targets; a bench asserting behavior slows down the measurement
   and hides in a run nobody reads.
8. **Workspace-wide tooling doesn't reach this package.**
   `cargo fmt --all` and `cargo clippy --all-targets` at the root skip
   `benches/`, so CI runs both against it by `--manifest-path`. The same
   applies to anything else that walks "the workspace" — wire it in
   deliberately or it silently covers nothing here.
9. **CI builds the benches; it does not time them.** Shared runners are too
   noisy for the numbers to mean anything, so CI runs `--test` (each case
   once) to prove they still work, and real measurements happen on a quiet
   machine.

## Collecting a report

[`bin/benchmark-report`](../bin/benchmark-report) takes a new directory
and runs the local suite in a separate `CRITERION_HOME`. List the cases
first and require one current result per case in that order. Ignore
`base/` and `change/` data. Read the mean and its 95% confidence interval
from `new/estimates.json`. Check the mean against the arithmetic average
of each sample's time divided by its iteration count in `new/sample.json`.
Linear sampling can give a different slope in the console.

Report samples, measured iterations, and time per iteration. A batch is
one iteration. Keep the raw data local and check the hardware, load,
and fixture before updating [the baseline](../BENCHMARKS.md) by hand.
CI checks the report logic with synthetic JSON only.
