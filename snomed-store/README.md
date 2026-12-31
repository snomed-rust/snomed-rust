# snomed-store

SNOMED® store.

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work.

Two in-memory stores built from parsed RF2 rows:

- **`SnapshotStore`** — "what does the terminology look like now": one
  latest version per component, plus derived indexes for hierarchy and
  reference-set queries. This is what most consumers want.
- **`HistoryStore`** — "what did it look like at some point in time": keeps
  every version of a component, sorted by `effectiveTime`, with
  point-in-time reconstruction. Built from Full-view files specifically.

Both are order-independent: insert rows in any order (any mix of Full,
Snapshot, and Delta) and get the same result — and *deterministic*, which
is the stronger promise: sequences come back in a fixed order (component
ids ascending, refset members by UUID), so two runs of the same program
on the same rows produce byte-identical output rather than merely equal
sets (spec/09 rules 5-6).

## What it implements

| Spec | Covers |
|---|---|
| [`spec/02-release-types.md`](../spec/02-release-types.md) | Directory-loading rules (`load_release_dir`) |
| [`spec/07-relationship-file.md`](../spec/07-relationship-file.md) | IS-A hierarchy = active + inferred + `typeId 116680003` rows, and only those; acyclicity, referential integrity, and rootless-concept detection via `validate()` |
| [`spec/07-identifier-file.md`](../spec/07-identifier-file.md) | Alternate identifier snapshot resolution (`(identifierSchemeId, alternateIdentifier)`) and full version history |
| [`spec/08-refset-files.md`](../spec/08-refset-files.md) | Refset membership = `refsetId` + `referencedComponentId` + active, uniform across every refset type; module-dependency validation (`spec/08` rule 5) via `validate()` / `validate_with_module_versions()` |
| [`spec/09-versioning.md`](../spec/09-versioning.md) | Snapshot construction (latest wins) and History construction (keep every version) |

## `SnapshotStore`

```rust
use snomed_store::SnapshotStore;
use snomed_rf2::release_type::ReleaseType;
use std::path::Path;

let mut builder = SnapshotStore::builder();
let report = builder.load_release_dir(Path::new("./SnomedCT_.../Snapshot"), ReleaseType::Snapshot)?;
println!("loaded {} files, skipped {}", report.loaded.len(), report.skipped.len());

let store = builder.build();
# Ok::<(), snomed_store::LoadError>(())
```

`load_release_dir` recursively walks the directory, routes each file by
name to the right typed reader, and reports (never errors on) file names
that don't parse as RF2 release names or content types this crate doesn't
load yet — see `LoadReport`. It *does* error on malformed data inside a
file it recognized and started reading; that's real data corruption, not
an anomaly to shrug off. You can also build a store purely
programmatically with `add_concept`/`add_concepts`,
`add_description(s)`, `add_relationship(s)`, and one `add_x_member(s)`
pair per refset type, then call `.build()`. Alternate identifiers use
`add_alternate_identifier(s)`.

`LoadReport::module_effective_times` records the latest row date per
module in this directory load (spec/02 rule 6). A header-only file counts
as loaded but contributes no module. Use release metadata for declared
module versions (spec/08 rule 5).

The directory-walking/file-selection half of `load_release_dir` is also
available standalone as `list_release_files(dir, release_type)`,
`list_all_release_files(dir)`, and
`list_all_release_files_with_skips(dir, &mut skipped)`, for callers that want
to route each recognized file somewhere other than a `SnapshotStoreBuilder`.
`snomed export`'s whole-release-directory mode uses
`list_all_release_files_with_skips` so it can protect inputs across all
release views and report malformed filenames without loading a store or
duplicating the walk-and-filter logic.

Query surface (all `O(1)` or index-backed except the transitive-closure
methods, which do a cycle-safe breadth-first search):

