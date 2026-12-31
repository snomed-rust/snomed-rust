# 11 — FHIR Terminology Service Building Blocks

Official sources:
- [`CodeSystem` operations](https://www.hl7.org/fhir/codesystem-operations.html):
  [`$lookup`](https://www.hl7.org/fhir/codesystem-operation-lookup.html)
  (Concept Look Up & Decomposition) and
  [`$subsumes`](https://www.hl7.org/fhir/codesystem-operation-subsumes.html)
  (Subsumption Testing).
- [`ValueSet` `$expand`](https://www.hl7.org/fhir/valueset-operation-expand.html)
  (Value Set Expansion).
- [SNOMED CT in FHIR](https://www.hl7.org/fhir/R4/snomedct.html) — the
  canonical system URI, version URI format, implicit value set syntax, and
  standard SNOMED CT properties. This is the piece that ties the two
  specs above to *this* terminology specifically, and is the primary
  source `snomed-fhir` implements against.

`snomed-fhir` provides the **semantic building blocks** a FHIR terminology
server needs for these three operations — not an HTTP server, not full FHIR
resource (de)serialization, not a multi-terminology registry. It answers
"what does `$lookup`/`$subsumes`/`$expand` mean for a `SnapshotStore`", as
plain Rust functions and structs; wiring that into an HTTP `Parameters`
request/response body, content negotiation, `OperationOutcome` errors, and
combining SNOMED CT with other code systems is a hosting server's job, out
of scope here (root `README.md`'s "where this fits" already draws this
line — this crate stays a *toolchain* piece, not a *server*).

**Single-system scope**: every operation MUST reject any system other than
`http://snomed.info/sct`, taken as a `system: &str` argument (`lookup`,
`subsumes`), from the base of the implicit value set URL (`expand`), or from
each criterion's `system` (`expand_value_set`) — this crate has no
concept of other terminologies to delegate to. A server fronting multiple
code systems is expected to dispatch by `system` *before* calling in here.

## System and version URIs

- Canonical system: `http://snomed.info/sct` (constant,
  `snomed_core::constants` doesn't carry URIs today — this crate adds its
  own `SNOMED_CT_SYSTEM` constant rather than growing `snomed-core` with a
  FHIR-specific string).
- Version URI: `http://snomed.info/sct/[sctid]/version/[YYYYMMDD]`, where
  `[sctid]` identifies the edition (most-dependent module) and `YYYYMMDD`
  is the release date. A `SnapshotStore` doesn't record which release it
  was built from (spec/09's snapshot semantics deliberately don't track
  provenance), so **the caller supplies the version string** to functions
  that need one — it's the one piece of context only the embedding server
  has (it knows which directory it loaded).
- The same version syntax may prefix an implicit value set URL
  (`http://snomed.info/sct/900000000000207008/version/20240101?fhir_vs=...`).
  `parse_implicit_value_set` does **not** accept that form: it requires
  the base to be exactly the canonical system, and rejects anything else
  with `FhirError::UnsupportedSystem` naming what it got (text with no
  scheme and no query names no system: `UnsupportedValueSet`). That is the
  single-system rule (rule 1) doing its job rather than a parsing gap —
  this crate has one store, loaded from one release, and honouring a
  version in the URL would mean either ignoring it (answering from the
  wrong release without saying so) or resolving it (a release-management
  job outside this crate). A host receiving a versioned URL must first
  select the snapshot for that edition and date. It can then pass the
  canonical unversioned URL with the original encoded query to `expand`.
  For a request naming an explicit version, the host MUST reject an
  unavailable edition or date before calling the semantic layer. For
  `lookup`, pass the version of the snapshot selected by the host.

## `$lookup` ✅

Input, from the operation definition: `code` + `system` (or `coding`),
`version`, `displayLanguage`, `property` (0..*, which properties to
return).

**Dialect instead of `displayLanguage`**: FHIR's `displayLanguage` is a
BCP-47 tag (e.g. `en-US`); SNOMED CT has no such tag — preference is
expressed via **language reference sets**, keyed by SCTID (e.g.
`900000000000509007` US English). Mapping BCP-47 to a language refset id
is a server policy question (which refset counts as "en-US" is
deployment-specific), not something this crate can decide — so `lookup`
takes a `language_refset: Option<SctId>` directly instead of a language
tag. A hosting server does the BCP-47-to-refset-id mapping itself.

Output, mapped onto what a `SnapshotStore` can answer:

| FHIR output param | Source |
|---|---|
| `name` | constant `"SNOMED CT"` |
| `version` | passed through from the caller-supplied version, if given |
| `display` | preferred term for `language_refset` if given and found, else the active FSN, else `None` if the concept exists but has no locatable description at all (distinct from the code not resolving at all, which is an `Err(FhirError::UnknownCode)` from `lookup` itself, not a `None` inside a successful result) |
| `definition` | active `TextDefinition` description term, if one is loaded (spec/06) |
| `designation` | every active FSN/synonym description (`TextDefinition` rows are excluded — already covered by `definition`), with its description `typeId` (rule 10) and `use` = Preferred/Acceptable read off the matching language refset member's `acceptabilityId` when the description is in `language_refset`, `Unspecified` otherwise |
| `property` — `inactive` | `!Concept::active` |
| `property` — `moduleId` | `Concept::module_id` |
| `property` — `sufficientlyDefined` | `Concept::is_sufficiently_defined()` |
| `property` — `parent` / `child` | `SnapshotStore::parents`/`children` — FHIR's standard properties, one entry per direct supertype/subtype |
| `property` — *`[sctid]`* | a **concept model attribute**: the property code is the attribute type's own SCTID, and the value is the target concept (or the literal, for a `RelationshipConcreteValues` row). One entry per matching active inferred relationship |
| `property` — `normalForm` | SNOMED CT Compositional Grammar text (with `\|term\|` labels) for the concept's necessary normal form, from a caller-supplied `NecessaryNormalFormReport` — see below |
| `property` — `normalFormTerse` | same, without `\|term\|` labels or whitespace |

An empty `property` request returns this crate's default set (`inactive`,
`moduleId`, `sufficientlyDefined`) rather than nothing, mirroring "if no
properties are specified, the server chooses what to return".
`normalForm`/`normalFormTerse` are never part of that default set — they
must be requested explicitly, since they need `nnf_report` (below).

### Standard property names

`display`, `designation`, and `definition` name output fields that are filled
on every call, so `property` accepts them and adds no entry (rule 9). A request
naming only these therefore returns an empty `property` list, not the default
set. FHIR's other standard names stay unsupported and are rejected with
`FhirError::UnsupportedProperty`: `name` and `version` (the result carries
both as fields) and `lang.[code]` (designation language selection; see
"Dialect instead of `displayLanguage`" above).

### `normalForm`/`normalFormTerse`

`snomed-classify::necessary_normal_form` has no per-concept entry point —
it runs full DL classification over an entire axiom set every call, with
no caching (`agents/classify-engineer.md`). Calling it inside `lookup`
per request would mean re-classifying the whole release on every
`$lookup` that asks for `normalForm`, which doesn't scale past small test
fixtures. So `lookup` takes an optional `nnf_report:
Option<&NecessaryNormalFormReport>` parameter instead: the caller
computes it **once** (typically at startup, or whenever the underlying
release changes) over the store's OWL axioms
(`store.all_owl_expression_members()`, skipping `constants::OWL_ONTOLOGY_REFSET`
header rows per `spec/12-owl.md`, parsed via `snomed_owl::parse`,
then `snomed_classify::necessary_normal_form`) and passes the same
report into every `lookup` call — the same "caller supplies context only
it has" pattern `version` already uses (see "System and version URIs"
above).

- Requesting `normalForm`/`normalFormTerse` with `nnf_report: None` is
  rejected with `FhirError::MissingClassification`, distinct from
  `UnsupportedProperty`: the property genuinely *is* implemented, this
  particular call just didn't supply what it needs.
- A concept in `nnf_report.incomplete` (spec/14 rule 8) is rejected with
  `FhirError::IncompleteNormalForm`: necessary normal forms leave out
  concrete values, so two drugs that differ only in strength would render
  the same expression. The concrete values themselves are available as
  concept model attribute properties, below.
- A concept absent from `nnf_report.forms` (never named by the
  classified axioms) renders as an empty expression (`""`), not an
  error — the same "legitimate absence of data" treatment as `display:
  None` for a description-less concept.
- A form with attributes but **no** proximal named parent (possible when
  a concept's only entailed superclass information is an existential
  restriction) renders `138875005 |SNOMED CT Concept|` as its focus: the
  grammar below has no expression without a focus concept, and the root
  is the one supertype every SNOMED CT concept has. A form with neither
  parents nor attributes still renders as `""`, per the rule above.
- Rendering is SNOMED CT Compositional Grammar
  (`focusConcept [":" refinement]`, `refinement` = an optional
  ungrouped `attributeSet` followed by zero or more `{ attributeGroup
  }`s) — implemented in `crate::normal_form`, not part of
  `snomed-classify` itself (that crate stays free of any string-rendering
  concern; rendering is FHIR-specific presentation, spec/14's own scope
  stops at the structured `NecessaryNormalForm`).

### Concept model attribute properties

A property code that isn't one of the fixed names above is read as an
SCTID naming a concept model attribute — `$lookup?property=363698007`
returns that concept's finding sites. The source is the store's own
**active inferred** relationships (spec/07's convention), not
`nnf_report`: the release states these directly, so requiring a
classification to read them back would be a needless dependency. It also
means the property works for any loaded release, whether or not the
caller computed a `NecessaryNormalFormReport`.

Three consequences worth stating:

- **Values are deduplicated and ordered.** The same attribute stated in
  two role groups says the same thing at `$lookup`'s level of detail,
  where role grouping isn't represented at all — `normalForm` is where
  grouping survives.
- **A concept that lacks the attribute yields no entries, not an error.**
  Same "legitimate absence of data" convention as `display: None`. A
  requested name that is neither a fixed property nor a valid concept SCTID is
  still rejected with `FhirError::UnsupportedProperty` naming it
  (rule 4).
- **IS-A needs no special case.** Asking for `116680003` returns the
  concept's supertypes as ordinary attribute entries; `parent`/`child`
  are the idiomatic spelling and return the same targets under FHIR's
  standard codes.

Because concept model attribute codes come from the release rather than
from this crate, `LookupProperty::code()` returns an owned `String`
rather than a `&'static str`.

## `$subsumes` ✅

Directly answerable from `SnapshotStore::subsumes`/`is_ancestor_of`
(spec/09's reflexive-subsumption primitive already IS this operation) —
the thinnest of the three, and the one implemented in this increment:

| Condition | `outcome` |
|---|---|
| `code_a == code_b` (both exist), or each subsumes the other (cyclic data) | `equivalent` |
| `store.subsumes(code_a, code_b)` (and not equal) | `subsumes` |
| `store.subsumes(code_b, code_a)` (and not equal) | `subsumed-by` |
| neither | `not-subsumed` |

Both `codingA`/`codingB` cross-system inputs (a coding from a *different*
system than the subsumption system) are explicitly out of scope — this
crate only ever compares two SNOMED CT codes against the SNOMED CT
hierarchy, per the single-system scope above.

## `$expand` ✅ (all five implicit value set forms)

FHIR's five SNOMED CT **implicit value sets**
([R4 SNOMED CT page](https://www.hl7.org/fhir/R4/snomedct.html)) map onto
existing `snomed-ecl`/`SnapshotStore` primitives. `snomed-fhir` parses the
`url` itself (`parse_implicit_value_set`) rather than requiring the caller
to pre-classify it, **including its percent-encoding**: a URL is
percent-encoded by definition (RFC 3986), and FHIR's own published
spelling of the ECL form is
`http://snomed.info/sct?fhir_vs=ecl/%3C%3C%2027624003`, so a crate that
accepts a `url` and cannot read that one is not accepting URLs. Decoding
is ~20 lines of `std`, needs no dependency, and happens *after* the `?`
and `fhir_vs=` splits, so an encoded `%3F`/`%3D` inside the payload can
never be mistaken for a real delimiter. The caller passes the original URL.
A query value is decoded exactly once, so `%2520` denotes the literal text
`%20` inside an ECL term.

Two decisions worth stating, since both could reasonably go the other
way:

- **`+` is a literal `+`, never a space.** That spelling belongs to
  `application/x-www-form-urlencoded` form bodies, not to URI query
  syntax — and ECL uses `+` in concrete numeric values (`#+5`), so
  decoding it would corrupt an expression rather than merely alter it.
- **Malformed encoding is its own error.** A `%` not followed by two hex
  digits, or an escape that decodes to invalid UTF-8, yields
  `FhirError::MalformedUrlEncoding`, not `UnsupportedValueSet`: the URL
  is broken, not unsupported, and a hosting server tells its client
  different things about those two.

| Implicit value set URI | Meaning | Maps to |
|---|---|---|
| `http://snomed.info/sct?fhir_vs` | every concept | ECL `*` |
| `http://snomed.info/sct?fhir_vs=isa/[sctid]` | `[sctid]` and its descendants | ECL `<< [sctid]` |
| `http://snomed.info/sct?fhir_vs=refset/[sctid]` | members of refset `[sctid]` | `store.refset_members([sctid])` (ECL `^ [sctid]`) |
| `http://snomed.info/sct?fhir_vs=ecl/[ecl]` | an arbitrary ECL expression | `snomed_ecl::parse`/`evaluate` directly |
| `http://snomed.info/sct?fhir_vs=refset` | explicitly defined reference sets | Union of `store.refset_ids()` and refsets identified by active order-zero descriptors (rule 8) |

[FHIR R4](https://hl7.org/fhir/R4/snomedct.html#implicit) distinguishes
listing defined refsets from listing the members of one refset. The
[RF2 descriptor specification](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-release-file-specification/reference-set-release-file-specification/5.2-reference-set-types/5.2.4-metadata-reference-sets/5.2.4.1-reference-set-descriptor)
identifies a refset by the descriptor's `referencedComponentId`. The
order-zero row describes its mandatory referenced component column, even
for a refset with no members. Some extensions inherit a descriptor, and a
partial load may omit the descriptor file. An active membership therefore
remains sufficient evidence on its own. Without either kind of evidence,
the snapshot cannot establish a current definition.

`activeOnly` maps to `store.is_active`; `count`/`offset` are a plain
slice of the (sorted, for determinism) result set; `includeDesignations`
reuses `$lookup`'s designation logic per matched concept. `filter` (free
text) does a case-insensitive substring match against each concept's
active description terms — a deliberate simplification versus FHIR's
"server decides, ideally with relevance ranking" latitude; documented as
such, not claimed to be feature-complete text search. An empty `filter` is no
filter: concepts without an active description stay in the result.

**Inline `valueSet` expansion (`expand_value_set`)** ✅ accepts a typed
`ValueSetCompose` model (`include`/`exclude` criteria, each with `system`,
enumerated `concepts`, and `ComposeFilter` variants `IsA`, `DescendentOf`,
`IsNotA`, `InRefset`, `NotInRefset`, and `Ecl`, plus optional `inactive`).
Separate `include` criteria are unioned, multiple `filters` within one
criterion are intersected, and `exclude` criteria are subtracted before
applying `activeOnly`, `filter`, and paging. A criterion with empty
`concepts` and `filters` matches every concept in the snapshot. Any
criterion whose `system` is not `http://snomed.info/sct` is rejected with
`FhirError::UnsupportedSystem` (rule 1). `InRefset` and `NotInRefset` on
a reference set the snapshot knows nothing about are rejected (rule 11). An
`Ecl` filter such as `^ [sctid]`, and the `?fhir_vs=refset/[sctid]` URL, keep
their ordinary meaning and match nothing for such a set.

**Not implemented:**

- **Parts of `ValueSet.compose` that the typed model cannot hold:**
  `include.valueSet` (and `exclude.valueSet`) imports, `include.version`,
  per-concept `concept.display` and `concept.designation`, and the
  `expressions` filter (post-coordinated expressions). A host that receives
  any of these MUST reject the request rather than drop them. Dropping them
  changes the answer without an error: a criterion left with no concepts and
  no filters matches every concept in the snapshot.

- **`context`-based expansion** (resolving which value set applies at a
  point of use — a questionnaire item, a profile element) is **out of
  scope permanently**, not pending. It needs a resource repository to
  resolve the context against, which is a hosting server's job; this
  crate never sees FHIR resources.

## Rules (normative for `snomed-fhir`)

1. Every function MUST reject a `system` other than
   `http://snomed.info/sct` with a clear error naming the rejected system —
   never silently ignore it or assume SNOMED CT.
2. `$subsumes` MUST be defined entirely in terms of
   `SnapshotStore::subsumes` (spec/09) — no separate hierarchy walk, so
   subsumption semantics (active + inferred + IS-A only) stay in exactly
   one place, same discipline as `snomed-ecl` rule 4.
3. For a supported system, `lookup` and `subsumes` MUST return
   `FhirError::UnknownCode` for a code absent from the snapshot. A known
   concept without a display term can still yield a successful lookup.
4. A requested `$lookup` `property` this crate cannot compute at all MUST
   be rejected with `FhirError::UnsupportedProperty` naming that
   property, not silently dropped from the response — a caller asking
   for a concept-model-attribute property and silently getting nothing
   back is worse than a clear "not supported" error. `normalForm`/
   `normalFormTerse` without a supplied `nnf_report` is a *different*
   failure mode — `FhirError::MissingClassification`, not
   `UnsupportedProperty` — since the property is genuinely implemented
   and only this particular call is missing required input; conflating
   the two would make it impossible for a caller to tell "will never
   work" from "will work if you pass `nnf_report`".
5. Implicit value set URI parsing MUST reuse `snomed-ecl`'s parser for the
   `ecl/` form and `SnapshotStore`'s existing hierarchy/membership queries
   for `isa/`/`refset/` — never a bespoke re-implementation of either.
6. Every `$expand` form MUST resolve each candidate to a concept in the
   snapshot before computing `total` and slicing the page. A partial release
   can contain an IS-A relationship or a refset identifier whose concept
   row is missing. A language refset can reference a description. Omit
   those unresolved codes from the expansion. Apply this rule after the
   store or ECL query so that loaded descendants reachable through a missing
   intermediate concept stay eligible. The store and ECL continue to expose
   raw membership (spec/08, spec/10). A loaded inactive concept stays eligible
   unless `activeOnly` is set.
7. Each `$expand` `contains` entry MUST carry `inactive`
   (`ValueSet.expansion.contains.inactive`), `true` exactly when the concept
   is inactive in the snapshot, so a host that expands with `activeOnly`
   false (e.g. to review historical entries) can tell them apart without a
   second lookup.
8. The bare `?fhir_vs=refset` MUST include each loaded refset concept
   exactly once if it has an active membership row or an active typed
   descriptor in `900000000000456007` with `attributeOrder = 0`. Apply
   rule 6 and the usual filtering and paging to this union. Inactive
   members alone, inactive descriptors, and additional columns alone are
   insufficient. The `refset/[sctid]` form MUST still use only active
   memberships (spec/08 rule 4).
9. `$lookup` MUST accept the `property` names `display`, `designation`, and
   `definition`. They select no `property` entry, because the matching output
   fields are filled on every call.
10. Each `designation` MUST carry the description's `typeId`, so that a
    fully specified name (`900000000000003001`) can be told from a synonym
    (`900000000000013009`).
11. `expand_value_set` MUST reject an `in` or `not-in` filter with
    `FhirError::UnknownRefset`, in `include` and in `exclude`, when the
    snapshot has no membership row for the reference set, active or inactive,
    and no active descriptor with `attributeOrder = 0`. Treating an unloaded
    set as empty would make `not-in`, or `in` under `exclude`, remove
    nothing without saying so.
12. `expand_value_set` MUST reject an `is-a`, `descendent-of`, or `is-not-a`
    filter on a concept the snapshot does not have with
    `FhirError::UnknownCode`, in `include` and in `exclude`. Otherwise
    `is-not-a`, or excluding `is-a`, would widen the set without saying so.
13. ECL in an expansion, whether a `?fhir_vs=ecl/` URL or a compose filter,
    MUST resolve `NAME#code` through `ExpandOptions::scheme_aliases`. An alias
    the caller did not supply is `FhirError::InvalidEcl`.
