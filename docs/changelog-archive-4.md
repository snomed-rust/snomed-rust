# Changelog archive 4

Entries for versions 0.39.0 through 0.46.0, moved verbatim from
[`CHANGELOG.md`](../CHANGELOG.md) to keep that file inside the
repository's 40 KB per-document budget
(rule 1 of `spec/docs-budget-and-links/index.md`). Older entries are in
[`changelog-archive-3.md`](changelog-archive-3.md); newer entries live in
`CHANGELOG.md`.

## [0.46.0] — 2026-09-10

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-first column, `sourceEffectiveTime` —
`ModuleDependencyRefsetMember`'s first filterable column, after both
`^` and `^R`. The time shape's first implemented column
(`timeComparisonOperator ws (timeValue | timeValueSet)`, confirmed
against the official ABNF): reuses `EffectiveTimeFilter`/
`time_comparison_matches` verbatim, the same grammar and machinery
`{{ M effectiveTime }}`'s shared-column filter already has, just
matched against `ModuleDependencyRefsetMember`'s own
`sourceEffectiveTime` column instead of the member row's shared
`effectiveTime`. Needed a genuinely new `MemberFilterKind` variant (no
implemented column shares this RF2 field name) and a new
`typed_field_row_matches` dispatch arm, but no `snomed-store` change —
`module_dependency_member_rows` was already present, retained for
every non-Simple/Language refset type regardless of whether
`snomed-ecl` had a filter for it yet. Every `memberFieldFilter`
grammar shape now has at least one implemented column. A minor bump:
new public API, no removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M sourceEffectiveTime >= "20240101" }}` restricts
  to `ModuleDependency` member rows whose own `sourceEffectiveTime`
  column satisfies the comparison — the same
  `timeComparisonOperator`/`timeValue`/`timeValueSet` grammar
  `{{ M effectiveTime }}` uses (reusing `EffectiveTimeFilter`'s exact
  shape and `time_comparison_matches`). Works after both `^` and
  `^R`, and conjoins with `moduleId`/`effectiveTime`/`active` and any
  other filter in the same block on the same member row. Only
  `ModuleDependencyRefsetMember` rows carry a `sourceEffectiveTime`
  column; every other row source never matches. `memberFieldFilter`'s
  thirty-first column, and `ModuleDependencyRefsetMember`'s first —
  an eleventh refset type outside the two map types. Needed a
  genuinely new `MemberFilterKind` variant but no new
  `snomed-store` change, reusing the already-present
  `SnapshotStore::module_dependency_member_rows`.

## [0.45.0] — 2026-09-10

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirtieth and final `MrcmAttributeDomainRefsetMember`
column, `attributeInGroupCardinality` —
`MrcmAttributeDomainRefsetMember`'s sixth and last column (after
`domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`/
`attributeCardinality`), after both `^` and `^R`. Still the
string-search shape, reusing `mapTarget`/`attributeCardinality`'s
exact grammar and `term_matches`; needed a genuinely new
`MemberFilterKind` variant (no implemented column shares this RF2
field name) but no new row-set check, reusing the type's existing row
set. Completes `MrcmAttributeDomainRefsetMember`'s column coverage —
the fourth refset type outside the two map types (after
`RefsetDescriptorRefsetMember`, `DescriptionTypeRefsetMember`, and
`MrcmDomainRefsetMember`) to reach it. A minor bump: new public API,
no removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M attributeInGroupCardinality = "0..1" }}`
  restricts to `MrcmAttributeDomain` member rows whose own
  `attributeInGroupCardinality` column matches — the same
  `match:`/`wild:`/`exact:` search-term grammar
  `mapTarget`/`domainConstraint`/`parentDomain`/
  `proximalPrimitiveConstraint`/`proximalPrimitiveRefinement`/
  `domainTemplateForPrecoordination`/`domainTemplateForPostcoordination`/
  `guideURL`/`attributeCardinality` use (reusing `TermFilter`'s exact
  shape and `term_matches`). Works after both `^` and `^R`, and
  conjoins with `domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`/
  `attributeCardinality` and the other shared-column kinds on the
  same member row — all six `MrcmAttributeDomainRefsetMember` columns
  live on the same row, so a block naming any combination is
  satisfied by that one row. Only `MrcmAttributeDomainRefsetMember`
  rows carry an `attributeInGroupCardinality` column; every other row
  source never matches. `memberFieldFilter`'s thirtieth column, and
  `MrcmAttributeDomainRefsetMember`'s sixth and last. Needed a
  genuinely new `MemberFilterKind` variant (no implemented column
  shares this RF2 field name) but no new row-set check, reusing the
  type's existing
  `SnapshotStore::mrcm_attribute_domain_member_rows`.

