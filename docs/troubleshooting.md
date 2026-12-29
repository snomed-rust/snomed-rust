# Troubleshooting / FAQ

Common questions and error messages, grouped by what you were trying to
do. If your question isn't here, the normative answer is almost always
in `spec/*.md` — see [`index.md`](../index.md) for which spec file
covers which crate — or in that crate's own `README.md`.

## "Where do I get SNOMED CT data?"

This repository ships **no SNOMED CT content** — RF2 release files are
licensed material distributed by SNOMED International and national
release centres (e.g. the NLM in the US, free to affiliates in member
countries). Obtain a release under your own affiliate license; never
commit release files into this repo (`.gitignore` blocks `sct2_*`/
`der2_*`/`data/`). Everything in [`docs/tutorial.md`](tutorial.md) and
every crate README runs against tiny, hand-authored fixtures instead, so
you can exercise the whole API without one.

## "`SctId::parse` fails with a `CheckDigit`/`InvalidLength`/... error"

`SctId::parse` validates structurally and cryptographically (the
Verhoeff check digit, spec/04) — a failure almost always means the id is
genuinely malformed, not a bug in this workspace. Common causes:

- **`CheckDigit`**: the last digit doesn't match what Verhoeff's
  algorithm computes for the rest. If you're hand-typing a test id, it's
  probably not a real SCTID — see the next question.
- **`InvalidLength(n)`**: SCTIDs are 6–18 digits. A common mistake is
  typing a `sourceEffectiveTime` or a UUID where an SCTID belongs.
- **`NonDigit`** / **`LeadingZero`**: the input has non-digit characters,
  or a leading zero (SCTIDs never do).

## "I need a fake SCTID for a test — what should I use?"

Don't hand-type a "looks real" id — it's very likely to fail the
Verhoeff check, and even if it happens to pass, it might collide with a
real concept. Use `SctId::compose`:

```rust
use snomed_core::sctid::{ComponentType, SctId};

let id = SctId::compose(1001, ComponentType::Concept, None).unwrap();
```

Use an `item` of `1000` or higher so the composed id meets the 6-digit
short-format minimum (this workspace's own testing convention — see
`CLAUDE.md` rule 5). If you need a real, well-known concept instead
(root, a metadata concept, a common clinical example), use one of the
ones already verified throughout this codebase — `138875005` (SNOMED CT
Concept), `404684003` (Clinical finding), `64572001` (Disease),
`22298006` (Myocardial infarction) — rather than typing a new one from
memory; "looks like a real SCTID" and "is a real SCTID" have burned this
project's own development more than once (see `tasks.md`'s history).

## "`load_release_dir` / `snomed load` reports files as skipped"