```rust
# use snomed_store::SnapshotStore;
# use snomed_core::sctid::SctId;
# fn f(store: &SnapshotStore, mi: SctId, finding: SctId, description_id: SctId) {
store.concept(mi);                          // -> Option<&Concept>
store.resolve_alternate_identifier(mi, "external-code"); // scheme SCTID + code -> Option<SctId>
store.is_active(mi);                        // -> bool
store.fsn(mi);                              // -> Option<&Description>
store.preferred_term(mi, snomed_core::constants::US_ENGLISH_LANGUAGE_REFSET);
store.acceptability(snomed_core::constants::US_ENGLISH_LANGUAGE_REFSET, description_id); // -> Option<SctId>, Preferred/Acceptable
store.parents(mi);                          // -> &[SctId]  (direct)
store.children(mi);                         // -> &[SctId]  (direct)
store.ancestors(mi);                        // -> HashSet<SctId>  (transitive)
store.descendants(mi);                      // -> HashSet<SctId>  (transitive)
store.subsumes(finding, mi);                // -> bool  (reflexive: finding == mi or finding is an ancestor)
store.is_member(snomed_core::constants::ICD10_EXTENDED_MAP_REFSET, mi); // -> bool, any refset type
store.refset_members(snomed_core::constants::US_ENGLISH_LANGUAGE_REFSET); // -> impl Iterator<Item = SctId>
store.refset_ids(); // -> impl Iterator<Item = SctId>, every refsetId with active content
store.refsets_containing(mi); // -> impl Iterator<Item = SctId>, the reverse: refsets whose members include this concept
# }
```

Plus per-refset-type accessors (`association_members`,
`attribute_value_members`, `simple_map_members`, `extended_map_members`,
`owl_expression_members`, `module_dependency_members`,
`refset_descriptor_members`, `description_type_members`,
`mrcm_domain_members`, `mrcm_attribute_domain_members`,
`mrcm_attribute_range_members`, `mrcm_module_scope_members`,
`ordered_component_members`, `ordered_association_members`,
`component_annotation_members`, `member_annotation_members`) that return
the full typed member rows rather than just a scalar, and
`relationships_of`/`relationship_concrete_values_of` for the raw
relationship data hierarchy queries are built on top of.

### Validation

Historical associations read in two directions, and the store indexes
both: `association_members(refset, component)` answers "what replaced
this retired concept?" (the direction the RF2 rows are written in), and
`association_sources(refset, target)` answers "which retired concepts
point at this active one?" — the question a data migration actually asks.
Neither is derivable from the other without scanning every member.

`store.validate()` checks referential integrity, IS-A acyclicity, and
the direct parents of active non-root concepts (spec/07 rule 2), and
returns a `ValidationReport`:

```rust
# use snomed_store::SnapshotStore;
# fn f(store: &SnapshotStore) {
let report = store.validate();
if !report.is_clean() {
    for id in &report.conflicting_member_ids { /* UUIDs used by multiple member types */ }
    for id in &report.dangling_member_components { /* member ids whose referencedComponentId doesn't resolve */ }
    for id in &report.dangling_annotation_members { /* annotation ids whose referencedMemberId doesn't resolve */ }
    for id in &report.contradictory_component_ids { /* two different rows for the kept version */ }
    for id in &report.contradictory_member_ids { /* the same, for refset members */ }
    for (scheme, code) in &report.contradictory_alternate_identifiers { /* and identifiers */ }
    for id in &report.concepts_with_only_inactive_parents { /* every IS-A parent resolves and is inactive */ }
    for id in &report.cyclic_concepts { /* concept ids sitting on an IS-A cycle */ }
    for id in &report.dangling_description_concepts { /* description ids whose conceptId doesn't resolve */ }
    for id in &report.dangling_relationship_sources { /* relationship ids whose sourceId doesn't resolve */ }
    for id in &report.dangling_relationship_destinations { /* ... destinationId ... */ }
    for id in &report.rootless_concepts { /* active concepts with no IS-A parent */ }
    for id in &report.unsatisfied_module_dependencies { /* module dependency rows whose target is absent or declared older than required */ }
    for id in &report.unverified_module_dependencies { /* module dependency rows whose target has loaded rows, no declared version, and older observed row dates */ }
}
# }
```