## [0.44.0] — 2026-09-10

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its twenty-ninth column, `attributeCardinality` —
`MrcmAttributeDomainRefsetMember`'s fifth column (after
`domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`), after both
`^` and `^R`. Back on the string-search shape, reusing
`mapTarget`/`domainConstraint`'s exact grammar and `term_matches`;
needed a genuinely new `MemberFilterKind` variant (no implemented
column shares this RF2 field name) but no new row-set check, reusing
the type's existing row set. A minor bump: new public API, no
removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M attributeCardinality = "0..1" }}` restricts to
  `MrcmAttributeDomain` member rows whose own `attributeCardinality`
  column matches — the same `match:`/`wild:`/`exact:` search-term
  grammar `mapTarget`/`domainConstraint`/`parentDomain`/
  `proximalPrimitiveConstraint`/`proximalPrimitiveRefinement`/
  `domainTemplateForPrecoordination`/`domainTemplateForPostcoordination`/
  `guideURL` use (reusing `TermFilter`'s exact shape and
  `term_matches`). Works after both `^` and `^R`, and conjoins with
  `domainId`/`ruleStrengthId`/`contentTypeId`/`grouped` and the other
  shared-column kinds on the same member row — all five
  `MrcmAttributeDomainRefsetMember` columns implemented so far live
  on the same row, so a block naming any combination is satisfied by
  that one row. Only `MrcmAttributeDomainRefsetMember` rows carry an
  `attributeCardinality` column; every other row source never
  matches. `memberFieldFilter`'s twenty-ninth column, and
  `MrcmAttributeDomainRefsetMember`'s fifth. Needed a genuinely new
  `MemberFilterKind` variant (no implemented column shares this RF2
  field name) but no new row-set check, reusing the type's existing
  `SnapshotStore::mrcm_attribute_domain_member_rows`.

## [0.43.0] — 2026-09-09

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its twenty-eighth column, `grouped` —
`MrcmAttributeDomainRefsetMember`'s fourth column (after
`domainId`/`ruleStrengthId`/`contentTypeId`), after both `^` and
`^R`. The first `memberFieldFilter` column to use the boolean shape
(`booleanComparisonOperator ws booleanValue`, confirmed against the
official ABNF), via a new `BooleanFieldFilter` — distinct from
`active`'s own `activeTrueValue / activeFalseValue / wildCard`
production, which carries a wildcard alternative this one doesn't.
Needed a genuinely new `MemberFilterKind` variant (no implemented
column shares this RF2 field name) but no new row-set check, reusing
the type's existing row set. A minor bump: new public API, no
removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M grouped = true }}` restricts to
  `MrcmAttributeDomain` member rows whose own `grouped` column
  matches — the first `memberFieldFilter` column on the boolean
  shape, reusing the same `TokenKind::True`/`TokenKind::False` tokens
  `active`'s own parsing already lexes (via the new
  `BooleanFieldFilter`), but without `active`'s `*` wildcard
  alternative, since `booleanValue` has no such production. Works
  after both `^` and `^R`, and conjoins with
  `domainId`/`ruleStrengthId`/`contentTypeId` and the other
  shared-column kinds on the same member row — all four
  `MrcmAttributeDomainRefsetMember` columns implemented so far live
  on the same row, so a block naming any combination is satisfied by
  that one row. Only `MrcmAttributeDomainRefsetMember` rows carry a
  `grouped` column; every other row source never matches.
  `memberFieldFilter`'s twenty-eighth column, and
  `MrcmAttributeDomainRefsetMember`'s fourth. Needed a genuinely new
  `MemberFilterKind` variant (no implemented column shares this RF2
  field name) but no new row-set check, reusing the type's existing
  `SnapshotStore::mrcm_attribute_domain_member_rows`.

