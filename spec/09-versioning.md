# 09 — Versioning, Modules, and Snapshot Semantics

## effectiveTime

`YYYYMMDD`, the date a version becomes effective. The day must exist in
the specified month. February has 29 days in leap years. A year divisible
by four is a leap year unless it is a century year, in which case it must
be divisible by 400. Lexicographic, numeric, and chronological ordering
agree, so a store may compare dates as integers. A component
row supersedes another row with the same id iff its `effectiveTime` is
greater.

## active

`1` or `0`. Inactivation is versioning, not deletion: an inactive component's
latest row stays in every Snapshot. Inactivated concepts usually gain
attribute-value refset members giving the reason (ambiguous, duplicate,
outdated, erroneous, …) and association refset members pointing at
replacements.

## moduleId

Every row belongs to a module — the unit of release ownership. The
International Edition uses `900000000000207008` (core) and
`900000000000012004` (model component). Extensions release their own modules;
the Module Dependency refset (`900000000000534007`) declares which module
versions a module depends on.

## Snapshot construction (normative for `snomed-store`)

Given any mix of Full, Snapshot, and Delta rows:

1. Maintain one slot per component id, per alternate-identifier composite
   key `(identifierSchemeId, alternateIdentifier)`, and per refset member
   UUID across all member types. Validation reports each UUID found in
   multiple types once, in ascending order. Resolve conflicts before
   building either typed or shared indexes. History remains per type.
2. On insert, replace the slot only if the incoming `effectiveTime` is
   strictly greater than the stored one.
3. Insertion order MUST NOT affect the result (last-write-wins keyed by
   effectiveTime, not by arrival).
