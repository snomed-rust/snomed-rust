# Lessons from FerroTERM

Reviewed 8 December 2026 at [FerroTERM commit 396eb77](https://github.com/FerroHEALTH/FerroTERM/tree/396eb77ca3317917210a8b916db68ffb1565c765).
FerroTERM serves several terminologies over FHIR. This workspace supplies
SNOMED CT operations over a caller's snapshot, with HTTP owned by
`fhir-loco`. The strongest overlap is in testing answers that both systems
can compute. The recommendations below concern our own implementation.
FerroTERM declares BUSL-1.1 at the repository root and Apache-2.0 for its
RF2 crate. [Local FHIR scope](../../11-fhir.md) · [FerroTERM license](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/LICENSE) · [RF2 manifest](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/crates/rf2/Cargo.toml)

## Check the ECL parser against a pinned corpus

FerroTERM's corpus test enumerates the official ECL 2.3 example files,
checks that all 121 are present, and parses each printed expression back to
the same tree. Our fuzz target already checks determinism on identical input.
The independent examples answer a different question that we can test with
the existing public parser. [FerroTERM corpus test](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/crates/sct-ecl/tests/it/corpus.rs) · [Corpus provenance](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/crates/sct-ecl/vendor/PROVENANCE.md) · [Local fuzz target](../../../fuzz/fuzz_targets/ecl_parse.rs)

**Local result on 8 December 2026: 109 accepted, 12 rejected.** With the
current working tree at base `416ae47`, a temporary Rust caller read each
`examples/**/*.txt` file at grammar commit `b0e0710` as UTF-8 and passed its
unchanged contents to `snomed_ecl::parse` once. This measures parsing only.
The example numbers below identify every rejection. [Pinned examples](https://github.com/IHTSDO/snomed-expression-constraint-language/tree/b0e07105ae395821bcc953f3d6084b57dc7bef2c/examples) · [Pinned ABNF](https://github.com/IHTSDO/snomed-expression-constraint-language/blob/b0e07105ae395821bcc953f3d6084b57dc7bef2c/syntax/abnf-brief.txt)

| Example numbers | Local result | Recommended disposition |
|---|---|---|
| 9.4.1, 9.4.3 | `UnexpectedToken` for numeric active values | Fix first. The ABNF explicitly admits `1` and `0` in `activeValue`. Map them to the existing true and false variants for concept, description, and member filters. Keep the separate `booleanValue` production scoped to its word forms. |
| 8.5.1 | `UnexpectedKeyword` for description `id` | Specify the description-ID filter, including sets and inequality. Test two descriptions on one concept so a conjunction must match the same description. |
| 9.3.7 | `InvalidEffectiveTime` for the empty string | ECL permits an empty time literal. Decide how it matches a published-only snapshot, and document that separately from RF2 date parsing. |
| 2.8, 2.9, 2.10, 2.14 | `InvalidSctId` on six-digit IDs | Record the SCTID validation reason and exercise the same grammar shapes with generated valid identifiers. Preserve the partition and length checks in spec/04. |
| 8.4.4 | `UnknownDialectAlias` | Document the example's `en-nhs-clinical` alongside the project's fixed alias policy. |
| 1.10, 10.1.4, 2.11 | `NotYetImplemented` | Retain named outcomes for alternate identifiers, member field selection, and boolean concrete comparisons. |

Make the check repeatable against an operator-supplied grammar checkout.
Classify each case by path and expected result or error kind. A missing
example, a newly rejected example, or an unexpected success should prompt
review. Keep the routine regression tests synthetic and offline.
[Local filter semantics](../../10-ecl-filters.md) · [Documented ECL limits](../../10-ecl-unimplemented.md)

### Repeating the check

On 15 December 2026 the parser accepted 113 examples. The remaining
eight rejections are checked by path and error. Four examples use a
six-digit placeholder with partition 11, which requires at least 11
digits (spec/04 rule 2). Synthetic tests exercise those shapes with
generated identifiers. Example 8.4.4 uses `en-nhs-clinical` where the
supported Appendix C alias is `en-x-nhs-clinical`. The other three use
the unsupported features in the table above.

From the workspace root, point `ECL_GRAMMAR` at an absolute path to a
clean checkout of the [pinned revision](https://github.com/IHTSDO/snomed-expression-constraint-language/tree/b0e07105ae395821bcc953f3d6084b57dc7bef2c).
The test reads the example paths from that commit and checks the working
tree before parsing. Routine workspace tests need no checkout.

```sh
ECL_GRAMMAR=/path/to/snomed-expression-constraint-language \
  cargo test -p snomed official_ecl_examples -- --ignored
```

## Establish which refsets a FHIR expansion should list

FerroTERM's December comparison with Snowstorm Lite reports 26 agreements
in 30 comparisons over one International Edition. One divergence was the
bare `?fhir_vs=refset` URL. HL7 defines it in terms of refsets explicitly
defined in the edition. On 8 December, `expand` took the keys of the active
membership index and dropped identifiers without a loaded concept. An active
refset concept whose last member was inactivated could disappear from that
index even though the concept and its descriptor were still present.
[Upstream run and divergences](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/conformance/differential/runs/2026-12-07-snowstorm-lite-int-20261101.md) · [HL7 R4 implicit value sets](https://hl7.org/fhir/R4/snomedct.html#implicit) · [Local expansion and tests](../../../snomed-fhir/src/expand.rs)

On 15 December 2026 [spec/11 rule 8](../../11-fhir.md) settled the
partial-snapshot policy. An active order-zero descriptor or active
membership identifies a refset. Individual expansions and ECL membership
still use only active members. The test
`bare_refsets_include_explicit_definitions_independently_of_members`
checks both URL forms on a synthetic snapshot with empty, inactive-only,
and populated refsets.
[RF2 descriptor columns](../../08-refset-files.md) · [FHIR expansion contract](../../11-fhir.md)

For an operator with licensed data, extend the existing release rehearsal
with an optional comparison against a reference server. Require the same
edition module, release date, and dialect before comparing displays. Compare
the subsumption outcome and the complete expansion code set across all pages.
Record the versions, case names, counts, and reasons for disagreements.
Keep raw terms and response bodies with the operator. The December result is
FerroTERM's reported run. A comparison involving this workspace is still open.
[FerroTERM comparison method](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/conformance/differential/README.md) · [Local rehearsal](../../../docs/troubleshooting.md)

The optional `compare_release` example compares a local capture of
successful operations with a validated Snapshot. The operator supplies the
local edition module, date and language refset independently of the capture
(spec/11, "System and version URIs"). Require matching context, a matching
release date on the selected edition's files and an active module concept.
Load the base before any extension (spec/02 rule 5). Each directory must
contribute rows and none may postdate the requested release. The final
directory must contain rows owned by the selected module (spec/02 rule 6).
A module's last change can predate the release. Accept authoritative module
versions from the operator (spec/08 rule 5). Reject any declaration later
than the selected release before comparing. Require at least one active
language member for an active description in the combined Snapshot for
the requested dialect. Keep HTTP and resource handling in the host.

Compare display text exactly, distinguish missing displays, and compare
the ordered pair's subsumption outcome. Require contiguous reference
expansion pages from offset zero with distinct concept codes up to the
reported total. Compare the complete set with the unpaged local expansion
under the same `activeOnly` flag. Reject malformed or incomplete captures
and fail on any disagreement. Report named cases, versions, counts and
reasons without echoing display strings, case inputs or response bodies.

## Measure repeated hierarchy queries before pricing an index

FerroTERM's graph builder computes ancestor and descendant bitmaps offline
and rejects cycles. Our store walks the graph on demand and supports queries
on cyclic data. The local benchmark samples 200 concepts and tests
subsumption from the root. It does not tell an embedder at what query volume
precomputation would repay its build time and memory on their workload.
[FerroTERM closure implementation](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/crates/concept-graph/src/closure.rs) · [Local store benchmark](../../../benches/benches/store.rs) · [Snapshot semantics](../../09-versioning.md)

Keep the on-demand traversal as the baseline. Measure repeated broad
queries and repeated queries on a small subtree of a seeded, multi-parent
hierarchy. Report build time, peak resident memory, query volume, and time
per query on the same machine. Pursue a std-only index experiment only if a
consumer workload shows traversal is a bottleneck. Compare result IDs on
partial and cyclic graphs before considering adoption.
[Benchmark policy](../../rust-bench.md) · [FerroTERM measurement conditions](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/bench/records/2026-09-23-apple-m2/README.md)

The [15 December baseline](../../../BENCHMARKS.md#repeated-descendant-queries)
records build time, process peak RSS, and repeated query costs on a seeded
multi-parent hierarchy. Keep on-demand traversal pending consumer evidence.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO.