## [0.42.0] — 2026-09-09

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its twenty-seventh column, `contentTypeId` —
`MrcmAttributeDomainRefsetMember`'s third column (after
`domainId`/`ruleStrengthId`), after both `^` and `^R`.
Concept-reference shape, reusing `correlationId`'s exact grammar and
`ModuleFilter`; needed a genuinely new `MemberFilterKind` variant (no
implemented column shares this RF2 field name) but no new row-set
check, reusing the type's existing row set. A minor bump: new public
API, no removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M contentTypeId = 723596005 }}` restricts to
  `MrcmAttributeDomain` member rows whose own `contentTypeId` column
  matches — the same concept-reference grammar
  `correlationId`/`mrcmRuleRefsetId`/`attributeDescription`/
  `attributeType`/`descriptionFormat`/`domainId`/`ruleStrengthId` use
  (reusing `ModuleFilter`'s exact shape). Works after both `^` and
  `^R`, and conjoins with `domainId`/`ruleStrengthId` and the other
  shared-column kinds on the same member row — all three
  `MrcmAttributeDomainRefsetMember` columns implemented so far live
  on the same row, so a block naming any combination is satisfied by
  that one row. Only `MrcmAttributeDomainRefsetMember` rows carry a
  `contentTypeId` column; every other row source never matches.
  `memberFieldFilter`'s twenty-seventh column, and
  `MrcmAttributeDomainRefsetMember`'s third. Needed a genuinely new
  `MemberFilterKind` variant (no implemented column shares this RF2
  field name) but no new row-set check, reusing the type's existing
  `SnapshotStore::mrcm_attribute_domain_member_rows`.
  `MrcmAttributeRangeRefsetMember` also has a `contentTypeId` column
  of its own, not yet extended to.

## [0.41.0] — 2026-09-09

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its twenty-sixth column, `ruleStrengthId` —
`MrcmAttributeDomainRefsetMember`'s second column (after `domainId`),
after both `^` and `^R`. Concept-reference shape, reusing
`correlationId`'s exact grammar and `ModuleFilter`; needed a
genuinely new `MemberFilterKind` variant (no implemented column
shares this RF2 field name) but no new row-set check, reusing the
type's existing row set. A minor bump: new public API, no removals or
signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M ruleStrengthId = 723589008 }}` restricts to
  `MrcmAttributeDomain` member rows whose own `ruleStrengthId` column
  matches — the same concept-reference grammar
  `correlationId`/`mrcmRuleRefsetId`/`attributeDescription`/
  `attributeType`/`descriptionFormat`/`domainId` use (reusing
  `ModuleFilter`'s exact shape). Works after both `^` and `^R`, and
  conjoins with `domainId` and the other shared-column kinds on the
  same member row — both `MrcmAttributeDomainRefsetMember` columns
  implemented so far live on the same row, so a block naming both is
  satisfied by that one row. Only `MrcmAttributeDomainRefsetMember`
  rows carry a `ruleStrengthId` column; every other row source never
  matches. `memberFieldFilter`'s twenty-sixth column, and
  `MrcmAttributeDomainRefsetMember`'s second. Needed a genuinely new
  `MemberFilterKind` variant (no implemented column shares this RF2
  field name) but no new row-set check, reusing the type's existing
  `SnapshotStore::mrcm_attribute_domain_member_rows`.
  `MrcmAttributeRangeRefsetMember` also has a `ruleStrengthId` column
  of its own, not yet extended to.

## [0.40.0] — 2026-09-09

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its twenty-fifth column, `domainId` — the first filterable
column on `MrcmAttributeDomainRefsetMember`, a tenth refset type
outside the two map types, after both `^` and `^R`.
Concept-reference shape, reusing `correlationId`'s exact grammar and
`ModuleFilter`; needed a genuinely new `MemberFilterKind` variant (no
implemented column shares this RF2 field name) and a genuinely new
row-set check (`SnapshotStore::mrcm_attribute_domain_member_rows`,
already present in the store) since it's this type's first filterable
column. A minor bump: new public API, no removals or signature
changes to anything existing.

### Added

- `snomed-ecl`: `{{ M domainId = 404684003 }}` restricts to
  `MrcmAttributeDomain` member rows whose own `domainId` column
  matches — the same concept-reference grammar
  `correlationId`/`mrcmRuleRefsetId`/`attributeDescription`/
  `attributeType`/`descriptionFormat` use (reusing `ModuleFilter`'s
  exact shape). Works after both `^` and `^R`. Only
  `MrcmAttributeDomainRefsetMember` rows carry a `domainId` column;
  every other row source never matches. `memberFieldFilter`'s
  twenty-fifth column, and the first on `MrcmAttributeDomainRefsetMember`
  — a tenth refset type outside the two map types. Needed a genuinely
  new `MemberFilterKind` variant (no implemented column shares this
  RF2 field name) and a genuinely new twelfth row-set check
  (`SnapshotStore::mrcm_attribute_domain_member_rows`, already present
  in the store).

## [0.39.0] — 2026-09-08

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its twenty-fourth column, `guideURL` — `MrcmDomainRefsetMember`'s
seventh and last column (after
`domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
`proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`/
`domainTemplateForPostcoordination`), after both `^` and `^R`.
String-search shape, reusing `mapTarget`/`domainConstraint`'s exact
grammar and `term_matches`; needed a genuinely new `MemberFilterKind`
variant (no implemented column shares this RF2 field name) but no new
row-set check, reusing the type's existing row set. Completes
`MrcmDomainRefsetMember`'s column coverage — the third refset type
outside the two map types, after `RefsetDescriptorRefsetMember` and
`DescriptionTypeRefsetMember`, to reach it. A minor bump: new public
API, no removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M guideURL = "snomed.org" }}` restricts to
  `MrcmDomain` member rows whose own `guideURL` column matches — the
  same `match:`/`wild:`/`exact:` search-term grammar
  `mapTarget`/`domainConstraint`/`parentDomain`/
  `proximalPrimitiveConstraint`/`proximalPrimitiveRefinement`/
  `domainTemplateForPrecoordination`/`domainTemplateForPostcoordination`
  use (reusing `TermFilter`'s exact shape and `term_matches`). Works
  after both `^` and `^R`, and conjoins with the type's other six
  columns and the other shared-column kinds on the same member row —
  all seven `MrcmDomainRefsetMember` string columns live on the same
  row, so a block naming any combination is satisfied by that one row.
  Only `MrcmDomainRefsetMember` rows carry a `guideURL` column; every
  other row source never matches. `memberFieldFilter`'s twenty-fourth
  column, and `MrcmDomainRefsetMember`'s seventh and last — completing
  that type's column coverage. Needed a genuinely new
  `MemberFilterKind` variant (no implemented column shares this RF2
  field name) but no new row-set check, reusing the type's existing
  `SnapshotStore::mrcm_domain_member_rows`.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