4. After loading, the store exposes only latest-version rows. For the
   four SCTID **component** types (Concept, Description, Relationship,
   RelationshipConcreteValue) and alternate identifiers, `active` filtering is applied at query
   time, not load time — inactive latest rows stay retrievable
   (`store.concept(id)` returns an inactive concept; `active_concepts()`
   filters). For **refset members**, inactive rows are dropped when the
   derived indexes are built (`build()`): every membership/acceptability
   index is active-only by construction, so "was this ever a member?" is a
   `HistoryStore` question (below), not a `SnapshotStore` one.

   What a snapshot keeps of the *rows* themselves differs by refset type,
   and the difference is load-bearing for anything that wants to filter on
   a member's own columns: Simple refsets are reduced to a
   `(refsetId, componentId)` membership set and Language refsets to a
   `(refsetId, descriptionId) -> acceptabilityId` map, keeping no *typed*
   rows, while the other sixteen types retain their typed rows behind
   per-type accessors (`association_members`, `extended_map_members`, …),
   **active members only**. Simple/Language are reduced rather than kept
   as typed rows because they are the two with the most members by
   far — a release's language refset alone runs to millions of rows.

   A second, separate index — `member_rows`/`member_components` — retains
   every refset type's members **stripped to their shared six columns**
   (`RefsetMemberCore`: id, `effectiveTime`, `active`, `moduleId`,
   `refsetId`, `referencedComponentId`), **active and inactive alike**,
   keyed by `(refsetId, referencedComponentId)`. This is what backs
   `snomed-ecl`'s `{{ M ... }}` member filter constraint (spec/10 rule
   18): a member filter can ask for a row's own `active`/`moduleId`/
   `effectiveTime`, including `active = false`, and evaluating it has no
   way to know statically which refset *type* a given `refsetId` names,
   so it needs one type-erased view that spans all eighteen types rather
   than eighteen typed ones. It deliberately does **not** replace the
   per-type/reduced structures above — those stay active-only, exactly as
   before, so no existing accessor's behavior changes — it is purely
   additive. Decided 2026-08-30 (`plan.md`'s "Open decisions", option 1):
   retain rows for all eighteen refset types rather than make
   `snomed-ecl::evaluate` fallible. A `RefsetMemberCore` is 48 bytes, but
   nearly every `(refsetId, referencedComponentId)` key holds one row, so the
   map entry and the group's own allocation cost about as much again. Every
   group of rows MUST therefore be stored without spare capacity: room for
   four rows, which a growing vector reserves for its first, would more than
   double the index.

   A third index — `member_refsets`/`all_member_concepts` — is
   `member_rows`'s reverse, restricted to Concept referenced components
   (mirroring `refsets_containing`'s own scope, spec/10 rule 17): every
   refset with a row, active or inactive, referencing a given concept.
   This is what backs `^R X {{ M ... }}` (spec/10 rule 18) — `^R`'s own
   forward index, `refsets_containing`, is active-only, the same gap
   `member_rows` closed for `^`'s own `{{ M }}`. Cost is bounded the same
   way `refsets_containing` already is: concept-scoped, not spanning the
   Language refsets' millions of description memberships.

   A fourth change, decided 2026-09-03 (`plan.md`'s "Open decisions"):
   each of the sixteen typed per-type indexes above (`association_members`,
   `simple_map_members`, …) gains an active-and-inactive sibling —
   `association_member_rows`, `simple_map_member_rows`, and so on —
   retaining the type's own typed columns (not `RefsetMemberCore`'s
   shared six), including inactive rows. This is what backs `{{ M ... }}`
   field filters (`memberFieldFilter`, spec/10 rule 18) that ask about a
   refset-type-specific column — `mapTarget`, the first implemented, is
   only on `SimpleMapRefsetMember`/`ExtendedMapRefsetMember`, so it
   cannot be answered from `member_rows`'s type-erased view, which has no
   such column. Each existing active-only accessor is unchanged — same
   name, same `&[T]` return type, same active-only content — the new
   accessor is purely additive, at the cost of storing the active subset
   twice (once in each) rather than changing an existing accessor's
   signature into something that would have to filter, and therefore
   allocate, on every call. Priced 2026-09-03 in `plan.md`: measured
   (`std::mem::size_of`) at 80 bytes per `SimpleMapRefsetMember` and 144
   per `ExtendedMapRefsetMember`, both excluding each row's own `String`
   heap buffers.
5. Where two rows contend for one slot and their `effectiveTime`s are
   equal, the lexicographically greater Rust member type name wins across
   types (e.g. `SimpleRefsetMember` wins over `SimpleMapRefsetMember`).
   Within a type the tie MUST be broken deterministically by the rows'
   own content, independently of arrival and hash order.
   The store keeps the greater row under the component/member type's
   field order (`Ord`), so a snapshot is a pure function of the *set* of
   rows it was built from, not of the sequence.

   Two such rows are contradictory input: they claim different content
   for the same version of the same component, which a real release never
   ships. `SnapshotStore::validate` MUST report each component id, member id,
   and alternate identifier whose kept version had two different rows. The rule exists because nothing prevents a caller from loading
   two editions that disagree, or hand-building the rows — and because
   "whichever arrived first" is exactly the arrival dependence rule 3
   forbids. (Refset members contend by member UUID rather than component
   id, but resolve the same way.)
6. Query results MUST be deterministic across processes, not merely
   order-independent in their *content*. The derived indexes are built by
   iterating hash maps, whose order differs from run to run, so each index
   is sorted before it is exposed: component id sequences ascend by id
   (`descriptions_of`, `relationships_of`, `relationships_to`,
   `relationship_concrete_values_of`, `parents`, `children`), as do the
   whole-store sequences (`concepts`, `active_concepts`, `refset_ids`,
   `member_refset_ids`, `all_member_concepts`) and each refset's
   components (`refset_members`, `member_components`). Refset member groups
   ascend by member UUID. Set-valued results (`ancestors`/`descendants`)
   are unordered by type; callers that render them MUST sort.

## Derived indexes

After loading, `snomed-store` builds:

- association members by target (`(refsetId, targetComponentId) ->
  source components`), the reverse of the per-refset member index: a
  historical association is written on the inactive component, so
  "which retired concepts point at this active one" — the question a
  data migration asks — needs its own index;
- descriptions by concept id;
- relationships by source concept id, **and by destination concept id**
  (`relationships_to` — backing `snomed-ecl`'s reverse flag);
- relationship concrete values by source concept id
  (`relationship_concrete_values_of`);
- the IS-A graph (parents/children) from active inferred
  `typeId = 116680003` rows ([07-relationship-file.md](07-relationship-file.md));
- transitive closure queries (`ancestors`, `descendants`, `subsumes`) computed
  by breadth-first traversal on demand;
- acceptability keyed by `(languageRefsetId, descriptionId)`
  (`acceptability`, backing `preferred_term` and FHIR designations);
- the unified refset membership index keyed by `refsetId`
  (`is_member`/`refset_members`/`refset_ids` — spec/08 rule 4), built
  from **active** members only (see Snapshot construction rule 4).
- **and its reverse**, keyed by referenced *concept* id
  (`refsets_containing` — backing `snomed-ecl`'s `^R`, spec/10 rule 17).
  Concept-only is the operator's own scope, not a size compromise: ECL
  defines `^R` solely over "reference sets whose referenced components
  are concepts", and the rows that exclusion drops are exactly the
  Language refsets' millions of description memberships. Indexing those
  would cost the most memory to answer a question no caller can ask.

## History construction

Normative for `snomed-store`'s `HistoryStoreBuilder`/`HistoryStore`.

`SnapshotStore` deliberately discards every version but the latest — that's
what makes it fast and what most consumers want. `HistoryStore` is the
complementary, smaller-scope sibling for the audit-trail questions a
Snapshot can't answer ("what did this concept look like a year ago",
"when did this description's case significance change"):

1. `HistoryStore` retains **every** version of a component, keyed by
   component id, not just the latest.
2. Its input MUST be Full-view rows ([02-release-types.md](02-release-types.md)
   — Full is "the only view from which any historical point-in-time
   snapshot can be reconstructed"). `HistoryStoreBuilder::load_release_dir`
   enforces this itself by **file name**: it has no `release_type`
   parameter and skips every non-Full file (a Snapshot file in the same
   tree is ignored, with a test proving it). The silent-incompleteness
   caveat applies only to the manual `add_concept`/`add_description`/
   `add_relationship` path, where a Snapshot *row* is indistinguishable
   in shape from a single Full row for the same id — there, and only
   there, the caller is responsible for feeding Full-view rows.
3. Per-id version lists are exposed sorted ascending by `effectiveTime`.
4. Point-in-time reconstruction (`concept_at`/`description_at`/
   `relationship_at(id, time)` and `alternate_identifier_at(scheme, code,
   time)` — one method per row type): the
   version with the greatest `effectiveTime` that is `<= time`, or `None`
   if the component's first version postdates `time` (it didn't exist
   yet) or the id has no history at all. This is exactly spec/02's "any
   two releases" Delta-derivation idea, generalized to an arbitrary date
   instead of just the two dates a real Delta file would span.
5. Scope: **everything a release ships** — the four SCTID component types
   (Concept, Description incl. TextDefinition, Relationship incl.
   StatedRelationship, RelationshipConcreteValues), alternate identifiers,
   and all eighteen refset member types. Three shapes, because RF2 has three
   identities: components are keyed by SCTID, alternate identifiers by
   `(identifierSchemeId, alternateIdentifier)` (spec/07-identifier-file),
   and refset members by member UUID (spec/08), so `concept_history(id)`,
   `alternate_identifier_history(scheme, code)`, and
   `language_member_history(uuid)` are parallel structures rather than one
   indexed map.

   Each type keeps its **own** history: concrete-value relationships are
   not folded in with ordinary relationships (same partition, different
   component type), and no member type answers for another. Asking for
   one by another's method returns empty rather than a mixed answer.

   This is what makes the audit questions a snapshot cannot answer
   answerable — "when did this description become the preferred term",
   "when did this concept join this refset" — since acceptability and
   membership both live in member rows, not component rows.
6. A row given more than once is one version: two packages that both carry
   the International rows must not double every history. Rows of one id with
   the same `effectiveTime` but different content are contradictory input
   (Snapshot construction rule 5); all are kept, in ascending content order,
   and point-in-time reconstruction answers with the last, the row a snapshot
   would keep.
