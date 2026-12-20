# Plan archive 3 — ECL `memberFieldFilter` column history (2026-09-03 .. 2026-11-19)

Archived verbatim from [`plan.md`](../plan.md)'s `## Current status` section
on 2026-12-20 to keep `plan.md` inside the repository's 40 KB per-document
budget (rule 1 of `spec/docs-budget-and-links/index.md`).

`{{ M ... }}`'s refset-type-specific
`memberFieldFilter` kind's store-retention call was decided 2026-09-03
("Open decisions" below): sixteen new `*_member_rows` accessors, one per
non-Simple/Language refset type, and `mapTarget`, `correlationId`,
`mapGroup`, `mapPriority`, `mapRule`, `mapAdvice`, `mapCategoryId`,
`targetComponentId`, `valueId`, `owlExpression`, and `order` — the
first eleven
concrete fields,
spanning three of `memberFieldFilter`'s five grammar shapes — landed
2026-09-03/06, after both `^` and `^R` in one increment each since both
reuse the same `member_row_matches` helper; `mapCategoryId` (2026-09-05)
reuses `correlationId`'s exact concept-reference shape and completes
`ExtendedMapRefsetMember`'s column coverage; `targetComponentId`
(2026-09-05) is the first field on a refset type other than the two map
types (`AssociationRefsetMember`), tested against a third typed row set
(`association_member_rows`) — the dispatch function renamed from
`typed_map_row_matches` to `typed_field_row_matches` once it stopped
being map-only; `valueId` (2026-09-06) is the second such field
(`AttributeValueRefsetMember`), a fourth row-set check added to the same
function; `owlExpression` (2026-09-06) is the third, on the
string-search shape this time (`OwlExpressionRefsetMember`, a fifth
row-set check); `order` (2026-09-06) is the fourth, back on the
numeric shape (`OrderedComponentRefsetMember`, a sixth row-set check),
confirming the pattern generalizes across grammar
shapes too; `targetComponentId`/`order` both then extended to
`OrderedAssociationRefsetMember` (2026-09-06, a fifth type outside the
two map types, a seventh row-set check) — needing no new variant at
all, since one `OrderedAssociationRefsetMember` row carries both
columns and both filter kinds already existed; `mrcmRuleRefsetId`
(2026-09-06) is a sixth type outside the two map types
(`MrcmModuleScopeRefsetMember`, an eighth row-set check), back to
needing a genuinely new variant since — unlike `targetComponentId`/
`order` — no other implemented column shares its RF2 field name; and
`attributeDescription` (2026-09-06) is a seventh type outside the two
map types (`RefsetDescriptorRefsetMember`, a ninth row-set check),
another genuinely new variant for the same reason — the store already
carried the `refset_descriptor_member_rows` accessor, so this
increment needed no `snomed-store` change; `attributeType`
(2026-09-06) is `RefsetDescriptorRefsetMember`'s second column,
another genuinely new variant, but needing no new row-set check at
all — both columns share one row, so the existing
`refset_descriptor_member_rows` block just grew a second `TypedFields`
entry, the same "two fields, one row" shape
`targetComponentId`/`order` have; and `attributeOrder` (2026-09-06) is
`RefsetDescriptorRefsetMember`'s third and last column, back on the
numeric shape, another genuinely new variant, again needing no new
row-set check — all three of that type's columns now populate from
the same row; `descriptionFormat` (2026-09-07) is an eighth type
outside the two map types (`DescriptionTypeRefsetMember`, a tenth
row-set check), back on the concept-reference shape, another genuinely
new variant since no implemented column shares its RF2 field name —
the store already carried the `description_type_member_rows` accessor,
so this increment too needed no `snomed-store` change; and
`descriptionLength` (2026-09-07) is `DescriptionTypeRefsetMember`'s
second and last column, back on the numeric shape, another genuinely
new variant, again needing no new row-set check — both of that type's
columns now populate from the same row; `domainConstraint`
(2026-09-07) is a ninth type outside the two map types
(`MrcmDomainRefsetMember`, an eleventh row-set check), the
string-search shape this time, another genuinely new variant since no
implemented column shares its RF2 field name; `parentDomain`
(2026-09-07) is `MrcmDomainRefsetMember`'s second column, another
genuinely new variant, needing no new row-set check since both columns
share one row; `proximalPrimitiveConstraint` (2026-09-07) is
`MrcmDomainRefsetMember`'s third column, another genuinely new
variant, again no new row-set check since all three columns share one
row; `proximalPrimitiveRefinement` (2026-09-07) is
`MrcmDomainRefsetMember`'s fourth column, another genuinely new
variant, again no new row-set check since all four columns share one
row; `domainTemplateForPrecoordination` (2026-09-08) is
`MrcmDomainRefsetMember`'s fifth column, another genuinely new
variant, again no new row-set check since all five columns share one
row; `domainTemplateForPostcoordination` (2026-09-08) is
`MrcmDomainRefsetMember`'s sixth column, another genuinely new
variant, again no new row-set check since all six columns share one
row; `guideURL` (2026-09-08) is `MrcmDomainRefsetMember`'s
seventh and last column, another genuinely new variant, again no new
row-set check since all seven columns share one row — completing that
type's column coverage, the third refset type outside the two map
types (after `RefsetDescriptorRefsetMember` and
`DescriptionTypeRefsetMember`) to reach it; `domainId` (2026-09-09)
is the first column on `MrcmAttributeDomainRefsetMember`, a tenth
refset type outside the two map types — another genuinely new
variant, and a genuinely new twelfth row-set check
(`mrcm_attribute_domain_member_rows`, already present in the store)
since it's that type's first filterable column; `ruleStrengthId`
(2026-09-09) is `MrcmAttributeDomainRefsetMember`'s second column,
another genuinely new variant, again no new row-set check since both
columns share one row; `contentTypeId` (2026-09-09) is
`MrcmAttributeDomainRefsetMember`'s third column, another genuinely
new variant, again no new row-set check since all three columns
share one row; `grouped` (2026-09-09) is
`MrcmAttributeDomainRefsetMember`'s fourth column — the first
`memberFieldFilter` column on the boolean shape
(`booleanComparisonOperator ws booleanValue`, confirmed against the
official ABNF before writing any Rust), new `BooleanFieldFilter`,
again no new row-set check since all four columns share one row; and
`attributeCardinality` (2026-09-10) is
`MrcmAttributeDomainRefsetMember`'s fifth column, back on the
string-search shape, another genuinely new variant, again no new
row-set check since all five columns share one row; and
`attributeInGroupCardinality` (2026-09-10) is
`MrcmAttributeDomainRefsetMember`'s sixth and last column, still the
string-search shape, another genuinely new variant, again no new
row-set check since all six columns share one row — completing that
type's column coverage, the fourth refset type outside the two map
types to reach it; `sourceEffectiveTime` (2026-09-10) is
`ModuleDependencyRefsetMember`'s first filterable column — an
eleventh refset type outside the two map types — and the time
shape's first implemented column (`timeComparisonOperator ws
(timeValue | timeValueSet)`, confirmed against the official ABNF),
reusing `EffectiveTimeFilter`/`time_comparison_matches` verbatim (the
same machinery `{{ M effectiveTime }}`'s shared-column filter already
has); needed a genuinely new `MemberFilterKind` variant and a new
thirteenth `typed_field_row_matches` dispatch arm, but no
`snomed-store` change, since `module_dependency_member_rows` was
already present; `targetEffectiveTime` (2026-09-10) is
`ModuleDependencyRefsetMember`'s second and last column, still the
time shape, another genuinely new variant, again no new row-set
check since both columns share one row — completing that type's
column coverage, the fifth refset type outside the two map types to
reach it; and `ruleStrengthId`/`contentTypeId` (2026-09-10) then
extended to `MrcmAttributeRangeRefsetMember`'s own pair of those
columns — a different increment shape entirely: *no* new
`MemberFilterKind` variant (the RF2 field names are identical to
`MrcmAttributeDomainRefsetMember`'s own pair, already implemented),
just a genuinely new fourteenth row-set check
(`mrcm_attribute_range_member_rows`, already present in the store)
since it's that type's first filterable column, a twelfth refset type
outside the two map types; `rangeConstraint` (2026-09-10) is
`MrcmAttributeRangeRefsetMember`'s first column of its own, back on
the string-search shape, another genuinely new variant (no
implemented column shares this RF2 field name), again no new row-set
check since all four columns implemented so far share one row; and
`attributeRule` (2026-09-10) is `MrcmAttributeRangeRefsetMember`'s
second and last column, still the string-search shape, another
genuinely new variant, again no new row-set check since all five
columns share one row — completing that type's column coverage, the
sixth refset type outside the two map types to reach it; and
`languageDialectCode` (2026-09-11) is `ComponentAnnotationRefsetMember`'s
first column, back on the string-search shape, another genuinely new
variant (no implemented column shares this RF2 field name), and this
time a genuinely new fifteenth row-set check
(`component_annotation_member_rows`, already present in the store)
since it's that type's first filterable column — a thirteenth refset
type outside the two map types; extended (2026-09-12) to
`MemberAnnotationRefsetMember`'s own column of the same name (a
distinct row, sharing only the RF2 field name — the same "reuse the
variant, add the row-set check" shape `ruleStrengthId`/`contentTypeId`
had extending to `MrcmAttributeRangeRefsetMember`): no second variant,
just a genuinely new sixteenth row-set check
(`member_annotation_member_rows`, also already present in the store)
— a fourteenth refset type outside the two map types; and `typeId`
(2026-09-12) is `ComponentAnnotationRefsetMember`'s second column,
back on the concept-reference shape, another genuinely new variant
(no implemented column shares this RF2 field name in this filter
kind), no new row-set check since it shares
`languageDialectCode`'s row — but its own dedicated
`TokenKind::TypeIdKeyword` parser arm, since `typeId` is already a
lexer keyword from `{{ D typeId = ... }}`. Caught a real bug before
shipping: a new variant must also be added to `member_row_matches`'s
dispatch `matches!` list, or it silently falls through to the
type-erased `member_rows` path and can never match; and `value`
(2026-09-12) is `ComponentAnnotationRefsetMember`'s third and last
column, back on the string-search shape, another genuinely new
variant, no new row-set check since it shares that row too —
completing `ComponentAnnotationRefsetMember`'s column coverage, the
seventh refset type outside the two map types to reach it; and
`typeId` extended (2026-09-13) to `MemberAnnotationRefsetMember`'s
own column of that name — no second variant, and this time not even
a new row-set check, since `languageDialectCode`'s own extension had
already added the `member_annotation_member_rows` block this
column's `TypedFields` entry could simply join; and `value` extended
(2026-09-13) the same way, completing
`MemberAnnotationRefsetMember`'s column coverage but for
`referencedMemberId`; that UUID-valued column followed (2026-11-19)
using the string-search grammar and canonical `MemberId` rendering,
completing the supported row.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
