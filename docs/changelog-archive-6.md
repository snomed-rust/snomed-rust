# Changelog archive 6

Entries for versions 0.51.0 through 0.56.0, moved verbatim from
[`CHANGELOG.md`](../CHANGELOG.md) to keep that file inside the
repository's 40 KB per-document budget
(rule 1 of `spec/docs-budget-and-links/index.md`). Older entries are in
[`changelog-archive-5.md`](changelog-archive-5.md); newer entries live in
`CHANGELOG.md`.

## [0.56.0] — 2026-09-13

**New ECL capability, additive.** `{{ M ... }}`'s `value` column
extends to `MemberAnnotationRefsetMember`'s own column of that name —
a distinct row from `ComponentAnnotationRefsetMember`'s, sharing only
the RF2 field name, after both `^` and `^R`. No new `MemberFilterKind`
variant, and not even a new row-set check: `languageDialectCode`'s
own earlier extension (0.52.0) had already added the
`member_annotation_member_rows` block this column's `TypedFields`
entry simply joins. Completes `MemberAnnotationRefsetMember`'s
column coverage but for `referencedMemberId`. A minor bump: new
public API surface (a new row source dispatched to), no removals or
signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M value = "a free-text note" }}` now also matches
  `MemberAnnotation` member rows' own `value` column, not just
  `ComponentAnnotation`'s — a distinct row sharing only the RF2 field
  name. No new `MemberFilterKind` variant (the existing `Value`
  dispatches to both row sets now), and not even a new row-set check:
  `languageDialectCode`'s own earlier extension had already added the
  `member_annotation_member_rows` block this column's `TypedFields`
  entry simply joins. Completes `MemberAnnotationRefsetMember`'s
  column coverage but for `referencedMemberId`.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.55.0] — 2026-09-13

**New ECL capability, additive.** `{{ M ... }}`'s `typeId` column
extends to `MemberAnnotationRefsetMember`'s own column of that name —
a distinct row from `ComponentAnnotationRefsetMember`'s, sharing only
the RF2 field name, after both `^` and `^R`. No new `MemberFilterKind`
variant, and not even a new row-set check: `languageDialectCode`'s
own earlier extension (0.52.0) had already added the
`member_annotation_member_rows` block this column's `TypedFields`
entry simply joins. A minor bump: new public API surface (a new row
source dispatched to), no removals or signature changes to anything
existing.

### Added

- `snomed-ecl`: `{{ M typeId = 1295447006 }}` now also matches
  `MemberAnnotation` member rows' own `typeId` column, not just
  `ComponentAnnotation`'s — a distinct row sharing only the RF2 field
  name. No new `MemberFilterKind` variant (the existing `TypeId`
  dispatches to both row sets now), and this time not even a new
  row-set check: `languageDialectCode`'s own earlier extension to
  `MemberAnnotationRefsetMember` already added the
  `member_annotation_member_rows` block this column's `TypedFields`
  entry simply joins.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.54.0] — 2026-09-12

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-seventh and final `ComponentAnnotationRefsetMember`
column, `value` — the free-text annotation itself, string-search
shape, after both `^` and `^R`. No new row-set check, sharing a row
with `languageDialectCode`/`typeId`. Completes
`ComponentAnnotationRefsetMember`'s column coverage — the seventh
refset type outside the two map types to reach it. A minor bump: new
public API, no removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M value = "a free-text note" }}` restricts to
  `ComponentAnnotation` member rows whose own `value` column matches —
  the same `match:`/`wild:`/`exact:` search-term grammar
  `mapTarget`/`languageDialectCode` use (reusing `TermFilter`'s exact
  shape and `term_matches`). Works after both `^` and `^R`, and
  conjoins with `languageDialectCode`/`typeId` and the other
  shared-column kinds on the same member row — all three of
  `ComponentAnnotationRefsetMember`'s columns now share one row, no
  new row-set check. `memberFieldFilter`'s thirty-seventh column, and
  `ComponentAnnotationRefsetMember`'s third and last — completing that
  type's column coverage, the seventh refset type outside the two map
  types to reach it.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.53.0] — 2026-09-12

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-sixth column, `typeId` —
`ComponentAnnotationRefsetMember`'s second column, the
concept-reference shape, after both `^` and `^R`. No new row-set
check, sharing a row with `languageDialectCode`. `typeId` already
lexes as a dedicated `TokenKind::TypeIdKeyword` (from `{{ D typeId =
... }}`), not a plain `Word`, so this is the first `memberFieldFilter`
parser arm matching a dedicated token kind directly. Also fixes a
dispatch bug this increment surfaced: a new `MemberFilterKind` variant
must be added to `member_row_matches`'s internal dispatch list or it
silently never matches — caught by this column's own tests before
release. A minor bump: new public API, no removals or signature
changes to anything existing.

