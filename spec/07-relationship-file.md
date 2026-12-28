# 07 — Relationship Files

Files:
- `sct2_Relationship_<ReleaseType>_<CountryNamespace>_<Date>.txt` — inferred
  (distribution normal form) relationships. **This is the file hierarchy
  queries use.**
- `sct2_StatedRelationship_...` — historical; stated definitions moved to the
  OWL Expression refset (`sct2_sRefset_OWL...`) from the 2019 releases onward.
- `sct2_RelationshipConcreteValues_...` — like Relationship but with a literal
  `value` column instead of `destinationId` (numbers/strings, e.g. drug
  strengths).

## Columns (Relationship, StatedRelationship)

| # | column | type | notes |
|---|---|---|---|
| 1 | `id` | SCTID | relationship partition (02/12) |
| 2 | `effectiveTime` | YYYYMMDD | |
| 3 | `active` | 0/1 | |
| 4 | `moduleId` | SCTID | |
| 5 | `sourceId` | SCTID | source concept |
| 6 | `destinationId` | SCTID | destination concept |
| 7 | `relationshipGroup` | integer ≥ 0 | 0 = ungrouped; equal nonzero values group role attributes |
| 8 | `typeId` | SCTID | attribute concept, e.g. `116680003 \|is a\|` |
| 9 | `characteristicTypeId` | SCTID | see below |
| 10 | `modifierId` | SCTID | always `900000000000451002 \|existential\|` in practice |

## Columns (RelationshipConcreteValues)

Identical to Relationship/StatedRelationship except column 6:

| # | column | type | notes |
|---|---|---|---|
| 6 | `value` | concrete value | see below, in place of `destinationId` |

### `value` wire format

- A decimal number: prefixed with `#`, e.g. `#500`, `#12.5`, `#-3`. The
  digits after `#` MUST form a valid decimal literal (optional leading `-`,
  digits, at most one `.` with a digit on both sides).
- A string: wrapped in double quotes, e.g. `"250mg"`. The value is everything
  between the first and last `"` character.
- Used for concrete domains — e.g. numeric drug strengths that don't warrant
  their own concept.

## characteristicTypeId values

- `900000000000011006` — inferred relationship (Relationship file).
- `900000000000010007` — stated relationship (legacy StatedRelationship file).
- `900000000000227009` — additional relationship (non-defining).

## Rules

1. `id` MUST carry a relationship partition identifier (02 or 12),
   enforced per file exactly as in [05-concept-file.md](05-concept-file.md)
   rule 1. The same check applies to `RelationshipConcreteValues` rows,
   whose ids are relationship ids too.
2. The subtype hierarchy is the set of **active** rows with
   `typeId = 116680003` in the **inferred** file: `sourceId` is the child,
   `destinationId` the parent. Every active concept except the root
   `138875005` has at least one active IS-A row.
   For each active concept except the root, `SnapshotStore::validate()`
   reports an empty `parents()` list under `rootless_concepts`. If the list
   is nonempty and every parent resolves to an inactive concept, report
   the child under `concepts_with_only_inactive_parents`. Report each child
   once, in ascending id order. A missing parent is handled under rule 5
   and leaves its activity unknown. These checks concern direct parents.
   Hierarchy queries still follow active inferred IS-A rows regardless
   of the activity of either endpoint.
3. The hierarchy MUST be acyclic; `snomed-store` treats a detected cycle as
   data corruption. Traversal (`ancestors`/`descendants`/`subsumes`) is
   cycle-safe by construction (bounded BFS) so a cycle can never hang a
   query. On cyclic paths, `ancestors` and `descendants` exclude the starting
   identifier, `is_ancestor_of(a, b)` agrees with membership of `a` in
   `ancestors(b)`, and `subsumes(a, a)` remains true.
   `SnapshotStore::validate()` MUST report each identifier on a cycle of
   active inferred IS-A edges exactly once, in ascending order. This includes self-loops
   and every branch of overlapping cycles. An identifier qualifies if
   following one or more parent edges can return to that identifier.
   Missing endpoint records are also reported under rule 5.
4. `relationshipGroup` numbers are only meaningful within one source concept.
5. `sourceId` and `destinationId` MUST both resolve to a concept present in
   the same release view. `SnapshotStore::validate()` reports any
   relationship whose `sourceId` or `destinationId` doesn't resolve
   (`dangling_relationship_sources` / `dangling_relationship_destinations`)
   rather than treating a dangling reference as silently absent from
   hierarchy/attribute queries. For a concrete-value relationship, check
   `sourceId` by the same rule. Its `value` is a literal.
