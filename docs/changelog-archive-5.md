# Changelog archive 5

Entries for versions 0.47.0 through 0.50.0, moved verbatim from
[`CHANGELOG.md`](../CHANGELOG.md) to keep that file inside the
repository's 40 KB per-document budget
(rule 1 of `spec/docs-budget-and-links/index.md`). Older entries are in
[`changelog-archive-4.md`](changelog-archive-4.md); newer entries live in
`CHANGELOG.md`.

## [0.50.0] — 2026-09-11

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-fourth and final `MrcmAttributeRangeRefsetMember`
column, `attributeRule` — `MrcmAttributeRangeRefsetMember`'s second
and last column (after `rangeConstraint`), after both `^` and `^R`.
Still the string-search shape, reusing `TermFilter`/`term_matches`
verbatim; needed a genuinely new `MemberFilterKind` variant (no
implemented column shares this RF2 field name) but no new row-set
check, reusing the type's existing row set. Completes
`MrcmAttributeRangeRefsetMember`'s column coverage — the sixth
refset type outside the two map types (after
`RefsetDescriptorRefsetMember`, `DescriptionTypeRefsetMember`,
`MrcmDomainRefsetMember`, `MrcmAttributeDomainRefsetMember`, and
`ModuleDependencyRefsetMember`) to reach it. A minor bump: new
public API, no removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M attributeRule = "116680003 = 404684003" }}`
  restricts to `MrcmAttributeRange` member rows whose own
  `attributeRule` column matches — the same
  `match:`/`wild:`/`exact:` search-term grammar
  `mapTarget`/`rangeConstraint` use (reusing `TermFilter`'s exact
  shape and `term_matches`). Works after both `^` and `^R`, and
  conjoins with `ruleStrengthId`/`contentTypeId`/`rangeConstraint`
  and any other filter in the same block on the same
  `MrcmAttributeRange` row — all five columns implemented so far on
  that type live on the same row. Only `MrcmAttributeRangeRefsetMember`
  rows carry an `attributeRule` column; every other row source never
  matches. `memberFieldFilter`'s thirty-fourth column, and
  `MrcmAttributeRangeRefsetMember`'s second and last. Needed a
  genuinely new `MemberFilterKind` variant but no new row-set change,
  reusing the already-present
  `SnapshotStore::mrcm_attribute_range_member_rows`.

### Changed

- `spec/10` split a second time: the `{{ M ... }}` member filter
  section outgrew `spec/10-ecl-filters.md`'s own 40 KB budget as
  `memberFieldFilter` columns accumulated, so it moved to a new
  `spec/10-ecl-member-filters.md` — the same reason
  `spec/10-ecl-unimplemented.md` was split out of `10-ecl.md`
  earlier. Five files now, still one normative whole; rule numbers
  are unaffected, since they all live in `10-ecl.md`. No code change.

## [0.49.0] — 2026-09-10

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-third column, `rangeConstraint` —
`MrcmAttributeRangeRefsetMember`'s first column of its own (after
`ruleStrengthId`/`contentTypeId` extended to that type), after both
`^` and `^R`. Back on the string-search shape, reusing
`TermFilter`/`term_matches` verbatim — the same grammar
`mapTarget`/`domainConstraint`/`attributeCardinality` already have.
Needed a genuinely new `MemberFilterKind` variant (no implemented
column shares this RF2 field name) but no new row-set check, reusing
the type's existing row set. A minor bump: new public API, no
removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M rangeConstraint = "<< 27113001" }}` restricts to
  `MrcmAttributeRange` member rows whose own `rangeConstraint` column
  matches — the same `match:`/`wild:`/`exact:` search-term grammar
  `mapTarget`/`domainConstraint`/`attributeCardinality` use (reusing
  `TermFilter`'s exact shape and `term_matches`). Works after both `^`
  and `^R`, and conjoins with `ruleStrengthId`/`contentTypeId` and the
  other shared-column kinds on the same `MrcmAttributeRange` row —
  all four columns implemented so far on that type live on the same
  row. Only `MrcmAttributeRangeRefsetMember` rows carry a
  `rangeConstraint` column; every other row source never matches.
  `memberFieldFilter`'s thirty-third column, and
  `MrcmAttributeRangeRefsetMember`'s first column of its own. Needed a
  genuinely new `MemberFilterKind` variant but no new row-set change,
  reusing the already-present
  `SnapshotStore::mrcm_attribute_range_member_rows`.

## [0.48.0] — 2026-09-10

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`'s
`ruleStrengthId`/`contentTypeId` filters now also match
`MrcmAttributeRangeRefsetMember`'s own pair of those columns, after
both `^` and `^R`. A distinct row from `MrcmAttributeDomainRefsetMember`'s
— sharing only the RF2 field *names*, not the row — so no new
`MemberFilterKind` variant is needed: the existing
`MemberFilterKind::RuleStrengthId`/`ContentTypeId` variants dispatch
correctly once `MrcmAttributeRangeRefsetMember`'s own row is tested
too. Needed a genuinely new row-set check
(`SnapshotStore::mrcm_attribute_range_member_rows`, already present in
the store) since it's that type's first filterable column — a twelfth
refset type outside the two map types. A minor bump: new behavior on
existing public API, no removals or signature changes.

### Changed

- `snomed-ecl`: `{{ M ruleStrengthId = 723561005 }}`/
  `{{ M contentTypeId = 723596005 }}` now also restrict to
  `MrcmAttributeRange` member rows whose own `ruleStrengthId`/
  `contentTypeId` columns match — the same concept-reference grammar
  already implemented for `MrcmAttributeDomainRefsetMember`'s pair
  (reusing `ModuleFilter`'s exact shape and the existing
  `MemberFilterKind` variants verbatim, no new variant added). Works
  after both `^` and `^R`, and conjoins with the shared-column kinds
  on the same `MrcmAttributeRange` row — both columns that type has
  live on the same row. `MrcmAttributeRangeRefsetMember`'s first
  filterable column, tested against a new
  `SnapshotStore::mrcm_attribute_range_member_rows` row-set check
  (already present in the store).

## [0.47.0] — 2026-09-10

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-second and final `ModuleDependencyRefsetMember`
column, `targetEffectiveTime` — `ModuleDependencyRefsetMember`'s
second and last column (after `sourceEffectiveTime`), after both `^`
and `^R`. Still the time shape, reusing `EffectiveTimeFilter`/
`time_comparison_matches` verbatim; needed a genuinely new
`MemberFilterKind` variant (no implemented column shares this RF2
field name) but no new row-set check, reusing the type's existing row
set. Completes `ModuleDependencyRefsetMember`'s column coverage — the
fifth refset type outside the two map types (after
`RefsetDescriptorRefsetMember`, `DescriptionTypeRefsetMember`,
`MrcmDomainRefsetMember`, and `MrcmAttributeDomainRefsetMember`) to
reach it. A minor bump: new public API, no removals or signature
changes to anything existing.

### Added

- `snomed-ecl`: `{{ M targetEffectiveTime >= "20240101" }}` restricts
  to `ModuleDependency` member rows whose own `targetEffectiveTime`
  column satisfies the comparison — the same
  `timeComparisonOperator`/`timeValue`/`timeValueSet` grammar
  `{{ M effectiveTime }}`/`sourceEffectiveTime` use (reusing
  `EffectiveTimeFilter`'s exact shape and `time_comparison_matches`).
  Works after both `^` and `^R`, and conjoins with
  `moduleId`/`effectiveTime`/`active`/`sourceEffectiveTime` and any
  other filter in the same block on the same member row — both
  `ModuleDependencyRefsetMember` columns implemented so far live on
  the same row. Only `ModuleDependencyRefsetMember` rows carry a
  `targetEffectiveTime` column; every other row source never matches.
  `memberFieldFilter`'s thirty-second column, and
  `ModuleDependencyRefsetMember`'s second and last. Needed a
  genuinely new `MemberFilterKind` variant but no new `snomed-store`
  change, reusing the already-present
  `SnapshotStore::module_dependency_member_rows`.