### Added

- `snomed-ecl`: `{{ M typeId = 1295447006 }}` restricts to
  `ComponentAnnotation` member rows whose own `typeId` column matches
  — the concept-reference shape, reusing `ModuleFilter` as
  `correlationId`/`domainId` do. `typeId` already lexes as a
  dedicated `TokenKind::TypeIdKeyword` (from `{{ D typeId = ... }}`),
  not a plain `Word`, so this filter's parser arm matches that token
  kind directly. Works after both `^` and `^R`, and conjoins with
  `languageDialectCode` and the other shared-column kinds on the same
  member row — both columns live on the same
  `ComponentAnnotationRefsetMember` row, so a block naming both is
  satisfied by that one row. `memberFieldFilter`'s thirty-sixth
  column; no new row-set check. Adding this variant surfaced a real
  dispatch gap: `member_row_matches`'s `matches!` list, which decides
  whether a block routes to the typed row sets at all, must list
  every `MemberFilterKind` variant — this one was initially missing
  from it, so the filter silently never matched anything until this
  column's own eval tests caught it before release.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.52.0] — 2026-09-12

**New ECL capability, additive.** `{{ M ... }}`'s
`memberFieldFilter`'s `languageDialectCode` column extends to
`MemberAnnotationRefsetMember`'s own column of that name — a distinct
row from `ComponentAnnotationRefsetMember`'s, sharing only the RF2
field name, after both `^` and `^R`. No new `MemberFilterKind`
variant, just a new row-set check
(`SnapshotStore::member_annotation_member_rows`, already present in
the store), the same "reuse the variant, add the row-set check" shape
`ruleStrengthId`/`contentTypeId` had extending to
`MrcmAttributeRangeRefsetMember`. A minor bump: new public API
surface (a new row-set dispatched to), no removals or signature
changes to anything existing.

### Added

- `snomed-ecl`: `{{ M languageDialectCode = "en-GB" }}` now also
  matches `MemberAnnotation` member rows' own `languageDialectCode`
  column, not just `ComponentAnnotation`'s — a distinct row sharing
  only the RF2 field name. No new `MemberFilterKind` variant (the
  existing `LanguageDialectCode` dispatches to both row sets now),
  just a new row-set check
  (`SnapshotStore::member_annotation_member_rows`, already present in
  the store) — the same "reuse the variant, add the row-set check"
  shape `ruleStrengthId`/`contentTypeId` had extending to
  `MrcmAttributeRangeRefsetMember`. A fourteenth refset type outside
  the two map types.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.51.0] — 2026-09-11

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-fifth column, `languageDialectCode` —
`ComponentAnnotationRefsetMember`'s first column, a thirteenth refset
type outside the two map types, after both `^` and `^R`. Still the
string-search shape, reusing `TermFilter`/`term_matches` verbatim;
needed a genuinely new `MemberFilterKind` variant (no implemented
column shares this RF2 field name) and a genuinely new row-set check
(`SnapshotStore::component_annotation_member_rows`, already present in
the store), since it's that type's first filterable column. A minor
bump: new public API, no removals or signature changes to anything
existing.

### Added

- `snomed-ecl`: `{{ M languageDialectCode = "en-GB" }}` restricts to
  `ComponentAnnotation` member rows whose own `languageDialectCode`
  column matches — the same `match:`/`wild:`/`exact:` search-term
  grammar `mapTarget`/`rangeConstraint`/`attributeRule` use (reusing
  `TermFilter`'s exact shape and `term_matches`). Works after both `^`
  and `^R`, and conjoins with `moduleId` and the other shared-column
  kinds on the same member row. `memberFieldFilter`'s thirty-fifth
  column, and `ComponentAnnotationRefsetMember`'s first — a thirteenth
  refset type outside `SimpleMap`/`ExtendedMap`, needing a genuinely
  new `MemberFilterKind` variant (no implemented column shares this
  RF2 field name) and a genuinely new fifteenth typed row-set check
  (`SnapshotStore::component_annotation_member_rows`, already present
  in the store from the sixteen-type retention decision). Not yet
  extended to `MemberAnnotationRefsetMember`'s own
  `languageDialectCode` column (a distinct row sharing only the RF2
  field name — the same open extension `ruleStrengthId`/`contentTypeId`
  had before reaching `MrcmAttributeRangeRefsetMember`).

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.