This is very often not an error — check `LoadReport::skipped` (or
`snomed load`'s printed `skipped <path>: <reason>` lines) for why. A
file is skipped, never erred on, when its name doesn't parse as a
`ReleaseFileName`, when its `release_type` doesn't match what you asked
for (e.g. you loaded `Snapshot` but the file is under `Full/`), or when
its (content type, summary) combination isn't one this workspace's
loader recognizes yet. The one case that *is* a hard error: malformed
*data* inside a file the loader does recognize and claims to understand
(spec/02 rule 3) — that's a real bug in either the release or your
expectations about it, not a "just skip it" situation.

If you expect a specific refset type to load and it's being skipped,
check spec/08's table for its real `(pattern, summary)` — a very common
cause is a file name that doesn't match SNOMED's actual naming
convention (this project's own test fixtures have deliberately hit this
exact trap more than once, to exercise the skip path).

## "A refresh failed partway through loading RF2"

Keep the last published snapshot available while loading all inputs into a
fresh builder. If any directory fails, discard the builder. It can contain
rows accepted before the error, including rows that a corrected package
omits. After correction, rebuild from all required inputs and run your
validation before publishing the replacement. The same recovery applies to
Full history imports (spec/02 rule 5).

## Rehearsing a base edition and extension import

Use extracted local directories for the extension and the base release it
depends on. Build the example before timing it so that the peak resident
memory measurement covers the import process.

```sh
cargo build --release -p snomed-store --example rehearse_release
# macOS. Maximum resident set size is in bytes.
/usr/bin/time -l target/release/examples/rehearse_release "$base" "$extension"
# Linux with GNU time. Maximum resident set size is in KiB.
/usr/bin/time -v target/release/examples/rehearse_release "$base" "$extension"
```

Record the edition identifiers, release dates, OS, hardware, loaded and skipped
file counts, load and indexing time, validation time, peak resident memory
with its unit, and validation counts. Treat skipped files as inputs to review.
Check the module IDs and latest row dates reported for each directory.
These dates can precede the release date when a module has no recent
changes (spec/02 rule 6). The example exits with an error if either
directory contributes no Snapshot rows or validation reports findings. Share aggregate
measurements and keep RF2 files and detailed error output local.

If the report lists unverified module dependencies, check the versions
of the loaded modules against the distributor's release metadata. An
unchanged module can satisfy a dependency even when all its rows predate
the required version. Supply that module's confirmed version after the
directories in both examples. For instance, run the rehearsal with

```sh
target/release/examples/rehearse_release "$base" "$extension" \
    --module-version "$base_module=$base_version"
```

Use a module concept SCTID and an eight-digit date (`YYYYMMDD`). Repeat
the flag for other modules. For repeated IDs, the greatest date wins
regardless of argument order.
Missing target rows and versions below the required date still fail
validation (spec/08 rule 5). Keep the declarations with the run record.

### Comparing FHIR operations with a reference server

After the import rehearsal, use the [comparison example](../snomed-fhir/examples/compare_release.rs)
to check successful `$lookup`, `$subsumes`, and `$expand` answers offline.
Use an authorized reference server for the same release. Keep its responses
and the normalized capture outside the repository. Use synthetic case names
and exclude patient data. The example performs no network requests.

```sh
cargo run --release -p snomed-fhir --example compare_release -- \
    "$module" "$date" "$dialect" "$capture" "$base" "$extension"
```

Omit `"$extension"` for a standalone edition. Append the same
`--module-version` flags used in the rehearsal. The comparison rejects
module versions later than `"$date"`. Take the local edition
module SCTID, eight-digit release date, and language refset SCTID from
your deployment. Confirm the server's language selection maps to this
same dialect. The example checks these values against the capture.
The local module concept must be active and own rows in the last
directory. Its Snapshot filenames must match the requested release date.
Each directory must contribute rows and none may be newer than that date.
At least one active description in the combined store must have active
membership in the dialect. Skipped files or validation findings require
review before comparison. Several modules may satisfy these checks, so
confirm the edition against your distribution's release metadata.

Prepare a UTF-8 file with literal tabs between fields, one row per line,
without quoting. Start with one `reference` row, followed by named cases.
Use only ASCII letters, digits, dots, underscores, plus signs, and hyphens
for the reference software version and unique case names. The example
includes those labels in the report.

| First field | Remaining fields in order |
|---|---|
| `reference` | Server software version, edition module SCTID, YYYYMMDD, language refset SCTID |
| `lookup` | Case name, concept SCTID, exact display text (empty final field for an absent display) |
| `subsumes` | Case name, code A, code B, outcome (`equivalent`, `subsumes`, `subsumed-by`, `not-subsumed`) |
| `expand` | Case name, canonical unversioned implicit value set URL, `activeOnly` (`true` or `false`), total |
| `page` | Zero-based offset followed by one field per concept SCTID |

Use an unfiltered, single-system expansion. Follow each `expand` row
immediately with every page, starting at zero. A zero total takes no
pages. The example checks offsets and distinct codes against the total
before comparing the complete sets regardless of code order.

Exit 0 means all cases matched. Exit 1 indicates a difference or an
output failure. Exit 2 means input or context checks failed. Record case
names, versions, counts, and reasons. For an expansion, `missing` counts
codes present only on the reference server and `extra` counts codes
present only locally. Investigate differences locally before sharing
aggregate findings.

## "ECL / OWL parsing fails with `NotYetImplemented`"

Both `snomed-ecl` and `snomed-owl` implement real, documented subsets of
their respective languages (spec/10, spec/12), not the full grammar. A
`NotYetImplemented` error names exactly which construct isn't supported
— check `spec/10-ecl-unimplemented.md` (ECL) or spec/12's "Not yet
implemented" section (OWL) to confirm it's a known gap (and see spec/10
rule 9 specifically: not every ECL gap gets a *named* error yet, some
still surface as a generic lex/parse error — that file explains which). This is intentional: neither crate will
ever silently accept unsupported syntax and evaluate it as something
else, or as nothing.

## "`classify`/`necessary_normal_form` seems to be missing an attribute"

