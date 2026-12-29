# Benchmarks

Performance claims about this workspace are measured, not asserted. This file
reports what was measured, on what, and how — so that a reader can reproduce
it or reject it.

Three things this file is not:

- **It is not a comparison with other tools.** No head-to-head measurement
  against Snowstorm, hermes, `snomed-owl-toolkit`, or anything else exists.
  [COMPARISONS.md](COMPARISONS.md) says the same thing at more length, and
  neither file should be used to write a speed claim about another project.
- **It is not a promise.** These are point measurements on one machine, on
  synthetic data. Your hardware, your release, and your query mix will differ.
- **It is not a benchmark of a real SNOMED CT release.** It cannot be:
  this repository holds no licensed content, so the fixture is generated. See
  [Fixture](#fixture) for exactly what that means for interpreting the numbers.

The policy behind all of this is [`spec/rust-bench.md`](spec/rust-bench.md).

## Running them yourself

```sh
cargo bench --manifest-path benches/Cargo.toml               # everything
cargo bench --manifest-path benches/Cargo.toml --bench ecl   # one area
cargo bench --manifest-path benches/Cargo.toml --bench release # RF2 release views
cargo bench --manifest-path benches/Cargo.toml -- ancestors  # one case
cargo bench --manifest-path benches/Cargo.toml -- --test     # smoke run, no timing
```

For a complete local report on a quiet machine, choose a new output
directory. The command uses Python 3.11 or later and the repo's Rust
toolchain through [`bin/with-toolchain`](bin/with-toolchain).

```sh
bin/with-toolchain active bin/benchmark-report target/bench-run
```

Open `target/bench-run/report.md` to review every case in suite order.
The [report helper](bin/benchmark-report) saves the case list and the
raw Criterion data alongside the report. It checks the mean against
the samples and rejects incomplete runs. The 95% interval comes from
the same mean estimate. For linear sampling, Criterion's console can
show a fitted slope instead. Some groups override the requested sample
count. Check the actual counts in the report.

Record CPU, memory, OS version, and source revision with the results.
Check for competing work throughout the run. Repeat on a quiet machine
if load interferes. The helper leaves this document and the usual
`benches/target/criterion/` baseline untouched.

Criterion lives in the separate `benches/` package. CI smoke-runs each
case once with `--test` and checks the report helper on synthetic data.
Only compare runs on the same machine with the same fixture.

## Machine and method

The main suite ran on 2026-11-30. The [multi-parent benchmark](#repeated-descendant-queries)
has a separate run and method below.

| | |
|---|---|
| CPU | Apple M4 Max, 16 cores |
| Memory | 128 GB |
| OS | macOS 27.2.1, arm64 |
| Toolchain | rustc 1.100.0 (stable), release profile |
| criterion | 0.8 |
| Command | `cargo bench --manifest-path benches/Cargo.toml -- --noplot --sample-size 20 --warm-up-time 1 --measurement-time 2` |

The tables show batch or single-call timings. For a batch of queries,
divide by 200 to get the average cost per query. For RF2 rows, divide
by the actual row count in the table. Query costs can vary with the
size of the selected subtree. These averages cannot predict the latency
of a particular request.

## Fixture

The input is a **seeded synthetic release**, not a real one, because this
repository holds no licensed SNOMED CT content and never will
([CLAUDE.md](CLAUDE.md) rule 3). The generator lives in `benches/src/lib.rs`.
It emits fictional concepts with real SCTIDs (Verhoeff-checked via
`SctId::compose`), real RF2 column layouts, a real acyclic IS-A hierarchy,
Language reference set members, and two overlapping concept-referencing Simple
reference sets. It is seeded, so two runs see byte-identical input and
criterion's run-to-run comparison means something.

The standard query fixture has **20,000 hierarchy concepts**, six metadata
concepts, 40,000 descriptions and 29,998 relationships. Its generated root
and six metadata concepts have no parents. The historical validation
benchmark checks for those seven findings before timing. The separate
release benchmark below covers a clean store.
Classification is measured at 500, 2,000, and 8,000
concepts, over axioms that include a property chain.

**How this differs from a real release, and what that costs the numbers:**

- A SNOMED CT International Edition is roughly an order of magnitude larger —
  around 370,000 active concepts. Read the linear-ish results here as
  throughput per row rather than as a prediction of whole-release wall time,
  and read the classification results as a scaling shape rather than a
  prediction at all.
- The synthetic hierarchy is generated, so its depth and branching factor are
  not the real terminology's. Hierarchy traversal costs depend on both.
- Descriptions are generated strings, so the term-matching filters see
  different length and character distributions than real clinical terms.

`snomed-store/examples/benchmark_synthetic_release.rs` answers the
different question these do not: it writes a ~370,000-concept release to disk
and times `load_release_dir` end to end, filesystem included.

### Loading a generated release

The [release benchmark](benches/benches/release.rs) uses `snomed-fake`
with seed 71, 1,500 lower-level concepts and four annual versions. It
loads all six RF2 files in each view, including the OWL, language, and
simple refsets. All three routes must produce a clean store with 1,529
concepts, 1,445 active. These are fixture counts verified on 2026-12-28.

| Case | Input rows excluding headers | Starting state |
|---|---:|---|
| `release_load/snapshot` | 17,380 | Empty builder |
| `release_load/full` | 18,249 | Empty builder |
| `release_load/delta_over_snapshot` | 372 | Previous Snapshot with 1,481 active concepts |

Each case includes directory traversal, reading uncompressed files,
parsing, resolving versions, and building the indexes. Generation, file
writes, and loading the previous Snapshot happen outside the timed loop.
Repeated reads can use the filesystem cache. `release_validate/snapshot`
measures validation of the already built current Snapshot. Changes to
the generator can reset these baselines (spec/rust-bench.md rule 3).

## Results

### Identifiers

The Verhoeff check runs over every identifier in every row of a release, so it
is the hottest arithmetic in the workspace.

| Case | Batch of 200 | Per identifier | Rate |
|---|---|---|---|
| `SctId::parse` | 3.19 µs | ~16.0 ns | ~63 M/s |
| `verhoeff::validate` | 1.83 µs | ~9.2 ns | ~109 M/s |
| `SctId::compose` (short format) | — | 86.7 ns | — |
| `SctId::compose` (long format) | — | 181.3 ns | — |
| Accessors on a parsed id | — | 3.83 ns | — |

### RF2 parsing

`Rf2Reader` over release file text already in memory; no filesystem, no
decompression.

| File type | 20k-concept release | Rows | Per row | Rate |
|---|---|---|---|---|
| Concept | 4.66 ms | 20,006 | ~233 ns | ~4.3 M rows/s |
| Description | 13.92 ms | 40,000 | ~348 ns | ~2.9 M rows/s |
| Relationship | 10.75 ms | 29,998 | ~358 ns | ~2.8 M rows/s |

Descriptions cost more per row than concepts because they carry more columns
and more text.

### Snapshot store

| Case | Batch of 200 | Per query |
|---|---|---|
| `ancestors` | 85.70 µs | ~428 ns |
| `descendants` | 73.45 µs | ~367 ns |
| `subsumes` (from the root) | 83.82 µs | ~419 ns |
| `fsn` | 4.20 µs | ~21 ns |
| `preferred_term` | 11.83 µs | ~59 ns |

Building every derived index for a 20,000-concept release (including its Simple
reference set members) — `SnapshotStoreBuilder::build`, the one-time cost that
makes the queries above cheap — takes **11.59 ms** [11.24 .. 12.13]. Validating
the built store (`SnapshotStore::validate`, referential integrity plus Kosaraju
IS-A cycle detection) takes **6.57 ms** [6.38 .. 6.81].

### ECL

Parsing takes about five times as long as evaluation for self and direct
reverse-refset lookup in this run. For descendant traversal, milliseconds
of evaluation dominate hundreds of nanoseconds of parsing. These timings
exclude cache lookup and retention costs. Measure repeated queries with
those costs included before choosing a caching strategy.

| Expression | Parse | Evaluate |
|---|---|---|
| `123` (self) | 160.2 ns | 29.7 ns |
| `> 123` (ancestor) | 446.5 ns | 379.2 ns |
| `>> 123` (ancestor or self) | 535.6 ns | 368.4 ns |
| `< 123` (descendant) | 411.9 ns | 1.36 ms |
| `<< 123` (descendant or self) | 156.0 ns | 1.09 ms |
| conjunction | 327.4 ns | 1.09 ms |
| disjunction | 283.2 ns | 1.53 ms |
| exclusion | 272.7 ns | 1.75 ms |
| `^ *` (memberOf wildcard) | 53.2 ns | 710.9 µs |
| `^R 123` | 185.6 ns | 39.7 ns |
| `^R (<< 123)` | 253.6 ns | 1.69 ms |

The `^R` pair is worth reading together: a direct reverse-refset lookup is
~40 ns, while the same operator over a descendant set is 1.69 ms — almost all
of which is the `<< 123` traversal, not the lookup.

Refinements, over the same 20,000-concept store:

| Refinement | Evaluate |
|---|---|
| single attribute | 4.35 ms |
| negated | 5.70 ms |
| hierarchy-valued attribute | 9.94 ms |
| attribute group | 12.58 ms |
| conjunction | 15.14 ms |
| nested value | 16.91 ms |

Description filters scale with description count rather than hierarchy depth,
which is why they sit in their own group:

| Filter | Evaluate |
|---|---|
| `typeId` expression | 3.74 ms |
| `type` token | 3.75 ms |
| `moduleId` expression | 5.12 ms |
| language | 5.25 ms |
| conjunction of filters | 9.39 ms |
| term, two words | 11.47 ms |
| term, exact | 12.21 ms |
| dialect, preferred | 13.06 ms |
| term, match | 16.77 ms |
| term, wildcard | 17.30 ms |

Dot notation and the reverse-flag refinement it desugars to are benchmarked
side by side deliberately — the sugar should not cost more than the thing it
expands to, and it does not:

| Case | Evaluate |
|---|---|
| `123 . 456` (dotted) | 4.06 ms |
| reverse-flag equivalent | 4.42 ms |
| dotted chain | 5.02 ms |
| dotted, wildcard attribute | 6.00 ms |

### FHIR operations

| Operation | Batch of 200 | Per call |
|---|---|---|
| `$lookup` | 75.08 µs | ~375 ns |
| `$subsumes` | 269.80 µs | ~1.35 µs |

The first page of an IS-A `$expand` took **2.05 ms** per call and the
filtered version took **10.91 ms**. The current benchmark checks both
100-entry pages before timing. The hierarchy contains 20,000 concepts.
The filter `concept 1` matches descriptions of 11,111 concepts before paging.

### Classification

The current [classification benchmark](benches/benches/classify.rs) checks
the effect of the property chain before timing. On 29 December 2026,
including the chain reduced the number of attributes in 70 of 500,
356 of 2,000, and 1,663 of 8,000 normal forms compared with omitting it.
Both runs produced complete forms with no skipped constructs.

`classify_transitive_chain` measures classification on a linear chain of
200 or 800 part-of links (spec/13 rule 4). Each fixture adds a transitivity
axiom and a rule that marks anything related to the final node. The
benchmark checks that removing transitivity leaves one marked node and
restoring it marks 200 or 800. Only the run with transitivity is timed.
To smoke-test these cases, run

```sh
cargo bench --manifest-path benches/Cargo.toml --bench classify -- --test classify_transitive_chain
```

The following table records the 30 November run. It predates the
classifier changes in 0.64.1, 0.65.2, and 0.66.0 described below.
Use these measurements only for that historical workload.

| Concepts | Axioms | `classify` | `necessary_normal_form` |
|---|---|---|---|
| 500 | 666 | 17.86 ms | 26.15 ms |
| 2,000 | 2,666 | 191.48 ms | 238.94 ms |
| 8,000 | 10,666 | 1.582 s | 2.477 s |

Each step is a 4× increase in size. Classification costs 10.7× then 8.3×;
normal form costs 9.1× then 10.4×. That is an empirical exponent of roughly
**n^1.6** across this range — clearly superlinear, and the single most
important thing on this page, because it means you cannot extrapolate a full
International Edition from the 8,000-concept figure by multiplying.

Two caveats keep that number honest. The exponent describes *this generated
axiom set*, whose shape is not the real terminology's, and three points are
three points: they establish that the growth is superlinear, not the exact
curve. Normal form generation costs about the same as classification because
it runs classification first and then a second pass over the result.

The shape matters as much as the size. When every concept is defined through
one attribute type, most concepts subsume each other, so the answer itself
grows with the square of their number. Up to 0.65.1 the time grew with the
cube; completion no longer repeats links it does not need (spec/13 rule 3).
`snomed-fake` axioms, one run each on a loaded machine, 24 December 2026:

| Concepts | Subsumptions | `classify` 0.65.1 | 0.65.2 |
|---|---:|---:|---:|
| 200 | 21,938 | 0.24 s | 0.02 s |
| 400 | 86,818 | 1.8 s | 0.11 s |
| 800 | 344,464 | 14 s | 0.5 s |

The same 800 concepts with twelve attribute types and 30% defined take 6 ms.
The `classify_one_attribute` benchmark covers a similar shape.

0.66.0 numbers its concepts before completion and looks up fewer rules. Over
seven runs each, `classify` took less than half as long as in 0.65.2 on
`snomed-fake` axioms for 2,000 concepts, comparing the fastest runs. Input whose
answer is large stays slow: a chain of 3,200 concepts, each stating a value from
a second chain as long, has 10 million subsumptions and took between 1 s and
4 s (16 s in 0.65.2). Limit the input size, or the time allowed, before
classifying axioms you do not trust.

Version 0.64.1 names each distinct nested expression once
(spec/13 rule 2). On 23 December 2026 the same axiom sets ran through both
versions on the same loaded machine, one run each, so only the ratios mean
anything:

| Concepts | `classify` before | after | Peak memory before | after |
|---|---:|---:|---:|---:|
| 2,000 | 0.17 s | 0.05 s | 36 MB | 22 MB |
| 8,000 | 1.55 s | 0.46 s | 226 MB | 107 MB |
| 32,000 | 11.75 s | 3.35 s | 1,054 MB | 517 MB |

These are user CPU seconds, not wall-clock times. Growth is still superlinear,
at about n^1.5. The gain is far larger when many concepts state the same
attribute value: for 4,000 such concepts, `snomed classify` went from 3.09 s
and 1.89 GB to 0.01 s and 20 MB. The `classify_shared_value` benchmark covers
that shape.

## Repeated descendant queries

On 15 December 2026 the [hierarchy benchmark](benches/benches/hierarchy.rs)
ran on an Apple M4 Max (16 cores, 128 GiB, macOS 27.2.1 arm64) with
rustc 1.100.1 and Criterion 0.8.2. It adds a second earlier parent to
4,999 of the 20,000 synthetic hierarchy nodes. Both queries repeatedly
materialize a fresh descendant set for the same start node. The benchmark
checks the result sizes before timing. The build starts with a populated
builder and excludes fixture generation.

| Operation | Measured calls | Mean per call | 95% confidence interval |
|---|---:|---:|---:|
| Build snapshot indexes | 180 | 11.57 ms | 11.33–11.92 ms |
| Root, 19,999 descendants | 2,900 | 1.65 ms | 1.54–1.77 ms |
| Small subtree, 32 descendants | 3,338,640 | 1.72 µs | 1.48–2.00 µs |

Run `cargo bench --manifest-path benches/Cargo.toml --bench hierarchy -- --noplot`.
The table uses 20 equal-sized samples per case after a three-second warmup.
An exploratory run with variable samples gave a wider build interval
(18.34–38.89 ms). Treat these figures as a local baseline. Neither run
measured the cost of maintaining a closure index.

For peak memory, run the compiled benchmark executable directly with
`--bench --noplot` under a fresh Python process. On macOS,
`resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss` after the child
exited was 83,230,720 bytes (79.4 MiB). This includes fixture generation,
builds, queries, and Criterion. Cargo and rustc ran separately.

## Reading these numbers responsibly

- **Do not compare across machines.** criterion's `change:` percentage is only
  meaningful against a previous run on the same machine, with the same fixture.
- **Do not compare across fixture changes.** When the generator changes, the
  comparison is between two different workloads and means nothing —
  `spec/rust-bench.md` rule 3 says so, and version 0.10.0 is an actual instance
  of it.
- **Do not extrapolate classification linearly.** See above.
- **Do not treat these as a competitive claim.** There is nothing here to
  compare against but this project's own past runs.

## What is not measured

Named because a benchmark suite's silences mislead more than its numbers:

- **Decompression and cold disk reads.** The release benchmark and store
  example read extracted files. Neither flushes the filesystem cache.
- **Retained store memory.** The hierarchy benchmark reports peak process
  RSS. It does not isolate the resident size of a loaded store.
- **Concurrency.** Everything is single-threaded, and nothing measures
  contention or parallel speedup.
- **A real SNOMED CT release**, for the licensing reason above. This is the
  most significant gap on the page, and it will not close inside this
  repository.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
