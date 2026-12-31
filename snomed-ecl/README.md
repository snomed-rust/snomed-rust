# snomed-ecl

SNOMED® ECL.

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work.

A hand-written lexer, recursive-descent parser, and set-based evaluator for
SNOMED CT's **Expression Constraint Language (ECL)** — the query language
behind refset/value-set definitions, MRCM range constraints, and
`$expand`/`$validate-code` in FHIR terminology servers.

Implements **simple expression constraints** (all eight hierarchy-expansion
operators, the ECL 2.2 `!!>`/`!!<` top/bottom set filters, `memberOf` /
`^R` reverse-membership, wildcard, boolean set operators, and
`{{ + HISTORY }}` supplements) plus **refinements** (`attributeId (= | !=)
value`, numeric/string concrete value comparisons, `AND`/`OR` and
parenthesized grouping, attribute cardinality `[min..max]`, the reverse
flag `R`, dot notation, and attribute groups `{ }`) and **filter
constraints** (`{{ C ... }}` concept filters, `{{ D ... }}` description
filters including `dialectId`/`dialect` alias sets, and `{{ M ... }}`
member filters across shared and 38 typed columns). See
[`spec/10-ecl.md`](../spec/10-ecl.md) — the normative spec, including
the full grammar, what's out of scope, and where the official grammar
lives if you need to extend this crate.

Depends on `snomed-core`, `snomed-rf2`, and `snomed-store` (zero external
dependencies by default; enabling the opt-in `regex` Cargo feature adds
`regex` for `regex:` search terms).

## Quick example

```rust
use snomed_ecl::{evaluate, parse};
# use snomed_store::SnapshotStore;
# fn f(store: &SnapshotStore) -> Result<(), snomed_ecl::EclError> {

// Everything under Clinical finding (404684003), minus everything under
// Disease (64572001):
let expr = parse("<< 404684003 MINUS << 64572001")?;
let matches = evaluate(&expr, store); // -> HashSet<SctId>

// A refinement: disorders with a specific associated morphology.
let expr = parse("<< 64572001 : 116676008 |Associated morphology| = 409774005")?;
let matches = evaluate(&expr, store);

// An attribute group: one role group with both a specific finding site
// and a specific morphology together (not just each somewhere on the
// concept — spec/10's attribute groups).
let expr = parse(
    "<< 404684003 : { 363698007 |Finding site| = << 39057004 AND \
     116676008 |Associated morphology| = << 55641003 }",
)?;
let matches = evaluate(&expr, store);

// A hierarchy-prefixed attribute name: matches relationships whose type
// is any descendant-or-self of 246090004 |Associated finding|, not just
// that one exact type.
let expr = parse("<< 404684003 : << 246090004 = 409774005")?;
let matches = evaluate(&expr, store);

// Concrete value comparisons (spec/07's concrete domains): the syntax
// shape, not a real SNOMED attribute — swap in whatever attribute type
// your release actually models as a RelationshipConcreteValue.
let expr = parse("<< 404684003 : 246501002 > #500")?;    // numeric
let expr = parse("<< 404684003 : 246501002 = \"E10.9\"")?; // string
let expr = parse("<< 404684003 : 246501002 = (\"E10.9\" \"E11.9\")")?; // concreteStringSet
let matches = evaluate(&expr, store);

// A concept filter: only active concepts under Clinical finding.
let expr = parse("<< 404684003 {{ C active = true }}")?;
let matches = evaluate(&expr, store);

// Only primitive concepts.
let expr = parse("<< 404684003 {{ C definitionStatus = primitive }}")?;
let matches = evaluate(&expr, store);

// Only concepts in the SNOMED CT core module.
let expr = parse("<< 404684003 {{ C moduleId = 900000000000207008 }}")?;
let matches = evaluate(&expr, store);

// Only concepts released on or after a given date.
let expr = parse("<< 404684003 {{ C effectiveTime >= \"20200101\" }}")?;
let matches = evaluate(&expr, store);

// `:` refinements and `{{ }}` filters both work after a parenthesized
// expression or `^ memberOf` too, not just a plain focus concept.
let expr = parse("(<< 404684003 MINUS << 64572001) {{ C active = true }}")?;
let matches = evaluate(&expr, store);
let expr = parse("^ 447562003 : 116676008 = 79654002")?;
let matches = evaluate(&expr, store);
# Ok(()) }
```