Check `ClassificationReport::skipped` / `NecessaryNormalFormReport::skipped`
— both report every construct they recognized but couldn't model (via
`SkippedConstruct`), rather than silently dropping it. Common causes:
`DataHasValue` (concrete values aren't classified, spec/13), a role
group or attribute filler that isn't a plain concept reference
(spec/14), or `ReflexiveObjectProperty`/`SubDataPropertyOf` (not
modeled, spec/13). `snomed classify`/`nnf` print these directly in
their output.

## "Why zero external dependencies?"

A deliberate, standing design decision (`CLAUDE.md` rule 2,
`AGENTS.md`), not an oversight — every parser, every JSON serializer,
every PRNG (benchmarks' and `snomed-fake`'s), is hand-rolled. The one
exception, decided 2026-12-21, is `snomed-cli`'s argument parser: `clap`,
builder API, default features off — four packages, all MIT OR Apache-2.0,
none in any library crate. Adding a dependency is a
`plan.md`-level decision, not something to reach for out of convenience;
see `plan.md`'s "Risks & watch items" for the current thinking on this.

The two places that genuinely need external crates — `libfuzzer-sys` for
fuzzing and `criterion` for benchmarking — live in packages *outside* the
workspace (`fuzz/`, `benches/`), each with its own `Cargo.toml` and an
empty `[workspace]` table. So `cargo build`, `cargo test`, and
`cargo clippy` build nothing but this repository's own code plus clap,
and the published library crates carry no dependencies at all,
dev-dependencies included.

## "What Rust version do I need?"

The current stable release minus two — 1.99 at the time of writing,
with the exact value in the root `Cargo.toml`'s `rust-version` and a CI
job that checks it. It moves whenever stable does; the policy is
[`spec/rust-msrv-n-minus-2/index.md`](../spec/rust-msrv-n-minus-2/index.md). If
`cargo build` reports "package requires rustc 1.x or newer", run
`rustup update`.

Fuzzing is the one exception: `libfuzzer-sys` needs nightly
(`cargo +nightly fuzz run ...`), which is exactly why `fuzz/` is not a
workspace member.

## "My ECL query returned concepts that aren't under what I asked for"

Almost certainly one of the three forms whose result is deliberately
*not* a subset of the focus set. They are the only ones, and each has a
distinctive shape:

| You wrote | You got back |
|---|---|
| `<< 404684003 . 363698007` | the finding **sites** of those findings — body structures, not findings |
| `^ 723264001` | the reference set's **members** — not the reference set |
| `^R 80891009` | the reference **sets containing** that concept — not the concept |

Dot notation (`.`) is the one that surprises people most, because it
reads like a field access on the focus set. It is defined as sugar for
the reverse-flag refinement `* : R 363698007 = << 404684003`
([`spec/10`](../spec/10-ecl.md) rule 15), and the two spellings are
tested against each other, so if one looks wrong the other will look
wrong the same way.

Two related non-bugs, both consequences of that definition:

- **Dot notation doesn't filter to active concepts.** `*` in ECL is
  every concept in the store, not every active one, so neither is `.`'s
  output. Add `{{ C active = true }}` if you want only active ones.
- **Dot notation ignores relationship groups.** An ungrouped refinement
  does too. `A . a` cannot express "the morphology grouped with *this*
  finding site" — that needs `{ }`, which the dotted form has no syntax
  for.

And one that is a real, deliberate quirk: `^` returns RF2 *membership*,
which is `referencedComponentId` of any refset type — so
`^ 900000000000509007` (a Language refset) returns **description** ids,
not concept ids, and `^ *` includes them. Whether `^` should filter to
concepts is an open question, priced in [`plan.md`](../plan.md) under
"Open decisions". `^R` has no such ambiguity: it is defined over
concept-referencing refsets only.

## "The same query printed things in a different order last run"

That should be impossible now, and it's worth reporting if you see it.
Store query results are sorted before they're exposed (component ids
ascending, refset member rows by member UUID), specifically so output is
byte-identical between runs — [`spec/09`](../spec/09-versioning.md)
rules 5-6. The exception is genuinely *set*-valued results
(`ancestors`, `descendants`, ECL's `evaluate`): those
are `HashSet`s by type, and callers that render them sort first — as
`snomed ecl` and `$expand` both do.

## "How do I run the fuzz targets or the benchmarks?"

```sh
cargo install cargo-fuzz                       # once
cd fuzz && cargo +nightly fuzz list            # what exists
cargo +nightly fuzz run ecl_parse corpus/ecl_parse seeds/ecl_parse \
  -- -max_total_time=60

cargo bench --manifest-path benches/Cargo.toml            # measure
cargo bench --manifest-path benches/Cargo.toml -- --test  # just check they run
```

Both are documented in [`spec/rust-fuzz.md`](../spec/rust-fuzz.md) and
[`spec/rust-bench.md`](../spec/rust-bench.md), including what each target
asserts and what each benchmark measures.

## Running a specific test / one crate's tests

```sh
cargo test -p snomed-classify                    # one crate, all its tests
cargo test -p snomed-ecl parses_attribute_group  # one crate, matching tests
cargo test --workspace                           # everything
```

## Still stuck?

- [`plan.md`](../plan.md) has the phase-by-phase history and the
  reasoning behind non-obvious decisions; the closed phases' full
  narrative is in [`docs/plan-archive.md`](plan-archive.md).
- [`tasks.md`](../tasks.md) has a granular, dated log of what was built,
  what broke, and how it got fixed — genuinely useful for "has this
  exact problem come up before" (search it before assuming something is
  a new bug).
- Each `agents/*-engineer.md` file documents the gotchas specific to the
  crate it covers, written for exactly this situation.