Every field lists the id of the *offending* component, not the missing
target. Cycle detection is an iterative (non-recursive) DFS over the same
`sourceId -> destinationId` IS-A edges hierarchy traversal uses, so it
survives arbitrarily deep chains without blowing the stack — and, unlike
plain traversal (which is already cycle-safe by construction and simply
won't hang), it reports exactly which concepts are *on* the cycle, not
concepts that merely lead into one. Every reference set member's
`referencedComponentId`, active or not, must resolve too, and so must a
member annotation's `referencedMemberId` (spec/08 rule 6). Other SCTID
columns, such as `refsetId` and `targetComponentId`, are not checked. An
extension loaded without its base reports its references into the base.

## `HistoryStore`

```rust
use snomed_store::HistoryStore;
use snomed_core::time::EffectiveTime;
# use snomed_core::sctid::SctId;
# fn f(mi: SctId) -> Result<(), Box<dyn std::error::Error>> {

let mut builder = HistoryStore::builder();
builder.load_release_dir(std::path::Path::new("./SnomedCT_.../Full"))?; // always Full — see below
let store = builder.build();

let history = store.concept_history(mi);            // -> &[Concept], oldest to newest
let as_of = store.concept_at(mi, EffectiveTime::parse("20200101")?); // -> Option<&Concept>
# Ok(()) }
```

`HistoryStoreBuilder::load_release_dir` has no `release_type` parameter —
it always filters to Full, because history built from Snapshot or Delta
rows would be silently incomplete (spec/09 rule 2). `concept_at`/
`description_at`/`relationship_at`/`relationship_concrete_value_at` and
`alternate_identifier_at` return
the version with the greatest `effectiveTime <= at`, i.e. "what was true as
of this date" — `None` if the component didn't exist yet, or is unknown
entirely. Scope: everything a release ships — all four SCTID component types
(including `RelationshipConcreteValues`, kept separate from ordinary
relationships: same partition, different component type), alternate
identifiers keyed by scheme and code, and all eighteen refset member
types, keyed by member UUID rather than SCTID
(`store.language_member_history(uuid)`,
`store.language_member_at(uuid, at)`). No type answers for another, so a
wrong-type lookup returns empty rather than a mixed answer.

That last part is what answers the questions a snapshot structurally
can't: acceptability and refset membership live in member rows, so "when
did this become the preferred term?" is a member-history question.

## Design notes

- **Hierarchy is exactly**: `active == true`, `characteristicTypeId ==`
  inferred, `typeId == 116680003 |is a|`. Stated relationships (pre-2019:
  the `StatedRelationship` file; since: the OWL expression refset) are
  stored and queryable via `relationships_of`, but never contribute to
  `parents`/`children`/`ancestors`/`descendants`/`subsumes`.
- **Membership is uniform across refset types.** `is_member`/
  `refset_members` reflect `refsetId` + `referencedComponentId` + active
  from *any* refset a component appears in — a description's Language
  refset membership and a concept's ICD-10 map membership are both just
  "membership", not special-cased by which extra columns that refset type
  happens to carry (spec/08 rule 4). `refset_ids` is the same unified
  index's key set — "every refsetId with active content" falls out for
  free once membership itself is unified, no separate index needed.
- **...but its reverse is concept-only.** `refsets_containing` answers
  "which refsets is this concept in?", and indexes referenced components
  in the Concept partition alone. That is the scope of the question, not
  a size compromise: ECL's `^R`, the operator it backs, is defined only
  over "reference sets whose referenced components are concepts", and the
  rows the restriction drops are exactly the Language refsets' millions
  of description memberships (spec/09's derived-index list, spec/10
  rule 17). Passing a description id returns nothing rather than an
  error.
- **No precomputed transitive closure.** Benchmarked at International
  Edition scale (`snomed-store/examples/benchmark_synthetic_release.rs`)
  — on-demand breadth-first search is µs-scale even at ~370k concepts, with
  enormous headroom versus any plausible query budget. See `plan.md`
  Phase 4 for the numbers and the reasoning; revisit only if a real-release
  profile says otherwise.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