## What's supported

| Category | Examples |
|---|---|
| Hierarchy | `<` `<<` `<!` `<<!` `>` `>>` `>!` `>>!`, including with a wildcard focus (`< *`) |
| Top/bottom | `!!> set` keeps members with no ancestor inside `set`; `!!< set` keeps members with no descendant inside `set` |
| History supplements | `{{ + HISTORY-MIN }}`, `-MOD`, `-MAX`, default/`(*)`, and `HISTORY (refset expression)` preserve the result and add inactive concepts linked through the selected historical association refsets |
| Wildcard | `*` — every concept the store knows about |
| Member of | `^ 447562003` (one refset), `^ *` (every refset in the store), `^ (< 450973005)` (a computed set of refsets) — active membership in *any* refset type; a literal id is a key into the membership index and need not be a concept in the store |
| Refset containing | `^R 73211009` (the refsets with an active member referencing the concept), `^R (<< 73211009)`, `^R *` — the inverse of `^`, over concept-referencing refsets only |
| Operator over a set | `< ^ 447562003` (descendants of the members — not the same as `^ (< 447562003)`), `< ^R 73211009`, `< (A OR B)` — the operator applies to each member of the set and the results union |
| Boolean sets | `AND` (chains freely), `OR` (chains freely), `MINUS` (exactly two operands — parenthesize to chain further) |
| Refinements | `attr = value`, `attr != value`, `AND`/`OR` at refinement level, parenthesized groups; `attr` and `value` may each be a full hierarchy expression, not just a plain concept reference; the focus before `:` may be a parenthesized expression or `^ memberOf`, not just a plain focus concept |
| Cardinality | `[min..max] attr = value` — counts matches instead of just checking "any"; defaults to `[1..*]` when omitted |
| Reverse flag | `R attr = value` — matches by the relationship's *source* instead of its destination |
| Dot notation | `< 19829001 . 116676008` — the *values* of an attribute across a set, rather than a subset of it; chains left-to-right (`A . x . y`); sugar for `* : R attr = A`, and tested to agree with it |
| Attribute groups | `[cardinality] { attr = x AND attr2 = y }` — requires one role group (nonzero `relationshipGroup`) to satisfy every attribute together |
| Concrete values | `attr > #500`, `attr <= #-2.5`, `attr = "E10.9"`, `attr = ("E10.9" "E11.9")` — numeric (`=`/`!=`/`<=`/`<`/`>=`/`>`) and string (`=`/`!=`, incl. an OR'd `concreteStringSet`) comparisons against a `RelationshipConcreteValue` |
| Concept filter | `{{ C active = true }}`, `{{ C active != false }}`, `{{ C active = * }}`, `{{ C definitionStatus = primitive }}`, `{{ C definitionStatus = (primitive defined) }}`, `{{ C definitionStatusId = 900000000000073002 }}`, `{{ C moduleId = 900000000000207008 }}`, `{{ C moduleId = << 900000000000012004 }}`, `{{ C effectiveTime >= "20200101" }}`, `{{ C effectiveTime = ("20200101" "20210101") }}` — restricts a set to concepts whose own row matches; multiple filters/blocks AND together; works after a parenthesized expression or `^ memberOf` too, not just a plain focus concept |
| Description filter | `{{ D term = "heart att" }}`, `{{ term = "heart" }}` (the `D` is optional), `{{ D term = ("heart" "cardiac") }}`, `{{ D type = fsn }}`, `{{ D type = (fsn syn) }}`, `{{ D typeId = 900000000000003001 }}`, `{{ D language = en }}`, `{{ D language = (en sv) }}`, `{{ D dialectId = 900000000000509007 (preferred) }}`, `{{ D dialect = en-us (preferred) }}`, `{{ D moduleId = 900000000000207008 }}`, `{{ D effectiveTime >= "20200101" }}`, `{{ D active = * }}` — the `moduleId`/`effectiveTime`/`active` filters read the **description's own** columns (spec/06), not its concept's; keeps concepts having **one description** that satisfies every filter in the block; active-only unless the block writes an `active` filter; `dialect` aliases use the official Appendix C table; `term` takes a search type — `match:` (the default, word-prefix, splitting words at punctuation as well as whitespace), `wild:` (`*` in a whole-term pattern), or `exact:` (case-sensitive equality) |
| Member filter | `^ 447562003 {{ M active = true }}`, `^R 73211009 {{ M moduleId = 900000000000207008 }}`, `{{ M effectiveTime >= "20200101" }}`, `{{ M referencedComponentId = << 73211009 }}` (any row type), `{{ M mapTarget = "I21.9" }}`, `{{ M mapRule = "TRUE" }}`, `{{ M mapAdvice = wild:"ALWAYS*" }}`, `{{ M owlExpression = "SubClassOf" }}`, `{{ M domainConstraint = "<< 404684003" }}`, `{{ M parentDomain = "<< 138875005" }}`, `{{ M proximalPrimitiveConstraint = "<< 71388002" }}`, `{{ M proximalPrimitiveRefinement = "{ 116676008 = 415582006 }" }}`, `{{ M domainTemplateForPrecoordination = "[[+id]]: { 116680003 = [[+id]] }" }}`, `{{ M domainTemplateForPostcoordination = "[[+id]]: { 116680003 = [[+id]] }" }}`, `{{ M guideURL = "snomed.org" }}` (string search, `mapTarget` on `SimpleMap`/`ExtendedMap` rows, `mapRule`/`mapAdvice` on `ExtendedMap` rows only, `owlExpression` on `OwlExpression` rows only, `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/`proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`/`domainTemplateForPostcoordination`/`guideURL` on `MrcmDomain` rows only, sharing a row — every column that type has), `{{ M correlationId = 116680003 }}`, `{{ M mapCategoryId = 116680003 }}` (concept reference, `ExtendedMap` rows only), `{{ M targetComponentId = 116680003 }}` (concept reference, `Association`/`OrderedAssociation` rows), `{{ M valueId = 116680003 }}` (concept reference, `AttributeValue` rows only), `{{ M mrcmRuleRefsetId = 116680003 }}` (concept reference, `MrcmModuleScope` rows only), `{{ M attributeDescription = 116680003 }}`, `{{ M attributeType = 116680003 }}` (concept reference, `RefsetDescriptor` rows only, all three of that type's columns on the same row), `{{ M descriptionFormat = 900000000000540000 }}` (concept reference, `DescriptionType` rows only), `{{ M domainId = 404684003 }}`, `{{ M ruleStrengthId = 723589008 }}`, `{{ M contentTypeId = 723596005 }}` (concept reference, `MrcmAttributeDomain` rows: all three columns on the same row; `ruleStrengthId`/`contentTypeId` also match `MrcmAttributeRange` rows' own pair of those columns, a distinct row, same RF2 field names, no new filter kind needed), `{{ M mapGroup >= #1 }}`, `{{ M mapPriority = #2 }}`, `{{ M order = #2 }}`, `{{ M attributeOrder = #3 }}`, `{{ M descriptionLength = #255 }}` (numeric, `mapGroup`/`mapPriority` on `ExtendedMap` rows only, `order` on `OrderedComponent`/`OrderedAssociation` rows, `attributeOrder` on `RefsetDescriptor` rows only, `descriptionLength` on `DescriptionType` rows only, sharing a row with `descriptionFormat`), `{{ M grouped = true }}` (boolean, `MrcmAttributeDomain` rows only, sharing a row with `domainId`/`ruleStrengthId`/`contentTypeId`), `{{ M attributeCardinality = "0..1" }}`, `{{ M attributeInGroupCardinality = "0..1" }}` (string search, `MrcmAttributeDomain` rows only, sharing a row with `domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`, and with each other — all six columns on the same row), `{{ M sourceEffectiveTime >= "20240101" }}`, `{{ M targetEffectiveTime >= "20240101" }}` (time, `ModuleDependency` rows only — the time shape's only implemented columns, the same grammar and machinery `{{ M effectiveTime }}` has, matched against the row's own `sourceEffectiveTime`/`targetEffectiveTime` columns, sharing a row with each other — both columns that type has), `{{ M rangeConstraint = "<< 27113001" }}`, `{{ M attributeRule = "116680003 = 404684003" }}` (string search, `MrcmAttributeRange` rows only — its own two columns, sharing a row with the extended `ruleStrengthId`/`contentTypeId` — every column that type has), `{{ M languageDialectCode = "en-GB" }}` (string search, `ComponentAnnotation` rows' first column, extended to `MemberAnnotation` rows' own column of the same name — a distinct row, no new filter kind needed), `{{ M referencedMemberId = exact:"80000000-0000-4000-8000-000000000194" }}` (UUID string search on `MemberAnnotation` rows), `{{ M typeId = 1295447006 }}` (concept reference, `ComponentAnnotation` rows' second column, sharing a row with `languageDialectCode`, extended to `MemberAnnotation` rows' own column of the same name — no new row-set check, reusing the block `languageDialectCode` already put there), `{{ M value = "a free-text note" }}` (string search, `ComponentAnnotation` rows' third and last column, sharing that row too — every column that type has, extended to `MemberAnnotation` rows' own column of the same name too — no new row-set check; together these cover every additional `MemberAnnotation` column) — restricts `^`'s referenced components, or `^R`'s result refsets, to those with a member row matching every filter in the block; `moduleId`/`effectiveTime`/`active` read the **member row's own** columns (spec/08), not its component's; active-only unless the block writes an `active` filter; works after both `^` and `^R` |
| Syntax details | pipe-delimited terms (`73211009 \|Diabetes mellitus\|`, non-semantic), case-insensitive keywords, `,` as an alternate spelling for `AND`, `/* comments */` |

Concept, description, and member filters accept `1` for `true` and `0` for
`false` in `active` comparisons. `{{ D id = (3001013 3002018) }}` matches
either description ID on the same row as the other filters. An empty
`effectiveTime` literal (`""`) asks for an unassigned date. Every RF2 row
has a date, so only `!=` matches against that literal.

Dialect filters also accept sets such as
`{{ D dialectId = (900000000000509007 (preferred) 900000000000508004 (acceptable)) }}`.
Entries are OR'd; acceptability may be constrained per entry and/or by a
shared set after the closing parenthesis.

Not yet implemented, never silently mishandled: `regex:` search terms when
the opt-in `regex` Cargo feature is disabled are rejected with a specific
`EclError::NotYetImplemented { feature, .. }` naming what's missing.
Alternate identifiers (`A#B`) are supported via `parse_with_aliases` with
a caller-supplied `SchemeAliasMap` (plain `parse` rejects unknown scheme
aliases with `EclError::UnknownAlternateIdentifierScheme`). Member-of field
selection (`^ [A, B]` / `^ [*]`, with optional `{{ M ... }}`) is evaluated
into typed `MemberFieldRow` values via `evaluate_fields` (an error for any
other expression), one per member row
(`[*]` is every non-metadata field; an unknown field name is a parse
error). Only a selection of exactly one concept-valued field is a set of
concepts: any other is a parse error inside another expression, and
`evaluate_concepts` returns an error for it at the top level, where
`evaluate` keeps only the component ids among the values.

Boolean concrete value comparisons (not representable in RF2's `value`
column at all — spec/10) are rejected with a specific
`EclError::NotYetImplemented { feature, .. }` (`spec/10` rule 9). Every
unknown future `memberFieldFilter` column beyond
`referencedComponentId`/`mapTarget`/`correlationId`/`mapGroup`/`mapPriority`/
`mapRule`/`mapAdvice`/`mapCategoryId`/`targetComponentId`/`valueId`/
`owlExpression`/`order`/`mrcmRuleRefsetId`/`attributeDescription`/
`attributeType`/`attributeOrder`/`descriptionFormat`/
`descriptionLength`/`domainConstraint`/`parentDomain`/
`proximalPrimitiveConstraint`/`proximalPrimitiveRefinement`/
`domainTemplateForPrecoordination`/`domainTemplateForPostcoordination`/
`guideURL`/`domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`/`attributeCardinality`/`attributeInGroupCardinality`/`sourceEffectiveTime`/`targetEffectiveTime`/`rangeConstraint`/`attributeRule`/`languageDialectCode`/`referencedMemberId`/`typeId`/`value`
(e.g. an additional column from a future typed refset record, distinct
from `targetComponentId`) is rejected
too, with a generic parse error (`spec/10` rule 9) — genuinely unimplemented
constructs, not just missing a label.

The full list, with why each one is still open, is
`spec/10-ecl-unimplemented.md`.

## Design notes worth knowing before you extend this crate

- **The lexer is pull-based** (`Lexer::next_token`), not eager whole-string
  tokenization. This is why an unsupported construct produces a specific,
  useful error: the parser stops asking for tokens the moment it decides a
  construct isn't supported, so it never reaches (and never chokes on) an
  unrecognized character further along in the string. See the module docs
  in `lexer.rs` and `agents/ecl-engineer.md` before "simplifying" this back
  to eager tokenization.
- **Grammar questions go to the ABNF, not the prose guide.**
  docs.snomed.org's Specification and Guide doesn't state operator
  precedence or arity; the formal ABNF grammar at
  `github.com/IHTSDO/snomed-expression-constraint-language`
  (`syntax/abnf-brief.txt`) does, unambiguously. Fetching it caught three
  real bugs during development (see `plan.md` Phase 5) — don't guess from
  memory on grammar shape.
- **Every hierarchy operator is implemented in terms of `SnapshotStore`'s
  existing primitives** (`parents`/`children`/`ancestors`/`descendants`),
  never a fresh traversal, so hierarchy semantics live in exactly one
  place in the workspace. The reverse flag follows the same rule via
  `SnapshotStore::relationships_to` (destination-indexed, mirroring the
  existing `relationships_of`), added specifically for it; attribute
  groups use the ordinary source-indexed `relationships_of`.
- **Attribute refinements match against active *inferred* relationships
  only** — the same view hierarchy queries use (spec/07), extended here
  rather than given new semantics.
- **Cardinality is a value, not an `Option`.** `AttributeConstraint`/
  `AttributeGroup::cardinality` is `Cardinality`, defaulting to `[1..*]`
  via `Cardinality::default()` when not written — evaluation never
  branches on "was a cardinality given", only on the (possibly default)
  range, so the pre-cardinality "any match" / "no match" behavior falls
  out as that default's special case rather than needing its own code
  path. See `spec/10-ecl.md`'s Refinements section for why role group `0`
  is excluded from `{ }` candidacy — a judgment call the official guide
  doesn't make explicitly, grounded in spec/07 instead.
- **Recursive descent has a shared depth limit** (`Parser::depth`,
  `MAX_NESTING_DEPTH = 100`), checked in the three productions with a
  `"(" ... ")"` recursive alternative (`parse_sub_expression_constraint`,
  `parse_sub_refinement`, `parse_sub_attribute_set` — spec/10 rule 19).
  The `ecl_parse` fuzz target found a real stack overflow on deeply
  nested input before this existed; if you add a fourth recursive
  production, give it the same `enter_nesting`/`depth -= 1` wrapper
  rather than assuming the existing three cover it.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
