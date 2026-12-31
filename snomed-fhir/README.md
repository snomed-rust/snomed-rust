# snomed-fhir

SNOMED® FHIR®.

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work.

HL7®, and FHIR® are the registered trademarks of
Health Level Seven International and their use of these trademarks does not
constitute an endorsement by HL7.

Semantic building blocks for FHIR terminology service operations over a
SNOMED CT [`SnapshotStore`](../snomed-store) — `$lookup`, `$subsumes`,
`$expand`. See [`spec/11-fhir.md`](../spec/11-fhir.md) — the normative
spec, distilled from the official
[`CodeSystem`](https://www.hl7.org/fhir/codesystem-operations.html)/
[`ValueSet`](https://www.hl7.org/fhir/valueset-operation-expand.html)
operation definitions and [SNOMED CT's FHIR
bindings](https://www.hl7.org/fhir/R4/snomedct.html).

**This is not an HTTP server.** It answers "what does `$lookup`/
`$subsumes`/`$expand` mean for a `SnapshotStore`" as plain Rust functions
and structs — turning that into a FHIR `Parameters`/`ValueSet` JSON body,
routing HTTP requests, and combining SNOMED CT with other code systems is a
hosting server's job. Depends on `snomed-classify`, `snomed-core`,
`snomed-ecl`, and `snomed-store`.

**Single-system, by design.** Every operation rejects any code system other
than [`SNOMED_CT_SYSTEM`] (`http://snomed.info/sct`): `subsumes` and `lookup`
take it as a `system: &str` argument, `expand` reads it from the base of the
value set URL, and `expand_value_set` from each criterion's `system`. This
crate has no concept of other terminologies to delegate to. A server fronting
multiple code systems dispatches by `system` before calling in here.

The [offline comparison example](examples/compare_release.rs) checks
displays, subsumption outcomes, and complete expansion code sets against
an operator's local capture. See the [release rehearsal](../docs/troubleshooting.md#comparing-fhir-operations-with-a-reference-server)
for the capture format and required edition and dialect information.

## What's implemented

### `$subsumes`

```rust
use snomed_fhir::{subsumes, SubsumeOutcome, SNOMED_CT_SYSTEM};
# use snomed_store::SnapshotStore;
# use snomed_core::sctid::SctId;
# fn f(store: &SnapshotStore, finding: SctId, mi: SctId) -> Result<(), snomed_fhir::FhirError> {

let outcome = subsumes(store, SNOMED_CT_SYSTEM, finding, mi)?;
match outcome {
    SubsumeOutcome::Equivalent => { /* same code */ }
    SubsumeOutcome::Subsumes => { /* finding is an ancestor of mi */ }
    SubsumeOutcome::SubsumedBy => { /* finding is a descendant of mi */ }
    SubsumeOutcome::NotSubsumed => { /* no hierarchy relationship */ }
}
outcome.as_fhir_code(); // -> "equivalent" | "subsumes" | "subsumed-by" | "not-subsumed"
# Ok(()) }
```

Defined entirely in terms of `SnapshotStore::subsumes` (spec/09's
reflexive-subsumption primitive already *is* this operation) — no separate
hierarchy walk, so subsumption semantics stay in exactly one place in the
workspace. Errors (`FhirError`) for an unsupported `system` or a code
absent from the store — never a panic.

### `$lookup`

```rust
use snomed_fhir::{lookup, SNOMED_CT_SYSTEM};
# use snomed_store::SnapshotStore;
# use snomed_core::{constants, sctid::SctId};
# fn f(store: &SnapshotStore, mi: SctId) -> Result<(), snomed_fhir::FhirError> {

let result = lookup(
    store,
    SNOMED_CT_SYSTEM,
    mi,
    None,                                                   // version: caller-supplied, not tracked by SnapshotStore
    Some(constants::US_ENGLISH_LANGUAGE_REFSET),             // stands in for FHIR's displayLanguage
    &[],                                                     // empty = this crate's default property set
    None,                                                    // nnf_report: needed only for normalForm/normalFormTerse
)?;
result.display;      // -> Option<String>: preferred term in the given refset, else the FSN
result.designation;  // -> Vec<Designation>: every active FSN/synonym, each with its type_id and Preferred/Acceptable/Unspecified use
result.property;     // -> Vec<LookupProperty>: inactive / moduleId / sufficientlyDefined by default
# Ok(()) }
```

`display`/`designation` read descriptions and language refset
acceptability (`SnapshotStore::preferred_term`/`fsn`/`acceptability`);
`definition` reads the active `TextDefinition` row if one is loaded. The
property names `display`, `designation`, and `definition` are accepted and add
no `property` entry, since those fields are always filled. `name`, `version`,
and `lang.[code]` are not supported as property names. A designation's
`type_id` tells a fully specified name from a synonym.
Beyond the fixed property names, `parent`/`child` return one entry per
direct supertype/subtype, and **any SCTID works as a property code**: it
names a concept model attribute, and the result carries one entry per
matching active inferred relationship (or literal, for a
`RelationshipConcreteValues` row). A concept that lacks the attribute
yields no entries — an absence, not an error. A requested name that is
neither a fixed property nor a valid SCTID returns
`FhirError::UnsupportedProperty` naming it, rather than silently omitting
it. Since attribute codes come from the release, `LookupProperty::code()`
returns an owned `String`.

`normalForm`/`normalFormTerse` need a `NecessaryNormalFormReport`,
computed once by the caller over the whole release
(`snomed_classify::necessary_normal_form`) rather than per `$lookup` call
— that computation is a full DL classification pass, too expensive to
redo on every request. Pass it as `lookup`'s last argument:

```rust
use snomed_fhir::{lookup, SNOMED_CT_SYSTEM};
# use snomed_store::SnapshotStore;
# use snomed_core::sctid::SctId;
# use snomed_classify::NecessaryNormalFormReport;
# fn f(store: &SnapshotStore, mi: SctId, nnf_report: &NecessaryNormalFormReport) -> Result<(), snomed_fhir::FhirError> {

let result = lookup(
    store,
    SNOMED_CT_SYSTEM,
    mi,
    None,
    None,
    &["normalForm", "normalFormTerse"],
    Some(nnf_report),
)?;
// result.property -> compositional grammar text. The focus concepts are
// the looked-up concept's PROXIMAL PARENTS (its necessary normal form),
// not the concept itself — e.g. looking up 22298006 |Myocardial
// infarction| renders something like
// "57809008 |Myocardial disease| : { 116676008 |Associated morphology| = ... }"
# Ok(()) }
```

If a concept's normal form has attributes but no proximal parent at all
(possible when its only entailed superclass information is an existential
restriction), the focus falls back to `138875005 |SNOMED CT Concept|` —
the grammar is `focusConcept [":" refinement]`, so a refinement with
nothing in front of it would not be a parseable expression. A concept
with no normal form at all still renders `""`.

Requesting either property with `nnf_report: None` returns
`FhirError::MissingClassification` naming the property — a distinct
error from `UnsupportedProperty`, since the property genuinely *is*
implemented and only needs the report supplied.

A concept in the report's `incomplete` set returns
`FhirError::IncompleteNormalForm`. Its normal form omits a concrete value or
an unmodeled attribute, so the expression could be equal to that of a
different concept, such as another strength of the same drug.

### `$expand`

```rust
use snomed_fhir::{expand, ExpandOptions};
# use snomed_store::SnapshotStore;
# use snomed_core::constants;
# fn f(store: &SnapshotStore) -> Result<(), snomed_fhir::FhirError> {

// Everything under Clinical finding (404684003), reflexive — same
// concepts as ECL "<< 404684003".
let result = expand(
    store,
    "http://snomed.info/sct?fhir_vs=isa/404684003",
    &ExpandOptions {
        active_only: true,
        language_refset: Some(constants::US_ENGLISH_LANGUAGE_REFSET),
        ..Default::default()
    },
)?;
result.total;     // -> usize: matches before count/offset paging
result.contains;  // -> Vec<ExpansionContains>: system/code/display (+ designation if requested)

// An arbitrary ECL expression, via the `ecl/` implicit value set form.
let result = expand(
    store,
    "http://snomed.info/sct?fhir_vs=ecl/<< 404684003 MINUS << 64572001",
    &ExpandOptions::default(),
)?;
# Ok(()) }
```

All five of SNOMED CT's implicit value set forms are implemented, mapped
onto existing primitives rather than reimplemented: `?fhir_vs` (every
concept), `?fhir_vs=isa/[sctid]` (self + descendants, via
`SnapshotStore::descendants` — mirrors `snomed-ecl`'s `<<` exactly),
`?fhir_vs=refset/[sctid]` (`SnapshotStore::refset_members`),
`?fhir_vs=ecl/[ecl]` (`snomed_ecl::parse`/`evaluate` directly, so an
invalid ECL expression comes back as `FhirError::InvalidEcl`, never a
panic), and the bare `?fhir_vs=refset` (refset concepts
with active members or an active order-zero descriptor, including empty
refsets, per spec/11 rule 8). `activeOnly`/`count`/
`offset`/`includeDesignations` are supported; `filter` does a
case-insensitive substring match against active description terms — a
deliberate simplification, not full-text search. `total` always reflects
the *pre-paging* match count, so a caller can tell "3 total, showing 1"
apart from "1 total".

## Inline `ValueSet.compose` expansion

`expand_value_set` expands a typed `ValueSetCompose` model (`include` and
`exclude` `ComposeCriterion` lists with `ComposeFilter` variants `IsA`,
`DescendentOf`, `IsNotA`, `InRefset`, `NotInRefset`, and `Ecl`) without a
JSON parser or external dependencies. `InRefset` and `NotInRefset` on a
reference set the snapshot holds nothing about return
`FhirError::UnknownRefset` instead of treating it as empty. `IsA`,
`DescendentOf`, and `IsNotA` on a concept the snapshot lacks return
`FhirError::UnknownCode`. ECL that writes `NAME#code` needs
`ExpandOptions::scheme_aliases`.

The model has no `include.valueSet`, `include.version`, per-concept
`display`/`designation`, or `expressions` filter. **A host MUST reject a
request that uses them rather than drop them** (spec/11): a criterion left
with no concepts and no filters matches every concept.

`$expand`'s `context` parameter is permanently out of scope for a
single-system terminology library (`spec/11`).

## Design notes

- **Version URIs are caller-supplied.** FHIR's SNOMED CT version URI
  (`http://snomed.info/sct/[sctid]/version/[YYYYMMDD]`) needs a release
  date `SnapshotStore` doesn't track (spec/09's snapshot semantics
  deliberately carry no provenance) — the hosting server, which knows what
  directory it loaded, supplies it.
- **Dialect instead of `displayLanguage`.** FHIR's `displayLanguage` is a
  BCP-47 tag; SNOMED CT expresses preference via language reference sets
  keyed by SCTID. Mapping one to the other is a deployment policy decision
  this crate can't make, so `$lookup`/`$expand` take a language refset
  SCTID directly rather than guessing a BCP-47-to-refset mapping.
- **Versioned implicit value set URLs are rejected, deliberately.**
  `http://snomed.info/sct/[edition]/version/[date]?fhir_vs=...` returns
  `FhirError::UnsupportedSystem`: this crate has one store loaded from one
  release, so honouring a version in the URL would mean either ignoring it
  (answering from the wrong release silently) or resolving it (release
  management, out of scope). The host selects the snapshot for that edition
  and date (rejecting one it does not have), then passes `expand` the
  unversioned URL with the original encoded query. `expand` takes no version;
  only `lookup` has a `version` parameter, which it returns as given.
- **URLs are percent-decoded here.** `expand` accepts a `url` in the
  spelling FHIR publishes it —
  `?fhir_vs=ecl/%3C%3C%2027624003` — decoding the `fhir_vs=` payload
  after the `?` and `fhir_vs=` splits, so an encoded `%3F`/`%3D` inside
  an expression is never mistaken for a delimiter. `+` stays a literal
  `+` (that spelling of a space is form-encoding, not URI syntax, and
  ECL's `#+5` needs the character), and a malformed escape is
  `FhirError::MalformedUrlEncoding` rather than `UnsupportedValueSet` —
  the URL is broken, not unsupported. Still no dependency: the decoder
  is ~20 lines of `std`.
- **`normalForm`/`normalFormTerse` are caller-computed, like `version`.**
  `lookup` never calls `snomed_classify::necessary_normal_form` itself —
  that function has no per-concept entry point and no caching, so
  calling it per `$lookup` request would mean re-classifying the whole
  release on every call. The caller computes a `NecessaryNormalFormReport`
  once and passes the same one into every `lookup` call, mirroring how
  `version` is supplied rather than derived.

## Host guidance for clinical use

These are decisions the hosting server owns; the crate supplies the pieces.

- **New entry vs. historical records.** For new coding, expand the field's
  value set with `active_only: true` and re-check the submitted code against
  the same snapshot and binding on save (a code outside the first page of a
  search is still valid; do not validate by scanning a page). For existing
  records, keep the recorded system, code, original display, and version; show
  the current term and `inactive` status (`ExpansionContains::inactive`,
  `$lookup`'s `inactive` property) separately. Distinguish four answers when
  validating: unknown system, unknown code, known code outside the value set,
  and an unavailable edition.
- **Replacing an inactive code.** Historical association refsets can give
  several possible targets (SAME AS, POSSIBLY EQUIVALENT TO, ...). Show all
  candidates with the association type and inactivation reason, and do not
  substitute automatically unless the association is an exact one.
- **Search display.** `filter` matches any active description term (including
  synonyms in other languages), and results are sorted by identifier for
  determinism, so identifier order is not a relevance order. For interactive
  entry, show the preferred display (set `language_refset`) beside the term
  that matched, make a language fallback visible, and use the fully specified
  name or its semantic tag to tell similar choices apart. Never auto-select
  the first hit.
- **Which edition answered.** The host chooses the snapshot and supplies the
  version label; bind them to an edition URI and a manifest of source
  packages, and have `SnapshotStore::validate()` (module dependencies,
  spec/08 rule 5) run before activating a release. Use the same binding for
  lookup responses, expansion caches, and classification reports.
- **Cohorts across upgrades.** ECL returns terminology ids only: a confirmed
  and a refuted condition with the same code both match. Define clinical and
  verification status in the host's own rules. Pin edition, expression, and
  ECL history profile (a broader profile can change which old entries
  qualify), and compare added/removed ids, not just totals, when moving to a
  new release.
- **Logs.** Error text can echo caller input; see [`PHI.md`](../PHI.md).

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
