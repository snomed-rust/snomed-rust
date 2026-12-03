# Tasks archive 59 — ECL member-filter completion record (0.15.0 .. 0.57.0)

### ECL member-filter backlog (supported typed rows complete)

- [x] State as of 2026-11-19: **0.57.0 released** and the next additive
      change implemented locally,
      `ComponentAnnotationRefsetMember`'s column coverage complete,
      `typeId`/`value` extended to `MemberAnnotationRefsetMember` —
      and `referencedMemberId` now completes that type —
      `mapTarget`
      (0.15.0),
      `correlationId` (0.16.0), `mapGroup` (0.17.0), `mapPriority`
      (0.18.0), `mapRule` (0.19.0), `mapAdvice` plus the `ecl_parse`
      fuzz-caught recursion-depth guard (spec/10 rule 19, 0.20.0),
      `mapCategoryId` (0.21.0), `targetComponentId` (0.22.0),
      `valueId` (0.23.0), `owlExpression` (0.24.0), `order`
      (0.25.0), `targetComponentId`/`order` extending to
      `OrderedAssociationRefsetMember` (0.26.0, zero new variants,
      reusing both existing filter kinds), `mrcmRuleRefsetId`
      (0.27.0, first genuinely new variant since `targetComponentId`,
      on `MrcmModuleScopeRefsetMember`), `attributeDescription`
      (0.28.0, second genuinely new variant in a row, on
      `RefsetDescriptorRefsetMember`), `attributeType` (0.29.0,
      `RefsetDescriptorRefsetMember`'s second column, another
      genuinely new variant but needing no new row-set check since
      both columns share one row), and `attributeOrder` (0.30.0,
      `RefsetDescriptorRefsetMember`'s third and last column, back on
      the numeric shape, another genuinely new variant, again needing
      no new row-set check), `descriptionFormat` (0.31.0
      — the eighth refset type outside the two map types, back on the
      concept-reference shape, another genuinely new variant, and a
      genuinely new tenth row-set check since it's the first filterable
      column on `DescriptionTypeRefsetMember`), `descriptionLength`
      (0.32.0 — `DescriptionTypeRefsetMember`'s second and
      last column, back on the numeric shape, another genuinely new
      variant, no new row-set check since both columns share one row),
      `domainConstraint` (0.33.0 — the ninth refset
      type outside the two map types, the string-search shape this
      time, another genuinely new variant, and a genuinely new eleventh
      row-set check since it's the first filterable column on
      `MrcmDomainRefsetMember`), `parentDomain` (0.34.0
      — `MrcmDomainRefsetMember`'s second column, another genuinely
      new variant, no new row-set check since both columns share one
      row), `proximalPrimitiveConstraint` (0.35.0 —
      `MrcmDomainRefsetMember`'s third column, another genuinely new
      variant, no new row-set check since all three columns share one
      row), `proximalPrimitiveRefinement` (0.36.0 —
      `MrcmDomainRefsetMember`'s fourth column, another genuinely new
      variant, no new row-set check since all four columns share one
      row), `domainTemplateForPrecoordination` (0.37.0 —
      `MrcmDomainRefsetMember`'s fifth column, another genuinely new
      variant, no new row-set check since all five columns share one
      row), `domainTemplateForPostcoordination` (0.38.0 —
      `MrcmDomainRefsetMember`'s sixth column, another genuinely new
      variant, no new row-set check since all six columns share one
      row), `guideURL` (0.39.0 —
      `MrcmDomainRefsetMember`'s seventh and last column, another
      genuinely new variant, no new row-set check since all seven
      columns share one row — completing that type's column coverage,
      the third refset type outside the two map types to reach it),
      `domainId` (0.40.0 — the first column on
      `MrcmAttributeDomainRefsetMember`, a tenth refset type outside
      the two map types, another genuinely new variant, and a
      genuinely new twelfth row-set check since it's that type's first
      filterable column), `ruleStrengthId` (0.41.0 —
      `MrcmAttributeDomainRefsetMember`'s second column, another
      genuinely new variant, no new row-set check since both columns
      share one row), `contentTypeId` (0.42.0 —
      `MrcmAttributeDomainRefsetMember`'s third column, another
      genuinely new variant, no new row-set check since all three
      columns share one row), `grouped` (0.43.0 — the
      first `memberFieldFilter` column on the boolean shape,
      `MrcmAttributeDomainRefsetMember`'s fourth column, again no new
      row-set check since all four columns share one row), and
      `attributeCardinality` (0.44.0 — back on the
      string-search shape, `MrcmAttributeDomainRefsetMember`'s fifth
      column, again no new row-set check since all five columns share
      one row), `attributeInGroupCardinality` (0.45.0 —
      still the string-search shape,
      `MrcmAttributeDomainRefsetMember`'s sixth and last column, again
      no new row-set check since all six columns share one row,
      completing that type's column coverage), and
      `sourceEffectiveTime` (0.46.0 — the time shape's first
      implemented column, `ModuleDependencyRefsetMember`'s first
      filterable column, an eleventh refset type outside the two map
      types, and — unusually — no new `snomed-store` change needed
      even though it's that type's first filterable column, since the
      accessor was already present), `targetEffectiveTime` (0.47.0 —
      still the time shape,
      `ModuleDependencyRefsetMember`'s second and last column, again
      no new row-set check since both columns share one row,
      completing that type's column coverage), `rangeConstraint`
      (0.49.0 — back on the string-search shape,
      `MrcmAttributeRangeRefsetMember`'s first column of its own,
      again no new row-set check since all four columns implemented
      so far share one row), and `attributeRule` (see Done above —
      still the string-search shape,
      `MrcmAttributeRangeRefsetMember`'s second and last column,
      again no new row-set check since all five columns share one
      row, completing that type's column coverage), and
      `languageDialectCode` (0.51.0 —
      back to needing a genuinely new type,
      `ComponentAnnotationRefsetMember`'s first column, a genuinely
      new fifteenth row-set check since it's that type's first
      filterable column, but the accessor itself was already present
      in the store; extended 2026-09-12 to
      `MemberAnnotationRefsetMember`'s own column of the same name,
      see Done above — no second variant, a genuinely new sixteenth
      row-set check), `typeId` (0.53.0 —
      back on the concept-reference shape,
      `ComponentAnnotationRefsetMember`'s second column, again no new
      row-set check since it shares `languageDialectCode`'s row; the
      first `memberFieldFilter` parser arm on a dedicated token kind
      rather than `Word`, and the increment that caught the
      `member_row_matches` dispatch-list omission bug), and `value`
      (0.54.0 —
      back on the string-search shape,
      `ComponentAnnotationRefsetMember`'s third and last column, again
      no new row-set check since all three share one row, completing
      that type's column coverage — the seventh refset type outside
      the two map types to reach it); `typeId` then extended (0.55.0)
      to `MemberAnnotationRefsetMember`'s own column of the same
      name — no second variant, and not even a new row-set check this
      time, since `languageDialectCode`'s own earlier extension
      already put a `member_annotation_member_rows` block there for
      this column to join; and `value` extended (see Done above) the
      same way, completing `MemberAnnotationRefsetMember`'s column
      coverage but for `referencedMemberId`,
      all after both `^` and
      `^R`.
      Together `mapAdvice`/`mapCategoryId` complete `ExtendedMap`'s
      column coverage entirely — every column that type has is now a
      filterable `memberFieldFilter` kind — and `targetComponentId`/
      `valueId`/`owlExpression`/`order`/`mrcmRuleRefsetId`/
      `attributeDescription`/`attributeType`/`attributeOrder`/
      `descriptionFormat`/`descriptionLength`/`domainConstraint`/
      `parentDomain`/`proximalPrimitiveConstraint`/
      `proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`/
      `domainTemplateForPostcoordination`/`guideURL`/`domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`/`attributeCardinality`/`attributeInGroupCardinality`/`sourceEffectiveTime`/`targetEffectiveTime`/`rangeConstraint`/`attributeRule`/`languageDialectCode`/`typeId`,
      and `value`
      are the
      first thirty columns
      implemented
      outside the two map types
      (`AssociationRefsetMember`/`AttributeValueRefsetMember`/
      `OwlExpressionRefsetMember`/`OrderedComponentRefsetMember`/
      `MrcmModuleScopeRefsetMember`/`RefsetDescriptorRefsetMember`/
      `DescriptionTypeRefsetMember`/`MrcmDomainRefsetMember`/
      `MrcmAttributeDomainRefsetMember`/`ModuleDependencyRefsetMember`/
      `MrcmAttributeRangeRefsetMember`/`ComponentAnnotationRefsetMember`,
      plus
      `OrderedAssociationRefsetMember` as a tenth type reusing the
      first two of those columns, and `MemberAnnotationRefsetMember`
      as an eleventh reusing `languageDialectCode`) —
      `RefsetDescriptorRefsetMember`,
      `DescriptionTypeRefsetMember`, `MrcmDomainRefsetMember`,
      `MrcmAttributeDomainRefsetMember`, `ModuleDependencyRefsetMember`,
      `MrcmAttributeRangeRefsetMember`, and
      `ComponentAnnotationRefsetMember`
      each carry every column they have, the first seven refset types
      outside the two map types with full column coverage. `grouped`
      is also the first `memberFieldFilter` column on the boolean
      shape (`booleanComparisonOperator ws booleanValue`, confirmed
      against the official ABNF), and `sourceEffectiveTime`/
      `targetEffectiveTime` the first and second on the time shape
      (`timeComparisonOperator ws (timeValue | timeValueSet)`),
      confirming the store retention and dispatch pattern generalizes
      to every shape, not just concept-reference.
      `{{ M ... }}` after `^`
      (0.13.0), after `^R` (0.14.0), and its `memberFieldFilter`
      alternative (0.15.0-0.56.0),
      all decided and executed under
      `spec/ai-release-authority/`'s criteria rather than a fresh
      per-release maintainer go-ahead (see `CHANGELOG.md`). Current verified
      totals are recorded above. Commit/tag signing passed on all three forges —
      see the Done sections above for how Codeberg's part closed. Every
      gap `spec/` documents as missing is closed, reclassified, or
      blocked on a decision below.
- [x] **`{{ M ... }}` member filters, supported typed-row scope complete** (`snomed-ecl`) —
      the `moduleId`/`effectiveTime`/`active` kinds are done after both
      `^` (2026-09-01) and `^R` (2026-09-02); the fourth grammar
      alternative, `memberFieldFilter`, now has its store-retention
      decided and all thirty-eight supported columns done after both `^`
      and `^R`:
      `mapTarget`, `correlationId`, `mapGroup` (2026-09-03),
      `mapPriority`, `mapRule`, `mapAdvice` (2026-09-04), `mapCategoryId`
      (2026-09-05, completes `ExtendedMap`'s column coverage),
      `targetComponentId` (2026-09-05, the first column outside the two
      map types), `valueId` (2026-09-06, the second),
      `owlExpression` (2026-09-06, the third, the first of those three
      on the string-search shape), and `order` (2026-09-06 — the fourth,
      back on the numeric shape). `targetComponentId`/`order` both then
      extended to `OrderedAssociationRefsetMember` (2026-09-06 — zero
      new variants, since both filter kinds already
      existed and one row carries both columns), `mrcmRuleRefsetId`
      (2026-09-06 — the sixth column outside the two map
      types, and the first genuinely new variant since `targetComponentId`,
      on `MrcmModuleScopeRefsetMember`), `attributeDescription`
      (2026-09-06 — the seventh column
      outside the two map types, another genuinely new variant, on
      `RefsetDescriptorRefsetMember`, needing no `snomed-store` change
      since that type was already retained), `attributeType`
      (2026-09-06 — `RefsetDescriptorRefsetMember`'s
      second column, another genuinely new variant, but needing no new
      row-set check at all since both columns share one row), and
      `attributeOrder` (2026-09-06 —
      `RefsetDescriptorRefsetMember`'s third and last column, back on
      the numeric shape, another genuinely new variant, again no new
      row-set check), `descriptionFormat` (2026-09-07 — the eighth
      column outside the two map types, on
      `DescriptionTypeRefsetMember`, back on the concept-reference
      shape, another genuinely new variant, and a genuinely new tenth
      row-set check since it's that type's first filterable column),
      `descriptionLength` (2026-09-07 —
      `DescriptionTypeRefsetMember`'s second and last column, back on
      the numeric shape, another genuinely new variant, no new row-set
      check since both columns share one row), and `domainConstraint`
      (2026-09-07, see Done above — the ninth column outside the two
      map types, on `MrcmDomainRefsetMember`, the string-search shape
      this time, another genuinely new variant, and a genuinely new
      eleventh row-set check since it's that type's first filterable
      column), `parentDomain` (2026-09-07 —
      `MrcmDomainRefsetMember`'s second column, another genuinely new
      variant, no new row-set check since both columns share one row),
      `proximalPrimitiveConstraint` (2026-09-07 —
      `MrcmDomainRefsetMember`'s third column, another genuinely new
      variant, no new row-set check since all three columns share one
      row), `proximalPrimitiveRefinement` (2026-09-07 —
      `MrcmDomainRefsetMember`'s fourth column, another
      genuinely new variant, no new row-set check since all four
      columns share one row), and `domainTemplateForPrecoordination`
      (2026-09-08, see Done above — `MrcmDomainRefsetMember`'s fifth
      column, another genuinely new variant, no new row-set check
      since all five columns share one row) followed.
      Completion record (the fields below are all implemented; this keeps
      the grammar/dispatch rationale that guided the work):
      - Every supported `memberFieldFilter` column uses the retained typed
        active-and-inactive `*_member_rows`. **`memberFieldFilter` is not
        one grammar shape but five, confirmed against the official ABNF**
        (`syntax/abnf-brief.txt`) — chosen by the named column's own
        semantic type: `expressionComparisonOperator ws
        subExpressionConstraint` (a concept reference — reuse
        `ModuleFilter`, `correlationId`'s shape), `numericComparisonOperator
        ws "#" numericValue` (`mapGroup`'s shape, reuse
        `NumericFieldFilter`/`parse_numeric_field_filter` — but
        **evaluate with `field_numeric_matches`, never `numeric_matches`**:
        the latter deliberately makes `!=` behave like `=` for
        `eclAttribute`'s cardinality-negated comparisons, which silently
        inverts a direct field comparison's `!=` if reused as-is —
        exactly the bug `mapGroup`'s own test caught before merge),
        `stringComparisonOperator ws (typedSearchTerm | typedSearchTermSet)`
        (`mapTarget`'s shape, reuse `TermFilter`),
        `booleanComparisonOperator ws booleanValue`, or
        `timeComparisonOperator ws (timeValue | timeValueSet)` — all five
        now have worked examples. Confirm which shape a
        column actually uses before implementing it; do not assume
        string search just because `mapTarget` was first. Extend
        `TypedFields` (`snomed-ecl/src/eval.rs`) with one more
        `Option` field per new column, the same way `mapGroup` added
        `map_group` alongside `map_target`/`correlation_id` — not a new
        function parameter. A column on a refset type already dispatched
        (either map type) needs no dispatch change beyond that; a column
        on a *new* refset type needs one more row-set check inside
        `typed_field_row_matches` (renamed from `typed_map_row_matches`
        when `targetComponentId`/`Association` stopped that being
        map-only, 2026-09-05) — not a new dispatch function, but not
        nothing either; don't assume the field-only change suffices
        without checking whether the type is already covered. The full
        completion list, one bullet per refset type, RF2 column names
        from `snomed-rf2/src/refset.rs`'s `HEADER` consts
        (Simple/Language excluded — spec/09 rule 4, they keep no typed
        rows at all), each annotated with its Rust field type and the
        grammar shape that type implies:
        - Association: **done** — `targetComponentId` (2026-09-05)
          covers the only column it has.
        - AttributeValue: **done** — `valueId` (2026-09-06) covers the
          only column it has.
        - ExtendedMap: **done** — `mapTarget`, `correlationId`,
          `mapGroup`, `mapPriority`, `mapRule`, `mapAdvice`, and
          `mapCategoryId` (2026-09-05) cover every column it has.
        - OwlExpression: **done** — `owlExpression` (2026-09-06) covers
          the only column it has.
        - ModuleDependency: **done** — `sourceEffectiveTime` and
          `targetEffectiveTime` use the time-comparison shape and share a
          typed row.
        - RefsetDescriptor: **done** — `attributeDescription`,
          `attributeType` (both 2026-09-06, reused
          `correlationId`/`mrcmRuleRefsetId`'s exact concept-reference
          grammar, tested against a ninth typed row set,
          `refset_descriptor_member_rows`, already present in the
          store), and `attributeOrder` (2026-09-06, numeric shape,
          reused `mapGroup`/`mapPriority`/`order`'s grammar, no new
          row-set check either — all three columns share one row)
          cover every column this type has, the first refset type
          outside the two map types with full column coverage.
        - DescriptionType: **done** — `descriptionFormat` (2026-09-07,
          concept-reference shape, reused `correlationId`'s exact
          grammar, tested against a tenth typed row set,
          `description_type_member_rows`) and `descriptionLength`
          (2026-09-07, numeric shape, reused `mapGroup`/`mapPriority`/
          `order`/`attributeOrder`'s grammar, no new row-set check
          either — both columns share one row) cover every column this
          type has, the second refset type outside the two map types
          with full column coverage.
        - MrcmDomain: **done** — `domainConstraint`, `parentDomain`,
          `proximalPrimitiveConstraint`,
          `proximalPrimitiveRefinement` (all 2026-09-07),
          `domainTemplateForPrecoordination`,
          `domainTemplateForPostcoordination`, and `guideURL` (all
          2026-09-08, `String` — string shape, reused
          `mapTarget`/`owlExpression`'s exact grammar, tested against a
          new eleventh typed row set, `mrcm_domain_member_rows`,
          already present in the store — no new row-set check for
          `parentDomain`/`proximalPrimitiveConstraint`/
          `proximalPrimitiveRefinement`/
          `domainTemplateForPrecoordination`/
          `domainTemplateForPostcoordination`/`guideURL`, all seven
          columns share one row) cover every column this type has, the
          third refset type outside the two map types with full
          column coverage.
        - MrcmAttributeDomain: **done** — `domainId`, `ruleStrengthId`,
          `contentTypeId` (`SctId` — concept-reference shape, reused
          `correlationId`'s exact grammar, tested against a new
          twelfth typed row set, `mrcm_attribute_domain_member_rows`,
          already present in the store — no new row-set check for
          `ruleStrengthId`/`contentTypeId`, all columns share one
          row), `grouped` (2026-09-09, `bool` — the first
          boolean-shape column, confirmed against the official ABNF,
          new `BooleanFieldFilter`, no new row-set check since all
          four columns share one row), and `attributeCardinality`
          (2026-09-10, `String` — string shape, reused
          `mapTarget`'s exact grammar, no new row-set check since all
          five columns share one row), plus
          `attributeInGroupCardinality` (`String` — string shape), complete
          that type's column coverage.
        - MrcmAttributeRange: **done** — `rangeConstraint`, `attributeRule`
          (`String` — string shape); `ruleStrengthId`, `contentTypeId`
          (`SctId` — concept-reference shape).
        - MrcmModuleScope: **done** (2026-09-06) — `mrcmRuleRefsetId`
          covers the only column it has.
        - OrderedComponent: **done** — `order` (2026-09-06) covers the
          only column it has.
        - OrderedAssociation: **done** (2026-09-06) — both
          `targetComponentId` and `order` now match its rows too,
          reusing the variants `Association`/`OrderedComponent`
          introduced rather than adding new ones.
        - ComponentAnnotation: **done** — `languageDialectCode`, `value` (`String`
          — string shape); `typeId` (`SctId` — concept-reference shape).
        - MemberAnnotation: **done** — `languageDialectCode`, `value` (`String` —
          string shape); `typeId` (`SctId` — concept-reference shape);
          `referencedMemberId` (`MemberId` UUID — implemented 2026-11-19
          with the string-search shape and canonical UUID rendering).
        This list is retained as a completion map, not as remaining work.
