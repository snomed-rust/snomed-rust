//! Evaluates a parsed [`ExpressionConstraint`] against a [`SnapshotStore`],
//! per `spec/10-ecl.md`.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use snomed_core::sctid::{ComponentType, SctId};
use snomed_store::SnapshotStore;

use snomed_core::concrete_value::ConcreteValue;
use snomed_core::time::EffectiveTime;
use snomed_core::{constants, Concept, Description, MemberId};

use snomed_rf2::refset::RefsetMemberCore;

use crate::error::EclError;

use crate::ast::{
    AcceptabilityValue, ActiveFilter, ActiveValue, AttributeComparison, AttributeConstraint,
    BooleanFieldFilter, Cardinality, ConceptFilterKind, DefinitionStatusFilter,
    DefinitionStatusValue, DescriptionFilterKind, DescriptionTypeValue, DialectFilter,
    EffectiveTimeFilter, ExpressionConstraint, FieldSelection, FieldValue, FocusConcept,
    HierarchyOp, HistorySupplement, LanguageFilter, MemberFieldRow, MemberFilterKind, ModuleFilter,
    NumericComparisonOp, NumericFieldFilter, RefinementConstraint, RefsetOperand, SearchTerm,
    SearchType, SimpleExpressionConstraint, TermFilter, TimeComparisonOp, TypeFilter,
    METADATA_COLUMNS,
};

/// Evaluates `expr` against `store`, returning the matching concept ids.
///
/// Per spec/10 rule 2, a focus concept id absent from `store` never panics
/// — it matches nothing, with or without a hierarchy operator.
///
/// A top-level field selection (`^ [..]`) yields only the component ids among
/// its selected values, so `^ [mapTarget] X` yields nothing. Read such rows
/// with [`evaluate_fields`], or call [`evaluate_concepts`] to have the case
/// reported as an error.
///
/// Evaluation recurses over `expr`. [`crate::parse`] limits how deep that
/// can go; a caller that builds an [`ExpressionConstraint`] by hand must
/// keep it to a similar depth (spec/10 rule 19).
pub fn evaluate(expr: &ExpressionConstraint, store: &SnapshotStore) -> HashSet<SctId> {
    // One function per operator: this one recurses, and in a debug build a
    // shared frame would hold the locals of every arm at every level.
    match expr {
        ExpressionConstraint::Simple(s) => evaluate_simple(s, store),
        ExpressionConstraint::MemberOf { refsets } => evaluate_member_of(refsets, store),
        ExpressionConstraint::RefsetContaining { concepts } => {
            evaluate_refset_containing(concepts, store)
        }
        // `constraintOperator inner` where `inner` isn't a plain focus
        // concept: the operator applies to each member of the result set
        // and the results union (spec/10 rule 16). Transitive operators
        // (`<`, `<<`, `>`, `>>`) run a single O(|V| + |E|) multi-source BFS
        // instead of one closure per seed so queries like `<< (*)` stay
        // linear in graph size while matching per-seed `evaluate_concept`
        // exactly, including on cycles.
        ExpressionConstraint::Operated { op, inner } => {
            apply_operator(*op, evaluate(inner, store), store)
        }
        ExpressionConstraint::Top(inner) => {
            members_reaching_no_other(evaluate(inner, store), |n| store.parents(n))
        }
        ExpressionConstraint::Bottom(inner) => {
            members_reaching_no_other(evaluate(inner, store), |n| store.children(n))
        }
        ExpressionConstraint::History { inner, supplement } => {
            evaluate_history(inner, supplement, store)
        }
        ExpressionConstraint::And(items) => evaluate_and(items, store),
        ExpressionConstraint::Or(items) => evaluate_or(items, store),
        ExpressionConstraint::Minus(left, right) => evaluate_minus(left, right, store),
        ExpressionConstraint::Refined { focus, refinement } => {
            evaluate_refined(focus, refinement, store)
        }
        ExpressionConstraint::Dotted { focus, attribute } => {
            evaluate_dotted(focus, attribute, store)
        }
        ExpressionConstraint::ConceptFilter { inner, filters } => {
            evaluate_concept_filter(inner, filters, store)
        }
        ExpressionConstraint::DescriptionFilter { inner, filters } => {
            evaluate_description_filter(inner, filters, store)
        }
        // `^ refsets {{ M ... }}` (spec/10 rule 18).
        ExpressionConstraint::MemberFilter { refsets, filters } => {
            evaluate_member_filter(refsets, filters, store)
        }
        // `^ [A, B] refsets [{{ M ... }}]` (spec/10): the SCTID-valued
        // fields, which is how a concept-valued selection composes with
        // hierarchy and boolean operators. Use `evaluate_fields` for typed
        // values.
        ExpressionConstraint::MemberFieldSelection {
            fields,
            refsets,
            filters,
        } => member_field_rows(fields, refsets, filters, store)
            .into_iter()
            .flat_map(|row| row.fields.into_values())
            .filter_map(|v| match v {
                FieldValue::Component(id) => Some(id),
                _ => None,
            })
            .collect(),
        // `^R concepts {{ M ... }}` (spec/10 rule 18) — the `^R`
        // counterpart to `MemberFilter`.
        ExpressionConstraint::RefsetContainingFilter { concepts, filters } => {
            evaluate_refset_containing_filter(concepts, filters, store)
        }
    }
}

/// [`evaluate`] for callers that need a set of concepts, such as a value set
/// expansion (spec/10 rule 23).
///
/// # Errors
///
/// [`EclError::FieldSelectionNotConceptValued`] when `expr` is a field
/// selection that does not name exactly one concept-valued column
/// ([`ExpressionConstraint::is_concept_valued`]); read its rows with
/// [`evaluate_fields`] instead.
pub fn evaluate_concepts(
    expr: &ExpressionConstraint,
    store: &SnapshotStore,
) -> Result<HashSet<SctId>, EclError> {
    if expr.is_concept_valued() {
        Ok(evaluate(expr, store))
    } else {
        Err(EclError::FieldSelectionNotConceptValued)
    }
}

/// `^ refsets` (spec/10 rule 16): the union of the referenced components of
/// every refset the target names. A literal id is used as a key, never
/// resolved as a concept — see [`RefsetOperand`] for why that distinction
/// is observable.
fn evaluate_member_of(refsets: &RefsetOperand, store: &SnapshotStore) -> HashSet<SctId> {
    match refsets {
        RefsetOperand::Id { id, .. } => store.refset_members(*id).collect(),
        RefsetOperand::AlternateIdentifier {
            scheme_id, code, ..
        } => store
            .resolve_alternate_identifier(*scheme_id, code)
            .map_or_else(HashSet::new, |id| store.refset_members(id).collect()),
        // `refset_ids()` is every refset with active content, which is what
        // "any reference set in the substrate" means — and avoids a
        // membership lookup per concept in the store.
        RefsetOperand::Wildcard => store
            .refset_ids()
            .flat_map(|refset_id| store.refset_members(refset_id))
            .collect(),
        // Evaluated once, not once per member (spec/10 rule 0).
        RefsetOperand::Expression(inner) => evaluate(inner, store)
            .into_iter()
            .flat_map(|refset_id| store.refset_members(refset_id))
            .collect(),
    }
}

/// `^R concepts` (spec/10 rule 17) — the exact inverse of `MemberOf`, over
/// the concept-only reverse index the operator is defined against.
fn evaluate_refset_containing(concepts: &RefsetOperand, store: &SnapshotStore) -> HashSet<SctId> {
    match concepts {
        RefsetOperand::Id { id, .. } => store.refsets_containing(*id).collect(),
        RefsetOperand::AlternateIdentifier {
            scheme_id, code, ..
        } => store
            .resolve_alternate_identifier(*scheme_id, code)
            .map_or_else(HashSet::new, |id| store.refsets_containing(id).collect()),
        // "at least one of the given concepts" with `*` for the concepts:
        // every refset that has any concept member. Read off the forward
        // index rather than unioning the reverse one over every concept in
        // the store.
        RefsetOperand::Wildcard => store
            .refset_ids()
            .filter(|&refset_id| {
                store
                    .refset_members(refset_id)
                    .any(|c| c.component_type() == Some(ComponentType::Concept))
            })
            .collect(),
        RefsetOperand::Expression(inner) => evaluate(inner, store)
            .into_iter()
            .flat_map(|concept_id| store.refsets_containing(concept_id))
            .collect(),
    }
}

/// The ECL 2.2 top/bottom operators filter an already-evaluated set, rather
/// than expanding each member like a hierarchy operator. The operand is
/// evaluated once (spec/10 rule 0). One walk from the whole set collects the
/// edges it follows, reversed; a member reached along those from another
/// member is one that reaches it. So the cost is linear in the part of the
/// hierarchy walked, however large the set is (rule 20).
fn members_reaching_no_other<'a>(
    mut set: HashSet<SctId>,
    neighbors: impl Fn(SctId) -> &'a [SctId],
) -> HashSet<SctId> {
    let mut reversed: HashMap<SctId, Vec<SctId>> = HashMap::new();
    let mut seen = set.clone();
    let mut pending: Vec<SctId> = set.iter().copied().collect();
    while let Some(node) = pending.pop() {
        for &next in neighbors(node) {
            reversed.entry(next).or_default().push(node);
            if seen.insert(next) {
                pending.push(next);
            }
        }
    }
    let reaching = multi_closure(&set, |n| reversed.get(&n).map_or(&[][..], Vec::as_slice));
    set.retain(|id| !reaching.contains(id));
    set
}

fn evaluate_and(items: &[ExpressionConstraint], store: &SnapshotStore) -> HashSet<SctId> {
    let mut sets = items.iter().map(|e| evaluate(e, store));
    let Some(mut acc) = sets.next() else {
        return HashSet::new();
    };
    for s in sets {
        acc = acc.intersection(&s).copied().collect();
    }
    acc
}

fn evaluate_or(items: &[ExpressionConstraint], store: &SnapshotStore) -> HashSet<SctId> {
    let mut acc = HashSet::new();
    for e in items {
        acc.extend(evaluate(e, store));
    }
    acc
}

fn evaluate_minus(
    left: &ExpressionConstraint,
    right: &ExpressionConstraint,
    store: &SnapshotStore,
) -> HashSet<SctId> {
    let l = evaluate(left, store);
    let r = evaluate(right, store);
    l.difference(&r).copied().collect()
}

fn evaluate_refined(
    focus: &ExpressionConstraint,
    refinement: &RefinementConstraint,
    store: &SnapshotStore,
) -> HashSet<SctId> {
    // Prepared once, before the per-concept loop — see
    // `PreparedRefinement` for why that is load-bearing.
    let prepared = prepare_refinement(refinement, store);
    evaluate(focus, store)
        .into_iter()
        .filter(|&c| evaluate_refinement(&prepared, c, store, None))
        .collect()
}

/// `focus . attribute` (spec/10 rule 15) — the only form whose result isn't
/// a subset of its input: it hands back the *destinations* of the matching
/// relationships. Defined as sugar for `* : R attribute = focus`, and
/// implemented from the same rows the reverse-flag refinement reads, so the
/// two can't drift. Both operand sets are evaluated once, not per
/// relationship (spec/10 rule 0).
fn evaluate_dotted(
    focus: &ExpressionConstraint,
    attribute: &ExpressionConstraint,
    store: &SnapshotStore,
) -> HashSet<SctId> {
    let sources = evaluate(focus, store);
    let types = evaluate(attribute, store);
    let mut out = HashSet::new();
    for source in &sources {
        for r in store.relationships_of(*source) {
            if r.active
                && r.is_inferred()
                && types.contains(&r.type_id)
                && store.concept(r.destination_id).is_some()
            {
                out.insert(r.destination_id);
            }
        }
    }
    out
}

fn evaluate_concept_filter(
    inner: &ExpressionConstraint,
    filters: &[ConceptFilterKind],
    store: &SnapshotStore,
) -> HashSet<SctId> {
    // Same reason as the refinement and description-filter functions:
    // `moduleId`/`definitionStatusId` take expressions, and those don't
    // depend on the concept being tested (spec/10 rule 0).
    let prepared: Vec<PreparedConceptFilter> = filters
        .iter()
        .map(|f| prepare_concept_filter(f, store))
        .collect();
    evaluate(inner, store)
        .into_iter()
        .filter(|&c| {
            store.concept(c).is_some_and(|concept| {
                filters
                    .iter()
                    .zip(&prepared)
                    .all(|(f, p)| concept_filter_matches(f, p, concept))
            })
        })
        .collect()
}

/// A description filter keeps a concept when **one** of its descriptions
/// satisfies every filter in the block — not when the filters are satisfied
/// piecemeal across different descriptions (spec/10).
fn evaluate_description_filter(
    inner: &ExpressionConstraint,
    filters: &[DescriptionFilterKind],
    store: &SnapshotStore,
) -> HashSet<SctId> {
    // The search terms are the same for every description, so tokenizing
    // and lowercasing them once here — rather than per description, per
    // concept — is the difference between work proportional to the query and
    // work proportional to the release. Measured in `benches/benches/ecl.rs`.
    let prepared: Vec<PreparedDescriptionFilter> =
        filters.iter().map(|f| prepare_filter(f, store)).collect();
    evaluate(inner, store)
        .into_iter()
        .filter(|&c| {
            store
                .descriptions_of(c)
                .any(|d| description_matches(filters, &prepared, d, store))
        })
        .collect()
}

/// Expands a result set through the selected historical association
/// reference sets (spec/10 rule 21). Association rows are authored on the
/// inactive source and point at its active replacement, so the reverse
/// index is the load-bearing direction here.
fn evaluate_history(
    inner: &ExpressionConstraint,
    supplement: &HistorySupplement,
    store: &SnapshotStore,
) -> HashSet<SctId> {
    let mut result = evaluate(inner, store);
    let mut refsets: HashSet<SctId> = match supplement {
        HistorySupplement::Minimum => HashSet::from([constants::SAME_AS_ASSOCIATION_REFSET]),
        HistorySupplement::Moderate => HashSet::from([
            constants::SAME_AS_ASSOCIATION_REFSET,
            constants::REPLACED_BY_ASSOCIATION_REFSET,
            constants::WAS_A_ASSOCIATION_REFSET,
            constants::PARTIALLY_EQUIVALENT_TO_ASSOCIATION_REFSET,
        ]),
        HistorySupplement::Maximum => store.descendants(constants::HISTORICAL_ASSOCIATION_REFSET),
        HistorySupplement::Refsets(expr) => evaluate(expr, store),
    };
    // These two reverse the usual historical-association direction and
    // are explicitly excluded by the official expansion, even when a
    // caller's custom expression happens to select them.
    refsets.remove(&constants::MOVED_FROM_ASSOCIATION_REFSET);
    refsets.remove(&constants::MOVED_TO_ASSOCIATION_REFSET);
    // Restrict to refsets that actually have active membership rows so a
    // wide custom expression like `HISTORY (*)` does not perform a
    // `|concepts| × |targets|` scan over non-refset concepts.
    let active_refsets: HashSet<SctId> = store.refset_ids().collect();
    refsets.retain(|r| active_refsets.contains(r));
    let targets: Vec<SctId> = result.iter().copied().collect();
    for refset in refsets {
        for target in &targets {
            result.extend(store.association_sources(refset, *target));
        }
    }
    result
}

/// Resolves a `RefsetOperand` (the operand of `^`, `^R`, and now
/// `{{ M }}`) to the concrete refset ids it names, without also unioning
/// each id's members the way the `MemberOf`/`RefsetContaining` arms of
/// `evaluate` do — `{{ M }}` needs the ids themselves, to look up each
/// one's own member rows. A literal id is used as-is, never resolved as a
/// concept — see [`RefsetOperand`]'s own doc for why that distinction is
/// observable.
fn resolve_refset_operand_ids(
    operand: &RefsetOperand,
    store: &SnapshotStore,
    include_inactive: bool,
) -> HashSet<SctId> {
    match operand {
        RefsetOperand::Id { id, .. } => HashSet::from([*id]),
        RefsetOperand::AlternateIdentifier {
            scheme_id, code, ..
        } => store
            .resolve_alternate_identifier(*scheme_id, code)
            .map_or_else(HashSet::new, |id| HashSet::from([id])),
        RefsetOperand::Wildcard => {
            if include_inactive {
                store.member_refset_ids().collect()
            } else {
                store.refset_ids().collect()
            }
        }
        // Evaluated once, not once per candidate (spec/10 rule 0).
        RefsetOperand::Expression(inner) => evaluate(inner, store),
    }
}

/// `^ refsets {{ M filter (AND filter)* }}` (spec/10 rule 18): the
/// referenced components of `refsets` with at least one member row
/// satisfying every filter in `filters` — the same "one row, all
/// filters" and "active unless the block says otherwise" rules
/// `description_matches` uses (spec/10 rule 14), read one level down: a
/// member row rather than a description.
fn evaluate_member_filter(
    refsets: &RefsetOperand,
    filters: &[MemberFilterKind],
    store: &SnapshotStore,
) -> HashSet<SctId> {
    let states_active = filters
        .iter()
        .any(|f| matches!(f, MemberFilterKind::Active(_)));
    // `moduleId` takes an expression, and that doesn't depend on the
    // member row being tested (spec/10 rule 0).
    let prepared: Vec<PreparedMemberFilter> = filters
        .iter()
        .map(|f| prepare_member_filter(f, store))
        .collect();
    let mut out = HashSet::new();
    for refset_id in resolve_refset_operand_ids(refsets, store, states_active) {
        // Without an explicit `active` filter, the candidate set is
        // active-only — matching plain `^`, and every other accessor's
        // default here — so a query that never mentions `active` cannot
        // be surprised by retired memberships appearing from nowhere.
        // Writing `active = false` (or `= *`) is what makes
        // `member_components`'s wider, inactive-inclusive set the right
        // one to scan instead.
        let candidates: Box<dyn Iterator<Item = SctId>> = if states_active {
            Box::new(store.member_components(refset_id))
        } else {
            Box::new(store.refset_members(refset_id))
        };
        for component_id in candidates {
            if member_row_matches(
                store,
                refset_id,
                component_id,
                filters,
                &prepared,
                states_active,
            ) {
                out.insert(component_id);
            }
        }
    }
    out
}

/// True when some row of `(refset_id, component_id)` — active-only
/// unless `states_active` says otherwise — satisfies every filter in
/// `filters` together: the "one row, all filters" rule spec/10 rule 18
/// states, shared by `{{ M }}` after both `^` and `^R`
/// (`evaluate_member_filter`/`evaluate_refset_containing_filter`).
///
/// A block naming a `memberFieldFilter` (`mapTarget`, `correlationId`,
/// `mapGroup`) reads from that field's own typed accessor(s) instead of
/// `member_rows`'s type-erased `RefsetMemberCore` view, which has no
/// column to test — `member_rows` still supplies every *other* filter in
/// the same block, via each typed row's own `core`, so "one row, all
/// filters" still means one `SimpleMap`/`ExtendedMap` row, not a
/// `RefsetMemberCore` row and a typed row compared independently.
/// **Every new `MemberFilterKind` variant for a type-specific column must
/// be added to the `matches!` list below**, or it silently falls through to the
/// `member_rows` path, where its `TypedFields` field is always `None`
/// and the filter can never match anything — caught once for real by
/// `typeId`'s eval tests (the first non-parser test written after
/// adding a variant here, since the parser test alone can't see this).
fn member_row_matches(
    store: &SnapshotStore,
    refset_id: SctId,
    component_id: SctId,
    filters: &[MemberFilterKind],
    prepared: &[PreparedMemberFilter],
    states_active: bool,
) -> bool {
    if filters.iter().any(|f| {
        matches!(
            f,
            MemberFilterKind::MapTarget(_)
                | MemberFilterKind::CorrelationId(_)
                | MemberFilterKind::MapGroup(_)
                | MemberFilterKind::MapPriority(_)
                | MemberFilterKind::MapRule(_)
                | MemberFilterKind::MapAdvice(_)
                | MemberFilterKind::MapCategoryId(_)
                | MemberFilterKind::TargetComponentId(_)
                | MemberFilterKind::ValueId(_)
                | MemberFilterKind::OwlExpression(_)
                | MemberFilterKind::Order(_)
                | MemberFilterKind::MrcmRuleRefsetId(_)
                | MemberFilterKind::AttributeDescription(_)
                | MemberFilterKind::AttributeType(_)
                | MemberFilterKind::AttributeOrder(_)
                | MemberFilterKind::DescriptionFormat(_)
                | MemberFilterKind::DescriptionLength(_)
                | MemberFilterKind::DomainConstraint(_)
                | MemberFilterKind::ParentDomain(_)
                | MemberFilterKind::ProximalPrimitiveConstraint(_)
                | MemberFilterKind::ProximalPrimitiveRefinement(_)
                | MemberFilterKind::DomainTemplateForPrecoordination(_)
                | MemberFilterKind::DomainTemplateForPostcoordination(_)
                | MemberFilterKind::GuideUrl(_)
                | MemberFilterKind::DomainId(_)
                | MemberFilterKind::RuleStrengthId(_)
                | MemberFilterKind::ContentTypeId(_)
                | MemberFilterKind::Grouped(_)
                | MemberFilterKind::AttributeCardinality(_)
                | MemberFilterKind::AttributeInGroupCardinality(_)
                | MemberFilterKind::SourceEffectiveTime(_)
                | MemberFilterKind::TargetEffectiveTime(_)
                | MemberFilterKind::RangeConstraint(_)
                | MemberFilterKind::AttributeRule(_)
                | MemberFilterKind::LanguageDialectCode(_)
                | MemberFilterKind::ReferencedMemberId(_)
                | MemberFilterKind::TypeId(_)
                | MemberFilterKind::Value(_)
        )
    }) {
        return typed_field_row_matches(
            store,
            refset_id,
            component_id,
            filters,
            prepared,
            states_active,
        );
    }
    store
        .member_rows(refset_id, component_id)
        .iter()
        .any(|row| {
            (states_active || row.active)
                && filters
                    .iter()
                    .zip(prepared)
                    .all(|(f, p)| member_filter_matches(f, p, row, &TypedFields::default()))
        })
}

/// Refset-type-specific column values on the typed row currently being
/// tested by [`member_filter_matches`] — `None` for whichever this row's
/// source doesn't carry. Bundled into one struct, rather than growing
/// `member_filter_matches`'s parameter list by one more `Option` for
/// every `memberFieldFilter` column this crate implements: `mapTarget`
/// is the only one so far shared by `SimpleMap` and `ExtendedMap`, so
/// every field added after it (`correlationId`, `mapGroup`,
/// `mapPriority`, `mapRule`, `mapAdvice`, `mapCategoryId`, …) is
/// `ExtendedMap`-only and adds one more field here instead of one more
/// function parameter everywhere. `target_component_id`/`value_id`/
/// `owl_expression`/`order`/`mrcm_rule_refset_id`/`attribute_description`/
/// `attribute_type`/`attribute_order`
/// are the first fields from refset types
/// outside the two map types
/// (`AssociationRefsetMember`/`AttributeValueRefsetMember`/
/// `OwlExpressionRefsetMember`/`OrderedComponentRefsetMember`/
/// `MrcmModuleScopeRefsetMember`/`RefsetDescriptorRefsetMember` —
/// `attribute_description`/`attribute_type`/`attribute_order` are all
/// three populated from the same `RefsetDescriptorRefsetMember` row,
/// the same "several fields, one row" case
/// `target_component_id`/`order` have for
/// `OrderedAssociationRefsetMember`). `description_format` is the first
/// field from `DescriptionTypeRefsetMember`, an eighth refset type
/// outside the two map types; `description_length` is its second and
/// last, populated from the same row. `domain_constraint` is the first
/// field from `MrcmDomainRefsetMember`, a ninth refset type outside
/// the two map types; `parent_domain` is its second,
/// `proximal_primitive_constraint` its third,
/// `proximal_primitive_refinement` its fourth,
/// `domain_template_for_precoordination` its fifth,
/// `domain_template_for_postcoordination` its sixth, `guide_url` its
/// seventh and last, all populated from the same row. `domain_id` is
/// the first field from `MrcmAttributeDomainRefsetMember`, a tenth
/// refset type outside the two map types; `rule_strength_id` is its
/// second, `content_type_id` its third, `grouped` its fourth,
/// `attribute_cardinality` its fifth, `attribute_in_group_cardinality`
/// its sixth and last, all populated from the same row.
/// `source_effective_time` is the first field from
/// `ModuleDependencyRefsetMember`, an eleventh refset type outside the
/// two map types — the time shape's first implemented column;
/// `target_effective_time` is its second and last, populated from the
/// same row. `range_constraint` is the first field of its own from
/// `MrcmAttributeRangeRefsetMember`, a twelfth refset type outside the
/// two map types — `rule_strength_id`/`content_type_id` already reach
/// that type's row too, reused from `MrcmAttributeDomainRefsetMember`'s
/// own pair (see [`typed_field_row_matches`]'s doc comment);
/// `attribute_rule` is its second and last, populated from the same
/// row. `language_dialect_code` is the first field from
/// `ComponentAnnotationRefsetMember`, a thirteenth refset type
/// outside the two map types, and also — reused verbatim, no second
/// field — `MemberAnnotationRefsetMember`'s own `languageDialectCode`
/// column, a fourteenth refset type outside the two map types, a
/// distinct row sharing only the RF2 field name. `type_id` is
/// `ComponentAnnotationRefsetMember`'s second column, populated from
/// the same row as `language_dialect_code`'s
/// `ComponentAnnotationRefsetMember` case, and also — reused
/// verbatim, no second field — `MemberAnnotationRefsetMember`'s own
/// `typeId` column, a distinct row sharing only the RF2 field name
/// with `ComponentAnnotationRefsetMember`'s (the same pairing
/// `language_dialect_code` already has between the two types);
/// `value` is `ComponentAnnotationRefsetMember`'s third and last,
/// populated from that same row, completing that type's column
/// coverage, and also — reused verbatim, no second field —
/// `MemberAnnotationRefsetMember`'s own `value` column, completing
/// that type's column coverage too (all three columns it has —
/// `languageDialectCode`/`typeId`/`value` — now populate from its one
/// `member_annotation_member_rows` row. `referenced_member_id` is that
/// row's remaining UUID column, completing its typed-field coverage.
#[derive(Default)]
struct TypedFields<'a> {
    map_target: Option<&'a str>,
    correlation_id: Option<SctId>,
    map_group: Option<u32>,
    map_priority: Option<u32>,
    map_rule: Option<&'a str>,
    map_advice: Option<&'a str>,
    map_category_id: Option<SctId>,
    target_component_id: Option<SctId>,
    value_id: Option<SctId>,
    owl_expression: Option<&'a str>,
    order: Option<u32>,
    mrcm_rule_refset_id: Option<SctId>,
    attribute_description: Option<SctId>,
    attribute_type: Option<SctId>,
    attribute_order: Option<u32>,
    description_format: Option<SctId>,
    description_length: Option<u32>,
    domain_constraint: Option<&'a str>,
    parent_domain: Option<&'a str>,
    proximal_primitive_constraint: Option<&'a str>,
    proximal_primitive_refinement: Option<&'a str>,
    domain_template_for_precoordination: Option<&'a str>,
    domain_template_for_postcoordination: Option<&'a str>,
    guide_url: Option<&'a str>,
    domain_id: Option<SctId>,
    rule_strength_id: Option<SctId>,
    content_type_id: Option<SctId>,
    grouped: Option<bool>,
    attribute_cardinality: Option<&'a str>,
    attribute_in_group_cardinality: Option<&'a str>,
    source_effective_time: Option<EffectiveTime>,
    target_effective_time: Option<EffectiveTime>,
    range_constraint: Option<&'a str>,
    attribute_rule: Option<&'a str>,
    language_dialect_code: Option<&'a str>,
    referenced_member_id: Option<MemberId>,
    type_id: Option<SctId>,
    value: Option<&'a str>,
}

/// The `mapTarget`/`correlationId`/`mapGroup`/`mapPriority`/`mapRule`/
/// `mapAdvice`/`mapCategoryId`/`targetComponentId`/`valueId`/
/// `owlExpression`/`order`/`mrcmRuleRefsetId` branch of
/// [`member_row_matches`]: the first seven exist only on
/// `SimpleMapRefsetMember`/`ExtendedMapRefsetMember` (and
/// `correlationId`/`mapGroup`/`mapPriority`/`mapRule`/`mapAdvice`/
/// `mapCategoryId` only on the latter — `SimpleMapRefsetMember` has no
/// such columns); `targetComponentId`/`valueId`/`owlExpression`/`order`/
/// `mrcmRuleRefsetId`
/// instead
/// exist only on `AssociationRefsetMember`/`AttributeValueRefsetMember`/
/// `OwlExpressionRefsetMember`/`OrderedComponentRefsetMember`/
/// `MrcmModuleScopeRefsetMember`
/// respectively, plus a seventh row set,
/// `OrderedAssociationRefsetMember` (`SnapshotStore::
/// ordered_association_member_rows`), which carries *both*
/// `targetComponentId` and `order` on the same row — the only place two
/// `TypedFields` are populated from one row rather than one, needing no
/// new `MemberFilterKind` variant or `TypedFields` field, since both
/// columns already exist from `Association`/`OrderedComponent`
/// respectively.
/// Each type is tested against its own typed row set
/// (`SnapshotStore::association_member_rows`/
/// `attribute_value_member_rows`/`owl_expression_member_rows`/
/// `ordered_component_member_rows`/`ordered_association_member_rows`/
/// `mrcm_module_scope_member_rows`/`refset_descriptor_member_rows`/
/// `description_type_member_rows`/`mrcm_domain_member_rows`/
/// `mrcm_attribute_domain_member_rows`/`module_dependency_member_rows`/
/// `mrcm_attribute_range_member_rows`/`component_annotation_member_rows`/
/// `member_annotation_member_rows`)
/// rather
/// than either map type's. `mrcm_attribute_range_member_rows` carries
/// no field of its own not already implemented — `ruleStrengthId`/
/// `contentTypeId` extend to it by RF2 field name, reusing
/// `MemberFilterKind::RuleStrengthId`/`ContentTypeId` verbatim, the
/// same "reuse the variant" case `OrderedAssociationRefsetMember` is
/// for `targetComponentId`/`order`, just two columns from one type
/// instead of two columns from two types. `member_annotation_member_rows`
/// is the same shape again: `languageDialectCode` extends to it by RF2
/// field name, reusing `MemberFilterKind::LanguageDialectCode` verbatim
/// — no new variant, just this new row-set check, since
/// `MemberAnnotationRefsetMember`'s own `languageDialectCode` column is
/// a distinct row from `ComponentAnnotationRefsetMember`'s, sharing
/// only the RF2 field name. `typeId` and `value` both extend to it
/// the same way, reusing `MemberFilterKind::TypeId`/`Value` verbatim
/// — no new variant, no new row-set check (the block already exists
/// for `languageDialectCode`), just one more `TypedFields` entry
/// each, populated from the same row — completing
/// `MemberAnnotationRefsetMember`'s column coverage (every column it
/// has but `referencedMemberId`).
/// Renamed from `typed_map_row_matches` once it stopped being map-only.
/// Whichever field-filter kind appears, a block naming it is
/// tested against all sixteen typed row sets rather than `member_rows`.
/// Testing every set whenever *any* field-filter kind appears (rather
/// than computing the exact type each filter needs) is deliberately
/// simple, not merely convenient: a `SimpleMap` row tested against a
/// block that also names an `ExtendedMap`-only or `Association`-only
/// column fails that filter on its own — `member_filter_matches` returns
/// `false` for a column the row's source doesn't carry — so it can never
/// wrongly match. The only cost of the wider test is a handful of wasted
/// lookups against a row set that turns out empty for this `(refset_id,
/// component_id)`.
fn visit_typed_slice<T>(
    rows: &[T],
    core_of: impl Fn(&T) -> &RefsetMemberCore,
    fields_of: impl Fn(&T) -> TypedFields<'_>,
    visit: &mut impl FnMut(&RefsetMemberCore, TypedFields<'_>),
) {
    for row in rows {
        visit(core_of(row), fields_of(row));
    }
}

fn visit_typed_rows(
    store: &SnapshotStore,
    refset_id: SctId,
    component_id: SctId,
    visit: &mut impl FnMut(&RefsetMemberCore, TypedFields<'_>),
) {
    visit_typed_slice(
        store.simple_map_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            map_target: Some(&row.map_target),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.extended_map_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            map_target: Some(&row.map_target),
            correlation_id: Some(row.correlation_id),
            map_group: Some(row.map_group),
            map_priority: Some(row.map_priority),
            map_rule: Some(&row.map_rule),
            map_advice: Some(&row.map_advice),
            map_category_id: Some(row.map_category_id),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.association_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            target_component_id: Some(row.target_component_id),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.attribute_value_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            value_id: Some(row.value_id),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.owl_expression_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            owl_expression: Some(&row.owl_expression),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.ordered_component_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            order: Some(row.order),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.ordered_association_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            target_component_id: Some(row.target_component_id),
            order: Some(row.order),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.mrcm_module_scope_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            mrcm_rule_refset_id: Some(row.mrcm_rule_refset_id),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.refset_descriptor_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            attribute_description: Some(row.attribute_description_id),
            attribute_type: Some(row.attribute_type_id),
            attribute_order: Some(row.attribute_order),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.description_type_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            description_format: Some(row.description_format_id),
            description_length: Some(row.description_length),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.mrcm_domain_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            domain_constraint: Some(&row.domain_constraint),
            parent_domain: Some(&row.parent_domain),
            proximal_primitive_constraint: Some(&row.proximal_primitive_constraint),
            proximal_primitive_refinement: Some(&row.proximal_primitive_refinement),
            domain_template_for_precoordination: Some(&row.domain_template_for_precoordination),
            domain_template_for_postcoordination: Some(&row.domain_template_for_postcoordination),
            guide_url: Some(&row.guide_url),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.mrcm_attribute_domain_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            domain_id: Some(row.domain_id),
            rule_strength_id: Some(row.rule_strength_id),
            content_type_id: Some(row.content_type_id),
            grouped: Some(row.grouped),
            attribute_cardinality: Some(&row.attribute_cardinality),
            attribute_in_group_cardinality: Some(&row.attribute_in_group_cardinality),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.module_dependency_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            source_effective_time: Some(row.source_effective_time),
            target_effective_time: Some(row.target_effective_time),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.mrcm_attribute_range_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            rule_strength_id: Some(row.rule_strength_id),
            content_type_id: Some(row.content_type_id),
            range_constraint: Some(&row.range_constraint),
            attribute_rule: Some(&row.attribute_rule),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.component_annotation_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            language_dialect_code: Some(&row.language_dialect_code),
            type_id: Some(row.type_id),
            value: Some(&row.value),
            ..TypedFields::default()
        },
        visit,
    );
    visit_typed_slice(
        store.member_annotation_member_rows(refset_id, component_id),
        |row| &row.core,
        |row| TypedFields {
            referenced_member_id: Some(row.referenced_member_id),
            language_dialect_code: Some(&row.language_dialect_code),
            type_id: Some(row.type_id),
            value: Some(&row.value),
            ..TypedFields::default()
        },
        visit,
    );
}

fn typed_field_row_matches(
    store: &SnapshotStore,
    refset_id: SctId,
    component_id: SctId,
    filters: &[MemberFilterKind],
    prepared: &[PreparedMemberFilter],
    states_active: bool,
) -> bool {
    let mut matched = false;
    visit_typed_rows(store, refset_id, component_id, &mut |core, fields| {
        matched |= (states_active || core.active)
            && filters
                .iter()
                .zip(prepared)
                .all(|(f, p)| member_filter_matches(f, p, core, &fields));
    });
    matched
}

fn insert_opt<T>(
    out: &mut BTreeMap<String, FieldValue>,
    name: &str,
    value: Option<T>,
    wrap: fn(T) -> FieldValue,
) {
    if let Some(v) = value {
        out.insert(name.to_owned(), wrap(v));
    }
}

fn insert_opt_str(out: &mut BTreeMap<String, FieldValue>, name: &str, value: Option<&str>) {
    if let Some(v) = value {
        out.insert(name.to_owned(), FieldValue::String(v.to_owned()));
    }
}

fn select_fields(
    core: &RefsetMemberCore,
    fields: &TypedFields<'_>,
    acceptability: Option<SctId>,
    selection: &FieldSelection,
) -> BTreeMap<String, FieldValue> {
    let mut all = BTreeMap::new();
    all.insert("id".to_owned(), FieldValue::Member(core.id));
    all.insert(
        "effectiveTime".to_owned(),
        FieldValue::Time(core.effective_time),
    );
    all.insert("active".to_owned(), FieldValue::Boolean(core.active));
    all.insert("moduleId".to_owned(), FieldValue::Component(core.module_id));
    all.insert("refsetId".to_owned(), FieldValue::Component(core.refset_id));
    all.insert(
        "referencedComponentId".to_owned(),
        FieldValue::Component(core.referenced_component_id),
    );
    insert_opt(
        &mut all,
        "acceptabilityId",
        acceptability,
        FieldValue::Component,
    );
    insert_opt_str(&mut all, "mapTarget", fields.map_target);
    insert_opt(
        &mut all,
        "correlationId",
        fields.correlation_id,
        FieldValue::Component,
    );
    insert_opt(&mut all, "mapGroup", fields.map_group, FieldValue::Integer);
    insert_opt(
        &mut all,
        "mapPriority",
        fields.map_priority,
        FieldValue::Integer,
    );
    insert_opt_str(&mut all, "mapRule", fields.map_rule);
    insert_opt_str(&mut all, "mapAdvice", fields.map_advice);
    insert_opt(
        &mut all,
        "mapCategoryId",
        fields.map_category_id,
        FieldValue::Component,
    );
    insert_opt(
        &mut all,
        "targetComponentId",
        fields.target_component_id,
        FieldValue::Component,
    );
    insert_opt(&mut all, "valueId", fields.value_id, FieldValue::Component);
    insert_opt_str(&mut all, "owlExpression", fields.owl_expression);
    insert_opt(&mut all, "order", fields.order, FieldValue::Integer);
    insert_opt(
        &mut all,
        "mrcmRuleRefsetId",
        fields.mrcm_rule_refset_id,
        FieldValue::Component,
    );
    insert_opt(
        &mut all,
        "attributeDescription",
        fields.attribute_description,
        FieldValue::Component,
    );
    insert_opt(
        &mut all,
        "attributeType",
        fields.attribute_type,
        FieldValue::Component,
    );
    insert_opt(
        &mut all,
        "attributeOrder",
        fields.attribute_order,
        FieldValue::Integer,
    );
    insert_opt(
        &mut all,
        "descriptionFormat",
        fields.description_format,
        FieldValue::Component,
    );
    insert_opt(
        &mut all,
        "descriptionLength",
        fields.description_length,
        FieldValue::Integer,
    );
    insert_opt_str(&mut all, "domainConstraint", fields.domain_constraint);
    insert_opt_str(&mut all, "parentDomain", fields.parent_domain);
    insert_opt_str(
        &mut all,
        "proximalPrimitiveConstraint",
        fields.proximal_primitive_constraint,
    );
    insert_opt_str(
        &mut all,
        "proximalPrimitiveRefinement",
        fields.proximal_primitive_refinement,
    );
    insert_opt_str(
        &mut all,
        "domainTemplateForPrecoordination",
        fields.domain_template_for_precoordination,
    );
    insert_opt_str(
        &mut all,
        "domainTemplateForPostcoordination",
        fields.domain_template_for_postcoordination,
    );
    insert_opt_str(&mut all, "guideURL", fields.guide_url);
    insert_opt(
        &mut all,
        "domainId",
        fields.domain_id,
        FieldValue::Component,
    );
    insert_opt(
        &mut all,
        "ruleStrengthId",
        fields.rule_strength_id,
        FieldValue::Component,
    );
    insert_opt(
        &mut all,
        "contentTypeId",
        fields.content_type_id,
        FieldValue::Component,
    );
    insert_opt(&mut all, "grouped", fields.grouped, FieldValue::Boolean);
    insert_opt_str(
        &mut all,
        "attributeCardinality",
        fields.attribute_cardinality,
    );
    insert_opt_str(
        &mut all,
        "attributeInGroupCardinality",
        fields.attribute_in_group_cardinality,
    );
    insert_opt(
        &mut all,
        "sourceEffectiveTime",
        fields.source_effective_time,
        FieldValue::Time,
    );
    insert_opt(
        &mut all,
        "targetEffectiveTime",
        fields.target_effective_time,
        FieldValue::Time,
    );
    insert_opt_str(&mut all, "rangeConstraint", fields.range_constraint);
    insert_opt_str(&mut all, "attributeRule", fields.attribute_rule);
    insert_opt_str(
        &mut all,
        "languageDialectCode",
        fields.language_dialect_code,
    );
    insert_opt(
        &mut all,
        "referencedMemberId",
        fields.referenced_member_id,
        FieldValue::Member,
    );
    insert_opt(&mut all, "typeId", fields.type_id, FieldValue::Component);
    insert_opt_str(&mut all, "value", fields.value);

    match selection {
        FieldSelection::Wildcard => {
            all.retain(|k, _| !METADATA_COLUMNS.contains(&k.as_str()));
        }
        FieldSelection::Fields(names) => {
            all.retain(|k, _| names.iter().any(|n| n.eq_ignore_ascii_case(k)));
        }
    }
    all
}

/// Evaluates a `^ [A, B]` or `^ [*]` member-of field-selection constraint
/// against `store`, returning one typed [`MemberFieldRow`] per matching
/// reference set member row in deterministic sorted order (spec/10, spec/09
/// rules 5–6).
///
/// # Errors
///
/// [`EclError::NotAFieldSelection`] when `expr` is not an
/// [`ExpressionConstraint::MemberFieldSelection`], so that the wrong kind of
/// expression is never mistaken for one with no rows.
pub fn evaluate_fields(
    expr: &ExpressionConstraint,
    store: &SnapshotStore,
) -> Result<Vec<MemberFieldRow>, EclError> {
    match expr {
        ExpressionConstraint::MemberFieldSelection {
            fields,
            refsets,
            filters,
        } => Ok(member_field_rows(fields, refsets, filters, store)),
        _ => Err(EclError::NotAFieldSelection),
    }
}

fn member_field_rows(
    fields: &FieldSelection,
    refsets: &RefsetOperand,
    filters: &[MemberFilterKind],
    store: &SnapshotStore,
) -> Vec<MemberFieldRow> {
    let states_active = filters
        .iter()
        .any(|f| matches!(f, MemberFilterKind::Active(_)));
    let prepared: Vec<PreparedMemberFilter> = filters
        .iter()
        .map(|f| prepare_member_filter(f, store))
        .collect();
    let mut out = Vec::new();
    for refset_id in resolve_refset_operand_ids(refsets, store, states_active) {
        let candidates: Box<dyn Iterator<Item = SctId>> = if states_active {
            Box::new(store.member_components(refset_id))
        } else {
            Box::new(store.refset_members(refset_id))
        };
        for component_id in candidates {
            let mut seen_ids = HashSet::new();
            visit_typed_rows(store, refset_id, component_id, &mut |core, typed| {
                seen_ids.insert(core.id);
                if (states_active || core.active)
                    && filters
                        .iter()
                        .zip(&prepared)
                        .all(|(f, p)| member_filter_matches(f, p, core, &typed))
                {
                    let selected = select_fields(core, &typed, None, fields);
                    if !selected.is_empty() {
                        out.push(MemberFieldRow {
                            refset_id: core.refset_id,
                            referenced_component_id: core.referenced_component_id,
                            fields: selected,
                        });
                    }
                }
            });
            for core in store.member_rows(refset_id, component_id) {
                if !seen_ids.contains(&core.id)
                    && (states_active || core.active)
                    && filters
                        .iter()
                        .zip(&prepared)
                        .all(|(f, p)| member_filter_matches(f, p, core, &TypedFields::default()))
                {
                    let acceptability = store
                        .language_member(core.id)
                        .filter(|member| member.core == *core)
                        .map(|member| member.acceptability_id);
                    let selected =
                        select_fields(core, &TypedFields::default(), acceptability, fields);
                    if !selected.is_empty() {
                        out.push(MemberFieldRow {
                            refset_id: core.refset_id,
                            referenced_component_id: core.referenced_component_id,
                            fields: selected,
                        });
                    }
                }
            }
        }
    }
    // Two member rows that select equal values stay two rows.
    out.sort();
    out
}

/// `^R concepts {{ M filter (AND filter)* }}` (spec/10 rule 18): the `^R`
/// counterpart to [`evaluate_member_filter`]. Restricts `^R concepts`'s
/// result (refsets with a member referencing at least one of `concepts`)
/// to those where a row *connecting the refset to `concepts`* also
/// satisfies every filter — same rules as `{{ M }}` after `^`, applied to
/// the row that qualifies each result refset rather than to `^`'s
/// referenced component's own row.
fn evaluate_refset_containing_filter(
    concepts: &RefsetOperand,
    filters: &[MemberFilterKind],
    store: &SnapshotStore,
) -> HashSet<SctId> {
    let states_active = filters
        .iter()
        .any(|f| matches!(f, MemberFilterKind::Active(_)));
    let prepared: Vec<PreparedMemberFilter> = filters
        .iter()
        .map(|f| prepare_member_filter(f, store))
        .collect();
    let mut out = HashSet::new();
    match concepts {
        RefsetOperand::Id { id, .. } => {
            refset_containing_filter_for_concept(
                *id,
                filters,
                &prepared,
                states_active,
                store,
                &mut out,
            );
        }
        RefsetOperand::AlternateIdentifier {
            scheme_id, code, ..
        } => {
            if let Some(id) = store.resolve_alternate_identifier(*scheme_id, code) {
                refset_containing_filter_for_concept(
                    id,
                    filters,
                    &prepared,
                    states_active,
                    store,
                    &mut out,
                );
            }
        }
        RefsetOperand::Wildcard => {
            if states_active {
                // Active-and-inactive: no single concept to key off, so
                // every concept with any refset row at all is a
                // candidate (spec/10 rule 18, mirroring
                // `evaluate_member_filter`'s own active-stated case).
                for concept_id in store.all_member_concepts() {
                    refset_containing_filter_for_concept(
                        concept_id,
                        filters,
                        &prepared,
                        states_active,
                        store,
                        &mut out,
                    );
                }
            } else {
                // Mirrors `RefsetContaining`'s own Wildcard case (spec/10
                // rule 17): every refset with at least one active concept
                // member, restricted further to one whose qualifying row
                // also satisfies the filters.
                for refset_id in store.refset_ids() {
                    let qualifies = store.refset_members(refset_id).any(|component_id| {
                        component_id.component_type() == Some(ComponentType::Concept)
                            && member_row_matches(
                                store,
                                refset_id,
                                component_id,
                                filters,
                                &prepared,
                                states_active,
                            )
                    });
                    if qualifies {
                        out.insert(refset_id);
                    }
                }
            }
        }
        RefsetOperand::Expression(inner) => {
            // Evaluated once, not once per candidate (spec/10 rule 0).
            for concept_id in evaluate(inner, store) {
                refset_containing_filter_for_concept(
                    concept_id,
                    filters,
                    &prepared,
                    states_active,
                    store,
                    &mut out,
                );
            }
        }
    }
    out
}

/// Tests every refset that could qualify `concept_id` into `^R`'s result
/// — active-only via [`SnapshotStore::refsets_containing`], or
/// active-and-inactive via [`SnapshotStore::member_refsets`] once the
/// block states its own `active` filter (same reasoning as
/// [`evaluate_member_filter`]) — inserting the ones where a row
/// referencing `concept_id` also satisfies every filter.
fn refset_containing_filter_for_concept(
    concept_id: SctId,
    filters: &[MemberFilterKind],
    prepared: &[PreparedMemberFilter],
    states_active: bool,
    store: &SnapshotStore,
    out: &mut HashSet<SctId>,
) {
    let candidates: Box<dyn Iterator<Item = SctId>> = if states_active {
        Box::new(store.member_refsets(concept_id))
    } else {
        Box::new(store.refsets_containing(concept_id))
    };
    for refset_id in candidates {
        if member_row_matches(
            store,
            refset_id,
            concept_id,
            filters,
            prepared,
            states_active,
        ) {
            out.insert(refset_id);
        }
    }
}

/// One `{{ M ... }}` filter's query-fixed part: the evaluated set for
/// `moduleId`/`correlationId` (both take an expression), tokenized search
/// terms for `mapTarget` (the same `PreparedSearch` shape `{{ D term }}`
/// prepares — spec/10 rule 0, computed once per query rather than once
/// per candidate row), nothing for the kinds that compare literals.
enum PreparedMemberFilter {
    Concepts(HashSet<SctId>),
    Term(Vec<PreparedSearch>),
    Literal,
}

impl PreparedMemberFilter {
    fn concept_matches(&self, candidate: Option<SctId>, negated: bool) -> bool {
        match (candidate, self) {
            (Some(candidate), Self::Concepts(values)) => values.contains(&candidate) != negated,
            _ => false,
        }
    }

    fn term_matches(&self, candidate: Option<&str>, values: &[SearchTerm], negated: bool) -> bool {
        match (candidate, self) {
            (Some(candidate), Self::Term(searches)) => {
                values
                    .iter()
                    .zip(searches)
                    .any(|(search, prepared)| term_matches(candidate, search, prepared))
                    != negated
            }
            _ => false,
        }
    }
}

fn prepare_member_filter(filter: &MemberFilterKind, store: &SnapshotStore) -> PreparedMemberFilter {
    match filter {
        MemberFilterKind::Module(ModuleFilter { value, .. })
        | MemberFilterKind::ReferencedComponentId(ModuleFilter { value, .. })
        | MemberFilterKind::CorrelationId(ModuleFilter { value, .. })
        | MemberFilterKind::MapCategoryId(ModuleFilter { value, .. })
        | MemberFilterKind::TargetComponentId(ModuleFilter { value, .. })
        | MemberFilterKind::ValueId(ModuleFilter { value, .. })
        | MemberFilterKind::MrcmRuleRefsetId(ModuleFilter { value, .. })
        | MemberFilterKind::AttributeDescription(ModuleFilter { value, .. })
        | MemberFilterKind::AttributeType(ModuleFilter { value, .. })
        | MemberFilterKind::DescriptionFormat(ModuleFilter { value, .. })
        | MemberFilterKind::DomainId(ModuleFilter { value, .. })
        | MemberFilterKind::RuleStrengthId(ModuleFilter { value, .. })
        | MemberFilterKind::ContentTypeId(ModuleFilter { value, .. })
        | MemberFilterKind::TypeId(ModuleFilter { value, .. }) => {
            PreparedMemberFilter::Concepts(evaluate(value, store))
        }
        MemberFilterKind::MapTarget(TermFilter { values, .. })
        | MemberFilterKind::MapRule(TermFilter { values, .. })
        | MemberFilterKind::MapAdvice(TermFilter { values, .. })
        | MemberFilterKind::OwlExpression(TermFilter { values, .. })
        | MemberFilterKind::DomainConstraint(TermFilter { values, .. })
        | MemberFilterKind::ParentDomain(TermFilter { values, .. })
        | MemberFilterKind::ProximalPrimitiveConstraint(TermFilter { values, .. })
        | MemberFilterKind::ProximalPrimitiveRefinement(TermFilter { values, .. })
        | MemberFilterKind::DomainTemplateForPrecoordination(TermFilter { values, .. })
        | MemberFilterKind::DomainTemplateForPostcoordination(TermFilter { values, .. })
        | MemberFilterKind::GuideUrl(TermFilter { values, .. })
        | MemberFilterKind::AttributeCardinality(TermFilter { values, .. })
        | MemberFilterKind::AttributeInGroupCardinality(TermFilter { values, .. })
        | MemberFilterKind::RangeConstraint(TermFilter { values, .. })
        | MemberFilterKind::AttributeRule(TermFilter { values, .. })
        | MemberFilterKind::LanguageDialectCode(TermFilter { values, .. })
        | MemberFilterKind::ReferencedMemberId(TermFilter { values, .. })
        | MemberFilterKind::Value(TermFilter { values, .. }) => {
            PreparedMemberFilter::Term(values.iter().map(prepare_search).collect())
        }
        _ => PreparedMemberFilter::Literal,
    }
}

/// A single `{{ M ... }}` filter against one member row's shared columns
/// (`core`) and, for the refset-type-specific kinds, that row's own value
/// of the column in `fields` — `None` when the row source doesn't carry
/// it (every source but `SimpleMap`/`ExtendedMap`'s own rows for
/// `mapTarget`, every source but `ExtendedMap`'s for the rest) — see
/// [`MemberFilterKind`] for which kinds are implemented.
fn member_filter_matches(
    filter: &MemberFilterKind,
    prepared: &PreparedMemberFilter,
    core: &RefsetMemberCore,
    fields: &TypedFields,
) -> bool {
    match filter {
        MemberFilterKind::Module(ModuleFilter { negated, .. }) => {
            prepared.concept_matches(Some(core.module_id), *negated)
        }
        MemberFilterKind::EffectiveTime(filter) => time_filter_matches(filter, core.effective_time),
        MemberFilterKind::Active(ActiveFilter { negated, value }) => {
            let matches = match value {
                ActiveValue::True => core.active,
                ActiveValue::False => !core.active,
                ActiveValue::Wildcard => true,
            };
            matches != *negated
        }
        MemberFilterKind::ReferencedComponentId(ModuleFilter { negated, .. }) => {
            prepared.concept_matches(Some(core.referenced_component_id), *negated)
        }
        MemberFilterKind::MapTarget(TermFilter { negated, values }) => {
            // No `map_target` on this row source: never matches, positive
            // or negated — the filter still names a real column, just not
            // one this row has, so "not equal" is as wrong an answer as
            // "equal" would be. `typed_map_row_matches` is the only
            // caller that ever passes `Some`, so this arm is reachable
            // only when a `MapTarget` filter is evaluated against a row
            // that isn't `SimpleMap`/`ExtendedMap`'s own.
            prepared.term_matches(fields.map_target, values, *negated)
        }
        MemberFilterKind::CorrelationId(ModuleFilter { negated, .. }) => {
            // No `correlation_id` on this row source (every source but
            // `ExtendedMap`'s own, `SimpleMap` included): never matches,
            // same reasoning as `MapTarget`'s `None` case above.
            prepared.concept_matches(fields.correlation_id, *negated)
        }
        MemberFilterKind::MapGroup(NumericFieldFilter { operator, value }) => {
            // No `map_group` on this row source (every source but
            // `ExtendedMap`'s own, `SimpleMap` included): never matches,
            // same reasoning as `CorrelationId`'s `None` case above.
            let Some(map_group) = fields.map_group else {
                return false;
            };
            numeric_matches(*operator, &map_group.to_string(), value)
        }
        MemberFilterKind::MapPriority(NumericFieldFilter { operator, value }) => {
            // No `map_priority` on this row source (every source but
            // `ExtendedMap`'s own, `SimpleMap` included): never matches,
            // same reasoning as `MapGroup`'s `None` case above.
            let Some(map_priority) = fields.map_priority else {
                return false;
            };
            numeric_matches(*operator, &map_priority.to_string(), value)
        }
        MemberFilterKind::MapRule(TermFilter { negated, values }) => {
            // No `map_rule` on this row source (every source but
            // `ExtendedMap`'s own, `SimpleMap` included): never matches,
            // same reasoning as `MapTarget`'s `None` case above.
            prepared.term_matches(fields.map_rule, values, *negated)
        }
        MemberFilterKind::MapAdvice(TermFilter { negated, values }) => {
            // No `map_advice` on this row source (every source but
            // `ExtendedMap`'s own, `SimpleMap` included): never matches,
            // same reasoning as `MapTarget`'s `None` case above.
            prepared.term_matches(fields.map_advice, values, *negated)
        }
        MemberFilterKind::MapCategoryId(ModuleFilter { negated, .. }) => {
            // No `map_category_id` on this row source (every source but
            // `ExtendedMap`'s own, `SimpleMap` included): never matches,
            // same reasoning as `CorrelationId`'s `None` case above.
            prepared.concept_matches(fields.map_category_id, *negated)
        }
        MemberFilterKind::TargetComponentId(ModuleFilter { negated, .. }) => {
            // No `target_component_id` on this row source (every source
            // but `Association`'s own): never matches, same reasoning as
            // `CorrelationId`'s `None` case above.
            prepared.concept_matches(fields.target_component_id, *negated)
        }
        MemberFilterKind::ValueId(ModuleFilter { negated, .. }) => {
            // No `value_id` on this row source (every source but
            // `AttributeValue`'s own): never matches, same reasoning as
            // `TargetComponentId`'s `None` case above.
            prepared.concept_matches(fields.value_id, *negated)
        }
        MemberFilterKind::OwlExpression(TermFilter { negated, values }) => {
            // No `owl_expression` on this row source (every source but
            // `OwlExpression`'s own): never matches, same reasoning as
            // `MapTarget`'s `None` case above.
            prepared.term_matches(fields.owl_expression, values, *negated)
        }
        MemberFilterKind::Order(NumericFieldFilter { operator, value }) => {
            // No `order` on this row source (every source but
            // `OrderedComponent`'s own): never matches, same reasoning
            // as `MapGroup`'s `None` case above.
            let Some(order) = fields.order else {
                return false;
            };
            numeric_matches(*operator, &order.to_string(), value)
        }
        MemberFilterKind::MrcmRuleRefsetId(ModuleFilter { negated, .. }) => {
            // No `mrcm_rule_refset_id` on this row source (every source
            // but `MrcmModuleScope`'s own): never matches, same
            // reasoning as `TargetComponentId`'s `None` case above.
            prepared.concept_matches(fields.mrcm_rule_refset_id, *negated)
        }
        MemberFilterKind::AttributeDescription(ModuleFilter { negated, .. }) => {
            // No `attribute_description` on this row source (every
            // source but `RefsetDescriptor`'s own): never matches, same
            // reasoning as `MrcmRuleRefsetId`'s `None` case above.
            prepared.concept_matches(fields.attribute_description, *negated)
        }
        MemberFilterKind::AttributeType(ModuleFilter { negated, .. }) => {
            // No `attribute_type` on this row source (every source but
            // `RefsetDescriptor`'s own): never matches, same reasoning
            // as `AttributeDescription`'s `None` case above.
            prepared.concept_matches(fields.attribute_type, *negated)
        }
        MemberFilterKind::AttributeOrder(NumericFieldFilter { operator, value }) => {
            // No `attribute_order` on this row source (every source but
            // `RefsetDescriptor`'s own): never matches, same reasoning
            // as `Order`'s `None` case above.
            let Some(attribute_order) = fields.attribute_order else {
                return false;
            };
            numeric_matches(*operator, &attribute_order.to_string(), value)
        }
        MemberFilterKind::DescriptionFormat(ModuleFilter { negated, .. }) => {
            // No `description_format` on this row source (every source
            // but `DescriptionType`'s own): never matches, same
            // reasoning as `AttributeType`'s `None` case above.
            prepared.concept_matches(fields.description_format, *negated)
        }
        MemberFilterKind::DescriptionLength(NumericFieldFilter { operator, value }) => {
            // No `description_length` on this row source (every source
            // but `DescriptionType`'s own): never matches, same
            // reasoning as `AttributeOrder`'s `None` case above.
            let Some(description_length) = fields.description_length else {
                return false;
            };
            numeric_matches(*operator, &description_length.to_string(), value)
        }
        MemberFilterKind::DomainConstraint(TermFilter { negated, values }) => {
            // No `domain_constraint` on this row source (every source
            // but `MrcmDomain`'s own): never matches, same reasoning as
            // `MapTarget`'s `None` case above.
            prepared.term_matches(fields.domain_constraint, values, *negated)
        }
        MemberFilterKind::ParentDomain(TermFilter { negated, values }) => {
            // No `parent_domain` on this row source (every source but
            // `MrcmDomain`'s own): never matches, same reasoning as
            // `DomainConstraint`'s `None` case above.
            prepared.term_matches(fields.parent_domain, values, *negated)
        }
        MemberFilterKind::ProximalPrimitiveConstraint(TermFilter { negated, values }) => {
            // No `proximal_primitive_constraint` on this row source
            // (every source but `MrcmDomain`'s own): never matches,
            // same reasoning as `ParentDomain`'s `None` case above.
            prepared.term_matches(fields.proximal_primitive_constraint, values, *negated)
        }
        MemberFilterKind::ProximalPrimitiveRefinement(TermFilter { negated, values }) => {
            // No `proximal_primitive_refinement` on this row source
            // (every source but `MrcmDomain`'s own): never matches,
            // same reasoning as `ProximalPrimitiveConstraint`'s `None`
            // case above.
            prepared.term_matches(fields.proximal_primitive_refinement, values, *negated)
        }
        MemberFilterKind::DomainTemplateForPrecoordination(TermFilter { negated, values }) => {
            // No `domain_template_for_precoordination` on this row
            // source (every source but `MrcmDomain`'s own): never
            // matches, same reasoning as `ProximalPrimitiveRefinement`'s
            // `None` case above.
            prepared.term_matches(fields.domain_template_for_precoordination, values, *negated)
        }
        MemberFilterKind::DomainTemplateForPostcoordination(TermFilter { negated, values }) => {
            // No `domain_template_for_postcoordination` on this row
            // source (every source but `MrcmDomain`'s own): never
            // matches, same reasoning as
            // `DomainTemplateForPrecoordination`'s `None` case above.
            prepared.term_matches(
                fields.domain_template_for_postcoordination,
                values,
                *negated,
            )
        }
        MemberFilterKind::GuideUrl(TermFilter { negated, values }) => {
            // No `guide_url` on this row source (every source but
            // `MrcmDomain`'s own): never matches, same reasoning as
            // `DomainTemplateForPostcoordination`'s `None` case above.
            prepared.term_matches(fields.guide_url, values, *negated)
        }
        MemberFilterKind::DomainId(ModuleFilter { negated, .. }) => {
            // No `domain_id` on this row source (every source but
            // `MrcmAttributeDomain`'s own): never matches, same
            // reasoning as `GuideUrl`'s `None` case above.
            prepared.concept_matches(fields.domain_id, *negated)
        }
        MemberFilterKind::RuleStrengthId(ModuleFilter { negated, .. }) => {
            // No `rule_strength_id` on this row source (every source
            // but `MrcmAttributeDomain`'s own): never matches, same
            // reasoning as `DomainId`'s `None` case above.
            prepared.concept_matches(fields.rule_strength_id, *negated)
        }
        MemberFilterKind::ContentTypeId(ModuleFilter { negated, .. }) => {
            // No `content_type_id` on this row source (every source
            // but `MrcmAttributeDomain`'s own): never matches, same
            // reasoning as `RuleStrengthId`'s `None` case above.
            prepared.concept_matches(fields.content_type_id, *negated)
        }
        MemberFilterKind::Grouped(BooleanFieldFilter { negated, value }) => {
            // No `grouped` on this row source (every source but
            // `MrcmAttributeDomain`'s own): never matches, same
            // reasoning as `ContentTypeId`'s `None` case above.
            let Some(grouped) = fields.grouped else {
                return false;
            };
            (grouped == *value) != *negated
        }
        MemberFilterKind::AttributeCardinality(TermFilter { negated, values }) => {
            // No `attribute_cardinality` on this row source (every
            // source but `MrcmAttributeDomain`'s own): never matches,
            // same reasoning as `Grouped`'s `None` case above.
            prepared.term_matches(fields.attribute_cardinality, values, *negated)
        }
        MemberFilterKind::AttributeInGroupCardinality(TermFilter { negated, values }) => {
            // No `attribute_in_group_cardinality` on this row source
            // (every source but `MrcmAttributeDomain`'s own): never
            // matches, same reasoning as `AttributeCardinality`'s
            // `None` case above.
            prepared.term_matches(fields.attribute_in_group_cardinality, values, *negated)
        }
        MemberFilterKind::SourceEffectiveTime(filter) => {
            // No `source_effective_time` on this row source (every
            // source but `ModuleDependency`'s own): never matches,
            // same reasoning as every other typed-column filter's
            // `None` case above.
            let Some(source_effective_time) = fields.source_effective_time else {
                return false;
            };
            time_filter_matches(filter, source_effective_time)
        }
        MemberFilterKind::TargetEffectiveTime(filter) => {
            // No `target_effective_time` on this row source (every
            // source but `ModuleDependency`'s own): never matches,
            // same reasoning as `SourceEffectiveTime`'s `None` case
            // above.
            let Some(target_effective_time) = fields.target_effective_time else {
                return false;
            };
            time_filter_matches(filter, target_effective_time)
        }
        MemberFilterKind::RangeConstraint(TermFilter { negated, values }) => {
            // No `range_constraint` on this row source (every source
            // but `MrcmAttributeRange`'s own): never matches, same
            // reasoning as every other typed-column filter's `None`
            // case above.
            prepared.term_matches(fields.range_constraint, values, *negated)
        }
        MemberFilterKind::AttributeRule(TermFilter { negated, values }) => {
            // No `attribute_rule` on this row source (every source
            // but `MrcmAttributeRange`'s own): never matches, same
            // reasoning as `RangeConstraint`'s `None` case above.
            prepared.term_matches(fields.attribute_rule, values, *negated)
        }
        MemberFilterKind::LanguageDialectCode(TermFilter { negated, values }) => {
            // No `language_dialect_code` on this row source (every
            // source but `ComponentAnnotation`'s and
            // `MemberAnnotation`'s own): never matches, same reasoning
            // as every other typed-column filter's `None` case above.
            prepared.term_matches(fields.language_dialect_code, values, *negated)
        }
        MemberFilterKind::ReferencedMemberId(TermFilter { negated, values }) => {
            let Some(referenced_member_id) = fields.referenced_member_id else {
                return false;
            };
            let canonical = referenced_member_id.to_string();
            prepared.term_matches(Some(&canonical), values, *negated)
        }
        MemberFilterKind::TypeId(ModuleFilter { negated, .. }) => {
            // No `type_id` on this row source (every source other than
            // `ComponentAnnotation` and `MemberAnnotation`): never
            // matches, same reasoning as every other typed-column filter's
            // `None` case above.
            prepared.concept_matches(fields.type_id, *negated)
        }
        MemberFilterKind::Value(TermFilter { negated, values }) => {
            // No `value` on this row source (every source other than
            // `ComponentAnnotation` and `MemberAnnotation`): never
            // matches, same reasoning as every other typed-column filter's
            // `None` case above.
            prepared.term_matches(fields.value, values, *negated)
        }
    }
}

/// True when `description` satisfies every filter in one `{{ D ... }}`
/// block.
///
/// **Only active descriptions match unless the block says otherwise.**
/// Every other matching path in this crate is active-only (spec/10 rule
/// 6, spec/07's hierarchy convention), and an inactive description is
/// retired text a search should not surface by default. An explicit
/// `active` filter — including `active = *` — replaces that default, which
/// is what makes the retired text reachable when a caller actually wants
/// it. This is a judgment call: neither the official grammar nor the
/// guide states the default (spec/10).
fn description_matches(
    filters: &[DescriptionFilterKind],
    prepared: &[PreparedDescriptionFilter],
    description: &Description,
    store: &SnapshotStore,
) -> bool {
    let states_active = filters
        .iter()
        .any(|f| matches!(f, DescriptionFilterKind::Active(_)));
    if !states_active && !description.active {
        return false;
    }
    filters
        .iter()
        .zip(prepared)
        .all(|(f, p)| description_filter_matches(f, p, description, store))
}

/// One description filter with its query-fixed parts already computed:
/// search terms tokenized, and expression-valued kinds evaluated. None of
/// these depend on the description being tested, so computing them per
/// description would be the mistake spec/10 rule 0 names — and worse than
/// at concept level, since a concept has many descriptions.
enum PreparedDescriptionFilter {
    Term(Vec<PreparedSearch>),
    /// The literal description IDs or evaluated `typeId` / `moduleId` set.
    Ids(HashSet<SctId>),
    /// `type`, `language`, `dialectId`, `effectiveTime`, `active`: nothing
    /// to precompute, since they compare against literals.
    Literal,
}

impl PreparedDescriptionFilter {
    fn id_matches(&self, candidate: SctId, negated: bool) -> bool {
        match self {
            Self::Ids(values) => values.contains(&candidate) != negated,
            _ => false,
        }
    }

    fn term_matches(&self, candidate: &str, values: &[SearchTerm], negated: bool) -> bool {
        match self {
            Self::Term(searches) => {
                values
                    .iter()
                    .zip(searches)
                    .any(|(search, prepared)| term_matches(candidate, search, prepared))
                    != negated
            }
            _ => false,
        }
    }
}

/// One search term, in the form its search type actually compares
/// against.
enum PreparedSearch {
    /// `match:` — the search term's words, lowercased.
    Match(Vec<String>),
    /// `wild:` — the lowercased pattern, read by [`wild_pattern`].
    Wild(Vec<Option<char>>),
    /// `exact:` — compared verbatim, so nothing to prepare.
    Exact,
    /// `regex:` — compiled once per query (spec/10 rule 0). `None` if a
    /// caller hand-built an invalid regex AST, so evaluation never panics.
    #[cfg(feature = "regex")]
    Regex(Option<regex::Regex>),
    /// `regex:` when the opt-in `regex` feature is disabled (reachable only
    /// via a hand-built AST).
    #[cfg(not(feature = "regex"))]
    UnsupportedRegex,
}

fn prepare_search(search: &SearchTerm) -> PreparedSearch {
    match search.search_type {
        SearchType::Match => PreparedSearch::Match(words(&search.text)),
        SearchType::Wild => PreparedSearch::Wild(wild_pattern(&search.text.to_lowercase())),
        SearchType::Exact => PreparedSearch::Exact,
        #[cfg(feature = "regex")]
        SearchType::Regex => PreparedSearch::Regex(regex::Regex::new(&search.text).ok()),
        #[cfg(not(feature = "regex"))]
        SearchType::Regex => PreparedSearch::UnsupportedRegex,
    }
}

fn prepare_filter(
    filter: &DescriptionFilterKind,
    store: &SnapshotStore,
) -> PreparedDescriptionFilter {
    match filter {
        DescriptionFilterKind::Id { values, .. } => {
            PreparedDescriptionFilter::Ids(values.iter().copied().collect())
        }
        DescriptionFilterKind::Term(TermFilter { values, .. }) => {
            PreparedDescriptionFilter::Term(values.iter().map(prepare_search).collect())
        }
        DescriptionFilterKind::TypeId(ModuleFilter { value, .. })
        | DescriptionFilterKind::Module(ModuleFilter { value, .. }) => {
            PreparedDescriptionFilter::Ids(evaluate(value, store))
        }
        _ => PreparedDescriptionFilter::Literal,
    }
}

/// One `{{ D ... }}` filter against one description.
fn description_filter_matches(
    filter: &DescriptionFilterKind,
    prepared: &PreparedDescriptionFilter,
    description: &Description,
    store: &SnapshotStore,
) -> bool {
    match filter {
        DescriptionFilterKind::Id { negated, .. } => prepared.id_matches(description.id, *negated),
        DescriptionFilterKind::Term(TermFilter { negated, values }) => {
            prepared.term_matches(&description.term, values, *negated)
        }
        DescriptionFilterKind::Type(TypeFilter { negated, values }) => {
            let matches = values.iter().any(|v| {
                description.type_id
                    == match v {
                        DescriptionTypeValue::Fsn => constants::FULLY_SPECIFIED_NAME,
                        DescriptionTypeValue::Synonym => constants::SYNONYM,
                        DescriptionTypeValue::Definition => constants::TEXT_DEFINITION,
                    }
            });
            matches != *negated
        }
        DescriptionFilterKind::TypeId(ModuleFilter { negated, .. }) => {
            prepared.id_matches(description.type_id, *negated)
        }
        DescriptionFilterKind::Language(LanguageFilter { negated, values }) => {
            let code = description.language_code.to_ascii_lowercase();
            let matches = values.contains(&code);
            matches != *negated
        }
        DescriptionFilterKind::Dialect(DialectFilter {
            negated,
            dialects,
            acceptability,
        }) => {
            let accepts = |found: SctId, wanted: &[AcceptabilityValue]| {
                wanted.is_empty()
                    || wanted.iter().any(|wanted| {
                        found
                            == match wanted {
                                AcceptabilityValue::Preferred => constants::PREFERRED,
                                AcceptabilityValue::Acceptable => constants::ACCEPTABLE,
                                AcceptabilityValue::Concept(id) => *id,
                            }
                    })
            };
            // Entries are OR'd; entry-specific and whole-filter
            // acceptability sets are both constraints on the same active
            // language-refset membership.
            let matches = dialects.iter().any(|dialect| {
                store
                    .acceptability(dialect.refset_id, description.id)
                    .is_some_and(|found| {
                        accepts(found, &dialect.acceptability) && accepts(found, acceptability)
                    })
            });
            matches != *negated
        }
        DescriptionFilterKind::Module(ModuleFilter { negated, .. }) => {
            prepared.id_matches(description.module_id, *negated)
        }
        DescriptionFilterKind::EffectiveTime(filter) => {
            time_filter_matches(filter, description.effective_time)
        }
        DescriptionFilterKind::Active(ActiveFilter { negated, value }) => {
            let matches = match value {
                ActiveValue::True => description.active,
                ActiveValue::False => !description.active,
                ActiveValue::Wildcard => true,
            };
            matches != *negated
        }
    }
}

/// Whether `term` satisfies one typed search term (spec/10), using the
/// form of the search prepared once per query.
fn term_matches(term: &str, search: &SearchTerm, prepared: &PreparedSearch) -> bool {
    match prepared {
        PreparedSearch::Match(needles) => match_words(term, needles),
        PreparedSearch::Wild(pattern) => wild_matches(&term.to_lowercase(), pattern),
        // Case-sensitive, deliberately: it is what distinguishes `exact:`
        // from `match:` on a single full word (spec/10 records the
        // judgment call).
        PreparedSearch::Exact => term == search.text,
        #[cfg(feature = "regex")]
        PreparedSearch::Regex(re) => re.as_ref().is_some_and(|re| re.is_match(term)),
        #[cfg(not(feature = "regex"))]
        PreparedSearch::UnsupportedRegex => false,
    }
}

/// `wild:` — the whole term must match `pattern`, where `*` stands for any
/// run of characters (spec/10) and `\` makes the next character literal, as
/// in `\*`. Both sides arrive lowercased.
///
/// Two pointers with a backtrack mark rather than recursion: a pattern of
/// alternating `*`s is otherwise exponential, and the pattern is caller
/// input.
fn wild_matches(term: &str, pattern: &[Option<char>]) -> bool {
    let term: Vec<char> = term.chars().collect();
    let (mut t, mut p) = (0, 0);
    let (mut star, mut resume) = (None, 0);
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "RCA-EXC-2: t, resume < term.len() and p, s < pattern.len() <= isize::MAX"
    )]
    while let Some(&current) = term.get(t) {
        if pattern.get(p) == Some(&None) {
            star = Some(p);
            resume = t;
            p += 1;
        } else if pattern.get(p) == Some(&Some(current)) {
            t += 1;
            p += 1;
        } else if let Some(s) = star {
            // Mismatch after a `*`: let the star swallow one more
            // character and retry from just past it.
            p = s + 1;
            resume += 1;
            t = resume;
        } else {
            return false;
        }
    }
    pattern.iter().skip(p).all(Option::is_none)
}

/// Reads a `wild:` pattern: `None` is a `*`, `Some` a literal character,
/// which a backslash can escape. Once per query, not per description
/// (spec/10 rule 0).
fn wild_pattern(text: &str) -> Vec<Option<char>> {
    let mut source = text.chars();
    let mut pattern = Vec::new();
    while let Some(c) = source.next() {
        pattern.push(match c {
            '*' => None,
            '\\' => Some(source.next().unwrap_or('\\')),
            literal => Some(literal),
        });
    }
    pattern
}

/// The grammar's default `match:` search type: every word of the search
/// term must be a case-insensitive **prefix of some word** in the
/// description term, in any order (spec/10). So `"heart att"` matches
/// "Heart attack", and `"att heart"` matches it too, but `"eart"` does
/// not — that is what distinguishes `match:` from a plain substring
/// search.
fn match_words(term: &str, needles: &[String]) -> bool {
    if needles.is_empty() {
        // A search term with no words in it — `""`, or `"-"`, or anything
        // that tokenizes to nothing — matches *nothing*, rather than the
        // vacuous-truth reading where `all` over an empty set is true.
        //
        // Both readings are defensible in the abstract; they differ in
        // how they fail. Vacuous truth makes the filter silently stop
        // filtering, so a caller whose search box was empty gets the
        // whole hierarchy back and no indication anything went wrong.
        // Matching nothing is visibly wrong instead, which is the failure
        // this workspace prefers (spec/10).
        return false;
    }
    let haystack = words(term);
    needles
        .iter()
        .all(|needle| haystack.iter().any(|w| w.starts_with(needle)))
}

/// Splits text into lowercase words at every non-alphanumeric character,
/// not merely at whitespace.
///
/// Punctuation being a separator matters more than it sounds: every
/// SNOMED CT fully specified name ends in a parenthesized semantic tag, so
/// splitting on whitespace alone leaves the word `(disorder)` — and
/// `term = "disorder"`, the most obvious query anyone writes, would match
/// nothing. Anatomy terms have the same problem with slashes
/// ("Left/right hand structure"). Both sides are split the same way, so a
/// search written with punctuation behaves identically to one without.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

/// One concept filter's query-fixed part: the evaluated set for the kinds
/// that take an expression, nothing for the kinds that compare literals.
enum PreparedConceptFilter {
    Concepts(HashSet<SctId>),
    Literal,
}

impl PreparedConceptFilter {
    fn matches(&self, candidate: SctId, negated: bool) -> bool {
        match self {
            Self::Concepts(values) => values.contains(&candidate) != negated,
            Self::Literal => false,
        }
    }
}

fn prepare_concept_filter(
    filter: &ConceptFilterKind,
    store: &SnapshotStore,
) -> PreparedConceptFilter {
    match filter {
        ConceptFilterKind::Module(ModuleFilter { value, .. })
        | ConceptFilterKind::DefinitionStatusId(ModuleFilter { value, .. }) => {
            PreparedConceptFilter::Concepts(evaluate(value, store))
        }
        _ => PreparedConceptFilter::Literal,
    }
}

/// A single `{{ C ... }}` filter against a concept's own row — see
/// [`ConceptFilterKind`] for which kinds are implemented.
fn concept_filter_matches(
    filter: &ConceptFilterKind,
    prepared: &PreparedConceptFilter,
    concept: &Concept,
) -> bool {
    match filter {
        ConceptFilterKind::Active(ActiveFilter { negated, value }) => {
            let matches = match value {
                ActiveValue::True => concept.active,
                ActiveValue::False => !concept.active,
                ActiveValue::Wildcard => true,
            };
            if *negated {
                !matches
            } else {
                matches
            }
        }
        ConceptFilterKind::DefinitionStatus(DefinitionStatusFilter { negated, values }) => {
            let matches = values.iter().any(|v| match v {
                DefinitionStatusValue::Primitive => {
                    concept.definition_status_id == constants::PRIMITIVE
                }
                DefinitionStatusValue::Defined => {
                    concept.definition_status_id == constants::DEFINED
                }
            });
            if *negated {
                !matches
            } else {
                matches
            }
        }
        ConceptFilterKind::DefinitionStatusId(ModuleFilter { negated, .. }) => {
            prepared.matches(concept.definition_status_id, *negated)
        }
        ConceptFilterKind::Module(ModuleFilter { negated, .. }) => {
            prepared.matches(concept.module_id, *negated)
        }
        ConceptFilterKind::EffectiveTime(filter) => {
            time_filter_matches(filter, concept.effective_time)
        }
    }
}

/// Evaluates an [`EffectiveTimeFilter`] against `actual`. For `!=` over a
/// set, `actual` must differ from *every* value in the set (`actual != d1
/// && actual != d2`), matching every other negated set filter; for `=` and
/// ordering operators, `actual` matches when any value in the set holds.
fn time_filter_matches(filter: &EffectiveTimeFilter, actual: EffectiveTime) -> bool {
    if filter.operator == TimeComparisonOp::NotEq {
        filter
            .values
            .iter()
            .all(|v| time_comparison_matches(TimeComparisonOp::NotEq, actual, *v))
    } else {
        filter
            .values
            .iter()
            .any(|v| time_comparison_matches(filter.operator, actual, *v))
    }
}

/// The per-value predicate for `effectiveTimeFilter` — a plain
/// equality/ordering check, unlike `Numeric`'s `Eq`/`NotEq` (see
/// `TimeComparisonOp`'s own doc for why no aggregate-negation trick is
/// needed here).
fn time_comparison_matches(
    op: TimeComparisonOp,
    actual: EffectiveTime,
    value: EffectiveTime,
) -> bool {
    match op {
        TimeComparisonOp::Eq => actual == value,
        TimeComparisonOp::NotEq => actual != value,
        TimeComparisonOp::Le => actual <= value,
        TimeComparisonOp::Lt => actual < value,
        TimeComparisonOp::Ge => actual >= value,
        TimeComparisonOp::Gt => actual > value,
    }
}

/// `group_scope`, when `Some(g)`, restricts matching to relationships
/// whose `relationshipGroup` is exactly `g` — used while evaluating one
/// candidate role group's attribute set (spec/10's attribute groups).
/// `None` (the top-level/ungrouped case) considers every matching
/// relationship regardless of group, per the official guide: cardinality
/// on a bare (non-grouped) attribute "constrains the number of times the
/// attribute may be included in *any* attribute group".
/// A refinement with every sub-expression already evaluated — the
/// attribute names and comparison values, which are the same set for
/// every candidate concept.
///
/// Preparing them once is not an optimization detail but a correctness-of
/// -cost property: evaluating them per candidate made a refinement whose
/// *value* was itself a refinement re-run the inner query once per
/// concept, so nesting multiplied the work by the concept count at every
/// level. A 119-byte expression took 39 seconds against an
/// eight-concept store, and would not have finished against a release.
/// Found by the `ecl_evaluate` fuzz target's slow-unit report.
enum PreparedRefinement {
    Attribute(PreparedAttribute),
    Group {
        cardinality: Cardinality,
        attributes: Box<PreparedRefinement>,
    },
    And(Vec<PreparedRefinement>),
    Or(Vec<PreparedRefinement>),
}

struct PreparedAttribute {
    reverse: bool,
    cardinality: Cardinality,
    /// The evaluated `eclAttributeName` — which `typeId`s count.
    types: HashSet<SctId>,
    comparison: PreparedComparison,
}

enum PreparedComparison {
    Expression {
        negated: bool,
        values: HashSet<SctId>,
    },
    Numeric {
        operator: NumericComparisonOp,
        value: String,
    },
    String {
        negated: bool,
        values: Vec<String>,
    },
}

fn prepare_refinement(r: &RefinementConstraint, store: &SnapshotStore) -> PreparedRefinement {
    match r {
        RefinementConstraint::Attribute(a) => {
            PreparedRefinement::Attribute(prepare_attribute(a, store))
        }
        RefinementConstraint::Group(g) => PreparedRefinement::Group {
            cardinality: g.cardinality,
            attributes: Box::new(prepare_refinement(&g.attributes, store)),
        },
        RefinementConstraint::And(items) => {
            PreparedRefinement::And(items.iter().map(|i| prepare_refinement(i, store)).collect())
        }
        RefinementConstraint::Or(items) => {
            PreparedRefinement::Or(items.iter().map(|i| prepare_refinement(i, store)).collect())
        }
    }
}

fn prepare_attribute(a: &AttributeConstraint, store: &SnapshotStore) -> PreparedAttribute {
    let comparison = match &a.comparison {
        AttributeComparison::Expression { negated, value } => PreparedComparison::Expression {
            negated: *negated,
            values: evaluate(value, store),
        },
        AttributeComparison::Numeric { operator, value } => PreparedComparison::Numeric {
            operator: *operator,
            value: value.clone(),
        },
        AttributeComparison::String { negated, values } => PreparedComparison::String {
            negated: *negated,
            values: values.clone(),
        },
    };
    PreparedAttribute {
        reverse: a.reverse,
        cardinality: a.cardinality,
        types: evaluate(&a.attribute, store),
        comparison,
    }
}

fn evaluate_refinement(
    r: &PreparedRefinement,
    concept: SctId,
    store: &SnapshotStore,
    group_scope: Option<u32>,
) -> bool {
    match r {
        PreparedRefinement::Attribute(a) => {
            evaluate_attribute_constraint(a, concept, store, group_scope)
        }
        PreparedRefinement::Group {
            cardinality,
            attributes,
        } => evaluate_attribute_group(*cardinality, attributes, concept, store),
        PreparedRefinement::And(items) => items
            .iter()
            .all(|i| evaluate_refinement(i, concept, store, group_scope)),
        PreparedRefinement::Or(items) => items
            .iter()
            .any(|i| evaluate_refinement(i, concept, store, group_scope)),
    }
}

/// Whether a cardinality depends on how many attributes there are, not only on
/// whether there is one. `[0..0]`, `[0..*]` and `[1..*]` ask about existence,
/// which every row answers, redundant or not (spec/10 rule 24).
fn counts_attributes(c: Cardinality) -> bool {
    c.min > 1 || c.max.is_some_and(|max| max > 0)
}

/// Whether the matching rows, given as `(row id, role group)`, satisfy `c`.
fn attribute_count_matches(
    c: Cardinality,
    matching: Vec<(SctId, u32)>,
    concept: SctId,
    store: &SnapshotStore,
    group_scope: Option<u32>,
) -> bool {
    // Leaving rows out only lowers the count.
    let raw = matching.len();
    if !counts_attributes(c) || u32::try_from(raw).is_ok_and(|raw| raw < c.min) {
        return cardinality_matches(c, raw);
    }
    let rows = attribute_rows(concept, store);
    // Inside `{ }` the question is about that group, whether or not another
    // group covers it.
    let covered = match group_scope {
        Some(_) => HashSet::new(),
        None => redundant_groups(&rows, store),
    };
    let repeated: HashSet<SctId> = rows
        .iter()
        .filter(|row| row.repeats(&rows, store))
        .map(|row| row.id)
        .collect();
    let count = matching
        .iter()
        .filter(|(id, group)| !covered.contains(group) && !repeated.contains(id))
        .count();
    cardinality_matches(c, count)
}

/// One active inferred attribute of a concept, concept-valued or concrete.
struct AttributeRow<'a> {
    id: SctId,
    group: u32,
    type_id: SctId,
    value: RowValue<'a>,
}

enum RowValue<'a> {
    Concept(SctId),
    Concrete(&'a ConcreteValue),
}

impl AttributeRow<'_> {
    /// Whether this row says everything `other` says: the same or a more
    /// specific type, and the same or a more specific value.
    fn covers(&self, other: &Self, store: &SnapshotStore) -> bool {
        store.subsumes(other.type_id, self.type_id)
            && match (&self.value, &other.value) {
                (RowValue::Concept(mine), RowValue::Concept(theirs)) => {
                    store.subsumes(*theirs, *mine)
                }
                (
                    RowValue::Concrete(ConcreteValue::Number(mine)),
                    RowValue::Concrete(ConcreteValue::Number(theirs)),
                ) => compare_decimal(mine, theirs).is_some_and(std::cmp::Ordering::is_eq),
                (RowValue::Concrete(mine), RowValue::Concrete(theirs)) => mine == theirs,
                _ => false,
            }
    }

    /// Whether another row of the same role group makes this one redundant.
    /// Of two rows that cover each other, the lower id is counted.
    fn repeats(&self, rows: &[Self], store: &SnapshotStore) -> bool {
        rows.iter().any(|other| {
            other.id != self.id
                && other.group == self.group
                && other.covers(self, store)
                && (!self.covers(other, store) || other.id < self.id)
        })
    }
}

fn attribute_rows(concept: SctId, store: &SnapshotStore) -> Vec<AttributeRow<'_>> {
    store
        .relationships_of(concept)
        .filter(|r| r.active && r.is_inferred())
        .map(|r| AttributeRow {
            id: r.id,
            group: r.relationship_group,
            type_id: r.type_id,
            value: RowValue::Concept(r.destination_id),
        })
        .chain(
            store
                .relationship_concrete_values_of(concept)
                .filter(|r| r.active && r.is_inferred())
                .map(|r| AttributeRow {
                    id: r.id,
                    group: r.relationship_group,
                    type_id: r.type_id,
                    value: RowValue::Concrete(&r.value),
                }),
        )
        .collect()
}

/// The role groups that another role group covers row for row. Of two groups
/// that cover each other, the lower number is counted.
fn redundant_groups(rows: &[AttributeRow<'_>], store: &SnapshotStore) -> HashSet<u32> {
    let mut groups: BTreeMap<u32, Vec<&AttributeRow<'_>>> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.group != 0) {
        groups.entry(row.group).or_default().push(row);
    }
    let covers = |outer: &[&AttributeRow<'_>], inner: &[&AttributeRow<'_>]| {
        inner
            .iter()
            .all(|row| outer.iter().any(|other| other.covers(row, store)))
    };
    groups
        .iter()
        .filter(|(group, mine)| {
            groups.iter().any(|(other, theirs)| {
                other != *group && covers(theirs, mine) && (!covers(mine, theirs) || other < *group)
            })
        })
        .map(|(group, _)| *group)
        .collect()
}

/// `concept` satisfies `[cardinality] [R] attribute_id (comparison)` —
/// spec/10. Dispatches on [`AttributeComparison`]. In every case the
/// comparison, `!=` included, is a test on one row (relationship or
/// concrete value), and the *count* of rows passing it is checked against
/// `cardinality`'s `[min..max]` (default `[1..*]`) — spec/10 rule 10. Rows
/// that repeat what another row says are left out of the count (rule 24).
fn evaluate_attribute_constraint(
    a: &PreparedAttribute,
    concept: SctId,
    store: &SnapshotStore,
    group_scope: Option<u32>,
) -> bool {
    // `eclAttributeName = subExpressionConstraint` (spec/10): the
    // attribute name is itself a set of concepts to match `type_id`
    // against — a plain concept reference is just the common case
    // (a singleton set), not a special-cased fast path. Evaluated once
    // per query, in `prepare_attribute`.
    let attribute_types = &a.types;
    match &a.comparison {
        // `(= | !=) value`: count active inferred relationships of this
        // type whose destination — or, with the reverse flag, whose
        // *source* — is (for `!=`, is not) in `value`'s evaluated set.
        // Reverse (`R`) swaps which end of the relationship is `concept`
        // versus `value`: `R attr = value` matches when some concept in
        // `value` has an active inferred `attr` relationship *to*
        // `concept` — `relationships_to`, not `relationships_of`.
        PreparedComparison::Expression {
            negated,
            values: value_set,
        } => {
            if a.reverse {
                // A reverse cardinality counts source concepts, so a source
                // stating the attribute in two role groups counts once.
                let sources: HashSet<SctId> = store
                    .relationships_to(concept)
                    .filter(|r| {
                        r.active
                            && r.is_inferred()
                            && attribute_types.contains(&r.type_id)
                            && match group_scope {
                                Some(group) => r.relationship_group == group,
                                None => true,
                            }
                    })
                    .filter(|r| value_set.contains(&r.source_id) != *negated)
                    .map(|r| r.source_id)
                    .collect();
                cardinality_matches(a.cardinality, sources.len())
            } else {
                let matching = store
                    .relationships_of(concept)
                    .filter(|r| {
                        r.active
                            && r.is_inferred()
                            && attribute_types.contains(&r.type_id)
                            && match group_scope {
                                Some(group) => r.relationship_group == group,
                                None => true,
                            }
                    })
                    .filter(|r| value_set.contains(&r.destination_id) != *negated)
                    .map(|r| (r.id, r.relationship_group))
                    .collect();
                attribute_count_matches(a.cardinality, matching, concept, store, group_scope)
            }
        }
        // `numericComparisonOperator "#" value`: count active inferred
        // `RelationshipConcreteValue` rows of this type whose `Number`
        // satisfies `operator` (a `String` value never matches a
        // numeric comparison — a type mismatch, not an error).
        PreparedComparison::Numeric { operator, value } => {
            let matching = store
                .relationship_concrete_values_of(concept)
                .filter(|r| {
                    r.active
                        && r.is_inferred()
                        && attribute_types.contains(&r.type_id)
                        && match group_scope {
                            Some(group) => r.relationship_group == group,
                            None => true,
                        }
                })
                .filter(|r| match &r.value {
                    ConcreteValue::Number(n) => numeric_matches(*operator, n, value),
                    ConcreteValue::String(_) => false,
                })
                .map(|r| (r.id, r.relationship_group))
                .collect();
            attribute_count_matches(a.cardinality, matching, concept, store, group_scope)
        }
        // `stringComparisonOperator (concreteString | concreteStringSet)`:
        // count active inferred `RelationshipConcreteValue` rows of this
        // type whose `String` exactly matches ANY entry of `values`
        // (2+ entries for a `concreteStringSet`, spec/10) — a `Number`
        // value never matches, either way. `!=` counts the strings equal to
        // none of `values`.
        PreparedComparison::String { negated, values } => {
            let matching = store
                .relationship_concrete_values_of(concept)
                .filter(|r| {
                    r.active
                        && r.is_inferred()
                        && attribute_types.contains(&r.type_id)
                        && match group_scope {
                            Some(group) => r.relationship_group == group,
                            None => true,
                        }
                })
                .filter(|r| match &r.value {
                    ConcreteValue::String(s) => values.iter().any(|v| v == s) != *negated,
                    ConcreteValue::Number(_) => false,
                })
                .map(|r| (r.id, r.relationship_group))
                .collect();
            attribute_count_matches(a.cardinality, matching, concept, store, group_scope)
        }
    }
}

/// Splits a `["-" | "+"] digit+ ["." digit+]` decimal literal into its
/// sign and canonical integer/fraction digits: leading integer zeros and
/// trailing fraction zeros are dropped, and zero is never negative. Any
/// other spelling (an exponent, `inf`, an empty part) is `None` — the
/// grammar spec/10 and `ConcreteValue::parse` share admits nothing else.
fn canonical_decimal(literal: &str) -> Option<(bool, &str, &str)> {
    let (negative, unsigned) = match literal.strip_prefix('-') {
        Some(unsigned) => (true, unsigned),
        None => (false, literal.strip_prefix('+').unwrap_or(literal)),
    };
    let (integer, fraction) = match unsigned.split_once('.') {
        Some((integer, fraction)) if !fraction.is_empty() => (integer, fraction),
        Some(_) => return None,
        None => (unsigned, ""),
    };
    if integer.is_empty()
        || !integer.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let integer = integer.trim_start_matches('0');
    let fraction = fraction.trim_end_matches('0');
    let is_zero = integer.is_empty() && fraction.is_empty();
    Some((negative && !is_zero, integer, fraction))
}

/// Orders two decimal literals exactly, digit by digit — never through a
/// binary float, which conflates `9007199254740993` with
/// `9007199254740992` (spec/10-ecl-refinements.md "Concrete value
/// comparisons"). `None` when either is not a decimal literal.
fn compare_decimal(actual: &str, target: &str) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    let (a_negative, a_integer, a_fraction) = canonical_decimal(actual)?;
    let (b_negative, b_integer, b_fraction) = canonical_decimal(target)?;
    let magnitude = a_integer
        .len()
        .cmp(&b_integer.len())
        .then_with(|| a_integer.cmp(b_integer))
        // Trailing zeros are trimmed, so plain lexicographic order on the
        // fraction digits is numeric order ("5" > "25", "5" < "51").
        .then_with(|| a_fraction.cmp(b_fraction));
    Some(match (a_negative, b_negative) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => magnitude,
        (true, true) => magnitude.reverse(),
    })
}

/// Compares two decimal literals (stored as text, per `ConcreteValue`'s
/// own "preserve precision" convention) exactly via [`compare_decimal`],
/// for concrete values and numeric member fields alike. A literal that
/// somehow fails to parse (shouldn't happen — both RF2 and this parser
/// constrain the grammar) never matches, `!=` included, rather than
/// panicking.
fn numeric_matches(operator: NumericComparisonOp, actual: &str, target: &str) -> bool {
    let Some(ordering) = compare_decimal(actual, target) else {
        return false;
    };
    match operator {
        NumericComparisonOp::Eq => ordering.is_eq(),
        NumericComparisonOp::NotEq => ordering.is_ne(),
        NumericComparisonOp::Le => ordering.is_le(),
        NumericComparisonOp::Lt => ordering.is_lt(),
        NumericComparisonOp::Ge => ordering.is_ge(),
        NumericComparisonOp::Gt => ordering.is_gt(),
    }
}

/// `concept` satisfies `[cardinality] { attributes }` when the number of
/// distinct **nonzero** `relationshipGroup` values among its active
/// inferred relationships for which `attributes` holds (evaluated with
/// that group's relationships as the only match candidates) falls within
/// `cardinality` (default `[1..*]`: "at least one group satisfies").
///
/// Group `0` means "ungrouped" (spec/07 rule — `relationshipGroup`'s own
/// documented semantics), not a real role group, so it's excluded from
/// candidacy here; the official ECL guide doesn't state this explicitly,
/// this crate's own already-established `relationshipGroup` semantics do.
fn evaluate_attribute_group(
    cardinality: Cardinality,
    attributes: &PreparedRefinement,
    concept: SctId,
    store: &SnapshotStore,
) -> bool {
    // Candidate groups come from both relationship views: a role group can
    // hold ordinary relationships, concrete values, or a mix (a substance
    // alongside its strength), and `{ attr > #500 }` must be able to match
    // a group whose only rows are concrete values (spec/10).
    let mut group_ids: Vec<u32> = store
        .relationships_of(concept)
        .filter(|r| r.active && r.is_inferred() && r.relationship_group != 0)
        .map(|r| r.relationship_group)
        .chain(
            store
                .relationship_concrete_values_of(concept)
                .filter(|r| r.active && r.is_inferred() && r.relationship_group != 0)
                .map(|r| r.relationship_group),
        )
        .collect();
    group_ids.sort_unstable();
    group_ids.dedup();

    let satisfied: Vec<u32> = group_ids
        .into_iter()
        .filter(|&gid| evaluate_refinement(attributes, concept, store, Some(gid)))
        .collect();
    let mut count = satisfied.len();
    // As for attributes: a group that another covers is not counted
    // (spec/10 rule 24).
    if counts_attributes(cardinality) && u32::try_from(count).is_ok_and(|n| n >= cardinality.min) {
        let covered = redundant_groups(&attribute_rows(concept, store), store);
        count = satisfied
            .iter()
            .filter(|gid| !covered.contains(gid))
            .count();
    }

    cardinality_matches(cardinality, count)
}

fn cardinality_matches(c: Cardinality, count: usize) -> bool {
    match u32::try_from(count) {
        Ok(count) => count >= c.min && c.max.is_none_or(|max| count <= max),
        // A count above `u32::MAX` is above every `min` and above every `max` the
        // grammar can state, so only an unbounded cardinality (`[n..*]`) matches. No
        // value is invented: this is the exact answer for the out-of-range count.
        Err(_) => c.max.is_none(),
    }
}

fn evaluate_simple(s: &SimpleExpressionConstraint, store: &SnapshotStore) -> HashSet<SctId> {
    match &s.focus {
        FocusConcept::Wildcard => evaluate_wildcard(s.op, store),
        // spec/10 rule 2: an absent focus matches nothing, even where
        // relationship rows name it, as `(id)` would.
        FocusConcept::Concept { id, .. } if store.concept(*id).is_none() => HashSet::new(),
        FocusConcept::Concept { id, .. } => evaluate_concept(s.op, *id, store),
        FocusConcept::AlternateIdentifier {
            scheme_id, code, ..
        } => {
            let Some(id) = store.resolve_alternate_identifier(*scheme_id, code) else {
                return HashSet::new();
            };
            if store.concept(id).is_none() {
                return HashSet::new();
            }
            evaluate_concept(s.op, id, store)
        }
    }
}

/// A hierarchy operator applied to a set of concepts: the union of the
/// operator's result for each (spec/10 rule 16).
fn apply_operator(op: HierarchyOp, seeds: HashSet<SctId>, store: &SnapshotStore) -> HashSet<SctId> {
    match op {
        HierarchyOp::DescendantOf | HierarchyOp::DescendantOrSelfOf => {
            let mut out = multi_closure(&seeds, |n| store.children(n));
            if op == HierarchyOp::DescendantOrSelfOf {
                out.extend(seeds.into_iter().filter(|&id| store.concept(id).is_some()));
            }
            out
        }
        HierarchyOp::AncestorOf | HierarchyOp::AncestorOrSelfOf => {
            let mut out = multi_closure(&seeds, |n| store.parents(n));
            if op == HierarchyOp::AncestorOrSelfOf {
                out.extend(seeds.into_iter().filter(|&id| store.concept(id).is_some()));
            }
            out
        }
        HierarchyOp::SelfOnly
        | HierarchyOp::ChildOf
        | HierarchyOp::ChildOrSelfOf
        | HierarchyOp::ParentOf
        | HierarchyOp::ParentOrSelfOf => {
            let mut out = HashSet::new();
            for id in seeds {
                out.extend(evaluate_concept(op, id, store));
            }
            out
        }
    }
}

/// A hierarchy operator applied to `*` is the operator applied to every
/// concept in the store, exactly as `(*)` is (spec/10, "Wildcard"). Edges may
/// name concepts that have no row, so there is no shortcut through
/// "has a parent".
fn evaluate_wildcard(op: HierarchyOp, store: &SnapshotStore) -> HashSet<SctId> {
    let all = store.concepts().map(|c| c.id).collect();
    if op == HierarchyOp::SelfOnly {
        all
    } else {
        apply_operator(op, all, store)
    }
}

#[derive(Clone, Copy)]
enum ReachOrigin {
    One(SctId),
    Many,
}

/// Union of strict transitive closures over every seed in `seeds`, in a
/// single O(|V| + |E|) pass (at most two visits per node). Tracking whether
/// a node has been reached by one seed or by at least two distinct seeds
/// preserves exact `next != start` semantics even on cyclic graphs: a node
/// belongs to `union_{s in seeds} closure(s)` iff at least one seed `s != v`
/// reaches `v` in one or more steps.
fn multi_closure<'a>(
    seeds: &HashSet<SctId>,
    neighbors: impl Fn(SctId) -> &'a [SctId],
) -> HashSet<SctId> {
    let mut origin: HashMap<SctId, ReachOrigin> = HashMap::new();
    let mut queue: VecDeque<(SctId, SctId)> = seeds.iter().map(|&s| (s, s)).collect();
    while let Some((node, seed)) = queue.pop_front() {
        for &next in neighbors(node) {
            match origin.get(&next).copied() {
                None => {
                    origin.insert(next, ReachOrigin::One(seed));
                    queue.push_back((next, seed));
                }
                Some(ReachOrigin::One(other)) if other != seed => {
                    origin.insert(next, ReachOrigin::Many);
                    queue.push_back((next, seed));
                }
                Some(_) => {}
            }
        }
    }
    origin
        .into_iter()
        .filter_map(|(node, reach)| match reach {
            ReachOrigin::Many => Some(node),
            ReachOrigin::One(seed) => (seed != node).then_some(node),
        })
        .collect()
}

fn evaluate_concept(op: HierarchyOp, id: SctId, store: &SnapshotStore) -> HashSet<SctId> {
    let mut result: HashSet<SctId> = match op {
        HierarchyOp::SelfOnly => HashSet::new(),
        HierarchyOp::DescendantOf | HierarchyOp::DescendantOrSelfOf => store.descendants(id),
        HierarchyOp::ChildOf | HierarchyOp::ChildOrSelfOf => {
            store.children(id).iter().copied().collect()
        }
        HierarchyOp::AncestorOf | HierarchyOp::AncestorOrSelfOf => store.ancestors(id),
        HierarchyOp::ParentOf | HierarchyOp::ParentOrSelfOf => {
            store.parents(id).iter().copied().collect()
        }
    };

    let includes_self = matches!(
        op,
        HierarchyOp::SelfOnly
            | HierarchyOp::DescendantOrSelfOf
            | HierarchyOp::ChildOrSelfOf
            | HierarchyOp::AncestorOrSelfOf
            | HierarchyOp::ParentOrSelfOf
    );
    if includes_self && store.concept(id).is_some() {
        result.insert(id);
    }
    result
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn cardinality_matches_counts_beyond_u32() {
        let at_least_one = Cardinality { min: 1, max: None };
        let at_most_max = Cardinality {
            min: 0,
            max: Some(u32::MAX),
        };
        // Last count that fits `u32`: compared normally.
        assert!(cardinality_matches(at_most_max, 4_294_967_295));
        // First count that does not fit `u32` (needs a 64-bit usize): above every bound.
        if let Ok(over) = usize::try_from(4_294_967_296_u64) {
            assert!(cardinality_matches(at_least_one, over));
            assert!(!cardinality_matches(at_most_max, over));
        }
        assert!(!cardinality_matches(at_least_one, 0));
    }

    use snomed_core::components::{Concept, Description, Relationship, RelationshipConcreteValue};
    use snomed_core::concrete_value::ConcreteValue;
    use snomed_core::constants;
    use snomed_core::member_id::MemberId;
    use snomed_core::sctid::ComponentType;
    use snomed_core::time::EffectiveTime;
    use snomed_rf2::refset::{
        AssociationRefsetMember, AttributeValueRefsetMember, ComponentAnnotationRefsetMember,
        DescriptionTypeRefsetMember, ExtendedMapRefsetMember, LanguageRefsetMember,
        MemberAnnotationRefsetMember, ModuleDependencyRefsetMember,
        MrcmAttributeDomainRefsetMember, MrcmAttributeRangeRefsetMember, MrcmDomainRefsetMember,
        MrcmModuleScopeRefsetMember, OrderedAssociationRefsetMember, OrderedComponentRefsetMember,
        OwlExpressionRefsetMember, RefsetDescriptorRefsetMember, RefsetMemberCore,
        SimpleMapRefsetMember, SimpleRefsetMember,
    };

    const ROOT: SctId = constants::ROOT_CONCEPT;
    const FINDING: SctId = SctId::new_unchecked(404684003);
    const DISEASE: SctId = SctId::new_unchecked(64572001);
    const MI: SctId = SctId::new_unchecked(22298006);

    fn concept(id: SctId) -> Concept {
        Concept {
            id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        }
    }

    fn is_a(item: u64, source: SctId, destination: SctId) -> Relationship {
        Relationship {
            id: SctId::compose(
                1000_u64.checked_add(item).unwrap(),
                ComponentType::Relationship,
                None,
            )
            .unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: source,
            destination_id: destination,
            relationship_group: 0,
            type_id: constants::IS_A,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        }
    }

    fn hierarchy_store() -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));
        b.build()
    }

    fn eval(input: &str, store: &SnapshotStore) -> HashSet<SctId> {
        evaluate(&parse(input).unwrap(), store)
    }

    /// spec/10 rule 20, against its definition, on small random graphs with
    /// cycles, repeated edges, and parents that have no concept row.
    #[test]
    fn top_and_bottom_match_their_definition_on_random_graphs() {
        let id = |i: u64| {
            SctId::compose(
                2000_u64.checked_add(i).unwrap(),
                ComponentType::Concept,
                None,
            )
            .unwrap()
        };
        let mut state = 1_u64;
        let mut below = |bound: u64| {
            state ^= state << 13_i32;
            state ^= state >> 7_i32;
            state ^= state << 17_i32;
            state.checked_rem(bound).unwrap()
        };
        for _ in 0_i32..300_i32 {
            let size = below(8).saturating_add(2);
            let mut b = SnapshotStore::builder();
            b.add_concepts((0..size.saturating_sub(1)).map(|i| concept(id(i))));
            for edge in 0..below(14) {
                b.add_relationship(is_a(edge, id(below(size)), id(below(size))));
            }
            let store = b.build();
            let set: HashSet<SctId> = (0..size).filter(|_| below(2) == 0).map(id).collect();
            let expected = |reached: fn(&SnapshotStore, SctId) -> HashSet<SctId>| {
                let keeps = |c: &SctId| {
                    let found = reached(&store, *c);
                    !set.iter().any(|other| other != c && found.contains(other))
                };
                set.iter().copied().filter(keeps).collect::<HashSet<_>>()
            };
            assert_eq!(
                members_reaching_no_other(set.clone(), |c| store.parents(c)),
                expected(SnapshotStore::ancestors)
            );
            assert_eq!(
                members_reaching_no_other(set.clone(), |c| store.children(c)),
                expected(SnapshotStore::descendants)
            );
        }
    }

    #[test]
    fn degenerate_intersection_and_computed_refset_operands_are_total() {
        let store = hierarchy_store();
        assert!(evaluate(&ExpressionConstraint::And(Vec::new()), &store).is_empty());
        assert!(resolve_refset_operand_ids(&RefsetOperand::Wildcard, &store, false).is_empty());
        assert!(resolve_refset_operand_ids(&RefsetOperand::Wildcard, &store, true).is_empty());
        assert_eq!(
            resolve_refset_operand_ids(
                &RefsetOperand::Expression(Box::new(parse("*").unwrap())),
                &store,
                false,
            ),
            HashSet::from([ROOT, FINDING, DISEASE, MI])
        );
    }

    #[test]
    fn descendant_and_ancestor_operators() {
        let store = hierarchy_store();
        assert_eq!(eval("< 404684003", &store), HashSet::from([DISEASE, MI]));
        assert_eq!(
            eval("<< 404684003", &store),
            HashSet::from([FINDING, DISEASE, MI])
        );
        assert_eq!(eval("<! 404684003", &store), HashSet::from([DISEASE]));
        assert_eq!(
            eval("<<! 404684003", &store),
            HashSet::from([FINDING, DISEASE])
        );
        assert_eq!(
            eval("> 22298006", &store),
            HashSet::from([DISEASE, FINDING, ROOT])
        );
        assert_eq!(
            eval(">> 22298006", &store),
            HashSet::from([MI, DISEASE, FINDING, ROOT])
        );
        assert_eq!(eval(">! 22298006", &store), HashSet::from([DISEASE]));
        assert_eq!(eval(">>! 22298006", &store), HashSet::from([MI, DISEASE]));
    }

    #[test]
    fn self_and_wildcard() {
        let store = hierarchy_store();
        assert_eq!(eval("404684003", &store), HashSet::from([FINDING]));
        assert_eq!(
            eval("*", &store),
            HashSet::from([ROOT, FINDING, DISEASE, MI])
        );
    }

    #[test]
    fn hierarchy_prefixed_wildcard() {
        let store = hierarchy_store();
        let all = HashSet::from([ROOT, FINDING, DISEASE, MI]);
        // *OrSelfOf variants are trivially "every concept".
        assert_eq!(eval("<< *", &store), all);
        assert_eq!(eval(">> *", &store), all);
        assert_eq!(eval("<<! *", &store), all);
        assert_eq!(eval(">>! *", &store), all);
        // < * / <! * = "has at least one parent" = everyone but ROOT.
        assert_eq!(eval("< *", &store), HashSet::from([FINDING, DISEASE, MI]));
        assert_eq!(eval("<! *", &store), HashSet::from([FINDING, DISEASE, MI]));
        // > * / >! * = "has at least one child" = everyone but MI (the leaf).
        assert_eq!(eval("> *", &store), HashSet::from([ROOT, FINDING, DISEASE]));
        assert_eq!(
            eval(">! *", &store),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
    }

    #[test]
    fn top_and_bottom_filter_by_ancestors_and_descendants_within_the_set() {
        let store = hierarchy_store();

        assert_eq!(eval("!!> *", &store), HashSet::from([ROOT]));
        assert_eq!(eval("!!< *", &store), HashSet::from([MI]));

        // The relationship is transitive within the constrained set: ROOT
        // and DISEASE need not be adjacent for ROOT to exclude DISEASE from
        // the top, or DISEASE to exclude ROOT from the bottom.
        assert_eq!(
            eval("!!> (138875005 OR 64572001)", &store),
            HashSet::from([ROOT])
        );
        assert_eq!(
            eval("!!< (138875005 OR 64572001)", &store),
            HashSet::from([DISEASE])
        );

        // A singleton has neither an ancestor nor a descendant inside its
        // own result set, so it is both top and bottom.
        assert_eq!(eval("!!> 64572001", &store), HashSet::from([DISEASE]));
        assert_eq!(eval("!!< 64572001", &store), HashSet::from([DISEASE]));
    }

    #[test]
    fn history_supplements_expand_the_normative_profiles() {
        let extension_history_refset = SctId::compose(3000, ComponentType::Concept, None).unwrap();
        let retired: Vec<SctId> = (2000..2007)
            .map(|item| SctId::compose(item, ComponentType::Concept, None).unwrap())
            .collect();
        let refsets = [
            constants::SAME_AS_ASSOCIATION_REFSET,
            constants::REPLACED_BY_ASSOCIATION_REFSET,
            constants::WAS_A_ASSOCIATION_REFSET,
            constants::PARTIALLY_EQUIVALENT_TO_ASSOCIATION_REFSET,
            extension_history_refset,
            constants::MOVED_FROM_ASSOCIATION_REFSET,
            constants::MOVED_TO_ASSOCIATION_REFSET,
        ];
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING));
        b.add_concept(concept(constants::HISTORICAL_ASSOCIATION_REFSET));
        for (index, refset) in refsets.into_iter().enumerate() {
            b.add_concept(concept(refset));
            b.add_relationship(is_a(
                100 + u64::try_from(index).unwrap(),
                refset,
                constants::HISTORICAL_ASSOCIATION_REFSET,
            ));
            b.add_association_member(AssociationRefsetMember {
                core: RefsetMemberCore {
                    id: MemberId::from_u128(u128::try_from(index).unwrap() + 1),
                    effective_time: EffectiveTime::new_unchecked(20190731),
                    active: true,
                    module_id: constants::CORE_MODULE,
                    refset_id: refset,
                    referenced_component_id: retired[index],
                },
                target_component_id: FINDING,
            });
        }
        let store = b.build();

        assert_eq!(
            eval("404684003 {{+HISTORY-MIN}}", &store),
            HashSet::from([FINDING, retired[0]])
        );
        assert_eq!(
            eval("404684003 {{+HISTORY-MOD}}", &store),
            HashSet::from([FINDING, retired[0], retired[1], retired[2], retired[3]])
        );
        let maximum = HashSet::from([
            FINDING, retired[0], retired[1], retired[2], retired[3], retired[4],
        ]);
        for query in [
            "404684003 {{+HISTORY}}",
            "404684003 {{+HISTORY-MAX}}",
            "404684003 {{+HISTORY (*)}}",
        ] {
            assert_eq!(eval(query, &store), maximum, "{query}");
        }
        assert_eq!(
            eval(
                "404684003 {{+HISTORY (900000000000527005 OR 900000000000526001)}}",
                &store
            ),
            HashSet::from([FINDING, retired[0], retired[1]])
        );
        // MOVED FROM and MOVED TO are excluded even if custom selection
        // names them, because their association direction is incompatible
        // with the history-supplement expansion.
        assert_eq!(
            eval("404684003 {{+HISTORY (900000000000525002)}}", &store),
            HashSet::from([FINDING])
        );
    }

    #[test]
    fn self_reference_absent_from_store_yields_empty() {
        let store = hierarchy_store();
        // A syntactically valid SCTID (real Verhoeff check digit) that
        // simply isn't a concept in this store.
        let unknown = SctId::compose(9999, ComponentType::Concept, None).unwrap();
        assert_eq!(eval(&unknown.to_string(), &store), HashSet::new());
        assert_eq!(eval(&format!("<< {unknown}"), &store), HashSet::new());
    }

    #[test]
    fn parentheses_do_not_change_results_on_dangling_edges() {
        let mut b = SnapshotStore::builder();
        // MI -> DISEASE -> FINDING, with only the two ends of one edge's
        // neighbours loaded: FINDING's row is absent, and so is MI's.
        b.add_concept(concept(ROOT));
        b.add_concept(concept(DISEASE));
        b.add_relationship(is_a(1, ROOT, FINDING));
        b.add_relationship(is_a(2, MI, DISEASE));
        let store = b.build();

        for op in ["<", "<<", "<!", "<<!", ">", ">>", ">!", ">>!"] {
            for focus in ["*".to_string(), FINDING.to_string(), DISEASE.to_string()] {
                assert_eq!(
                    eval(&format!("{op} {focus}"), &store),
                    eval(&format!("{op} ({focus})"), &store),
                    "{op} {focus}"
                );
            }
            // spec/10 rule 2: the absent focus itself contributes nothing.
            assert_eq!(eval(&format!("{op} {FINDING}"), &store), HashSet::new());
        }
        // An absent id reached through a set is still a node of the graph.
        assert_eq!(
            eval(&format!("<<! (> {ROOT})"), &store),
            HashSet::from([ROOT])
        );
        assert_eq!(eval("<! *", &store), HashSet::from([MI]));
        assert_eq!(eval(">! *", &store), HashSet::from([FINDING]));
    }

    #[test]
    fn and_or_minus() {
        let store = hierarchy_store();
        // << FINDING = {FINDING, DISEASE, MI}; >> MI = {MI, DISEASE, FINDING, ROOT}.
        assert_eq!(
            eval("<< 404684003 AND >> 22298006", &store),
            HashSet::from([FINDING, DISEASE, MI])
        );
        assert_eq!(
            eval("22298006 OR 138875005", &store),
            HashSet::from([MI, ROOT])
        );
        assert_eq!(
            eval("<< 404684003 MINUS << 64572001", &store),
            HashSet::from([FINDING])
        );
    }

    #[test]
    fn member_of_spans_every_refset_type() {
        // Proves the snomed-store fix (is_member/refset_members generalized
        // across refset types) is what memberOf relies on: a description's
        // language-refset membership, not a Simple-refset row.
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        let fsn_id = SctId::compose(2001, ComponentType::Description, None).unwrap();
        b.add_description(Description {
            id: fsn_id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id: MI,
            language_code: "en".to_string(),
            type_id: constants::FULLY_SPECIFIED_NAME,
            term: "Myocardial infarction (disorder)".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        b.add_language_member(LanguageRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000030").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: constants::US_ENGLISH_LANGUAGE_REFSET,
                referenced_component_id: fsn_id,
            },
            acceptability_id: constants::PREFERRED,
        });
        let store = b.build();

        let expr = format!("^ {}", constants::US_ENGLISH_LANGUAGE_REFSET);
        assert_eq!(eval(&expr, &store), HashSet::from([fsn_id]));
    }

    fn simple_member(
        uuid: &str,
        time: u32,
        active: bool,
        refset_id: SctId,
        component_id: SctId,
    ) -> SimpleRefsetMember {
        SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse(uuid).unwrap(),
                effective_time: EffectiveTime::new_unchecked(time),
                active,
                module_id: constants::CORE_MODULE,
                refset_id,
                referenced_component_id: component_id,
            },
        }
    }

    const ICD10_MAP: SctId = constants::ICD10_EXTENDED_MAP_REFSET;

    /// The motivating case from `spec/10-ecl-unimplemented.md`: before the
    /// member-row retention this filter needed, `{{ M active = false }}`
    /// could never match anything, because every derived index dropped
    /// inactive rows. It must now reach a component whose *only*
    /// membership in the refset is inactive — invisible to plain `^ X`.
    #[test]
    fn member_filter_active_false_reaches_an_inactive_only_membership() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000040",
            20200131,
            false,
            ICD10_MAP,
            MI,
        ));
        let store = b.build();

        let expr = format!("^ {ICD10_MAP} {{{{ M active = false }}}}");
        assert_eq!(eval("^ 447562003", &store), HashSet::new());
        assert_eq!(eval(&expr, &store), HashSet::from([MI]));
        assert_eq!(
            eval(&format!("^ {ICD10_MAP} {{{{ M active = * }}}}"), &store),
            HashSet::from([MI])
        );
    }

    /// Without an explicit `active` filter, `{{ M }}` stays active-only —
    /// the same default `{{ D }}` uses (spec/10 rule 14), read down to a
    /// member row: a `moduleId`/`effectiveTime` filter must not
    /// accidentally surface a retired membership just because it also
    /// happens to satisfy the stated filter.
    #[test]
    fn member_filter_without_active_stays_active_only_by_default() {
        let other_module = SctId::new_unchecked(900000000000012004); // model module
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(DISEASE));
        // `moduleId = X`'s value is a `subExpressionConstraint`: it must
        // itself resolve to a concept in the store, same caveat spec/10's
        // `{{ C moduleId }}` documents (an absent concept evaluates to the
        // empty set, so the filter would match nothing rather than
        // erroring).
        b.add_concept(concept(other_module));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000041").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20200131),
                active: false,
                module_id: other_module,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000042").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: other_module,
                refset_id: ICD10_MAP,
                referenced_component_id: DISEASE,
            },
        });
        let store = b.build();

        let expr = format!("^ {ICD10_MAP} {{{{ M moduleId = {other_module} }}}}");
        // MI's only row is inactive: excluded by the implicit default even
        // though its moduleId matches. DISEASE's active row matches.
        assert_eq!(eval(&expr, &store), HashSet::from([DISEASE]));
    }

    /// `moduleId`/`effectiveTime` compare the *member row's* own columns
    /// (spec/08), not the referenced component's — proven by giving the
    /// concept and its membership row different values for both.
    #[test]
    fn member_filter_module_and_effective_time_use_the_rows_own_columns() {
        let member_module = SctId::new_unchecked(900000000000012004); // model module
        let mut b = SnapshotStore::builder();
        b.add_concept(Concept {
            module_id: constants::CORE_MODULE,
            ..concept(MI)
        });
        b.add_concept(concept(member_module));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000043").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20210701),
                active: true,
                module_id: member_module,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        let store = b.build();

        let module_expr = format!("^ {ICD10_MAP} {{{{ M moduleId = {member_module} }}}}");
        assert_eq!(eval(&module_expr, &store), HashSet::from([MI]));
        let wrong_module_expr = format!("^ {ICD10_MAP} {{{{ M moduleId = {} }}}}", MI);
        assert_eq!(eval(&wrong_module_expr, &store), HashSet::new());

        let time_expr = format!("^ {ICD10_MAP} {{{{ M effectiveTime >= \"20200101\" }}}}");
        assert_eq!(eval(&time_expr, &store), HashSet::from([MI]));
        let too_early_expr = format!("^ {ICD10_MAP} {{{{ M effectiveTime < \"20200101\" }}}}");
        assert_eq!(eval(&too_early_expr, &store), HashSet::new());
    }

    /// Every filter in one `{{ M ... }}` block must be satisfied by the
    /// **same** member row (spec/10 rule 18, mirroring `{{ D }}`'s rule
    /// 14): a component with two separate rows, each matching only one
    /// filter, must not match the conjoined block.
    #[test]
    fn member_filter_conjoins_filters_against_the_same_row() {
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: module_a, old effectiveTime.
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000044").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20100101),
                active: true,
                module_id: module_a,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        // Row 2: module_b, new effectiveTime — different member UUID, same
        // (refset, component) pair (e.g. a map with more than one row).
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000045").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20210101),
                active: true,
                module_id: module_b,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        let store = b.build();

        // No single row has both module_a AND a post-2020 effectiveTime.
        let mismatched = format!(
            "^ {ICD10_MAP} {{{{ M moduleId = {module_a}, effectiveTime >= \"20200101\" }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        // Row 2 alone satisfies both.
        let matched = format!(
            "^ {ICD10_MAP} {{{{ M moduleId = {module_b}, effectiveTime >= \"20200101\" }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));

        // Chained blocks narrow the same rows, after `^` and after `^R`.
        for (start, found) in [
            (format!("^ {ICD10_MAP}"), MI),
            (format!("^R {MI}"), ICD10_MAP),
        ] {
            for (module, expected) in [
                (module_a, HashSet::new()),
                (module_b, HashSet::from([found])),
            ] {
                let chained = format!(
                    "{start} {{{{ M moduleId = {module} }}}} \
                     {{{{ M effectiveTime >= \"20200101\" }}}}"
                );
                assert_eq!(eval(&chained, &store), expected, "{chained}");
            }
        }
    }

    /// A constraint operator before `^` applies *after* the member filter
    /// (rule 16, extended by rule 18): filtering happens on the raw
    /// members first, then the hierarchy operator unions over the
    /// filtered result — never the other way around.
    #[test]
    fn a_member_without_a_concept_row_is_still_a_node() {
        // spec/10-ecl-set-operators.md, "Ids without a concept row".
        let absent = SctId::compose(4300, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concepts([concept(ROOT), concept(MI)]);
        b.add_relationship(is_a(1, MI, absent));
        b.add_relationship(is_a(2, absent, ROOT));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(9002),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: absent,
            },
        });
        let store = b.build();
        let members = format!("^ {ICD10_MAP}");
        assert_eq!(eval(&members, &store), HashSet::from([absent]));
        for op in ["<", "<<", "<!", "<<!"] {
            let through_set = eval(&format!("{op} {members}"), &store);
            assert_eq!(through_set, HashSet::from([MI]), "{op}");
            assert!(eval(&format!("{op} {absent}"), &store).is_empty(), "{op}");
        }
    }

    #[test]
    fn hierarchy_prefix_applies_after_the_member_filter() {
        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));
        b.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000046",
            20190731,
            true,
            ICD10_MAP,
            DISEASE,
        ));
        let store = b.build();

        // `^ ICD10_MAP {{ M active = true }}` = { DISEASE }; `<<` over
        // that is DISEASE plus its descendants, never touching FINDING or
        // ROOT (which would appear if `<<` had wrongly applied first).
        let expr = format!("<< ^ {ICD10_MAP} {{{{ M active = true }}}}");
        assert_eq!(eval(&expr, &store), HashSet::from([DISEASE, MI]));
    }

    /// A store for the `memberOf` forms of spec/10 rule 16.
    ///
    /// ```text
    /// ROOT - FINDING - DISEASE - MI          (the IS-A chain)
    /// refset_parent - refset_a, refset_b     (refsets in a hierarchy)
    /// refset_a: { FINDING }
    /// refset_b: { DISEASE }
    /// ```
    ///
    /// Returns `(store, refset_parent, refset_a, refset_b)`.
    fn member_of_store() -> (SnapshotStore, SctId, SctId, SctId) {
        let id = |item: u64| SctId::compose(item, ComponentType::Concept, None).unwrap();
        let (refset_parent, refset_a, refset_b) = (id(9300), id(9301), id(9302));

        let mut b = SnapshotStore::builder();
        for c in [
            ROOT,
            FINDING,
            DISEASE,
            MI,
            refset_parent,
            refset_a,
            refset_b,
        ] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));
        b.add_relationship(is_a(4, refset_a, refset_parent));
        b.add_relationship(is_a(5, refset_b, refset_parent));

        let mut member = |item: u32, refset_id: SctId, component_id: SctId| {
            b.add_simple_member(SimpleRefsetMember {
                core: RefsetMemberCore {
                    id: MemberId::parse(&format!("80000000-0000-4000-8000-0000000000{item:02}"))
                        .unwrap(),
                    effective_time: EffectiveTime::new_unchecked(20190731),
                    active: true,
                    module_id: constants::CORE_MODULE,
                    refset_id,
                    referenced_component_id: component_id,
                },
            });
        };
        member(41, refset_a, FINDING);
        member(42, refset_b, DISEASE);

        (b.build(), refset_parent, refset_a, refset_b)
    }

    /// [`member_of_store`] plus a Language refset member, so the
    /// concept-only scope of `^R` has something to exclude.
    fn member_of_store_with_a_language_refset() -> (SnapshotStore, SctId, SctId, SctId) {
        let (_, refset_parent, refset_a, refset_b) = member_of_store();
        let mut b = SnapshotStore::builder();
        for c in [
            ROOT,
            FINDING,
            DISEASE,
            MI,
            refset_parent,
            refset_a,
            refset_b,
        ] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));
        b.add_relationship(is_a(4, refset_a, refset_parent));
        b.add_relationship(is_a(5, refset_b, refset_parent));
        let mut simple = |item: u32, refset_id: SctId, component_id: SctId| {
            b.add_simple_member(SimpleRefsetMember {
                core: RefsetMemberCore {
                    id: MemberId::parse(&format!("80000000-0000-4000-8000-0000000000{item:02}"))
                        .unwrap(),
                    effective_time: EffectiveTime::new_unchecked(20190731),
                    active: true,
                    module_id: constants::CORE_MODULE,
                    refset_id,
                    referenced_component_id: component_id,
                },
            });
        };
        simple(51, refset_a, FINDING);
        simple(52, refset_b, DISEASE);

        let description_id = SctId::compose(2002, ComponentType::Description, None).unwrap();
        b.add_description(Description {
            id: description_id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id: MI,
            language_code: "en".to_string(),
            type_id: constants::FULLY_SPECIFIED_NAME,
            term: "Myocardial infarction (disorder)".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        b.add_language_member(LanguageRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000053").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: constants::US_ENGLISH_LANGUAGE_REFSET,
                referenced_component_id: description_id,
            },
            acceptability_id: constants::PREFERRED,
        });
        (b.build(), refset_parent, refset_a, refset_b)
    }

    /// `^ *` — "all concepts that are referenced by any reference set in
    /// the substrate" (spec/10 rule 16).
    #[test]
    fn member_of_wildcard_unions_every_refset() {
        let (store, ..) = member_of_store();
        assert_eq!(eval("^ *", &store), HashSet::from([FINDING, DISEASE]));
    }

    /// `< ^ X` applies the operator to each member and unions — it is not
    /// "the members of the descendants of X" (spec/10 rule 16).
    #[test]
    fn a_hierarchy_prefix_applies_to_the_member_set() {
        let (store, _, refset_a, _) = member_of_store();
        assert_eq!(
            eval(&format!("^ {refset_a}"), &store),
            HashSet::from([FINDING])
        );
        assert_eq!(
            eval(&format!("< ^ {refset_a}"), &store),
            HashSet::from([DISEASE, MI])
        );
        assert_eq!(
            eval(&format!("<< ^ {refset_a}"), &store),
            HashSet::from([FINDING, DISEASE, MI])
        );
        assert_eq!(
            eval(&format!("> ^ {refset_a}"), &store),
            HashSet::from([ROOT])
        );
    }

    /// The other reading is spelled with parentheses, and the two must
    /// not be confusable: `^ ( < X )` is the memberOf of a *set of
    /// refsets*, `< ^ X` is the descendants of one refset's members.
    #[test]
    fn member_of_a_computed_refset_set_differs_from_a_prefixed_member_of() {
        let (store, refset_parent, refset_a, _) = member_of_store();
        // The union of refset_a's and refset_b's members.
        assert_eq!(
            eval(&format!("^ (< {refset_parent})"), &store),
            HashSet::from([FINDING, DISEASE])
        );
        assert_ne!(
            eval(&format!("^ (< {refset_parent})"), &store),
            eval(&format!("< ^ {refset_a}"), &store)
        );
    }

    /// A literal refset id is a key into the membership index, not a
    /// concept that must exist — see [`RefsetOperand`]. A store built
    /// from refset files alone still answers `^ X`.
    #[test]
    fn a_literal_refset_id_need_not_be_a_concept_in_the_store() {
        let refset = SctId::compose(9310, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000043").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset,
                referenced_component_id: MI,
            },
        });
        let store = b.build();
        assert_eq!(eval(&format!("^ {refset}"), &store), HashSet::from([MI]));
        // The computed form does resolve concepts, so it finds nothing
        // here — the distinction the AST keeps.
        assert_eq!(eval(&format!("^ ({refset})"), &store), HashSet::new());
    }

    /// `^R X` (spec/10 rule 17) is the exact inverse of `^`: the refsets
    /// with an active member referencing X.
    #[test]
    fn refset_containing_any_inverts_member_of() {
        let (store, _, refset_a, refset_b) = member_of_store();
        assert_eq!(
            eval(&format!("^R {FINDING}"), &store),
            HashSet::from([refset_a])
        );
        assert_eq!(
            eval(&format!("^R {DISEASE}"), &store),
            HashSet::from([refset_b])
        );
        // A concept in no refset, and a refset id itself (which is not a
        // *member* of anything here).
        assert_eq!(eval(&format!("^R {MI}"), &store), HashSet::new());
        assert_eq!(eval(&format!("^R {refset_a}"), &store), HashSet::new());
    }

    /// "the set of reference sets that contain **at least one** of the
    /// given concepts" — so a set operand unions, it does not intersect.
    #[test]
    fn refset_containing_any_unions_over_the_operand() {
        let (store, _, refset_a, refset_b) = member_of_store();
        assert_eq!(
            eval(&format!("^R ({FINDING} OR {DISEASE})"), &store),
            HashSet::from([refset_a, refset_b])
        );
        // `<< FINDING` covers FINDING, DISEASE and MI; only the first two
        // are members of anything.
        assert_eq!(
            eval(&format!("^R (<< {FINDING})"), &store),
            HashSet::from([refset_a, refset_b])
        );
    }

    /// `^R *` is every refset with at least one *concept* member — the
    /// scope rule 17 restricts the operator to. The Language refset in
    /// this store references a description, so it must not appear.
    #[test]
    fn refset_containing_any_wildcard_excludes_description_only_refsets() {
        let (store, _, refset_a, refset_b) = member_of_store_with_a_language_refset();
        assert_eq!(eval("^R *", &store), HashSet::from([refset_a, refset_b]));
        // ...while `^ *`, which has no such restriction, does include the
        // description it references.
        assert!(eval("^ *", &store).len() > eval("^R *", &store).len());
    }

    /// `^ ^R X` round-trips: the members of the refsets containing X
    /// include X itself.
    #[test]
    fn member_of_refset_containing_any_includes_the_original_concept() {
        let (store, ..) = member_of_store();
        assert!(eval(&format!("^ (^R {FINDING})"), &store).contains(&FINDING));
    }

    /// The `^R` analogue of `member_filter_active_false_reaches_an_
    /// inactive_only_membership`: `^R X` alone can never surface a refset
    /// whose only membership referencing X is inactive
    /// (`refsets_containing` is active-only), but `{{ M active = false }}`
    /// must, since that is the whole reason `member_refsets` exists.
    #[test]
    fn refset_containing_filter_active_false_reaches_an_inactive_only_membership() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000060",
            20200131,
            false,
            ICD10_MAP,
            MI,
        ));
        let store = b.build();

        let expr = format!("^R {MI} {{{{ M active = false }}}}");
        assert_eq!(eval(&format!("^R {MI}"), &store), HashSet::new());
        assert_eq!(eval(&expr, &store), HashSet::from([ICD10_MAP]));
    }

    /// Without an explicit `active` filter, `{{ M }}` after `^R` stays
    /// active-only by default, same as after `^`.
    #[test]
    fn refset_containing_filter_without_active_stays_active_only_by_default() {
        let other_module = SctId::new_unchecked(900000000000012004); // model module
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(other_module));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000061").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20200131),
                active: false,
                module_id: other_module,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        let store = b.build();

        let expr = format!("^R {MI} {{{{ M moduleId = {other_module} }}}}");
        // The only row referencing MI is inactive: excluded by the
        // implicit default even though its moduleId matches.
        assert_eq!(eval(&expr, &store), HashSet::new());
    }

    /// `moduleId`/`effectiveTime` compare the *member row's* own columns
    /// — the row in the refset that references the operand concept, not
    /// the concept's own row or the refset concept's own row.
    #[test]
    fn refset_containing_filter_module_and_effective_time_use_the_rows_own_columns() {
        let member_module = SctId::new_unchecked(900000000000012004); // model module
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(member_module));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000062").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20210701),
                active: true,
                module_id: member_module,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        let store = b.build();

        let module_expr = format!("^R {MI} {{{{ M moduleId = {member_module} }}}}");
        assert_eq!(eval(&module_expr, &store), HashSet::from([ICD10_MAP]));
        let wrong_module_expr = format!("^R {MI} {{{{ M moduleId = {MI} }}}}");
        assert_eq!(eval(&wrong_module_expr, &store), HashSet::new());

        let time_expr = format!("^R {MI} {{{{ M effectiveTime >= \"20200101\" }}}}");
        assert_eq!(eval(&time_expr, &store), HashSet::from([ICD10_MAP]));
        let too_early_expr = format!("^R {MI} {{{{ M effectiveTime < \"20200101\" }}}}");
        assert_eq!(eval(&too_early_expr, &store), HashSet::new());
    }

    /// Every filter in one block must be satisfied by the **same** row —
    /// two rows each matching one filter must not satisfy the block.
    #[test]
    fn refset_containing_filter_conjoins_filters_against_the_same_row() {
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000063").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20100101),
                active: true,
                module_id: module_a,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000064").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20210101),
                active: true,
                module_id: module_b,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
        });
        let store = b.build();

        let mismatched =
            format!("^R {MI} {{{{ M moduleId = {module_a}, effectiveTime >= \"20200101\" }}}}");
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched =
            format!("^R {MI} {{{{ M moduleId = {module_b}, effectiveTime >= \"20200101\" }}}}");
        assert_eq!(eval(&matched, &store), HashSet::from([ICD10_MAP]));
    }

    /// A constraint operator before `^R` applies *after* the member
    /// filter (rule 16/17, extended by rule 18): the filter runs on the
    /// raw `^R` result first, then the hierarchy operator unions over
    /// the filtered set.
    #[test]
    fn hierarchy_prefix_applies_after_the_refset_containing_filter() {
        let (store, refset_parent, refset_a, refset_b) = member_of_store();
        // refset_a/refset_b are IS-A children of refset_parent; refset_a
        // has FINDING as a member, refset_b has DISEASE. `^R FINDING` =
        // {refset_a}; `{{ M active = true }}` is a no-op filter here (the
        // membership is already active), so the result must be
        // unaffected by adding it. `<<` then applies to {refset_a} —
        // which has no children of its own, so the result is still just
        // {refset_a} — never to refset_parent or refset_b, which would
        // only appear if `<<` had wrongly applied to the *operand*
        // (FINDING) or before the filter ran.
        let expr = format!("^R {FINDING} {{{{ M active = true }}}}");
        assert_eq!(eval(&expr, &store), HashSet::from([refset_a]));
        let with_prefix = format!("<< (^R {FINDING} {{{{ M active = true }}}})");
        assert_eq!(eval(&with_prefix, &store), HashSet::from([refset_a]));
        assert!(!eval(&with_prefix, &store).contains(&refset_parent));
        assert!(!eval(&with_prefix, &store).contains(&refset_b));
    }

    /// `^R * {{ M ... }}` with an explicit `active` filter exercises the
    /// widest, least-indexed path (`all_member_concepts` /
    /// `member_refsets`, no single operand concept to key off).
    #[test]
    fn refset_containing_filter_wildcard_with_active_filter() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000065",
            20200131,
            false,
            ICD10_MAP,
            MI,
        ));
        let store = b.build();

        // `^R *` alone: the membership is inactive, so nothing shows up.
        assert_eq!(eval("^R *", &store), HashSet::new());
        // With `active = false` stated, the wildcard path must still find
        // it via `all_member_concepts`/`member_refsets`, not just the
        // single-id path already covered above.
        let expr = "^R * {{ M active = false }}";
        assert_eq!(eval(expr, &store), HashSet::from([ICD10_MAP]));
    }

    #[test]
    fn refset_containing_filter_supports_default_active_wildcard_and_expression_operands() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(constants::CORE_MODULE));
        b.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000066",
            20200131,
            true,
            ICD10_MAP,
            MI,
        ));
        let other_refset = SctId::compose(10080, ComponentType::Concept, None).unwrap();
        let other_module = SctId::compose(10081, ComponentType::Concept, None).unwrap();
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000067").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20200131),
                active: true,
                module_id: other_module,
                refset_id: other_refset,
                referenced_component_id: MI,
            },
        });
        let store = b.build();
        let module = constants::CORE_MODULE;

        assert_eq!(
            eval(&format!("^R * {{{{ M moduleId = {module} }}}}"), &store),
            HashSet::from([ICD10_MAP])
        );
        assert_eq!(
            eval(
                &format!("^R ({MI} OR {MI}) {{{{ M active = true }}}}"),
                &store
            ),
            HashSet::from([ICD10_MAP, other_refset])
        );
    }

    fn extended_map_member(
        uuid: &str,
        time: u32,
        active: bool,
        refset_id: SctId,
        component_id: SctId,
        map_target: &str,
    ) -> ExtendedMapRefsetMember {
        ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse(uuid).unwrap(),
                effective_time: EffectiveTime::new_unchecked(time),
                active,
                module_id: constants::CORE_MODULE,
                refset_id,
                referenced_component_id: component_id,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: map_target.to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        }
    }

    /// The canonical `memberFieldFilter` example (spec/10-ecl-member-filters.md,
    /// the docs.snomed.org guide's own): `mapTarget` on an ExtendedMap
    /// row. Also proves `{{ M }}` after `^R` reaches it, via the same
    /// shared `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_map_target_matches_extended_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(extended_map_member(
            "80000000-0000-4000-8000-000000000080",
            20190731,
            true,
            ICD10_MAP,
            MI,
            "I21.9",
        ));
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapTarget = \"22.9\" }}", &store),
            HashSet::new(),
            "the search term doesn't match this row's mapTarget"
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapTarget = \"I21.9\" }}", &store),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M mapTarget = \"I21.9\" }}}}"),
                &store
            ),
            HashSet::from([ICD10_MAP])
        );
    }

    /// `mapTarget` uses `match:` semantics by default — word-prefix, not
    /// substring — the same search-term infrastructure `{{ D term }}`
    /// already has, reused rather than reimplemented.
    #[test]
    fn member_filter_map_target_search_types() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(extended_map_member(
            "80000000-0000-4000-8000-000000000081",
            20190731,
            true,
            ICD10_MAP,
            MI,
            "Heart attack",
        ));
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapTarget = \"att heart\" }}", &store),
            HashSet::from([MI]),
            "match: is word-prefix, order-independent"
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapTarget = \"eart\" }}", &store),
            HashSet::new(),
            "match: is not a substring search"
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapTarget = wild:\"Heart*\" }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                "^ 447562003 {{ M mapTarget = exact:\"heart attack\" }}",
                &store
            ),
            HashSet::new(),
            "exact: is case-sensitive"
        );
    }

    /// `mapTarget` exists on both `SimpleMap` and `ExtendedMap` — a row
    /// on either type must be reachable.
    #[test]
    fn member_filter_map_target_matches_simple_map_rows_too() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000082").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_target: "I21.9".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapTarget = \"I21.9\" }}", &store),
            HashSet::from([MI])
        );
    }

    /// The whole reason `mapTarget` needed a store change: a row whose
    /// only membership is inactive is invisible to plain `^`, but
    /// reachable once the block states `active = false` — the same
    /// motivating case the shared-column `{{ M }}` work established,
    /// now for a typed field.
    #[test]
    fn member_filter_map_target_active_false_reaches_an_inactive_only_row() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(extended_map_member(
            "80000000-0000-4000-8000-000000000083",
            20200131,
            false,
            ICD10_MAP,
            MI,
            "I21.9",
        ));
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapTarget = \"I21.9\" }}", &store),
            HashSet::new(),
            "active-only by default"
        );
        assert_eq!(
            eval(
                "^ 447562003 {{ M active = false, mapTarget = \"I21.9\" }}",
                &store
            ),
            HashSet::from([MI])
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `mapTarget`: two separate rows, each
    /// satisfying only one filter, must not satisfy the block together.
    #[test]
    fn member_filter_map_target_conjoins_with_shared_columns_on_the_same_row() {
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right module, wrong mapTarget.
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000084").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "R99".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        // Row 2: right mapTarget, wrong module.
        b.add_extended_map_member(extended_map_member(
            "80000000-0000-4000-8000-000000000085",
            20190731,
            true,
            ICD10_MAP,
            MI,
            "I21.9",
        ));
        let store = b.build();

        let mismatched =
            format!("^ {ICD10_MAP} {{{{ M moduleId = {module_a}, mapTarget = \"I21.9\" }}}}");
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched =
            format!("^ {ICD10_MAP} {{{{ M moduleId = {module_b}, mapTarget = \"I21.9\" }}}}");
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `correlationId` — the second `memberFieldFilter` column, and the
    /// first to use the "concept reference" grammar shape rather than
    /// `mapTarget`'s string search. `ExtendedMapRefsetMember`-only, so
    /// this also proves the type-erased `moduleId (=|!=)
    /// subExpressionConstraint` value form works unchanged when reused
    /// for a refset-type-specific column. Also proves `{{ M }}` after
    /// `^R` reaches it, via the same shared `member_row_matches` the `^`
    /// path uses.
    #[test]
    fn member_filter_correlation_id_matches_extended_map_rows() {
        let exact_match = SctId::compose(1000, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(1001, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000086").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: exact_match,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ 447562003 {{{{ M correlationId = {broad_to_narrow} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own correlationId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ 447562003 {{{{ M correlationId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M correlationId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([ICD10_MAP])
        );
    }

    /// `SimpleMapRefsetMember` has no `correlationId` column at all — a
    /// membership that exists only there must never match, the same
    /// "column absent on this row source" case `mapTarget` has for every
    /// non-map type, one level narrower (within the map types themselves).
    #[test]
    fn member_filter_correlation_id_never_matches_simple_map_rows() {
        let exact_match = SctId::compose(1002, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000087").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_target: "I21.9".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ 447562003 {{{{ M correlationId = {exact_match} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) across two
    /// `memberFieldFilter` kinds together, not just a field filter and a
    /// shared-column one: two rows, each satisfying only one of
    /// `mapTarget`/`correlationId`, must not satisfy a block naming both.
    #[test]
    fn member_filter_correlation_id_conjoins_with_map_target_on_the_same_row() {
        let exact_match = SctId::compose(1003, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(1004, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        // Row 1: right mapTarget, wrong correlationId.
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000088").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: broad_to_narrow,
            map_category_id: constants::CORE_MODULE,
        });
        // Row 2: right correlationId, wrong mapTarget.
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000089").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "R99".to_string(),
            correlation_id: exact_match,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        let mismatched = format!(
            "^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", correlationId = {exact_match} }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched =
            format!("^ {ICD10_MAP} {{{{ M mapTarget = \"R99\", correlationId = {exact_match} }}}}");
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `mapGroup` — the third `memberFieldFilter` column, and the first
    /// to use the numeric grammar shape. `ExtendedMapRefsetMember`-only,
    /// so this also proves `numeric_matches` (already exercised by
    /// `eclAttribute`'s own numeric concrete value comparisons) works
    /// unchanged when reused for a refset-type-specific column. Also
    /// proves `{{ M }}` after `^R` reaches it, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_map_group_matches_extended_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-00000000008a").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 2,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapGroup = #1 }}", &store),
            HashSet::new(),
            "the row's own mapGroup doesn't match"
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapGroup = #2 }}", &store),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M mapGroup = #2 }}}}"), &store),
            HashSet::from([ICD10_MAP])
        );
    }

    /// Every `numericComparisonOperator` symbol, not just `=` — proving
    /// `parse_numeric_field_filter` accepts the full six-symbol set
    /// `memberFieldFilter`'s numeric shape grants, unlike
    /// `eclAttribute`'s split parse.
    #[test]
    fn member_filter_map_group_comparison_operators() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-00000000008b").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 2,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapGroup != #1 }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapGroup > #1 }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapGroup <= #2 }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapGroup < #2 }}", &store),
            HashSet::new()
        );
    }

    /// `SimpleMapRefsetMember` has no `mapGroup` column at all — a
    /// membership that exists only there must never match, the same
    /// "column absent on this row source" case `correlationId` has.
    #[test]
    fn member_filter_map_group_never_matches_simple_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-00000000008c").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_target: "I21.9".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapGroup = #1 }}", &store),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) across three
    /// `memberFieldFilter` kinds together: a row satisfying `mapTarget`
    /// and `correlationId` but not `mapGroup` must not satisfy a block
    /// naming all three.
    #[test]
    fn member_filter_map_group_conjoins_with_other_field_filters_on_the_same_row() {
        let exact_match = SctId::compose(1005, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-00000000008d").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: exact_match,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        let mismatched = format!(
            "^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", correlationId = {exact_match}, mapGroup = #2 }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", correlationId = {exact_match}, mapGroup = #1 }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `mapPriority` — the fourth `memberFieldFilter` column, and the
    /// second to use the numeric shape (the same one `mapGroup` uses, on
    /// a different RF2 column). `ExtendedMapRefsetMember`-only. Also
    /// proves `{{ M }}` after `^R` reaches it, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_map_priority_matches_extended_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-00000000008e").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 3,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapPriority = #1 }}", &store),
            HashSet::new(),
            "the row's own mapPriority doesn't match"
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapPriority = #3 }}", &store),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M mapPriority = #3 }}}}"), &store),
            HashSet::from([ICD10_MAP])
        );
    }

    /// `SimpleMapRefsetMember` has no `mapPriority` column at all — a
    /// membership that exists only there must never match, the same
    /// "column absent on this row source" case `mapGroup` has.
    #[test]
    fn member_filter_map_priority_never_matches_simple_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-00000000008f").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_target: "I21.9".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapPriority = #1 }}", &store),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) across two numeric-shaped
    /// `memberFieldFilter` kinds together: a row satisfying `mapGroup` but
    /// not `mapPriority` must not satisfy a block naming both.
    #[test]
    fn member_filter_map_priority_conjoins_with_map_group_on_the_same_row() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000090").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 2,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        let mismatched = format!("^ {ICD10_MAP} {{{{ M mapGroup = #1, mapPriority = #1 }}}}");
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!("^ {ICD10_MAP} {{{{ M mapGroup = #1, mapPriority = #2 }}}}");
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `mapRule` — the fifth `memberFieldFilter` column, and the second
    /// to use the string-search shape (the same one `mapTarget` uses, on
    /// a different RF2 column). `ExtendedMapRefsetMember`-only. Also
    /// proves `{{ M }}` after `^R` reaches it, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_map_rule_matches_extended_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000091").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: "TRUE".to_string(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapRule = \"OTHERWISE\" }}", &store),
            HashSet::new(),
            "the row's own mapRule doesn't match"
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapRule = \"TRUE\" }}", &store),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M mapRule = \"TRUE\" }}}}"), &store),
            HashSet::from([ICD10_MAP])
        );
    }

    /// `SimpleMapRefsetMember` has no `mapRule` column at all — a
    /// membership that exists only there must never match, the same
    /// "column absent on this row source" case `mapTarget`'s
    /// `ExtendedMap`-only siblings have.
    #[test]
    fn member_filter_map_rule_never_matches_simple_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000092").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_target: "I21.9".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapRule = \"TRUE\" }}", &store),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) across two string-shaped
    /// `memberFieldFilter` kinds together: a row satisfying `mapTarget`
    /// but not `mapRule` must not satisfy a block naming both.
    #[test]
    fn member_filter_map_rule_conjoins_with_map_target_on_the_same_row() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000093").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: "TRUE".to_string(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        let mismatched =
            format!("^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", mapRule = \"OTHERWISE\" }}}}");
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched =
            format!("^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", mapRule = \"TRUE\" }}}}");
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `mapAdvice` — the sixth `memberFieldFilter` column, and the third
    /// to use the string-search shape (the same one `mapTarget`/`mapRule`
    /// use, on a different RF2 column). `ExtendedMapRefsetMember`-only.
    /// Also proves `{{ M }}` after `^R` reaches it, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_map_advice_matches_extended_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000094").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: "ALWAYS I21.9".to_string(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapAdvice = \"NEVER\" }}", &store),
            HashSet::new(),
            "the row's own mapAdvice doesn't match"
        );
        assert_eq!(
            eval("^ 447562003 {{ M mapAdvice = \"ALWAYS\" }}", &store),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M mapAdvice = \"ALWAYS\" }}}}"),
                &store
            ),
            HashSet::from([ICD10_MAP])
        );
    }

    /// `SimpleMapRefsetMember` has no `mapAdvice` column at all — a
    /// membership that exists only there must never match, the same
    /// "column absent on this row source" case `mapRule` has.
    #[test]
    fn member_filter_map_advice_never_matches_simple_map_rows() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000095").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_target: "I21.9".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval("^ 447562003 {{ M mapAdvice = \"ALWAYS\" }}", &store),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) across two string-shaped
    /// `memberFieldFilter` kinds together: a row satisfying `mapTarget`
    /// but not `mapAdvice` must not satisfy a block naming both.
    #[test]
    fn member_filter_map_advice_conjoins_with_map_target_on_the_same_row() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000096").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: "ALWAYS I21.9".to_string(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        let mismatched =
            format!("^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", mapAdvice = \"NEVER\" }}}}");
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched =
            format!("^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", mapAdvice = \"ALWAYS\" }}}}");
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `mapCategoryId` — the seventh and last `memberFieldFilter` column,
    /// completing `ExtendedMapRefsetMember`'s column coverage. Reuses
    /// `correlationId`'s exact concept-reference shape (the same one
    /// `moduleId` uses, on a different RF2 column). `ExtendedMapRefsetMember`
    /// -only. Also proves `{{ M }}` after `^R` reaches it, via the same
    /// shared `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_map_category_id_matches_extended_map_rows() {
        let exact_match = SctId::compose(1005, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(1006, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000097").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ 447562003 {{{{ M mapCategoryId = {broad_to_narrow} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own mapCategoryId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ 447562003 {{{{ M mapCategoryId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M mapCategoryId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([ICD10_MAP])
        );
    }

    /// `SimpleMapRefsetMember` has no `mapCategoryId` column at all — a
    /// membership that exists only there must never match, the same
    /// "column absent on this row source" case `correlationId` has.
    #[test]
    fn member_filter_map_category_id_never_matches_simple_map_rows() {
        let exact_match = SctId::compose(1007, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000098").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_target: "I21.9".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ 447562003 {{{{ M mapCategoryId = {exact_match} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) across two
    /// `memberFieldFilter` kinds together: a row satisfying `mapTarget`
    /// but not `mapCategoryId` must not satisfy a block naming both.
    #[test]
    fn member_filter_map_category_id_conjoins_with_map_target_on_the_same_row() {
        let exact_match = SctId::compose(1008, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(1009, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000099").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ICD10_MAP,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: exact_match,
        });
        let store = b.build();

        let mismatched = format!(
            "^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", mapCategoryId = {broad_to_narrow} }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {ICD10_MAP} {{{{ M mapTarget = \"I21.9\", mapCategoryId = {exact_match} }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `targetComponentId` — the first `memberFieldFilter` column outside
    /// the two map types: `AssociationRefsetMember`'s own
    /// `targetComponentId` column, reusing `correlationId`/
    /// `mapCategoryId`'s exact concept-reference shape. Tested against a
    /// third typed row set (`association_member_rows`), never
    /// `simple_map_member_rows`/`extended_map_member_rows`. Also proves
    /// `{{ M }}` after `^R` reaches it, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_target_component_id_matches_association_rows() {
        let same_as = SctId::compose(9600, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9601, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(9602, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000100").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {same_as} {{{{ M targetComponentId = {broad_to_narrow} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own targetComponentId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {same_as} {{{{ M targetComponentId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M targetComponentId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([same_as])
        );
    }

    /// `ExtendedMapRefsetMember`/`SimpleMapRefsetMember` have no
    /// `targetComponentId` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_target_component_id_never_matches_map_rows() {
        let exact_match = SctId::compose(9603, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_extended_map_member(extended_map_member(
            "80000000-0000-4000-8000-000000000101",
            20190731,
            true,
            ICD10_MAP,
            MI,
            "I21.9",
        ));
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ 447562003 {{{{ M targetComponentId = {exact_match} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `targetComponentId`: two separate rows,
    /// each satisfying only one filter, must not satisfy the block
    /// together.
    #[test]
    fn member_filter_target_component_id_conjoins_with_module_id_on_the_same_row() {
        let same_as = SctId::compose(9604, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9605, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right targetComponentId, wrong module.
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000102").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        // Row 2: right module, wrong targetComponentId.
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000103").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: SctId::compose(9606, ComponentType::Concept, None).unwrap(),
        });
        let store = b.build();

        let mismatched = format!(
            "^ {same_as} {{{{ M moduleId = {module_b}, targetComponentId = {exact_match} }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {same_as} {{{{ M moduleId = {module_a}, targetComponentId = {exact_match} }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `valueId` — the second `memberFieldFilter` column outside the two
    /// map types: `AttributeValueRefsetMember`'s own `valueId` column,
    /// reusing `correlationId`/`mapCategoryId`/`targetComponentId`'s
    /// exact concept-reference shape. Tested against a fourth typed row
    /// set (`attribute_value_member_rows`), never
    /// `simple_map_member_rows`/`extended_map_member_rows`/
    /// `association_member_rows`. Also proves `{{ M }}` after `^R`
    /// reaches it, via the same shared `member_row_matches` the `^`
    /// path uses.
    #[test]
    fn member_filter_value_id_matches_attribute_value_rows() {
        let concept_inactive = SctId::compose(9700, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9701, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(9702, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_attribute_value_member(AttributeValueRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000104").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: concept_inactive,
                referenced_component_id: MI,
            },
            value_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {concept_inactive} {{{{ M valueId = {broad_to_narrow} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own valueId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {concept_inactive} {{{{ M valueId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M valueId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([concept_inactive])
        );
    }

    /// `AssociationRefsetMember`/`SimpleMapRefsetMember`/
    /// `ExtendedMapRefsetMember` have no `valueId` column — a membership
    /// that exists only there must never match, the same "column absent
    /// on this row source" case every other field filter has for the
    /// row types it doesn't apply to.
    #[test]
    fn member_filter_value_id_never_matches_association_rows() {
        let same_as = SctId::compose(9703, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9704, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000105").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {same_as} {{{{ M valueId = {exact_match} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `valueId`: two separate rows, each
    /// satisfying only one filter, must not satisfy the block together.
    #[test]
    fn member_filter_value_id_conjoins_with_module_id_on_the_same_row() {
        let concept_inactive = SctId::compose(9705, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9706, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right valueId, wrong module.
        b.add_attribute_value_member(AttributeValueRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000106").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: concept_inactive,
                referenced_component_id: MI,
            },
            value_id: exact_match,
        });
        // Row 2: right module, wrong valueId.
        b.add_attribute_value_member(AttributeValueRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000107").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: concept_inactive,
                referenced_component_id: MI,
            },
            value_id: SctId::compose(9707, ComponentType::Concept, None).unwrap(),
        });
        let store = b.build();

        let mismatched = format!(
            "^ {concept_inactive} {{{{ M moduleId = {module_b}, valueId = {exact_match} }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {concept_inactive} {{{{ M moduleId = {module_a}, valueId = {exact_match} }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `owlExpression` — the third `memberFieldFilter` column outside
    /// the two map types, and the first of the three to use the
    /// string-search shape (`targetComponentId`/`valueId` used the
    /// concept-reference shape): `OwlExpressionRefsetMember`'s own
    /// `owlExpression` column, reusing `mapTarget`/`mapRule`/
    /// `mapAdvice`'s exact `TermFilter`/`term_matches` machinery.
    /// Tested against a fifth typed row set
    /// (`owl_expression_member_rows`). Also proves `{{ M }}` after `^R`
    /// reaches it, via the same shared `member_row_matches` the `^`
    /// path uses.
    #[test]
    fn member_filter_owl_expression_matches_owl_expression_rows() {
        let owl_axiom = SctId::compose(9800, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_owl_expression_member(OwlExpressionRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000108").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: owl_axiom,
                referenced_component_id: MI,
            },
            owl_expression: "SubClassOf(:22298006 :64572001)".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {owl_axiom} {{{{ M owlExpression = \"EquivalentClasses\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own owlExpression doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {owl_axiom} {{{{ M owlExpression = \"SubClassOf\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M owlExpression = \"SubClassOf\" }}}}"),
                &store
            ),
            HashSet::from([owl_axiom])
        );
    }

    /// `AssociationRefsetMember`/`AttributeValueRefsetMember`/
    /// `SimpleMapRefsetMember`/`ExtendedMapRefsetMember` have no
    /// `owlExpression` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_owl_expression_never_matches_attribute_value_rows() {
        let concept_inactive = SctId::compose(9801, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_attribute_value_member(AttributeValueRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000109").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: concept_inactive,
                referenced_component_id: MI,
            },
            value_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {concept_inactive} {{{{ M owlExpression = \"SubClassOf\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `owlExpression`: two separate rows,
    /// each satisfying only one filter, must not satisfy the block
    /// together.
    #[test]
    fn member_filter_owl_expression_conjoins_with_module_id_on_the_same_row() {
        let owl_axiom = SctId::compose(9802, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right owlExpression, wrong module.
        b.add_owl_expression_member(OwlExpressionRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000110").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: owl_axiom,
                referenced_component_id: MI,
            },
            owl_expression: "SubClassOf(:22298006 :64572001)".to_string(),
        });
        // Row 2: right module, wrong owlExpression.
        b.add_owl_expression_member(OwlExpressionRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000111").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: owl_axiom,
                referenced_component_id: MI,
            },
            owl_expression: "EquivalentClasses(:22298006 :404684003)".to_string(),
        });
        let store = b.build();

        let mismatched = format!(
            "^ {owl_axiom} {{{{ M moduleId = {module_b}, owlExpression = \"SubClassOf\" }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {owl_axiom} {{{{ M moduleId = {module_a}, owlExpression = \"SubClassOf\" }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `order` — the fourth `memberFieldFilter` column outside the two
    /// map types, and the first of those four on the numeric shape
    /// (`targetComponentId`/`valueId` used concept-reference,
    /// `owlExpression` used string-search): `OrderedComponentRefsetMember`'s
    /// own `order` column, reusing `mapGroup`/`mapPriority`'s exact
    /// `NumericFieldFilter`/`numeric_matches` machinery — the
    /// comparison-operator correctness itself is already proven by
    /// `mapGroup`'s own dedicated test, so this doesn't repeat it.
    /// Tested against a sixth typed row set
    /// (`ordered_component_member_rows`). Also proves `{{ M }}` after
    /// `^R` reaches it, via the same shared `member_row_matches` the
    /// `^` path uses.
    #[test]
    fn member_filter_order_matches_ordered_component_rows() {
        let description_order = SctId::compose(9900, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_ordered_component_member(OrderedComponentRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000112").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_order,
                referenced_component_id: MI,
            },
            order: 3,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {description_order} {{{{ M order = #1 }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own order doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {description_order} {{{{ M order = #3 }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M order = #3 }}}}"), &store),
            HashSet::from([description_order])
        );
    }

    /// `OwlExpressionRefsetMember`/`AttributeValueRefsetMember`/
    /// `AssociationRefsetMember`/the two map types have no `order`
    /// column — a membership that exists only there must never match,
    /// the same "column absent on this row source" case every other
    /// field filter has for the row types it doesn't apply to.
    #[test]
    fn member_filter_order_never_matches_owl_expression_rows() {
        let owl_axiom = SctId::compose(9901, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_owl_expression_member(OwlExpressionRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000113").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: owl_axiom,
                referenced_component_id: MI,
            },
            owl_expression: "SubClassOf(:22298006 :64572001)".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(&format!("^ {owl_axiom} {{{{ M order = #1 }}}}"), &store),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `order`: two separate rows, each
    /// satisfying only one filter, must not satisfy the block together.
    #[test]
    fn member_filter_order_conjoins_with_module_id_on_the_same_row() {
        let description_order = SctId::compose(9902, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right order, wrong module.
        b.add_ordered_component_member(OrderedComponentRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000114").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: description_order,
                referenced_component_id: MI,
            },
            order: 3,
        });
        // Row 2: right module, wrong order.
        b.add_ordered_component_member(OrderedComponentRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000115").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: description_order,
                referenced_component_id: MI,
            },
            order: 5,
        });
        let store = b.build();

        let mismatched =
            format!("^ {description_order} {{{{ M moduleId = {module_b}, order = #3 }}}}");
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched =
            format!("^ {description_order} {{{{ M moduleId = {module_a}, order = #3 }}}}");
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `OrderedAssociationRefsetMember` carries both `targetComponentId`
    /// and `order` on the same row — the fifth refset type outside the
    /// two map types, but reusing both `MemberFilterKind::
    /// TargetComponentId` (from `AssociationRefsetMember`) and
    /// `MemberFilterKind::Order` (from `OrderedComponentRefsetMember`)
    /// rather than adding new variants. Tested against a seventh typed
    /// row set (`ordered_association_member_rows`). Also proves each
    /// filter reaches it after `^R`, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_target_component_id_and_order_match_ordered_association_rows() {
        let historical_relationship = SctId::compose(9903, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9904, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_ordered_association_member(OrderedAssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000116").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: historical_relationship,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
            order: 3,
        });
        let store = b.build();

        // Each filter alone reaches the row.
        assert_eq!(
            eval(
                &format!(
                    "^ {historical_relationship} {{{{ M targetComponentId = {exact_match} }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("^ {historical_relationship} {{{{ M order = #3 }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // Both filters together must be satisfied by the same row's two
        // columns (spec/10 rule 18's "one row, all filters").
        assert_eq!(
            eval(
                &format!(
                    "^ {historical_relationship} {{{{ M targetComponentId = {exact_match}, order = #3 }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row too, for both filter kinds.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M targetComponentId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([historical_relationship])
        );
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M order = #3 }}}}"), &store),
            HashSet::from([historical_relationship])
        );
    }

    /// A plain `AssociationRefsetMember` row has no `order` column, and
    /// a plain `OrderedComponentRefsetMember` row has no
    /// `targetComponentId` column — `OrderedAssociationRefsetMember`
    /// being a distinct fourth type from the other three that carries
    /// either column doesn't let a filter matching one accidentally
    /// match the other's rows.
    #[test]
    fn member_filter_order_never_matches_plain_association_rows() {
        let same_as = SctId::compose(9905, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9906, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000117").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(&format!("^ {same_as} {{{{ M order = #1 }}}}"), &store),
            HashSet::new()
        );
    }

    /// `mrcmRuleRefsetId` — the twelfth `memberFieldFilter` column, and
    /// the sixth outside the two map types. Unlike
    /// `targetComponentId`/`order`, no other implemented column shares
    /// this RF2 field name, so it needed a genuinely new
    /// `MemberFilterKind` variant rather than extending an existing
    /// one — reusing `correlationId`/`mapCategoryId`/`targetComponentId`/
    /// `valueId`'s exact concept-reference shape. Tested against an
    /// eighth typed row set (`mrcm_module_scope_member_rows`). Also
    /// proves `{{ M }}` after `^R` reaches it, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_mrcm_rule_refset_id_matches_mrcm_module_scope_rows() {
        let mrcm_module_scope = SctId::compose(9907, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9908, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(9909, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_mrcm_module_scope_member(MrcmModuleScopeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000118").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_module_scope,
                referenced_component_id: MI,
            },
            mrcm_rule_refset_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_module_scope} {{{{ M mrcmRuleRefsetId = {broad_to_narrow} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own mrcmRuleRefsetId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_module_scope} {{{{ M mrcmRuleRefsetId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M mrcmRuleRefsetId = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([mrcm_module_scope])
        );
    }

    /// `AssociationRefsetMember`/every other typed row source has no
    /// `mrcmRuleRefsetId` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_mrcm_rule_refset_id_never_matches_association_rows() {
        let same_as = SctId::compose(9910, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9911, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000119").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {same_as} {{{{ M mrcmRuleRefsetId = {exact_match} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `mrcmRuleRefsetId`: two separate rows,
    /// each satisfying only one filter, must not satisfy the block
    /// together.
    #[test]
    fn member_filter_mrcm_rule_refset_id_conjoins_with_module_id_on_the_same_row() {
        let mrcm_module_scope = SctId::compose(9912, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9913, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right mrcmRuleRefsetId, wrong module.
        b.add_mrcm_module_scope_member(MrcmModuleScopeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000120").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: mrcm_module_scope,
                referenced_component_id: MI,
            },
            mrcm_rule_refset_id: exact_match,
        });
        // Row 2: right module, wrong mrcmRuleRefsetId.
        b.add_mrcm_module_scope_member(MrcmModuleScopeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000121").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: mrcm_module_scope,
                referenced_component_id: MI,
            },
            mrcm_rule_refset_id: SctId::compose(9914, ComponentType::Concept, None).unwrap(),
        });
        let store = b.build();

        let mismatched = format!(
            "^ {mrcm_module_scope} {{{{ M moduleId = {module_b}, mrcmRuleRefsetId = {exact_match} }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {mrcm_module_scope} {{{{ M moduleId = {module_a}, mrcmRuleRefsetId = {exact_match} }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `attributeDescription` — the thirteenth `memberFieldFilter`
    /// column, and the seventh outside the two map types. Like
    /// `mrcmRuleRefsetId`, no other implemented column shares this RF2
    /// field name, so it needed a genuinely new `MemberFilterKind`
    /// variant rather than extending an existing one — reusing
    /// `correlationId`/`mapCategoryId`/`targetComponentId`/`valueId`/
    /// `mrcmRuleRefsetId`'s exact concept-reference shape. Tested
    /// against a ninth typed row set (`refset_descriptor_member_rows`).
    /// Also proves `{{ M }}` after `^R` reaches it, via the same shared
    /// `member_row_matches` the `^` path uses.
    #[test]
    fn member_filter_attribute_description_matches_refset_descriptor_rows() {
        let refset_descriptor = SctId::compose(9915, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9916, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(9917, ComponentType::Concept, None).unwrap();
        let attribute_type = SctId::compose(9918, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000122").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: exact_match,
            attribute_type_id: attribute_type,
            attribute_order: 0,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {refset_descriptor} {{{{ M attributeDescription = {broad_to_narrow} }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the row's own attributeDescription doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M attributeDescription = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M attributeDescription = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([refset_descriptor])
        );
    }

    /// `AssociationRefsetMember`/every other typed row source has no
    /// `attributeDescription` column — a membership that exists only
    /// there must never match, the same "column absent on this row
    /// source" case every other field filter has for the row types it
    /// doesn't apply to.
    #[test]
    fn member_filter_attribute_description_never_matches_association_rows() {
        let same_as = SctId::compose(9919, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9920, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000123").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {same_as} {{{{ M attributeDescription = {exact_match} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `attributeDescription`: two separate
    /// rows, each satisfying only one filter, must not satisfy the block
    /// together.
    #[test]
    fn member_filter_attribute_description_conjoins_with_module_id_on_the_same_row() {
        let refset_descriptor = SctId::compose(9921, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9922, ComponentType::Concept, None).unwrap();
        let attribute_type = SctId::compose(9923, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right attributeDescription, wrong module.
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000124").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: exact_match,
            attribute_type_id: attribute_type,
            attribute_order: 0,
        });
        // Row 2: right module, wrong attributeDescription.
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000125").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: SctId::compose(9924, ComponentType::Concept, None).unwrap(),
            attribute_type_id: attribute_type,
            attribute_order: 0,
        });
        let store = b.build();

        let mismatched = format!(
            "^ {refset_descriptor} {{{{ M moduleId = {module_b}, attributeDescription = {exact_match} }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {refset_descriptor} {{{{ M moduleId = {module_a}, attributeDescription = {exact_match} }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `attributeType` (spec/10 rule 18) — the fourteenth
    /// `memberFieldFilter` column, and `RefsetDescriptorRefsetMember`'s
    /// second (after `attributeDescription`). Like
    /// `attributeDescription`/`mrcmRuleRefsetId`, no other implemented
    /// column shares this RF2 field name, so it needed a genuinely new
    /// `MemberFilterKind` variant, though it reuses the same
    /// concept-reference shape. Tested against the same ninth typed row
    /// set (`refset_descriptor_member_rows`) `attributeDescription`
    /// uses — no new row-set check needed, since both columns live on
    /// the same row. Also proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_attribute_type_matches_refset_descriptor_rows() {
        let refset_descriptor = SctId::compose(9925, ComponentType::Concept, None).unwrap();
        let description = SctId::compose(9926, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9927, ComponentType::Concept, None).unwrap();
        let broad_to_narrow = SctId::compose(9928, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_concept(concept(broad_to_narrow));
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000126").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: description,
            attribute_type_id: exact_match,
            attribute_order: 0,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M attributeType = {broad_to_narrow} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own attributeType doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M attributeType = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M attributeType = {exact_match} }}}}"),
                &store
            ),
            HashSet::from([refset_descriptor])
        );
    }

    /// `AssociationRefsetMember`/every other typed row source has no
    /// `attributeType` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_attribute_type_never_matches_association_rows() {
        let same_as = SctId::compose(9929, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9930, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000127").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {same_as} {{{{ M attributeType = {exact_match} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `attributeDescription`/`attributeType` both live on the same
    /// `RefsetDescriptorRefsetMember` row (spec/08) — the same "two
    /// fields, one row" case `targetComponentId`/`order` have for
    /// `OrderedAssociationRefsetMember`: each filter alone reaches the
    /// row, and a block naming both is satisfied by that one row, not
    /// by two different rows each matching one filter.
    #[test]
    fn member_filter_attribute_description_and_attribute_type_both_match_the_same_row() {
        let refset_descriptor = SctId::compose(9931, ComponentType::Concept, None).unwrap();
        let description = SctId::compose(9932, ComponentType::Concept, None).unwrap();
        let attribute_type = SctId::compose(9933, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(description));
        b.add_concept(concept(attribute_type));
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000128").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: description,
            attribute_type_id: attribute_type,
            attribute_order: 0,
        });
        let store = b.build();

        // Each filter alone reaches the row.
        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M attributeDescription = {description} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M attributeType = {attribute_type} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // Together, one row satisfies both.
        assert_eq!(
            eval(
                &format!(
                    "^ {refset_descriptor} {{{{ M attributeDescription = {description}, attributeType = {attribute_type} }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
    }

    /// `attributeOrder` (spec/10 rule 18) — the fifteenth
    /// `memberFieldFilter` column, and `RefsetDescriptorRefsetMember`'s
    /// third and last (after `attributeDescription`/`attributeType`).
    /// Back on the numeric shape, reusing `mapGroup`/`mapPriority`/
    /// `order`'s exact grammar and `numeric_matches`; distinct
    /// from `order` itself (`OrderedComponentRefsetMember`'s own
    /// column) despite the name overlap. Tested against the same ninth
    /// typed row set every `RefsetDescriptor` column uses — no new
    /// row-set check needed. Also proves `{{ M }}` after `^R` reaches
    /// it.
    #[test]
    fn member_filter_attribute_order_matches_refset_descriptor_rows() {
        let refset_descriptor = SctId::compose(9934, ComponentType::Concept, None).unwrap();
        let description = SctId::compose(9935, ComponentType::Concept, None).unwrap();
        let attribute_type = SctId::compose(9936, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(description));
        b.add_concept(concept(attribute_type));
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000129").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: description,
            attribute_type_id: attribute_type,
            attribute_order: 2,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M attributeOrder = #1 }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own attributeOrder doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M attributeOrder = #2 }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M attributeOrder = #2 }}}}"), &store),
            HashSet::from([refset_descriptor])
        );
    }

    /// `AssociationRefsetMember`/every other typed row source has no
    /// `attributeOrder` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_attribute_order_never_matches_association_rows() {
        let same_as = SctId::compose(9937, ComponentType::Concept, None).unwrap();
        let exact_match = SctId::compose(9938, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(exact_match));
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000130").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: same_as,
                referenced_component_id: MI,
            },
            target_component_id: exact_match,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {same_as} {{{{ M attributeOrder = #1 }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `attributeDescription`/`attributeType`/`attributeOrder` all
    /// three live on the same `RefsetDescriptorRefsetMember` row
    /// (spec/08) — a block naming all three is satisfied by that one
    /// row, not by separate rows each matching one filter.
    #[test]
    fn member_filter_all_three_refset_descriptor_columns_conjoin_on_the_same_row() {
        let refset_descriptor = SctId::compose(9939, ComponentType::Concept, None).unwrap();
        let description = SctId::compose(9940, ComponentType::Concept, None).unwrap();
        let attribute_type = SctId::compose(9941, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(description));
        b.add_concept(concept(attribute_type));
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000131").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: description,
            attribute_type_id: attribute_type,
            attribute_order: 5,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {refset_descriptor} {{{{ M attributeDescription = {description}, attributeType = {attribute_type}, attributeOrder = #5 }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {refset_descriptor} {{{{ M attributeDescription = {description}, attributeOrder = #6 }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong attributeOrder on the only row rules it out"
        );
    }

    /// `descriptionFormat` (spec/10 rule 18) — the sixteenth
    /// `memberFieldFilter` column, and the first on
    /// `DescriptionTypeRefsetMember`. Concept-reference shape, reusing
    /// `correlationId`/`mrcmRuleRefsetId`/`attributeDescription`/
    /// `attributeType`'s exact grammar, but tested against a tenth typed
    /// row set, `description_type_member_rows` — a genuinely new
    /// row-set check, unlike `attributeType`/`attributeOrder`'s reuse of
    /// `attributeDescription`'s row set. Also proves `{{ M }}` after
    /// `^R` reaches it.
    #[test]
    fn member_filter_description_format_matches_description_type_rows() {
        let description_type = SctId::compose(9942, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9943, ComponentType::Concept, None).unwrap();
        let other_format = SctId::compose(9944, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_concept(concept(other_format));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000132").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {description_type} {{{{ M descriptionFormat = {other_format} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own descriptionFormat doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {description_type} {{{{ M descriptionFormat = {plain_text} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M descriptionFormat = {plain_text} }}}}"),
                &store
            ),
            HashSet::from([description_type])
        );
    }

    /// `RefsetDescriptorRefsetMember`/every other typed row source has no
    /// `descriptionFormat` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_description_format_never_matches_refset_descriptor_rows() {
        let refset_descriptor = SctId::compose(9945, ComponentType::Concept, None).unwrap();
        let description = SctId::compose(9946, ComponentType::Concept, None).unwrap();
        let attribute_type = SctId::compose(9947, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(description));
        b.add_concept(concept(attribute_type));
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000133").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: description,
            attribute_type_id: attribute_type,
            attribute_order: 1,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M descriptionFormat = {description} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `descriptionFormat`: two separate rows,
    /// each satisfying only one filter, must not satisfy the block
    /// together.
    #[test]
    fn member_filter_description_format_conjoins_with_module_id_on_the_same_row() {
        let description_type = SctId::compose(9948, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9949, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right descriptionFormat, wrong module.
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000134").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        // Row 2: right module, wrong descriptionFormat.
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000135").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: SctId::compose(9950, ComponentType::Concept, None).unwrap(),
            description_length: 255,
        });
        let store = b.build();

        let mismatched = format!(
            "^ {description_type} {{{{ M moduleId = {module_b}, descriptionFormat = {plain_text} }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {description_type} {{{{ M moduleId = {module_a}, descriptionFormat = {plain_text} }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `descriptionLength` (spec/10 rule 18) — the seventeenth
    /// `memberFieldFilter` column, and `DescriptionTypeRefsetMember`'s
    /// second and last (after `descriptionFormat`). Back on the numeric
    /// shape, reusing `mapGroup`/`mapPriority`/`order`/`attributeOrder`'s
    /// exact grammar and `numeric_matches`. Tested against the
    /// same tenth typed row set `descriptionFormat` uses — no new
    /// row-set check needed. Also proves `{{ M }}` after `^R` reaches
    /// it.
    #[test]
    fn member_filter_description_length_matches_description_type_rows() {
        let description_type = SctId::compose(9951, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9952, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000136").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {description_type} {{{{ M descriptionLength = #1 }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own descriptionLength doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {description_type} {{{{ M descriptionLength = #255 }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M descriptionLength = #255 }}}}"),
                &store
            ),
            HashSet::from([description_type])
        );
    }

    /// `RefsetDescriptorRefsetMember`/every other typed row source has no
    /// `descriptionLength` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_description_length_never_matches_refset_descriptor_rows() {
        let refset_descriptor = SctId::compose(9953, ComponentType::Concept, None).unwrap();
        let description = SctId::compose(9954, ComponentType::Concept, None).unwrap();
        let attribute_type = SctId::compose(9955, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(description));
        b.add_concept(concept(attribute_type));
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000137").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset_descriptor,
                referenced_component_id: MI,
            },
            attribute_description_id: description,
            attribute_type_id: attribute_type,
            attribute_order: 1,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {refset_descriptor} {{{{ M descriptionLength = #1 }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `descriptionFormat`/`descriptionLength` both live on the same
    /// `DescriptionTypeRefsetMember` row (spec/08) — a block naming
    /// both is satisfied by that one row, not by separate rows each
    /// matching one filter.
    #[test]
    fn member_filter_description_format_and_description_length_conjoin_on_the_same_row() {
        let description_type = SctId::compose(9956, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9957, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000138").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {description_type} {{{{ M descriptionFormat = {plain_text}, descriptionLength = #255 }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {description_type} {{{{ M descriptionFormat = {plain_text}, descriptionLength = #256 }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong descriptionLength on the only row rules it out"
        );
    }

    /// `domainConstraint` (spec/10 rule 18) — the eighteenth
    /// `memberFieldFilter` column, and the first on
    /// `MrcmDomainRefsetMember`. String-search shape, reusing
    /// `mapTarget`/`mapRule`/`mapAdvice`/`owlExpression`'s exact
    /// grammar and `term_matches`, but tested against an eleventh
    /// typed row set, `mrcm_domain_member_rows` — a genuinely new
    /// row-set check. Also proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_domain_constraint_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9958, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000139").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M domainConstraint = \"71388002\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own domainConstraint doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M domainConstraint = \"404684003\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_domain])
        );
    }

    /// `DescriptionTypeRefsetMember`/every other typed row source has no
    /// `domainConstraint` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_domain_constraint_never_matches_description_type_rows() {
        let description_type = SctId::compose(9959, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9960, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000140").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {description_type} {{{{ M domainConstraint = \"404684003\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// "One row, all filters" (spec/10 rule 18) for a block mixing a
    /// shared-column filter with `domainConstraint`: two separate rows,
    /// each satisfying only one filter, must not satisfy the block
    /// together.
    #[test]
    fn member_filter_domain_constraint_conjoins_with_module_id_on_the_same_row() {
        let mrcm_domain = SctId::compose(9961, ComponentType::Concept, None).unwrap();
        let module_a = SctId::new_unchecked(900000000000012004);
        let module_b = constants::CORE_MODULE;
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(module_a));
        b.add_concept(concept(module_b));
        // Row 1: right domainConstraint, wrong module.
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000141").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_a,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        // Row 2: right module, wrong domainConstraint.
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000142").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: module_b,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 71388002".to_string(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        let mismatched = format!(
            "^ {mrcm_domain} {{{{ M moduleId = {module_b}, domainConstraint = \"404684003\" }}}}"
        );
        assert_eq!(eval(&mismatched, &store), HashSet::new());
        let matched = format!(
            "^ {mrcm_domain} {{{{ M moduleId = {module_a}, domainConstraint = \"404684003\" }}}}"
        );
        assert_eq!(eval(&matched, &store), HashSet::from([MI]));
    }

    /// `parentDomain` (spec/10 rule 18) — the nineteenth
    /// `memberFieldFilter` column, and `MrcmDomainRefsetMember`'s
    /// second column (after `domainConstraint`). String-search shape,
    /// reusing `mapTarget`/`domainConstraint`'s exact grammar and
    /// `term_matches`, tested against the same eleventh typed row set
    /// `domainConstraint` uses — no new row-set check needed. Also
    /// proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_parent_domain_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9962, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000143").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M parentDomain = \"71388002\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own parentDomain doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M parentDomain = \"138875005\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M parentDomain = \"138875005\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_domain])
        );
    }

    /// `DescriptionTypeRefsetMember`/every other typed row source has no
    /// `parentDomain` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_parent_domain_never_matches_description_type_rows() {
        let description_type = SctId::compose(9963, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9964, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000144").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {description_type} {{{{ M parentDomain = \"138875005\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `domainConstraint`/`parentDomain` both live on the same
    /// `MrcmDomainRefsetMember` row (spec/08) — a block naming both is
    /// satisfied by that one row, not by separate rows each matching
    /// one filter.
    #[test]
    fn member_filter_domain_constraint_and_parent_domain_conjoin_on_the_same_row() {
        let mrcm_domain = SctId::compose(9965, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000145").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", parentDomain = \"138875005\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", parentDomain = \"71388002\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong parentDomain on the only row rules it out"
        );
    }

    /// `proximalPrimitiveConstraint` (spec/10 rule 18) — the twentieth
    /// `memberFieldFilter` column, and `MrcmDomainRefsetMember`'s
    /// third column (after `domainConstraint`/`parentDomain`).
    /// String-search shape, reusing `mapTarget`/`domainConstraint`'s
    /// exact grammar and `term_matches`, tested against the same
    /// eleventh typed row set `domainConstraint`/`parentDomain` use —
    /// no new row-set check needed. Also proves `{{ M }}` after `^R`
    /// reaches it.
    #[test]
    fn member_filter_proximal_primitive_constraint_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9966, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000146").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 404684003".to_string(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M proximalPrimitiveConstraint = \"71388002\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own proximalPrimitiveConstraint doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M proximalPrimitiveConstraint = \"404684003\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M proximalPrimitiveConstraint = \"404684003\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_domain])
        );
    }

    /// `DescriptionTypeRefsetMember`/every other typed row source has no
    /// `proximalPrimitiveConstraint` column — a membership that exists
    /// only there must never match, the same "column absent on this
    /// row source" case every other field filter has for the row types
    /// it doesn't apply to.
    #[test]
    fn member_filter_proximal_primitive_constraint_never_matches_description_type_rows() {
        let description_type = SctId::compose(9967, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9968, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000147").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {description_type} {{{{ M proximalPrimitiveConstraint = \"404684003\" }}}}"
                ),
                &store
            ),
            HashSet::new()
        );
    }

    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`
    /// all three live on the same `MrcmDomainRefsetMember` row
    /// (spec/08) — a block naming any combination of the three is
    /// satisfied by that one row, not by separate rows each matching
    /// one filter.
    #[test]
    fn member_filter_all_three_mrcm_domain_string_columns_conjoin_on_the_same_row() {
        let mrcm_domain = SctId::compose(9969, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000148").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", parentDomain = \"138875005\", proximalPrimitiveConstraint = \"71388002\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", proximalPrimitiveConstraint = \"404684003\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong proximalPrimitiveConstraint on the only row rules it out"
        );
    }

    /// `proximalPrimitiveRefinement` (spec/10 rule 18) — the
    /// twenty-first `memberFieldFilter` column, and
    /// `MrcmDomainRefsetMember`'s fourth column (after
    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`).
    /// String-search shape, reusing `mapTarget`/`domainConstraint`'s
    /// exact grammar and `term_matches`, tested against the same
    /// eleventh typed row set the other three columns use — no new
    /// row-set check needed. Also proves `{{ M }}` after `^R` reaches
    /// it.
    #[test]
    fn member_filter_proximal_primitive_refinement_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9970, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000149").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: "{ 116676008 = 415582006 }".to_string(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M proximalPrimitiveRefinement = \"719989006\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own proximalPrimitiveRefinement doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M proximalPrimitiveRefinement = \"116676008\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M proximalPrimitiveRefinement = \"116676008\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_domain])
        );
    }

    /// `DescriptionTypeRefsetMember`/every other typed row source has no
    /// `proximalPrimitiveRefinement` column — a membership that exists
    /// only there must never match, the same "column absent on this
    /// row source" case every other field filter has for the row types
    /// it doesn't apply to.
    #[test]
    fn member_filter_proximal_primitive_refinement_never_matches_description_type_rows() {
        let description_type = SctId::compose(9971, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9972, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000150").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {description_type} {{{{ M proximalPrimitiveRefinement = \"116676008\" }}}}"
                ),
                &store
            ),
            HashSet::new()
        );
    }

    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
    /// `proximalPrimitiveRefinement` all four live on the same
    /// `MrcmDomainRefsetMember` row (spec/08) — a block naming any
    /// combination of the four is satisfied by that one row, not by
    /// separate rows each matching one filter.
    #[test]
    fn member_filter_all_four_mrcm_domain_string_columns_conjoin_on_the_same_row() {
        let mrcm_domain = SctId::compose(9973, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000151").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: "{ 116676008 = 415582006 }".to_string(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", parentDomain = \"138875005\", proximalPrimitiveConstraint = \"71388002\", proximalPrimitiveRefinement = \"116676008\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", proximalPrimitiveRefinement = \"719989006\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong proximalPrimitiveRefinement on the only row rules it out"
        );
    }

    /// `domainTemplateForPrecoordination` (spec/10 rule 18) — the
    /// twenty-second `memberFieldFilter` column, and
    /// `MrcmDomainRefsetMember`'s fifth column (after
    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
    /// `proximalPrimitiveRefinement`). String-search shape, reusing
    /// `mapTarget`/`domainConstraint`'s exact grammar and
    /// `term_matches`, tested against the same eleventh typed row set
    /// the other four columns use — no new row-set check needed. Also
    /// proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_domain_template_for_precoordination_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9974, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000152").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: "{ 116676008 = 415582006 }".to_string(),
            domain_template_for_precoordination:
                "[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }".to_string(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainTemplateForPrecoordination = \"719989006\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the row's own domainTemplateForPrecoordination doesn't match"
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainTemplateForPrecoordination = \"405815000\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M domainTemplateForPrecoordination = \"405815000\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_domain])
        );
    }

    /// `DescriptionTypeRefsetMember`/every other typed row source has no
    /// `domainTemplateForPrecoordination` column — a membership that
    /// exists only there must never match, the same "column absent on
    /// this row source" case every other field filter has for the row
    /// types it doesn't apply to.
    #[test]
    fn member_filter_domain_template_for_precoordination_never_matches_description_type_rows() {
        let description_type = SctId::compose(9975, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9976, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000153").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {description_type} {{{{ M domainTemplateForPrecoordination = \"405815000\" }}}}"
                ),
                &store
            ),
            HashSet::new()
        );
    }

    /// `domainTemplateForPostcoordination` (spec/10 rule 18) — the
    /// twenty-third `memberFieldFilter` column, and
    /// `MrcmDomainRefsetMember`'s sixth column (after
    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
    /// `proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`).
    /// String-search shape, reusing `mapTarget`/`domainConstraint`'s
    /// exact grammar and `term_matches`, tested against the same
    /// eleventh typed row set the other five columns use — no new
    /// row-set check needed. Also proves `{{ M }}` after `^R` reaches
    /// it.
    #[test]
    fn member_filter_domain_template_for_postcoordination_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9978, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000155").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: "{ 116676008 = 415582006 }".to_string(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination:
                "[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }".to_string(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainTemplateForPostcoordination = \"719989006\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the row's own domainTemplateForPostcoordination doesn't match"
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainTemplateForPostcoordination = \"405815000\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M domainTemplateForPostcoordination = \"405815000\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_domain])
        );
    }

    /// `DescriptionTypeRefsetMember`/every other typed row source has no
    /// `domainTemplateForPostcoordination` column — a membership that
    /// exists only there must never match, the same "column absent on
    /// this row source" case every other field filter has for the row
    /// types it doesn't apply to.
    #[test]
    fn member_filter_domain_template_for_postcoordination_never_matches_description_type_rows() {
        let description_type = SctId::compose(9979, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9980, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000156").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {description_type} {{{{ M domainTemplateForPostcoordination = \"405815000\" }}}}"
                ),
                &store
            ),
            HashSet::new()
        );
    }

    /// `guideURL` (spec/10 rule 18) — the twenty-fourth
    /// `memberFieldFilter` column, and `MrcmDomainRefsetMember`'s
    /// seventh and last column (after
    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
    /// `proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`/
    /// `domainTemplateForPostcoordination`). String-search shape,
    /// reusing `mapTarget`/`domainConstraint`'s exact grammar and
    /// `term_matches`, tested against the same eleventh typed row set
    /// the other six columns use — no new row-set check needed. Also
    /// proves `{{ M }}` after `^R` reaches it. Completes
    /// `MrcmDomainRefsetMember`'s column coverage — the third refset
    /// type outside the two map types, after `RefsetDescriptorRefsetMember`
    /// and `DescriptionTypeRefsetMember`, to reach it.
    #[test]
    fn member_filter_guide_url_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9981, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000157").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: "{ 116676008 = 415582006 }".to_string(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: "http://snomed.org/dom71388002".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M guideURL = \"example.org\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own guideURL doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M guideURL = \"snomed.org\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M guideURL = \"snomed.org\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_domain])
        );
    }

    /// `DescriptionTypeRefsetMember`/every other typed row source has no
    /// `guideURL` column — a membership that exists only there must
    /// never match, the same "column absent on this row source" case
    /// every other field filter has for the row types it doesn't apply
    /// to.
    #[test]
    fn member_filter_guide_url_never_matches_description_type_rows() {
        let description_type = SctId::compose(9982, ComponentType::Concept, None).unwrap();
        let plain_text = SctId::compose(9983, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(plain_text));
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000158").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: description_type,
                referenced_component_id: MI,
            },
            description_format_id: plain_text,
            description_length: 255,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {description_type} {{{{ M guideURL = \"snomed.org\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
    /// `proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`/
    /// `domainTemplateForPostcoordination`/`guideURL` all seven live on
    /// the same `MrcmDomainRefsetMember` row (spec/08) — a block naming
    /// any combination of the seven is satisfied by that one row, not
    /// by separate rows each matching one filter.
    #[test]
    fn member_filter_all_seven_mrcm_domain_string_columns_conjoin_on_the_same_row() {
        let mrcm_domain = SctId::compose(9977, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000154").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: "<< 404684003".to_string(),
            parent_domain: "<< 138875005".to_string(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: "{ 116676008 = 415582006 }".to_string(),
            domain_template_for_precoordination:
                "[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }".to_string(),
            domain_template_for_postcoordination:
                "[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }".to_string(),
            guide_url: "http://snomed.org/dom71388002".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", parentDomain = \"138875005\", proximalPrimitiveConstraint = \"71388002\", proximalPrimitiveRefinement = \"116676008\", domainTemplateForPrecoordination = \"405815000\", domainTemplateForPostcoordination = \"405815000\", guideURL = \"snomed.org\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_domain} {{{{ M domainConstraint = \"404684003\", guideURL = \"example.org\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong guideURL on the only row rules it out"
        );
    }

    /// `domainId` (spec/10 rule 18) — the twenty-fifth `memberFieldFilter`
    /// column, and the first on `MrcmAttributeDomainRefsetMember`.
    /// Concept-reference shape, reusing
    /// `correlationId`/`mrcmRuleRefsetId`/`attributeDescription`/
    /// `attributeType`/`descriptionFormat`'s exact grammar, but tested
    /// against a genuinely new twelfth typed row set,
    /// `mrcm_attribute_domain_member_rows` — a genuinely new row-set
    /// check, since it's this type's first filterable column. Also
    /// proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_domain_id_matches_mrcm_attribute_domain_rows() {
        let mrcm_attribute_domain = SctId::compose(9984, ComponentType::Concept, None).unwrap();
        let domain = SctId::compose(9985, ComponentType::Concept, None).unwrap();
        let other_domain = SctId::compose(9986, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(domain));
        b.add_concept(concept(other_domain));
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000159").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_domain,
                referenced_component_id: MI,
            },
            domain_id: domain,
            grouped: false,
            attribute_cardinality: String::new(),
            attribute_in_group_cardinality: String::new(),
            rule_strength_id: constants::CORE_MODULE,
            content_type_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M domainId = {other_domain} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own domainId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M domainId = {domain} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M domainId = {domain} }}}}"), &store),
            HashSet::from([mrcm_attribute_domain])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `domainId` column — a membership that exists only there must
    /// never match, the same "column absent on this row source" case
    /// every other field filter has for the row types it doesn't apply
    /// to.
    #[test]
    fn member_filter_domain_id_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9987, ComponentType::Concept, None).unwrap();
        let domain = SctId::compose(9988, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000160").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M domainId = {domain} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `ruleStrengthId` (spec/10 rule 18) — the twenty-sixth
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// second column (after `domainId`). Concept-reference shape,
    /// reusing `correlationId`/`domainId`'s exact grammar, but tested
    /// against the same twelfth typed row set `domainId` uses — no new
    /// row-set check needed. Also proves `{{ M }}` after `^R` reaches
    /// it.
    #[test]
    fn member_filter_rule_strength_id_matches_mrcm_attribute_domain_rows() {
        let mrcm_attribute_domain = SctId::compose(9989, ComponentType::Concept, None).unwrap();
        let domain = SctId::compose(9990, ComponentType::Concept, None).unwrap();
        let mandatory = SctId::compose(9991, ComponentType::Concept, None).unwrap();
        let optional = SctId::compose(9992, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(domain));
        b.add_concept(concept(mandatory));
        b.add_concept(concept(optional));
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000161").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_domain,
                referenced_component_id: MI,
            },
            domain_id: domain,
            grouped: false,
            attribute_cardinality: String::new(),
            attribute_in_group_cardinality: String::new(),
            rule_strength_id: mandatory,
            content_type_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M ruleStrengthId = {optional} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own ruleStrengthId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M ruleStrengthId = {mandatory} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M ruleStrengthId = {mandatory} }}}}"),
                &store
            ),
            HashSet::from([mrcm_attribute_domain])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `ruleStrengthId` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_rule_strength_id_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(9993, ComponentType::Concept, None).unwrap();
        let mandatory = SctId::compose(9994, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000162").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M ruleStrengthId = {mandatory} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `contentTypeId` (spec/10 rule 18) — the twenty-seventh
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// third column (after `domainId`/`ruleStrengthId`).
    /// Concept-reference shape, reusing `correlationId`/`domainId`'s
    /// exact grammar, but tested against the same twelfth typed row
    /// set `domainId`/`ruleStrengthId` use — no new row-set check
    /// needed. Also proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_content_type_id_matches_mrcm_attribute_domain_rows() {
        let mrcm_attribute_domain = SctId::compose(9998, ComponentType::Concept, None).unwrap();
        let domain = SctId::compose(9999, ComponentType::Concept, None).unwrap();
        let all_content = SctId::compose(10000, ComponentType::Concept, None).unwrap();
        let some_content = SctId::compose(10001, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(domain));
        b.add_concept(concept(all_content));
        b.add_concept(concept(some_content));
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000164").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_domain,
                referenced_component_id: MI,
            },
            domain_id: domain,
            grouped: false,
            attribute_cardinality: String::new(),
            attribute_in_group_cardinality: String::new(),
            rule_strength_id: constants::CORE_MODULE,
            content_type_id: all_content,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M contentTypeId = {some_content} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own contentTypeId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M contentTypeId = {all_content} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M contentTypeId = {all_content} }}}}"),
                &store
            ),
            HashSet::from([mrcm_attribute_domain])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `contentTypeId` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_content_type_id_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10002, ComponentType::Concept, None).unwrap();
        let all_content = SctId::compose(10003, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000165").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M contentTypeId = {all_content} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `grouped` (spec/10 rule 18) — the twenty-eighth
    /// `memberFieldFilter` column, and the first to use the boolean
    /// shape (`booleanComparisonOperator ws booleanValue`, confirmed
    /// against the official ABNF). `MrcmAttributeDomainRefsetMember`'s
    /// fourth column (after `domainId`/`ruleStrengthId`/`contentTypeId`),
    /// but tested against the same twelfth typed row set those three
    /// use — no new row-set check needed. Also proves `{{ M }}` after
    /// `^R` reaches it.
    #[test]
    fn member_filter_grouped_matches_mrcm_attribute_domain_rows() {
        let mrcm_attribute_domain = SctId::compose(10005, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000166").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_domain,
                referenced_component_id: MI,
            },
            domain_id: constants::CORE_MODULE,
            grouped: true,
            attribute_cardinality: String::new(),
            attribute_in_group_cardinality: String::new(),
            rule_strength_id: constants::CORE_MODULE,
            content_type_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M grouped = false }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own grouped doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_domain} {{{{ M grouped = true }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(&format!("^R {MI} {{{{ M grouped = true }}}}"), &store),
            HashSet::from([mrcm_attribute_domain])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `grouped` column — a membership that exists only there must
    /// never match, the same "column absent on this row source" case
    /// every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_grouped_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10006, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000167").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M grouped = true }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `attributeCardinality` (spec/10 rule 18) — the twenty-ninth
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// fifth column (after `domainId`/`ruleStrengthId`/`contentTypeId`/
    /// `grouped`). Back on the string-search shape, reusing
    /// `mapTarget`/`domainConstraint`'s exact grammar, but tested
    /// against the same twelfth typed row set the other four columns
    /// use — no new row-set check needed. Also proves `{{ M }}` after
    /// `^R` reaches it.
    #[test]
    fn member_filter_attribute_cardinality_matches_mrcm_attribute_domain_rows() {
        let mrcm_attribute_domain = SctId::compose(10007, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000168").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_domain,
                referenced_component_id: MI,
            },
            domain_id: constants::CORE_MODULE,
            grouped: false,
            attribute_cardinality: "0..1".to_string(),
            attribute_in_group_cardinality: String::new(),
            rule_strength_id: constants::CORE_MODULE,
            content_type_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_domain} {{{{ M attributeCardinality = exact:\"1..*\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the row's own attributeCardinality doesn't match"
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_domain} {{{{ M attributeCardinality = exact:\"0..1\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M attributeCardinality = exact:\"0..1\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_attribute_domain])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `attributeCardinality` column — a membership that exists only
    /// there must never match, the same "column absent on this row
    /// source" case every other field filter has for the row types it
    /// doesn't apply to.
    #[test]
    fn member_filter_attribute_cardinality_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10008, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000169").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M attributeCardinality = \"0..1\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `attributeInGroupCardinality` (spec/10 rule 18) — the thirtieth
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// sixth and last column (after `domainId`/`ruleStrengthId`/
    /// `contentTypeId`/`grouped`/`attributeCardinality`). Still the
    /// string-search shape, reusing `mapTarget`/`attributeCardinality`'s
    /// exact grammar, but tested against the same twelfth typed row set
    /// the other five columns use — no new row-set check needed. Also
    /// proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_attribute_in_group_cardinality_matches_mrcm_attribute_domain_rows() {
        let mrcm_attribute_domain = SctId::compose(10009, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000170").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_domain,
                referenced_component_id: MI,
            },
            domain_id: constants::CORE_MODULE,
            grouped: true,
            attribute_cardinality: String::new(),
            attribute_in_group_cardinality: "0..1".to_string(),
            rule_strength_id: constants::CORE_MODULE,
            content_type_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_domain} {{{{ M attributeInGroupCardinality = exact:\"1..*\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the row's own attributeInGroupCardinality doesn't match"
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_domain} {{{{ M attributeInGroupCardinality = exact:\"0..1\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M attributeInGroupCardinality = exact:\"0..1\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_attribute_domain])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `attributeInGroupCardinality` column — a membership that exists
    /// only there must never match, the same "column absent on this
    /// row source" case every other field filter has for the row types
    /// it doesn't apply to.
    #[test]
    fn member_filter_attribute_in_group_cardinality_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10010, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000171").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M attributeInGroupCardinality = \"0..1\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`/
    /// `attributeCardinality`/`attributeInGroupCardinality` all six
    /// live on the same `MrcmAttributeDomainRefsetMember` row
    /// (spec/08) — a block naming any combination of the six is
    /// satisfied by that one row, not by separate rows each matching
    /// one filter.
    #[test]
    fn member_filter_all_six_mrcm_attribute_domain_columns_conjoin_on_the_same_row() {
        let mrcm_attribute_domain = SctId::compose(9995, ComponentType::Concept, None).unwrap();
        let domain = SctId::compose(9996, ComponentType::Concept, None).unwrap();
        let mandatory = SctId::compose(9997, ComponentType::Concept, None).unwrap();
        let all_content = SctId::compose(10004, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(domain));
        b.add_concept(concept(mandatory));
        b.add_concept(concept(all_content));
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000163").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_domain,
                referenced_component_id: MI,
            },
            domain_id: domain,
            grouped: true,
            attribute_cardinality: "0..1".to_string(),
            attribute_in_group_cardinality: "1..1".to_string(),
            rule_strength_id: mandatory,
            content_type_id: all_content,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_domain} {{{{ M domainId = {domain}, ruleStrengthId = {mandatory}, contentTypeId = {all_content}, grouped = true, attributeCardinality = \"0..1\", attributeInGroupCardinality = \"1..1\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_domain} {{{{ M domainId = {domain}, attributeInGroupCardinality = exact:\"0..1\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong attributeInGroupCardinality on the only row rules it out"
        );
    }

    /// `sourceEffectiveTime` (spec/10 rule 18) — the thirty-first
    /// `memberFieldFilter` column, and the time shape's first
    /// implemented column, tested against `ModuleDependencyRefsetMember`'s
    /// own `sourceEffectiveTime` column (an eleventh typed row set,
    /// already present in the store before this column existed). Also
    /// proves `{{ M }}` after `^R` reaches it, and exercises every
    /// `TimeComparisonOp` symbol the same way
    /// `concept_filter_effective_time_restricts_by_comparison` does for
    /// the concept-filter shape.
    #[test]
    fn member_filter_source_effective_time_matches_module_dependency_rows() {
        let module_dependency = SctId::compose(10011, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_module_dependency_member(ModuleDependencyRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000172").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: module_dependency,
                referenced_component_id: MI,
            },
            source_effective_time: EffectiveTime::new_unchecked(20190731),
            target_effective_time: EffectiveTime::new_unchecked(20190731),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M sourceEffectiveTime = \"20200101\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own sourceEffectiveTime doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M sourceEffectiveTime = \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M sourceEffectiveTime <= \"20200101\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M sourceEffectiveTime > \"20200101\" }}}}"),
                &store
            ),
            HashSet::new()
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M sourceEffectiveTime = \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([module_dependency])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `sourceEffectiveTime` column — a membership that exists only
    /// there must never match, the same "column absent on this row
    /// source" case every other field filter has for the row types it
    /// doesn't apply to.
    #[test]
    fn member_filter_source_effective_time_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10012, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000173").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M sourceEffectiveTime = \"20190731\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `targetEffectiveTime` (spec/10 rule 18) — the thirty-second
    /// `memberFieldFilter` column, and `ModuleDependencyRefsetMember`'s
    /// second and last column, tested against the same eleventh typed
    /// row set `sourceEffectiveTime` uses — no new row-set check
    /// needed. Also proves `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_target_effective_time_matches_module_dependency_rows() {
        let module_dependency = SctId::compose(10013, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_module_dependency_member(ModuleDependencyRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000174").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: module_dependency,
                referenced_component_id: MI,
            },
            source_effective_time: EffectiveTime::new_unchecked(20190731),
            target_effective_time: EffectiveTime::new_unchecked(20190731),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M targetEffectiveTime = \"20200101\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own targetEffectiveTime doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M targetEffectiveTime = \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M targetEffectiveTime <= \"20200101\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("^ {module_dependency} {{{{ M targetEffectiveTime > \"20200101\" }}}}"),
                &store
            ),
            HashSet::new()
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M targetEffectiveTime = \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([module_dependency])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `targetEffectiveTime` column — a membership that exists only
    /// there must never match, the same "column absent on this row
    /// source" case every other field filter has for the row types it
    /// doesn't apply to.
    #[test]
    fn member_filter_target_effective_time_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10014, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000175").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M targetEffectiveTime = \"20190731\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `sourceEffectiveTime`/`targetEffectiveTime` both live on the
    /// same `ModuleDependencyRefsetMember` row (spec/08) — a block
    /// naming both is satisfied by that one row, not by separate rows
    /// each matching one filter. Completes
    /// `ModuleDependencyRefsetMember`'s column coverage.
    #[test]
    fn member_filter_both_module_dependency_columns_conjoin_on_the_same_row() {
        let module_dependency = SctId::compose(10015, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_module_dependency_member(ModuleDependencyRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000176").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: module_dependency,
                referenced_component_id: MI,
            },
            source_effective_time: EffectiveTime::new_unchecked(20190731),
            target_effective_time: EffectiveTime::new_unchecked(20200131),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {module_dependency} {{{{ M sourceEffectiveTime = \"20190731\", targetEffectiveTime = \"20200131\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {module_dependency} {{{{ M sourceEffectiveTime = \"20190731\", targetEffectiveTime = \"20190731\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "wrong targetEffectiveTime on the only row rules it out"
        );
    }

    /// `ruleStrengthId`/`contentTypeId` extended to
    /// `MrcmAttributeRangeRefsetMember`'s own pair of those columns —
    /// no new `MemberFilterKind` variant, just a new
    /// `mrcm_attribute_range_member_rows` row-set check reusing the
    /// existing variants (spec/10 rule 18). Also proves `{{ M }}`
    /// after `^R` reaches it, and that both columns conjoin on the
    /// same row.
    #[test]
    fn member_filter_rule_strength_and_content_type_match_mrcm_attribute_range_rows() {
        let mrcm_attribute_range = SctId::compose(10016, ComponentType::Concept, None).unwrap();
        let mandatory = SctId::compose(10017, ComponentType::Concept, None).unwrap();
        let all_content = SctId::compose(10018, ComponentType::Concept, None).unwrap();
        let optional = SctId::compose(10019, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(mandatory));
        b.add_concept(concept(all_content));
        b.add_concept(concept(optional));
        b.add_mrcm_attribute_range_member(MrcmAttributeRangeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000177").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_range,
                referenced_component_id: MI,
            },
            range_constraint: String::new(),
            attribute_rule: String::new(),
            rule_strength_id: mandatory,
            content_type_id: all_content,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_range} {{{{ M ruleStrengthId = {optional} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own ruleStrengthId doesn't match"
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_range} {{{{ M ruleStrengthId = {mandatory}, contentTypeId = {all_content} }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M ruleStrengthId = {mandatory} }}}}"),
                &store
            ),
            HashSet::from([mrcm_attribute_range])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source with no
    /// `MrcmAttributeRangeRefsetMember` row must never match a block
    /// naming `ruleStrengthId`/`contentTypeId` against
    /// `mrcm_attribute_range_member_rows` specifically — this proves
    /// the extension doesn't spuriously match
    /// `MrcmAttributeDomainRefsetMember`'s own distinct row for the
    /// same RF2 field names when only the range refset id is queried.
    #[test]
    fn member_filter_rule_strength_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10020, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000178").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M ruleStrengthId = {MI} }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `rangeConstraint` (spec/10 rule 18) — the thirty-third
    /// `memberFieldFilter` column, and `MrcmAttributeRangeRefsetMember`'s
    /// first column of its own (after `ruleStrengthId`/`contentTypeId`
    /// extended to it), tested against the same fourteenth typed row
    /// set those columns use — no new row-set check needed. Also
    /// proves `{{ M }}` after `^R` reaches it, and that it conjoins
    /// with the reused `ruleStrengthId`/`contentTypeId` filters on the
    /// same row.
    #[test]
    fn member_filter_range_constraint_matches_mrcm_attribute_range_rows() {
        let mrcm_attribute_range = SctId::compose(10021, ComponentType::Concept, None).unwrap();
        let mandatory = SctId::compose(10022, ComponentType::Concept, None).unwrap();
        let all_content = SctId::compose(10023, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(mandatory));
        b.add_concept(concept(all_content));
        b.add_mrcm_attribute_range_member(MrcmAttributeRangeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000179").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_range,
                referenced_component_id: MI,
            },
            range_constraint: "<< 27113001".to_string(),
            attribute_rule: String::new(),
            rule_strength_id: mandatory,
            content_type_id: all_content,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_range} {{{{ M rangeConstraint = exact:\"<< 27000000\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the row's own rangeConstraint doesn't match"
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_range} {{{{ M rangeConstraint = \"<< 27113001\", ruleStrengthId = {mandatory} }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M rangeConstraint = \"<< 27113001\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_attribute_range])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `rangeConstraint` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_range_constraint_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10024, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000180").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M rangeConstraint = \"<< 27113001\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `attributeRule` (spec/10 rule 18) — the thirty-fourth
    /// `memberFieldFilter` column, and `MrcmAttributeRangeRefsetMember`'s
    /// second and last column, tested against the same fourteenth
    /// typed row set `rangeConstraint` uses — no new row-set check
    /// needed. Also proves `{{ M }}` after `^R` reaches it, and that
    /// it conjoins with `rangeConstraint` on the same row.
    #[test]
    fn member_filter_attribute_rule_matches_mrcm_attribute_range_rows() {
        let mrcm_attribute_range = SctId::compose(10025, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_attribute_range_member(MrcmAttributeRangeRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000181").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_attribute_range,
                referenced_component_id: MI,
            },
            range_constraint: "<< 27113001".to_string(),
            attribute_rule: "116680003 = 404684003".to_string(),
            rule_strength_id: constants::CORE_MODULE,
            content_type_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_attribute_range} {{{{ M attributeRule = exact:\"x\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own attributeRule doesn't match"
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {mrcm_attribute_range} {{{{ M attributeRule = \"116680003 = 404684003\", rangeConstraint = \"<< 27113001\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M attributeRule = \"116680003 = 404684003\" }}}}"),
                &store
            ),
            HashSet::from([mrcm_attribute_range])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `attributeRule` column — a membership that exists only there
    /// must never match, the same "column absent on this row source"
    /// case every other field filter has for the row types it doesn't
    /// apply to.
    #[test]
    fn member_filter_attribute_rule_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10026, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000182").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M attributeRule = \"116680003 = 404684003\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `languageDialectCode` (spec/10 rule 18) — the thirty-fifth
    /// `memberFieldFilter` column, still the string-search shape,
    /// reusing `mapTarget`/`attributeRule`'s exact grammar.
    /// `ComponentAnnotationRefsetMember`'s first column — a
    /// thirteenth refset type outside the two map types, needing a
    /// genuinely new fifteenth row-set check. Also proves `{{ M }}`
    /// after `^R` reaches it.
    #[test]
    fn member_filter_language_dialect_code_matches_component_annotation_rows() {
        let component_annotation = SctId::compose(10027, ComponentType::Concept, None).unwrap();
        let annotation_type = SctId::compose(10028, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(annotation_type));
        b.add_component_annotation_member(ComponentAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000183").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: component_annotation,
                referenced_component_id: MI,
            },
            language_dialect_code: "en-GB".to_string(),
            type_id: annotation_type,
            value: "a free-text note".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {component_annotation} {{{{ M languageDialectCode = exact:\"en-US\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the row's own languageDialectCode doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {component_annotation} {{{{ M languageDialectCode = \"en-GB\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M languageDialectCode = \"en-GB\" }}}}"),
                &store
            ),
            HashSet::from([component_annotation])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `languageDialectCode` column — a membership that exists only
    /// there must never match, the same "column absent on this row
    /// source" case every other field filter has for the row types it
    /// doesn't apply to.
    #[test]
    fn member_filter_language_dialect_code_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10029, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000184").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M languageDialectCode = \"en-GB\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `languageDialectCode` also reaches `MemberAnnotationRefsetMember`'s
    /// own column of that name — the same "reuse the variant, add the
    /// row-set check" shape `ruleStrengthId`/`contentTypeId` had
    /// extending to `MrcmAttributeRangeRefsetMember`: no new
    /// `MemberFilterKind` variant, just a new row-set check, since the
    /// RF2 field name is identical but the row is a distinct one (this
    /// type also carries `referencedMemberId`, unlike
    /// `ComponentAnnotationRefsetMember`).
    #[test]
    fn member_filter_language_dialect_code_matches_member_annotation_rows() {
        let member_annotation = SctId::compose(10030, ComponentType::Concept, None).unwrap();
        let annotation_type = SctId::compose(10031, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(annotation_type));
        b.add_member_annotation_member(MemberAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000185").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: member_annotation,
                referenced_component_id: MI,
            },
            referenced_member_id: MemberId::parse("80000000-0000-4000-8000-000000000186").unwrap(),
            language_dialect_code: "en-GB".to_string(),
            type_id: annotation_type,
            value: "a free-text note on a member".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {member_annotation} {{{{ M languageDialectCode = exact:\"en-US\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own languageDialectCode doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {member_annotation} {{{{ M languageDialectCode = \"en-GB\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
    }

    /// `typeId` (spec/10 rule 18) — `ComponentAnnotationRefsetMember`'s
    /// second column, back on the concept-reference shape (reusing
    /// `ModuleFilter`/`correlationId`'s exact grammar), sharing a row
    /// with `languageDialectCode`. Also proves `{{ M }}` after `^R`
    /// reaches it.
    #[test]
    fn member_filter_type_id_matches_component_annotation_rows() {
        let component_annotation = SctId::compose(10032, ComponentType::Concept, None).unwrap();
        let annotation_type = SctId::compose(10033, ComponentType::Concept, None).unwrap();
        let other_type = SctId::compose(10034, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(annotation_type));
        b.add_concept(concept(other_type));
        b.add_component_annotation_member(ComponentAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000187").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: component_annotation,
                referenced_component_id: MI,
            },
            language_dialect_code: "en-GB".to_string(),
            type_id: annotation_type,
            value: "a free-text note".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {component_annotation} {{{{ M typeId = {other_type} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own typeId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {component_annotation} {{{{ M typeId = {annotation_type} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M typeId = {annotation_type} }}}}"),
                &store
            ),
            HashSet::from([component_annotation])
        );
    }

    /// `typeId` also reaches `MemberAnnotationRefsetMember`'s own
    /// column of that name — the same "reuse the variant, add the
    /// row-set check" shape `languageDialectCode` already established
    /// extending to this type: no new `MemberFilterKind` variant, and
    /// this time not even a new row-set check, since the block
    /// `languageDialectCode`'s own extension put there already tests
    /// this row source.
    #[test]
    fn member_filter_type_id_matches_member_annotation_rows() {
        let member_annotation = SctId::compose(10035, ComponentType::Concept, None).unwrap();
        let annotation_type = SctId::compose(10036, ComponentType::Concept, None).unwrap();
        let other_type = SctId::compose(10040, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(annotation_type));
        b.add_concept(concept(other_type));
        b.add_member_annotation_member(MemberAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000188").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: member_annotation,
                referenced_component_id: MI,
            },
            referenced_member_id: MemberId::parse("80000000-0000-4000-8000-000000000189").unwrap(),
            language_dialect_code: "en-GB".to_string(),
            type_id: annotation_type,
            value: "a free-text note on a member".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {member_annotation} {{{{ M typeId = {other_type} }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own typeId doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {member_annotation} {{{{ M typeId = {annotation_type} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `typeId` column reached by this filter kind — a membership that
    /// exists only there must never match.
    #[test]
    fn member_filter_type_id_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10041, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000192").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M typeId = 447562003 }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `value` (spec/10 rule 18) — `ComponentAnnotationRefsetMember`'s
    /// third and last column, back on the string-search shape,
    /// completing that type's column coverage (the seventh refset
    /// type outside the two map types to reach it). Also proves
    /// `{{ M }}` after `^R` reaches it.
    #[test]
    fn member_filter_value_matches_component_annotation_rows() {
        let component_annotation = SctId::compose(10037, ComponentType::Concept, None).unwrap();
        let annotation_type = SctId::compose(10038, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(annotation_type));
        b.add_component_annotation_member(ComponentAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000190").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: component_annotation,
                referenced_component_id: MI,
            },
            language_dialect_code: "en-GB".to_string(),
            type_id: annotation_type,
            value: "a free-text note".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {component_annotation} {{{{ M value = \"nonexistent\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own value doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {component_annotation} {{{{ M value = \"free-text\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // `^R` reaches the same row, through the shared row-matching path.
        assert_eq!(
            eval(
                &format!("^R {MI} {{{{ M value = \"free-text\" }}}}"),
                &store
            ),
            HashSet::from([component_annotation])
        );
    }

    /// `MrcmDomainRefsetMember`/every other typed row source has no
    /// `value` column reached by this filter kind — a membership that
    /// exists only there must never match.
    #[test]
    fn member_filter_value_never_matches_mrcm_domain_rows() {
        let mrcm_domain = SctId::compose(10039, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000191").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: mrcm_domain,
                referenced_component_id: MI,
            },
            domain_constraint: String::new(),
            parent_domain: String::new(),
            proximal_primitive_constraint: String::new(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {mrcm_domain} {{{{ M value = \"free-text\" }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// `value` also reaches `MemberAnnotationRefsetMember`'s own
    /// column of that name — the same "reuse the variant, add
    /// nothing" shape `typeId` just established extending to this
    /// type: no new `MemberFilterKind` variant, and not even a new
    /// row-set check, since `languageDialectCode`'s own extension
    /// already put the `member_annotation_member_rows` block in
    /// place. Completes `MemberAnnotationRefsetMember`'s column
    /// coverage but for `referencedMemberId`.
    #[test]
    fn member_filter_value_matches_member_annotation_rows() {
        let member_annotation = SctId::compose(10042, ComponentType::Concept, None).unwrap();
        let annotation_type = SctId::compose(10043, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(annotation_type));
        b.add_member_annotation_member(MemberAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000193").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: member_annotation,
                referenced_component_id: MI,
            },
            referenced_member_id: MemberId::parse("80000000-0000-4000-8000-000000000194").unwrap(),
            language_dialect_code: "en-GB".to_string(),
            type_id: annotation_type,
            value: "a free-text note on a member".to_string(),
        });
        let store = b.build();

        assert_eq!(
            eval(
                &format!("^ {member_annotation} {{{{ M value = \"nonexistent\" }}}}"),
                &store
            ),
            HashSet::new(),
            "the row's own value doesn't match"
        );
        assert_eq!(
            eval(
                &format!("^ {member_annotation} {{{{ M value = \"free-text\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
    }

    /// `referencedMemberId` (spec/10 rule 18) reaches only
    /// `MemberAnnotationRefsetMember` rows and compares their UUID in
    /// canonical lowercase form through the standard string-search
    /// machinery. Both `^` and reverse member-of `^R` use the same row.
    #[test]
    fn member_filter_referenced_member_id_matches_member_annotation_rows() {
        let member_annotation = SctId::compose(10044, ComponentType::Concept, None).unwrap();
        let annotation_type = SctId::compose(10045, ComponentType::Concept, None).unwrap();
        let referenced_member_id = "80000000-0000-4000-8000-000000000194";
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI));
        b.add_concept(concept(annotation_type));
        b.add_member_annotation_member(MemberAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000195").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: member_annotation,
                referenced_component_id: MI,
            },
            referenced_member_id: MemberId::parse(referenced_member_id).unwrap(),
            language_dialect_code: "en-GB".to_string(),
            type_id: annotation_type,
            value: "member note".to_string(),
        });
        b.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000196",
            20190731,
            true,
            ICD10_MAP,
            MI,
        ));
        let store = b.build();

        assert_eq!(
            eval(
                &format!(
                    "^ {member_annotation} {{{{ M referencedMemberId = exact:\"{referenced_member_id}\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert!(eval(
            &format!(
                "^ {ICD10_MAP} {{{{ M referencedMemberId = exact:\"{referenced_member_id}\" }}}}"
            ),
            &store
        )
        .is_empty());
        assert_eq!(
            eval(
                &format!(
                    "^ {member_annotation} {{{{ M referencedMemberId = wild:\"80000000-*-000000000194\" }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!(
                    "^ {member_annotation} {{{{ M referencedMemberId = exact:\"not-a-uuid\" }}}}"
                ),
                &store
            ),
            HashSet::new(),
            "the string-shaped filter accepts but does not match malformed UUID text"
        );
        assert_eq!(
            eval(
                &format!(
                    "^R {MI} {{{{ M referencedMemberId != exact:\"00000000-0000-0000-0000-000000000000\" }}}}"
                ),
                &store
            ),
            HashSet::from([member_annotation])
        );
    }

    /// `constraintOperator "(" expressionConstraint ")"` — the operator
    /// applies to each member of the set and the results union.
    #[test]
    fn a_hierarchy_prefix_applies_to_a_parenthesized_set() {
        let (store, ..) = member_of_store();
        assert_eq!(
            eval(&format!("< ({FINDING} OR {DISEASE})"), &store),
            HashSet::from([DISEASE, MI])
        );
        assert_eq!(
            eval(&format!("<< ({DISEASE})"), &store),
            eval(&format!("<< {DISEASE}"), &store)
        );
    }

    fn refinement_store() -> (SnapshotStore, SctId, SctId, SctId) {
        let attr_type = SctId::compose(9001, ComponentType::Concept, None).unwrap();
        let value_a = SctId::compose(9002, ComponentType::Concept, None).unwrap();
        let value_b = SctId::compose(9003, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI, attr_type, value_a, value_b] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));
        // DISEASE has attr_type = value_a; MI has attr_type = value_b.
        b.add_relationship(Relationship {
            id: SctId::compose(2001, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: DISEASE,
            destination_id: value_a,
            relationship_group: 0,
            type_id: attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        b.add_relationship(Relationship {
            id: SctId::compose(2002, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            destination_id: value_b,
            relationship_group: 0,
            type_id: attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        (b.build(), attr_type, value_a, value_b)
    }

    #[test]
    fn attribute_refinement_filters_by_relationship() {
        let (store, attr_type, value_a, value_b) = refinement_store();
        let expr = format!("<< {DISEASE} : {attr_type} = {value_a}");
        assert_eq!(eval(&expr, &store), HashSet::from([DISEASE]));

        let expr = format!("<< {DISEASE} : {attr_type} = {value_b}");
        assert_eq!(eval(&expr, &store), HashSet::from([MI]));

        // A hierarchy-prefixed value: descendantOrSelfOf(value_a) is just
        // {value_a} here (leaf, no children), so behaves like `= value_a`.
        let expr = format!("<< {DISEASE} : {attr_type} = << {value_a}");
        assert_eq!(eval(&expr, &store), HashSet::from([DISEASE]));
    }

    #[test]
    fn negated_attribute_refinement() {
        let (store, attr_type, value_a, _value_b) = refinement_store();
        // Within {DISEASE, MI}: DISEASE has attr_type=value_a, so `!=` keeps
        // only MI.
        let expr = format!("<< {DISEASE} : {attr_type} != {value_a}");
        assert_eq!(eval(&expr, &store), HashSet::from([MI]));
    }

    fn cardinality_store() -> (SnapshotStore, SctId, SctId, SctId) {
        let attr_type = SctId::compose(9101, ComponentType::Concept, None).unwrap();
        let value_a = SctId::compose(9102, ComponentType::Concept, None).unwrap();
        let value_b = SctId::compose(9103, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [MI, attr_type, value_a, value_b] {
            b.add_concept(concept(c));
        }
        // MI has exactly two matching relationships of attr_type.
        b.add_relationship(Relationship {
            id: SctId::compose(4001, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            destination_id: value_a,
            relationship_group: 0,
            type_id: attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        b.add_relationship(Relationship {
            id: SctId::compose(4002, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            destination_id: value_b,
            relationship_group: 0,
            type_id: attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        (b.build(), attr_type, value_a, value_b)
    }

    #[test]
    fn cardinality_counts_matches_regardless_of_group() {
        let (store, attr_type, ..) = cardinality_store();
        // MI has 2 matching relationships; [2..*] and the default [1..*]
        // both accept it, [1..1] does not.
        assert_eq!(
            eval(&format!("{MI} : [2..*] {attr_type} = *"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} = *"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : [1..1] {attr_type} = *"), &store),
            HashSet::new()
        );
    }

    #[test]
    fn negated_cardinality_counts_rows_outside_the_value_set() {
        let (store, attr_type, ..) = cardinality_store();
        // Both of MI's rows are inside `*`, so none passes `!= *`.
        assert_eq!(
            eval(&format!("{MI} : [0..0] {attr_type} != *"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : [3..*] {attr_type} != *"), &store),
            HashSet::new()
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} != *"), &store),
            HashSet::new()
        );
    }

    fn reverse_flag_store() -> (SnapshotStore, SctId, SctId, SctId) {
        // FRACTURE --finding_site--> BONE.
        let finding_site = SctId::compose(9110, ComponentType::Concept, None).unwrap();
        let fracture = SctId::compose(9111, ComponentType::Concept, None).unwrap();
        let bone = SctId::compose(9112, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [finding_site, fracture, bone] {
            b.add_concept(concept(c));
        }
        b.add_relationship(Relationship {
            id: SctId::compose(4010, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: fracture,
            destination_id: bone,
            relationship_group: 1,
            type_id: finding_site,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        (b.build(), finding_site, fracture, bone)
    }

    #[test]
    fn reverse_flag_matches_by_destination_not_source() {
        let (store, finding_site, fracture, bone) = reverse_flag_store();
        // bone is finding_site's destination on the fracture relationship:
        // "R finding_site = fracture" selects concepts that are a finding
        // site *of* fracture, i.e. bone — not fracture itself.
        assert_eq!(
            eval(&format!("{bone} : R {finding_site} = {fracture}"), &store),
            HashSet::from([bone])
        );
        // The non-reversed form doesn't match bone (bone has no outgoing
        // finding_site relationship of its own).
        assert_eq!(
            eval(&format!("{bone} : {finding_site} = {fracture}"), &store),
            HashSet::new()
        );
        // Nor does the reversed form match fracture (fracture is the
        // source, not the destination, of its own finding_site edge).
        assert_eq!(
            eval(
                &format!("{fracture} : R {finding_site} = {fracture}"),
                &store
            ),
            HashSet::new()
        );
        let grouped_reverse = PreparedAttribute {
            reverse: true,
            cardinality: Cardinality::default(),
            types: HashSet::from([finding_site]),
            comparison: PreparedComparison::Expression {
                negated: false,
                values: HashSet::from([fracture]),
            },
        };
        assert!(evaluate_attribute_constraint(
            &grouped_reverse,
            bone,
            &store,
            Some(1)
        ));
    }

    /// A tiny "disorder" shape for `dottedExpressionConstraint`
    /// (spec/10 rule 15):
    ///
    /// ```text
    /// disorder_a --finding_site--> lung --part_of--> thorax
    ///            --morphology----> inflammation (inactive concept)
    /// disorder_b --finding_site--> lung
    /// disorder_b --finding_site--> heart   (inactive relationship)
    /// ```
    ///
    /// Returns `(store, finding_site, part_of, morphology, disorder_a,
    /// disorder_b, lung, thorax, inflammation, heart)`.
    fn dotted_store() -> (
        SnapshotStore,
        SctId,
        SctId,
        SctId,
        SctId,
        SctId,
        SctId,
        SctId,
        SctId,
        SctId,
    ) {
        let id = |item: u64| SctId::compose(item, ComponentType::Concept, None).unwrap();
        let (finding_site, part_of, morphology) = (id(9200), id(9201), id(9202));
        let (disorder_a, disorder_b) = (id(9203), id(9204));
        let (lung, thorax, inflammation, heart) = (id(9205), id(9206), id(9207), id(9208));

        let mut b = SnapshotStore::builder();
        for c in [
            finding_site,
            part_of,
            morphology,
            disorder_a,
            disorder_b,
            lung,
            thorax,
            heart,
        ] {
            b.add_concept(concept(c));
        }
        // Deliberately inactive: rule 15 says a dotted expression must not
        // filter its *result* by concept status, because `* : R a = A`
        // doesn't either (`*` is every concept, not every active one).
        b.add_concept(Concept {
            active: false,
            ..concept(inflammation)
        });

        let mut rel = |item: u64, source: SctId, type_id: SctId, dest: SctId, active: bool| {
            b.add_relationship(Relationship {
                id: SctId::compose(
                    4200_u64.checked_add(item).unwrap(),
                    ComponentType::Relationship,
                    None,
                )
                .unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active,
                module_id: constants::CORE_MODULE,
                source_id: source,
                destination_id: dest,
                relationship_group: 1,
                type_id,
                characteristic_type_id: constants::INFERRED_RELATIONSHIP,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
        };
        rel(1, disorder_a, finding_site, lung, true);
        rel(2, disorder_a, morphology, inflammation, true);
        rel(3, disorder_b, finding_site, lung, true);
        rel(4, disorder_b, finding_site, heart, false);
        rel(5, lung, part_of, thorax, true);

        (
            b.build(),
            finding_site,
            part_of,
            morphology,
            disorder_a,
            disorder_b,
            lung,
            thorax,
            inflammation,
            heart,
        )
    }

    #[test]
    fn dot_notation_returns_attribute_values_not_the_focus() {
        let (store, finding_site, _, morphology, a, b, lung, _, inflammation, heart) =
            dotted_store();
        // The whole point of the form: the result is disjoint from the
        // focus set.
        assert_eq!(
            eval(&format!("({a} OR {b}) . {finding_site}"), &store),
            HashSet::from([lung])
        );
        // An inactive concept still comes back — see `dotted_store`.
        assert_eq!(
            eval(&format!("{a} . {morphology}"), &store),
            HashSet::from([inflammation])
        );
        // An inactive *relationship* does not (rule 6's rows, read from
        // the other end).
        assert!(!eval(&format!("{b} . {finding_site}"), &store).contains(&heart));
        // A focus with no relationship of that type yields nothing rather
        // than falling back to the focus itself.
        assert_eq!(
            eval(&format!("{lung} . {finding_site}"), &store),
            HashSet::new()
        );
    }

    #[test]
    fn dot_notation_chains_left_to_right() {
        let (store, finding_site, part_of, _, a, b, _, thorax, _, _) = dotted_store();
        assert_eq!(
            eval(
                &format!("({a} OR {b}) . {finding_site} . {part_of}"),
                &store
            ),
            HashSet::from([thorax])
        );
    }

    /// spec/10 rule 15: `A . a` is sugar for `* : R a = A`, so the two
    /// must agree — including on the group-blindness of an ungrouped
    /// refinement (`dotted_store` puts every relationship in group 1).
    #[test]
    fn dot_notation_agrees_with_the_reverse_flag_form() {
        let (store, finding_site, part_of, morphology, a, b, ..) = dotted_store();
        for (focus, attr) in [
            (format!("({a} OR {b})"), finding_site),
            (format!("{a}"), morphology),
            (format!("{b}"), part_of),
            ("*".to_string(), finding_site),
        ] {
            assert_eq!(
                eval(&format!("{focus} . {attr}"), &store),
                eval(&format!("* : R {attr} = {focus}"), &store),
                "`{focus} . {attr}` and its reverse-flag equivalent disagree"
            );
        }

        // Even on a partial store where a relationship points at a missing
        // destination concept, `A . a` and `* : R a = A` must still agree.
        let mut partial = SnapshotStore::builder();
        let src = SctId::compose(9250, ComponentType::Concept, None).unwrap();
        let missing_dest = SctId::compose(9251, ComponentType::Concept, None).unwrap();
        partial.add_concept(concept(src));
        partial.add_concept(concept(finding_site));
        partial.add_relationship(Relationship {
            id: SctId::compose(4250, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: src,
            destination_id: missing_dest,
            relationship_group: 0,
            type_id: finding_site,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let partial = partial.build();
        assert_eq!(
            eval(&format!("{src} . {finding_site}"), &partial),
            eval(&format!("* : R {finding_site} = {src}"), &partial),
        );
        assert!(eval(&format!("{src} . {finding_site}"), &partial).is_empty());
    }

    /// `eclAttributeName = subExpressionConstraint`: the attribute is a
    /// *set* of type ids, so a hierarchy prefix widens which edges count.
    #[test]
    fn dot_notation_takes_an_expression_as_the_attribute_name() {
        let (store, finding_site, part_of, _, a, _, lung, thorax, _, _) = dotted_store();
        assert_eq!(
            eval(
                &format!("({a} OR {lung}) . ({finding_site} OR {part_of})"),
                &store
            ),
            HashSet::from([lung, thorax])
        );
        assert_eq!(eval(&format!("{a} . *"), &store).len(), 2);
    }

    fn attribute_group_store() -> (SnapshotStore, SctId, SctId, SctId, SctId, SctId, SctId) {
        let subject = SctId::compose(9120, ComponentType::Concept, None).unwrap();
        let attr_a = SctId::compose(9121, ComponentType::Concept, None).unwrap();
        let attr_b = SctId::compose(9122, ComponentType::Concept, None).unwrap();
        let value_a = SctId::compose(9123, ComponentType::Concept, None).unwrap();
        let value_b = SctId::compose(9124, ComponentType::Concept, None).unwrap();
        let value_c = SctId::compose(9125, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [subject, attr_a, attr_b, value_a, value_b, value_c] {
            b.add_concept(concept(c));
        }
        let rel = |item: u64, group: u32, type_id: SctId, dest: SctId| Relationship {
            id: SctId::compose(
                4100_u64.checked_add(item).unwrap(),
                ComponentType::Relationship,
                None,
            )
            .unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: subject,
            destination_id: dest,
            relationship_group: group,
            type_id,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        };
        // Group 1: attr_a=value_a AND attr_b=value_b (together).
        b.add_relationship(rel(1, 1, attr_a, value_a));
        b.add_relationship(rel(2, 1, attr_b, value_b));
        // Group 2: attr_a=value_c only.
        b.add_relationship(rel(3, 2, attr_a, value_c));
        (
            b.build(),
            subject,
            attr_a,
            attr_b,
            value_a,
            value_b,
            value_c,
        )
    }

    #[test]
    fn attribute_group_requires_all_attributes_in_the_same_group() {
        let (store, subject, attr_a, attr_b, value_a, value_b, value_c) = attribute_group_store();
        // Group 1 alone satisfies attr_a=value_a AND attr_b=value_b.
        let expr = format!("{subject} : {{ {attr_a} = {value_a} AND {attr_b} = {value_b} }}");
        assert_eq!(eval(&expr, &store), HashSet::from([subject]));

        // No single group has attr_a=value_c AND attr_b=value_b (value_c is
        // group 2's, value_b is group 1's) — cross-group combinations don't
        // count, unlike a plain (bare) AND at refinement level would.
        let expr = format!("{subject} : {{ {attr_a} = {value_c} AND {attr_b} = {value_b} }}");
        assert_eq!(eval(&expr, &store), HashSet::new());
    }

    #[test]
    fn group_cardinality_counts_satisfying_groups() {
        let (store, subject, attr_a, ..) = attribute_group_store();
        // Both group 1 and group 2 have an attr_a relationship, so
        // `{ attr_a = * }` is satisfied by 2 distinct groups.
        assert_eq!(
            eval(&format!("{subject} : [2..*] {{ {attr_a} = * }}"), &store),
            HashSet::from([subject])
        );
        assert_eq!(
            eval(&format!("{subject} : [3..*] {{ {attr_a} = * }}"), &store),
            HashSet::new()
        );
    }

    #[test]
    fn ungrouped_relationships_are_not_candidate_groups() {
        let attr_type = SctId::compose(9130, ComponentType::Concept, None).unwrap();
        let value = SctId::compose(9131, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        for c in [MI, attr_type, value] {
            b.add_concept(concept(c));
        }
        // The only matching relationship is ungrouped (relationshipGroup 0).
        b.add_relationship(Relationship {
            id: SctId::compose(4200, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            destination_id: value,
            relationship_group: 0,
            type_id: attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let store = b.build();

        // Braced (group) form: group 0 isn't a candidate group, so no match.
        assert_eq!(
            eval(&format!("{MI} : {{ {attr_type} = {value} }}"), &store),
            HashSet::new()
        );
        // Bare form: counts every matching relationship regardless of
        // group, including the ungrouped one — so this does match.
        assert_eq!(
            eval(&format!("{MI} : {attr_type} = {value}"), &store),
            HashSet::from([MI])
        );
    }

    #[test]
    fn and_or_refinement_evaluation() {
        let (store, attr_type, value_a, value_b) = refinement_store();
        let expr = format!("<< {DISEASE} : {attr_type} = {value_a} OR {attr_type} = {value_b}");
        assert_eq!(eval(&expr, &store), HashSet::from([DISEASE, MI]));

        let expr = format!("<< {DISEASE} : {attr_type} = {value_a} AND {attr_type} = {value_b}");
        assert_eq!(eval(&expr, &store), HashSet::new());
    }

    /// attr_child1 and attr_child2 are both IS-A children of attr_parent.
    /// MI has one relationship of each type, both pointing at `value`.
    fn attribute_name_hierarchy_store() -> (SnapshotStore, SctId, SctId, SctId, SctId) {
        let attr_parent = SctId::compose(9150, ComponentType::Concept, None).unwrap();
        let attr_child1 = SctId::compose(9151, ComponentType::Concept, None).unwrap();
        let attr_child2 = SctId::compose(9152, ComponentType::Concept, None).unwrap();
        let value = SctId::compose(9153, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [MI, attr_parent, attr_child1, attr_child2, value] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, attr_child1, attr_parent));
        b.add_relationship(is_a(2, attr_child2, attr_parent));
        for (item, type_id) in [(4400, attr_child1), (4401, attr_child2)] {
            b.add_relationship(Relationship {
                id: SctId::compose(item, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                source_id: MI,
                destination_id: value,
                relationship_group: 0,
                type_id,
                characteristic_type_id: constants::INFERRED_RELATIONSHIP,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
        }
        (b.build(), attr_parent, attr_child1, attr_child2, value)
    }

    #[test]
    fn hierarchy_prefixed_attribute_name_matches_multiple_types() {
        let (store, attr_parent, attr_child1, _attr_child2, value) =
            attribute_name_hierarchy_store();
        // A plain (unprefixed) attr_child1 only counts its own
        // relationship — one match, not enough for [2..*].
        let expr = format!("{MI} : [2..*] {attr_child1} = {value}");
        assert_eq!(eval(&expr, &store), HashSet::new());

        // `<<` on the attribute *name* pulls in both attr_child1's and
        // attr_child2's relationships, satisfying [2..*] — proving the
        // attribute name is evaluated as a full subExpressionConstraint
        // (spec/10), not matched by direct SctId equality.
        let expr = format!("{MI} : [2..*] << {attr_parent} = {value}");
        assert_eq!(eval(&expr, &store), HashSet::from([MI]));
    }

    /// MI has a `RelationshipConcreteValue` of `attr_type` with a numeric
    /// value of 10 and another (different type) with a string value.
    fn concrete_value_store() -> (SnapshotStore, SctId, SctId) {
        let attr_type = SctId::compose(9140, ComponentType::Concept, None).unwrap();
        let string_attr_type = SctId::compose(9141, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [MI, attr_type, string_attr_type] {
            b.add_concept(concept(c));
        }
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id: SctId::compose(4300, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::Number("10".to_string()),
            relationship_group: 0,
            type_id: attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id: SctId::compose(4301, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::String("250mg".to_string()),
            relationship_group: 0,
            type_id: string_attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        // Opposite wire types under the same attribute ids exercise the
        // required type-mismatch behavior. Nonzero groups also make them
        // candidates when a refinement is evaluated inside `{ ... }`.
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id: SctId::compose(4302, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::String("not-a-number".to_string()),
            relationship_group: 1,
            type_id: attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id: SctId::compose(4303, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::Number("250".to_string()),
            relationship_group: 2,
            type_id: string_attr_type,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        (b.build(), attr_type, string_attr_type)
    }

    #[test]
    fn numeric_concrete_value_comparisons() {
        let (store, attr_type, _) = concrete_value_store();
        assert_eq!(
            eval(&format!("{MI} : {attr_type} = #10"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} = #11"), &store),
            HashSet::new()
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} != #11"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} <= #10"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} < #10"), &store),
            HashSet::new()
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} >= #10"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : {attr_type} > #9"), &store),
            HashSet::from([MI])
        );
        // A String-typed concrete value never matches a numeric comparison.
        assert_eq!(
            eval(&format!("{MI} : {attr_type} = #250"), &store),
            HashSet::new()
        );
        assert_eq!(
            eval(&format!("{MI} : {{ [0..*] {attr_type} = #10 }}"), &store),
            HashSet::from([MI])
        );
    }

    #[test]
    fn string_concrete_value_comparisons() {
        let (store, _, string_attr_type) = concrete_value_store();
        assert_eq!(
            eval(&format!("{MI} : {string_attr_type} = \"250mg\""), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("{MI} : {string_attr_type} = \"500mg\""), &store),
            HashSet::new()
        );
        assert_eq!(
            eval(&format!("{MI} : {string_attr_type} != \"500mg\""), &store),
            HashSet::from([MI])
        );
        // Nor does it pass a string `!=`.
        // This attribute's one string equals the operand; its number is not
        // a string that differs from it.
        let (_, numeric_attr, _) = concrete_value_store();
        let mismatched = format!("{MI} : {numeric_attr} != \"not-a-number\"");
        assert!(eval(&mismatched, &store).is_empty());
        assert!(eval(&format!("{MI} : {string_attr_type} != #250"), &store).is_empty());
        // A Number-typed concrete value never matches a string comparison.
        assert_eq!(
            eval(&format!("{MI} : {string_attr_type} = \"10\""), &store),
            HashSet::new()
        );
        assert_eq!(
            eval(
                &format!("{MI} : {{ [0..*] {string_attr_type} = \"250mg\" }}"),
                &store
            ),
            HashSet::from([MI])
        );
    }

    #[test]
    fn concrete_string_set_matches_any_member() {
        let (store, _, string_attr_type) = concrete_value_store();
        // MI's actual value is "250mg" — matches because it's one of the
        // set, not because it's the first or only one.
        assert_eq!(
            eval(
                &format!("{MI} : {string_attr_type} = (\"500mg\" \"250mg\")"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("{MI} : {string_attr_type} = (\"500mg\" \"1000mg\")"),
                &store
            ),
            HashSet::new()
        );
        // MI's only string is in the set, so none passes `!=`.
        assert_eq!(
            eval(
                &format!("{MI} : {string_attr_type} != (\"500mg\" \"250mg\")"),
                &store
            ),
            HashSet::new()
        );
    }

    /// ROOT and FINDING are active; DISEASE is inactive.
    fn concept_filter_store() -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(concept(FINDING));
        b.add_concept(Concept {
            active: false,
            ..concept(DISEASE)
        });
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.build()
    }

    #[test]
    fn concept_filter_active_restricts_by_the_concepts_own_active_flag() {
        let store = concept_filter_store();
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ C active = true }}}}"), &store),
            HashSet::from([ROOT, FINDING])
        );
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ C active = false }}}}"), &store),
            HashSet::from([DISEASE])
        );
        // `!=` negates.
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ C active != true }}}}"), &store),
            HashSet::from([DISEASE])
        );
        // `*` is a no-op — matches regardless of active status.
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ C active = * }}}}"), &store),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
    }

    #[test]
    fn concept_filter_chains_and_combines_with_and_list() {
        let store = concept_filter_store();
        // Two chained `{{ }}` blocks: the second only sees what the
        // first already let through.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C active = true }}}} {{{{ C active = false }}}}"),
                &store
            ),
            HashSet::new()
        );
        // A comma-separated (AND'd) filter list within one block behaves
        // the same as chaining when both filters are on the same field.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C active = true, active = false }}}}"),
                &store
            ),
            HashSet::new()
        );
    }

    /// ROOT and DISEASE are primitive; FINDING is defined.
    fn definition_status_store() -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(Concept {
            definition_status_id: constants::DEFINED,
            ..concept(FINDING)
        });
        b.add_concept(concept(DISEASE));
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.build()
    }

    #[test]
    fn concept_filter_definition_status_restricts_by_primitive_or_defined() {
        let store = definition_status_store();
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatus = primitive }}}}"),
                &store
            ),
            HashSet::from([ROOT, DISEASE])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatus = defined }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        // `!=` negates.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatus != primitive }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        // A `definitionStatusTokenSet` with both values is a no-op
        // (matches everything, since every legal value is primitive or
        // defined).
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatus = (primitive defined) }}}}"),
                &store
            ),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
    }

    /// ROOT is in module_a; FINDING and DISEASE are in module_b.
    fn module_filter_store() -> (SnapshotStore, SctId, SctId) {
        let module_a = SctId::compose(9160, ComponentType::Concept, None).unwrap();
        let module_b = SctId::compose(9161, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [module_a, module_b] {
            b.add_concept(concept(c));
        }
        b.add_concept(Concept {
            module_id: module_a,
            ..concept(ROOT)
        });
        b.add_concept(Concept {
            module_id: module_b,
            ..concept(FINDING)
        });
        b.add_concept(Concept {
            module_id: module_b,
            ..concept(DISEASE)
        });
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        (b.build(), module_a, module_b)
    }

    #[test]
    fn concept_filter_module_restricts_by_module_id() {
        let (store, module_a, module_b) = module_filter_store();
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C moduleId = {module_a} }}}}"),
                &store
            ),
            HashSet::from([ROOT])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C moduleId = {module_b} }}}}"),
                &store
            ),
            HashSet::from([FINDING, DISEASE])
        );
        // `!=` negates.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C moduleId != {module_a} }}}}"),
                &store
            ),
            HashSet::from([FINDING, DISEASE])
        );
        // The value can be a full hierarchy expression, not just a plain
        // concept reference — same `subExpressionConstraint` treatment
        // as attribute names/values.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C moduleId = ({module_a} OR {module_b}) }}}}"),
                &store
            ),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C moduleId = ({module_a} {module_b}) }}}}"),
                &store
            ),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
        assert!(eval(
            &format!("<< {ROOT} {{{{ C moduleId != ({module_a} {module_b}) }}}}"),
            &store
        )
        .is_empty());
    }

    /// ROOT is 2019-01-31; FINDING is 2019-07-31; DISEASE is 2020-07-31.
    fn effective_time_store() -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        b.add_concept(Concept {
            effective_time: EffectiveTime::new_unchecked(20190131),
            ..concept(ROOT)
        });
        b.add_concept(concept(FINDING));
        b.add_concept(Concept {
            effective_time: EffectiveTime::new_unchecked(20200731),
            ..concept(DISEASE)
        });
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.build()
    }

    #[test]
    fn concept_filter_effective_time_restricts_by_comparison() {
        let store = effective_time_store();
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C effectiveTime = \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C effectiveTime != \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([ROOT, DISEASE])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C effectiveTime < \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([ROOT])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C effectiveTime >= \"20190731\" }}}}"),
                &store
            ),
            HashSet::from([FINDING, DISEASE])
        );
        // A `timeValueSet` ORs across the values.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C effectiveTime = (\"20190131\" \"20200731\") }}}}"),
                &store
            ),
            HashSet::from([ROOT, DISEASE])
        );
    }

    #[test]
    fn effective_time_comparisons_differ_exactly_at_the_boundary() {
        let actual = EffectiveTime::new_unchecked(20190731);
        // Results against the day before, the same day, and the day after.
        for (op, expected) in [
            (TimeComparisonOp::Eq, [false, true, false]),
            (TimeComparisonOp::NotEq, [true, false, true]),
            (TimeComparisonOp::Le, [false, true, true]),
            (TimeComparisonOp::Lt, [false, false, true]),
            (TimeComparisonOp::Ge, [true, true, false]),
            (TimeComparisonOp::Gt, [true, false, false]),
        ] {
            let results = [20190730, 20190731, 20190801]
                .map(|v| time_comparison_matches(op, actual, EffectiveTime::new_unchecked(v)));
            assert_eq!(results, expected, "{op:?}");
        }
    }

    #[test]
    fn concrete_strings_match_only_inside_a_real_role_group() {
        // spec/10: group 0 means "ungrouped", so `{ }` never matches it, and
        // both attributes must hold in the same group.
        let (a, b_type) = (constants::CORE_MODULE, constants::PRIMITIVE);
        let mut b = SnapshotStore::builder();
        let rows = [
            // ROOT: both values, ungrouped.
            (1, ROOT, 0, a, "x"),
            (2, ROOT, 0, b_type, "y"),
            // MI: both values, in one group.
            (3, MI, 1, a, "x"),
            (4, MI, 1, b_type, "y"),
            // FINDING: the same values, in different groups.
            (5, FINDING, 1, a, "x"),
            (6, FINDING, 2, b_type, "y"),
        ];
        for c in [ROOT, MI, FINDING, a, b_type] {
            b.add_concept(concept(c));
        }
        for (item, source_id, relationship_group, type_id, value) in rows {
            b.add_relationship_concrete_value(RelationshipConcreteValue {
                id: SctId::compose(9500 + item, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                source_id,
                value: ConcreteValue::String(value.to_string()),
                relationship_group,
                type_id,
                characteristic_type_id: constants::INFERRED_RELATIONSHIP,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
        }
        let store = b.build();
        assert_eq!(
            eval(&format!("* : {{ {a} = \"x\", {b_type} = \"y\" }}"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(&format!("* : {a} = \"x\", {b_type} = \"y\""), &store),
            HashSet::from([ROOT, MI, FINDING])
        );
    }

    #[test]
    fn stated_relationships_never_match_a_refinement() {
        // spec/10 rule 6: attribute matching uses active *inferred* rows
        // only. Stated axioms live in the OWL refset (spec/07), and a
        // release ships both views of the same concept — so a fixture with
        // only a stated row is what proves the filter is doing work. Every
        // other fixture in this file is inferred-only, which would let a
        // regressed `is_inferred()` check pass unnoticed.
        let attr_type = SctId::compose(9150, ComponentType::Concept, None).unwrap();
        let value = SctId::compose(9151, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [ROOT, MI, attr_type, value] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, MI, ROOT));
        b.add_relationship(Relationship {
            id: SctId::compose(4400, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            destination_id: value,
            relationship_group: 0,
            type_id: attr_type,
            characteristic_type_id: constants::STATED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        // Same shape as the stated row, but concrete-valued.
        let numeric_attr = SctId::compose(9152, ComponentType::Concept, None).unwrap();
        b.add_concept(concept(numeric_attr));
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id: SctId::compose(4401, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::Number("10".to_string()),
            relationship_group: 0,
            type_id: numeric_attr,
            characteristic_type_id: constants::STATED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let store = b.build();

        assert!(
            eval(&format!("<< {ROOT} : {attr_type} = {value}"), &store).is_empty(),
            "a stated relationship must not satisfy a refinement"
        );
        assert!(
            eval(&format!("<< {ROOT} : {numeric_attr} = #10"), &store).is_empty(),
            "a stated concrete value must not satisfy a refinement"
        );
        // Nor does it count for `!=`, so there is no row to be outside.
        assert!(eval(&format!("<< {ROOT} : {attr_type} != *"), &store).is_empty());
        assert_eq!(
            eval(
                &format!("<< {ROOT} : [0..0] {attr_type} != {value}"),
                &store
            ),
            HashSet::from([ROOT, MI])
        );
    }

    #[test]
    fn a_group_of_only_concrete_values_can_satisfy_an_attribute_group() {
        // spec/10: candidate role groups come from both relationship views.
        // A group whose only rows are `RelationshipConcreteValue`s — a drug
        // strength with no co-grouped substance row — used to be invisible
        // to `{ }`, since candidacy was collected from `Relationship` rows
        // alone.
        let strength = SctId::compose(9160, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        for c in [ROOT, MI, strength] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, MI, ROOT));
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id: SctId::compose(4410, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::Number("750".to_string()),
            relationship_group: 1,
            type_id: strength,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let store = b.build();

        assert_eq!(
            eval(&format!("<< {ROOT} : {{ {strength} > #500 }}"), &store),
            HashSet::from([MI])
        );
        // The group scope still bites: a value the comparison excludes
        // leaves no satisfying group.
        assert!(eval(&format!("<< {ROOT} : {{ {strength} > #900 }}"), &store).is_empty());
        // Group 0 is "ungrouped", never a candidate group — unchanged.
        assert!(eval(&format!("<< {ROOT} : {{ {strength} = #750 }}"), &store).len() == 1);
    }

    fn description_store() -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, MI] {
            b.add_concept(concept(c));
        }
        // The description-type metadata concepts, so an expression *over*
        // them has something to evaluate against: spec/10 rule 2 makes an
        // absent concept the empty set, which would silently make every
        // `typeId` filter match nothing. A real release always carries
        // them; a hand-built fixture has to say so.
        for c in [
            constants::FULLY_SPECIFIED_NAME,
            constants::SYNONYM,
            constants::TEXT_DEFINITION,
        ] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, MI, FINDING));
        let described =
            |item: u64, concept_id: SctId, type_id: SctId, term: &str, active: bool| Description {
                id: SctId::compose(item, ComponentType::Description, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active,
                module_id: constants::CORE_MODULE,
                concept_id,
                language_code: "en".to_string(),
                type_id,
                term: term.to_string(),
                case_significance_id: constants::CASE_INSENSITIVE,
            };
        b.add_descriptions([
            described(
                5001,
                MI,
                constants::FULLY_SPECIFIED_NAME,
                "Myocardial infarction (disorder)",
                true,
            ),
            described(5002, MI, constants::SYNONYM, "Heart attack", true),
            described(5003, MI, constants::SYNONYM, "Cardiac infarct", false),
            described(
                5004,
                FINDING,
                constants::FULLY_SPECIFIED_NAME,
                "Clinical finding (finding)",
                true,
            ),
            described(
                5005,
                FINDING,
                constants::TEXT_DEFINITION,
                "A finding observed in a patient.",
                true,
            ),
        ]);
        b.build()
    }

    #[test]
    fn numeric_active_filters_match_the_same_rows_as_words() {
        let mut builder = SnapshotStore::builder();
        builder.add_concept(concept(ROOT)).add_concept(Concept {
            active: false,
            ..concept(MI)
        });
        builder.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000001",
            20190731,
            false,
            ICD10_MAP,
            ROOT,
        ));
        builder.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000002",
            20190731,
            true,
            ICD10_MAP,
            MI,
        ));
        let store = builder.build();
        let descriptions = description_store();
        for (prefix, snapshot, active, inactive) in [
            ("* {{ C", &store, HashSet::from([ROOT]), HashSet::from([MI])),
            (
                "* {{ D",
                &descriptions,
                HashSet::from([MI, FINDING]),
                HashSet::from([MI]),
            ),
            (
                "^ * {{ M",
                &store,
                HashSet::from([MI]),
                HashSet::from([ROOT]),
            ),
        ] {
            for (op, digit, word, expected) in [
                ("=", "1", "true", &active),
                ("!=", "0", "false", &active),
                ("=", "0", "false", &inactive),
                ("!=", "1", "true", &inactive),
            ] {
                for value in [digit, word] {
                    let query = format!("{prefix} active {op} {value} }}}}");
                    assert_eq!(&eval(&query, snapshot), expected, "{query}");
                }
            }
        }
        assert_eq!(
            eval("^R 138875005 {{ M active = 0 }}", &store),
            HashSet::from([ICD10_MAP])
        );
    }

    #[test]
    fn description_id_and_other_filters_must_match_one_row() {
        let store = description_store();
        let [fsn, syn, retired, other] = [5001, 5002, 5003, 5004]
            .map(|n| SctId::compose(n, ComponentType::Description, None).unwrap());
        let query = |body: String| eval(&format!("* {{{{ D {body} }}}}"), &store);
        assert_eq!(
            eval(&format!("* {{{{ ID = ({syn}) }}}}"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            query(format!("id = ({syn}/*or*/{other})")),
            HashSet::from([MI, FINDING])
        );
        assert!(query(format!("id = {fsn}, term = \"heart\"")).is_empty());
        assert_eq!(
            query(format!("id != {fsn}, term = \"heart\"")),
            HashSet::from([MI])
        );
        assert_eq!(
            query(format!("id != ({fsn} {syn})")),
            HashSet::from([FINDING])
        );
        assert!(query(format!("id = {retired}")).is_empty());
        assert_eq!(
            query(format!("id = {retired}, active = 0")),
            HashSet::from([MI])
        );
    }

    #[test]
    fn unassigned_time_has_no_order_or_equality_with_published_dates() {
        let store = description_store();
        for op in ["=", "<", "<=", ">", ">="] {
            assert!(eval(&format!("* {{{{ C effectiveTime {op} \"\" }}}}"), &store).is_empty());
        }
        assert_eq!(
            eval(r#"* {{ C effectiveTime != "" }}"#, &store),
            eval("*", &store)
        );
        assert_eq!(
            eval(r#"* {{ D effectiveTime = (""/*or*/"20190731") }}"#, &store),
            HashSet::from([MI, FINDING])
        );
        assert!(eval(r#"* {{ D effectiveTime != ("20190731" "") }}"#, &store).is_empty());
        let mut builder = SnapshotStore::builder();
        builder.add_simple_member(simple_member(
            "80000000-0000-4000-8000-000000000001",
            20190731,
            true,
            ICD10_MAP,
            ROOT,
        ));
        let store = builder.build();
        assert!(eval(r#"^ * {{ M effectiveTime = "" }}"#, &store).is_empty());
        assert_eq!(
            eval(r#"^ * {{ M effectiveTime != "" }}"#, &store),
            HashSet::from([ROOT])
        );
    }

    #[test]
    fn description_filter_term_matching() {
        let store = description_store();
        // The grammar's default `match:` type: each search word must
        // prefix some word of the term, in any order.
        assert_eq!(
            eval("<< 138875005 {{ term = \"heart\" }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("<< 138875005 {{ D term = \"att heart\" }}", &store),
            HashSet::from([MI]),
            "word order doesn't matter"
        );
        assert_eq!(
            eval("<< 138875005 {{ D term = \"myocard\" }}", &store),
            HashSet::from([MI]),
            "a prefix of a word matches"
        );
        assert!(
            eval("<< 138875005 {{ D term = \"eart\" }}", &store).is_empty(),
            "mid-word substrings do not — that's what `match:` means"
        );
        // Punctuation separates words: every SNOMED FSN ends in a
        // parenthesized semantic tag, so `term = "disorder"` matching
        // nothing would make the most obvious query anyone writes useless.
        assert_eq!(
            eval("<< 138875005 {{ D term = \"disorder\" }}", &store),
            HashSet::from([MI]),
            "a semantic tag is a word, not part of one"
        );
        assert_eq!(
            eval("<< 138875005 {{ D term = \"(disorder)\" }}", &store),
            HashSet::from([MI]),
            "and searching with the punctuation behaves the same"
        );
        assert_eq!(
            eval(
                "<< 138875005 {{ D term = (\"finding\" \"heart\") }}",
                &store
            ),
            HashSet::from([FINDING, MI]),
            "a term set is OR'd"
        );
    }

    #[test]
    fn nested_refinements_do_not_multiply_work_per_concept() {
        // An attribute's name and value sets don't depend on the concept
        // being tested, so they are evaluated once per constraint. When
        // they were evaluated per candidate instead, a refinement whose
        // *value* was itself a refinement re-ran the inner query once per
        // concept, and nesting multiplied by the concept count at every
        // level: this expression took 39 seconds against an eight-concept
        // store (found by the `ecl_evaluate` fuzz target's slow-unit
        // report). If that regresses, this test stops finishing rather
        // than failing — a hang in CI is the signal.
        let mut b = SnapshotStore::builder();
        for item in 0..30u64 {
            b.add_concept(concept(
                SctId::compose(1500 + item, ComponentType::Concept, None).unwrap(),
            ));
        }
        let store = b.build();
        let attr = SctId::compose(1500, ComponentType::Concept, None).unwrap();

        let mut expr = format!("*: {attr} = *");
        for _ in 0_i32..10_i32 {
            expr = format!("{expr} : {attr} = *");
        }
        assert!(
            eval(&expr, &store).is_empty(),
            "no concept has attributes, so the answer is empty — the point \
             is that it arrives at all"
        );
    }

    #[test]
    fn description_filter_typed_search_terms() {
        // spec/10: `match:` is the default and spells out what a bare
        // term already does; `wild:` reads `*` as any run of characters;
        // `exact:` is a case-sensitive whole-term equality.
        let store = description_store();
        assert_eq!(
            eval("<< 138875005 {{ D term = match:\"heart\" }}", &store),
            eval("<< 138875005 {{ D term = \"heart\" }}", &store),
            "the explicit prefix spells out the default"
        );
        assert_eq!(
            eval("<< 138875005 {{ D term = wild:\"*attack\" }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("<< 138875005 {{ D term = wild:\"heart*\" }}", &store),
            HashSet::from([MI])
        );
        assert!(
            eval("<< 138875005 {{ D term = wild:\"attack\" }}", &store).is_empty(),
            "wild matches the whole term, so a bare word must match it entirely"
        );
        // `exact:` is case-sensitive — the property that distinguishes it
        // from `match:` on a single full word.
        assert_eq!(
            eval("<< 138875005 {{ D term = exact:\"Heart attack\" }}", &store),
            HashSet::from([MI])
        );
        assert!(eval("<< 138875005 {{ D term = exact:\"heart attack\" }}", &store).is_empty());
        assert!(eval("<< 138875005 {{ D term = exact:\"Heart\" }}", &store).is_empty());
        // A search term with nothing to match — empty, or all
        // punctuation — matches nothing rather than silently disabling
        // the filter and returning the whole hierarchy.
        assert!(eval("<< 138875005 {{ D term = \"\" }}", &store).is_empty());
        assert!(eval("<< 138875005 {{ D term = \"-\" }}", &store).is_empty());
        assert!(eval("<< 138875005 {{ D term = match:\"()\" }}", &store).is_empty());
        // A set may mix types.
        assert_eq!(
            eval(
                "<< 138875005 {{ D term = (exact:\"Heart attack\" wild:\"*finding*\") }}",
                &store
            ),
            HashSet::from([MI, FINDING])
        );
        // `regex:` is named when the opt-in `regex` feature is off, and
        // evaluates regular expressions when it is on.
        #[cfg(not(feature = "regex"))]
        {
            assert!(matches!(
                parse("<< 138875005 {{ D term = regex:\"he.*\" }}"),
                Err(crate::error::EclError::NotYetImplemented { .. })
            ));
            // A hand-built AST with SearchType::Regex never panics even
            // when the `regex` feature is disabled.
            let hand_built = ExpressionConstraint::DescriptionFilter {
                inner: Box::new(parse("*").unwrap()),
                filters: vec![DescriptionFilterKind::Term(TermFilter {
                    negated: false,
                    values: vec![SearchTerm {
                        search_type: SearchType::Regex,
                        text: "Heart".to_owned(),
                    }],
                })],
            };
            assert!(evaluate(&hand_built, &store).is_empty());
        }
        #[cfg(feature = "regex")]
        {
            assert_eq!(
                eval(
                    r#"<< 138875005 {{ D term = regex:"^Heart\\s+attack$" }}"#,
                    &store
                ),
                HashSet::from([MI])
            );
            assert!(eval(
                r#"<< 138875005 {{ D term = regex:"^heart\\s+attack$" }}"#,
                &store
            )
            .is_empty());
            assert_eq!(
                eval(
                    r#"<< 138875005 {{ D term = regex:"(?i)^heart\\s+attack$" }}"#,
                    &store
                ),
                HashSet::from([MI])
            );
            assert_eq!(
                eval(
                    r#"<< 138875005 {{ D term = regex:"\\(disorder\\)$" }}"#,
                    &store
                ),
                HashSet::from([MI])
            );
            assert_eq!(
                eval(
                    r#"<< 138875005 {{ D term = (exact:"Heart attack" regex:"finding\\)$") }}"#,
                    &store
                ),
                HashSet::from([MI, FINDING])
            );
            assert_eq!(
                eval(
                    r#"<< 138875005 {{ D term != regex:"Heart|Myocardial" }}"#,
                    &store
                ),
                HashSet::from([FINDING])
            );
            assert!(matches!(
                parse(r#"<< 138875005 {{ D term = regex:"[unclosed" }}"#),
                Err(crate::error::EclError::InvalidRegex { .. })
            ));
            // A hand-built invalid regex AST never panics during evaluation.
            let hand_built = ExpressionConstraint::DescriptionFilter {
                inner: Box::new(parse("*").unwrap()),
                filters: vec![DescriptionFilterKind::Term(TermFilter {
                    negated: false,
                    values: vec![SearchTerm {
                        search_type: SearchType::Regex,
                        text: "[unclosed".to_owned(),
                    }],
                })],
            };
            assert!(evaluate(&hand_built, &store).is_empty());
        }
    }

    #[test]
    fn description_filter_is_active_only_by_default() {
        let store = description_store();
        // "Cardiac infarct" is an inactive description, so it doesn't
        // surface unless the block says something about `active`.
        assert!(eval("<< 138875005 {{ D term = \"cardiac\" }}", &store).is_empty());
        assert_eq!(
            eval(
                "<< 138875005 {{ D term = \"cardiac\", active = false }}",
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                "<< 138875005 {{ D term = \"cardiac\", active = * }}",
                &store
            ),
            HashSet::from([MI])
        );
    }

    #[test]
    fn description_filter_module_and_effective_time() {
        // spec/10: these filter the *description's* own columns, not its
        // concept's — a description can be edited in a later release, or
        // contributed by an extension module, without the concept moving.
        let extension_module = SctId::compose(9200, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        for c in [ROOT, MI, FINDING, constants::CORE_MODULE, extension_module] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, MI, ROOT));
        b.add_relationship(is_a(2, FINDING, ROOT));
        let described = |item: u64, concept_id: SctId, module: SctId, time: u32| Description {
            id: SctId::compose(item, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(time),
            active: true,
            module_id: module,
            concept_id,
            language_code: "en".to_string(),
            type_id: constants::SYNONYM,
            term: format!("Term {item}"),
            case_significance_id: constants::CASE_INSENSITIVE,
        };
        b.add_descriptions([
            described(8001, MI, constants::CORE_MODULE, 20190731),
            described(8002, FINDING, extension_module, 20240101),
        ]);
        let store = b.build();

        let core = constants::CORE_MODULE;
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ D moduleId = {core} }}}}"), &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D moduleId = {extension_module} }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ D moduleId != {core} }}}}"), &store),
            HashSet::from([FINDING])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D effectiveTime >= \"20200101\" }}}}"),
                &store
            ),
            HashSet::from([FINDING]),
            "the description's own effectiveTime, not the concept's"
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D effectiveTime = (\"20190731\" \"20240101\") }}}}"),
                &store
            ),
            HashSet::from([MI, FINDING])
        );
        // Same block, same description.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D moduleId = {core}, effectiveTime < \"20200101\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
    }

    #[test]
    fn description_filter_dialect_id_and_acceptability() {
        // spec/10: a dialect filter asks whether the description is an
        // active member of that language refset — the question
        // `SnapshotStore::acceptability` already answers — optionally
        // narrowed to preferred or acceptable.
        let us = constants::US_ENGLISH_LANGUAGE_REFSET;
        let gb = constants::GB_ENGLISH_LANGUAGE_REFSET;
        let mut b = SnapshotStore::builder();
        for c in [ROOT, MI, FINDING] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, MI, ROOT));
        b.add_relationship(is_a(2, FINDING, ROOT));

        let described = |item: u64, concept_id: SctId, term: &str| Description {
            id: SctId::compose(item, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id,
            language_code: "en".to_string(),
            type_id: constants::SYNONYM,
            term: term.to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        };
        let mi_term = described(7001, MI, "Heart attack");
        let finding_term = described(7002, FINDING, "Clinical finding");
        let member = |uuid: u128, refset: SctId, description: SctId, acceptability: SctId| {
            LanguageRefsetMember {
                core: RefsetMemberCore {
                    id: MemberId::from_u128(uuid),
                    effective_time: EffectiveTime::new_unchecked(20190731),
                    active: true,
                    module_id: constants::CORE_MODULE,
                    refset_id: refset,
                    referenced_component_id: description,
                },
                acceptability_id: acceptability,
            }
        };
        b.add_language_member(member(1, us, mi_term.id, constants::PREFERRED));
        b.add_language_member(member(2, gb, mi_term.id, constants::ACCEPTABLE));
        b.add_language_member(member(3, us, finding_term.id, constants::ACCEPTABLE));
        b.add_descriptions([mi_term, finding_term]);
        let store = b.build();

        // Membership alone, no acceptability named.
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ D dialectId = {us} }}}}"), &store),
            HashSet::from([MI, FINDING])
        );
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ D dialectId = {gb} }}}}"), &store),
            HashSet::from([MI])
        );
        // Appendix C aliases resolve to the same canonical refset ids at
        // parse time, including alias sets and acceptability constraints.
        assert_eq!(
            eval(&format!("<< {ROOT} {{{{ D dialect = en-us }}}}"), &store),
            eval(&format!("<< {ROOT} {{{{ D dialectId = {us} }}}}"), &store)
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialect = (en-us (preferred) en-gb (acceptable)) }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        // Narrowed by acceptability — the classic "preferred in US
        // English" query.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialectId = {us} (preferred) }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialectId = {us} (acceptable) }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        // A set covers both, and `prefer`/`accept` are the same tokens.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialectId = {us} (prefer accept) }}}}"),
                &store
            ),
            HashSet::from([MI, FINDING])
        );
        // The same description must satisfy every filter in the block: MI
        // is preferred in US English, and that description says "heart".
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialectId = {us} (preferred), term = \"heart\" }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert!(eval(
            &format!("<< {ROOT} {{{{ D dialectId = {gb} (preferred) }}}}"),
            &store
        )
        .is_empty());
        // A refset the store knows nothing about: no members, no match.
        assert!(eval(&format!("<< {ROOT} {{{{ D dialectId = {MI} }}}}"), &store).is_empty());

        // A dialectIdSet ORs entries, while each entry may carry its own
        // acceptability. `!=` negates the whole set.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialectId = ({us} (acceptable) {gb} (preferred)) }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialectId != ({us} (preferred) {gb} (acceptable)) }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        // A trailing set applies to every dialect entry. If an entry also
        // has a set, both constraints apply to its one acceptability.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ D dialectId = ({us} {gb}) (acceptable) }}}}"),
                &store
            ),
            HashSet::from([MI, FINDING])
        );
        assert_eq!(
            eval(
                &format!(
                    "<< {ROOT} {{{{ D dialectId = ({us} (preferred) {gb} (acceptable)) (acceptable) }}}}"
                ),
                &store
            ),
            HashSet::from([MI])
        );
        // The concept-reference acceptability spelling is equivalent to
        // its token for the standard metadata identifiers.
        assert_eq!(
            eval(
                &format!(
                    "<< {ROOT} {{{{ D dialectId = ({us} ({} |Preferred|)) }}}}",
                    constants::PREFERRED
                ),
                &store
            ),
            HashSet::from([MI])
        );
    }

    #[test]
    fn description_filter_language() {
        // spec/10: `language` matches the description's own languageCode
        // column. The code is a bare word — the reason the lexer stopped
        // treating unknown words as errors.
        let mut b = SnapshotStore::builder();
        for c in [ROOT, MI, FINDING] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, MI, ROOT));
        b.add_relationship(is_a(2, FINDING, ROOT));
        let described = |item: u64, concept_id: SctId, language: &str, term: &str| Description {
            id: SctId::compose(item, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id,
            language_code: language.to_string(),
            type_id: constants::SYNONYM,
            term: term.to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        };
        b.add_descriptions([
            described(6001, MI, "en", "Heart attack"),
            described(6002, FINDING, "sv", "Klinisk fynd"),
        ]);
        let store = b.build();

        assert_eq!(
            eval("<< 138875005 {{ D language = en }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("<< 138875005 {{ D language = sv }}", &store),
            HashSet::from([FINDING])
        );
        // Case-insensitive, since RF2 writes the column lowercase and a
        // query shouldn't have to know that.
        assert_eq!(
            eval("<< 138875005 {{ D language = EN }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("<< 138875005 {{ D language = (en sv) }}", &store),
            HashSet::from([MI, FINDING]),
            "a code set is OR'd"
        );
        assert_eq!(
            eval("<< 138875005 {{ D language != en }}", &store),
            HashSet::from([FINDING])
        );
        // Same block, same description: an English *synonym* saying
        // "heart".
        assert_eq!(
            eval(
                "<< 138875005 {{ D language = en, term = \"heart\" }}",
                &store
            ),
            HashSet::from([MI])
        );
        assert!(eval(
            "<< 138875005 {{ D language = sv, term = \"heart\" }}",
            &store
        )
        .is_empty());
    }

    #[test]
    fn description_filter_type_id_form() {
        // spec/10: `typeId` asks `type`'s question with a concept
        // expression, for callers generating queries rather than writing
        // them.
        let store = description_store();
        let fsn = constants::FULLY_SPECIFIED_NAME;
        let synonym = constants::SYNONYM;
        assert_eq!(
            eval(&format!("<< 138875005 {{{{ D typeId = {fsn} }}}}"), &store),
            eval("<< 138875005 {{ D type = fsn }}", &store)
        );
        assert_eq!(
            eval(
                &format!("<< 138875005 {{{{ D typeId = ({fsn} OR {synonym}) }}}}"),
                &store
            ),
            eval("<< 138875005 {{ D type = (fsn syn) }}", &store),
            "an expression covers what the token set covers"
        );
        assert_eq!(
            eval(&format!("<< 138875005 {{{{ D typeId != {fsn} }}}}"), &store),
            eval("<< 138875005 {{ D type != fsn }}", &store)
        );
    }

    #[test]
    fn description_filter_type_and_conjunction() {
        let store = description_store();
        assert_eq!(
            eval("<< 138875005 {{ D type = fsn }}", &store),
            HashSet::from([FINDING, MI])
        );
        assert_eq!(
            eval("<< 138875005 {{ D type = syn }}", &store),
            HashSet::from([MI])
        );
        assert_eq!(
            eval("<< 138875005 {{ D type = def, active = true }}", &store),
            HashSet::from([FINDING])
        );
        // Both filters must hold of the *same* description: MI has an FSN
        // and a description matching "heart", but no FSN matching "heart".
        assert!(eval("<< 138875005 {{ D type = fsn, term = \"heart\" }}", &store).is_empty());
        assert_eq!(
            eval("<< 138875005 {{ D type = syn, term = \"heart\" }}", &store),
            HashSet::from([MI])
        );
        // `!=` applies per description: both concepts have some active
        // non-FSN description.
        assert_eq!(
            eval("<< 138875005 {{ D type != fsn }}", &store),
            HashSet::from([FINDING, MI])
        );
    }

    #[test]
    fn concept_filter_definition_status_id() {
        // spec/10: the concept-expression form of the definition status
        // filter, alongside the `primitive`/`defined` keyword form.
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(Concept {
            definition_status_id: constants::DEFINED,
            ..concept(MI)
        });
        b.add_concept(concept(FINDING));
        b.add_relationship(is_a(1, MI, ROOT));
        b.add_relationship(is_a(2, FINDING, ROOT));
        // The definition status concepts themselves, so an expression over
        // them has something to evaluate against.
        b.add_concept(concept(constants::PRIMITIVE));
        b.add_concept(concept(constants::DEFINED));
        let store = b.build();

        let defined = constants::DEFINED;
        let primitive = constants::PRIMITIVE;
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatusId = {defined} }}}}"),
                &store
            ),
            HashSet::from([MI])
        );
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatusId != {defined} }}}}"),
                &store
            ),
            HashSet::from([ROOT, FINDING])
        );
        // It takes a full expression, not just one id — the whole point of
        // the `Id` form over the keyword form.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatusId = ({primitive} OR {defined}) }}}}"),
                &store
            ),
            HashSet::from([ROOT, FINDING, MI])
        );
        // And it agrees with the keyword form on the same question.
        assert_eq!(
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatusId = {defined} }}}}"),
                &store
            ),
            eval(
                &format!("<< {ROOT} {{{{ C definitionStatus = defined }}}}"),
                &store
            )
        );
    }

    #[test]
    fn prepared_filter_helpers_reject_mismatched_internal_shapes() {
        let search = SearchTerm {
            search_type: SearchType::Exact,
            text: "value".into(),
        };

        let member_literal = PreparedMemberFilter::Literal;
        assert!(!member_literal.concept_matches(Some(ROOT), false));
        assert!(!member_literal.term_matches(Some("value"), std::slice::from_ref(&search), false));
        assert!(
            !PreparedMemberFilter::Concepts(HashSet::from([ROOT])).term_matches(
                Some("value"),
                std::slice::from_ref(&search),
                false
            )
        );
        assert!(!PreparedMemberFilter::Term(vec![PreparedSearch::Exact])
            .concept_matches(Some(ROOT), false));
        assert!(!PreparedMemberFilter::Concepts(HashSet::from([ROOT])).concept_matches(None, true));

        let description_literal = PreparedDescriptionFilter::Literal;
        assert!(!description_literal.id_matches(ROOT, false));
        assert!(!description_literal.term_matches("value", &[search], false));
        assert!(!PreparedConceptFilter::Literal.matches(ROOT, false));

        assert!(!numeric_matches(NumericComparisonOp::Eq, "invalid", "1"));
        assert!(numeric_matches(NumericComparisonOp::Ge, "2", "1"));
        assert!(!numeric_matches(NumericComparisonOp::NotEq, "invalid", "1"));

        let referenced_member_filter = MemberFilterKind::ReferencedMemberId(TermFilter {
            negated: false,
            values: vec![SearchTerm {
                search_type: SearchType::Exact,
                text: "value".into(),
            }],
        });
        let core = RefsetMemberCore {
            id: MemberId::parse("80000000-0000-4000-8000-000000000199").unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            refset_id: ICD10_MAP,
            referenced_component_id: MI,
        };
        assert!(!member_filter_matches(
            &referenced_member_filter,
            &PreparedMemberFilter::Term(vec![PreparedSearch::Exact]),
            &core,
            &TypedFields::default()
        ));
    }

    /// Decimal literals compare exactly, never through `f64`
    /// (spec/10-ecl-refinements.md "Concrete value comparisons").
    #[test]
    fn decimal_comparison_is_exact() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let cases = [
            ("9007199254740993", "9007199254740992", Greater),
            ("9007199254740992", "9007199254740993", Less),
            ("0.30000000000000001", "0.3", Greater),
            ("1.50", "1.5", Equal),
            ("+007", "7.000", Equal),
            ("-0", "0.0", Equal),
            ("-0.0", "+0", Equal),
            ("-1", "1", Less),
            ("1", "-1", Greater),
            ("-2.5", "-2.25", Less),
            ("-2.25", "-2.5", Greater),
            ("10", "9.99", Greater),
            ("0.5", "0.25", Greater),
            ("0.5", "0.51", Less),
            (
                "123456789012345678901234567890",
                "123456789012345678901234567891",
                Less,
            ),
        ];
        for (a, b, expected) in cases {
            assert_eq!(compare_decimal(a, b), Some(expected), "{a} vs {b}");
        }
        for bad in [
            "", "-", "+", ".5", "5.", "1e5", "inf", "NaN", "1.2.3", "--1", "1_0", "١",
        ] {
            assert_eq!(compare_decimal(bad, "1"), None, "{bad:?}");
            assert_eq!(compare_decimal("1", bad), None, "{bad:?}");
        }
        assert!(numeric_matches(
            NumericComparisonOp::Gt,
            "9007199254740993",
            "9007199254740992"
        ));
        assert!(!numeric_matches(
            NumericComparisonOp::Eq,
            "9007199254740993",
            "9007199254740992"
        ));
        assert!(numeric_matches(
            NumericComparisonOp::NotEq,
            "9007199254740993",
            "9007199254740992"
        ));
        assert!(!numeric_matches(
            NumericComparisonOp::Le,
            "9007199254740993",
            "9007199254740992"
        ));
    }

    #[test]
    fn effective_time_not_eq_set_excludes_every_listed_date() {
        let mut b = SnapshotStore::builder();
        b.add_concept(Concept {
            id: ROOT,
            effective_time: EffectiveTime::new_unchecked(20200101),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        });
        b.add_concept(Concept {
            id: FINDING,
            effective_time: EffectiveTime::new_unchecked(20210101),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        });
        b.add_concept(Concept {
            id: DISEASE,
            effective_time: EffectiveTime::new_unchecked(20220101),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        });
        let store = b.build();

        assert_eq!(
            eval(
                r#"* {{ C effectiveTime != ("20200101" "20210101") }}"#,
                &store
            ),
            HashSet::from([DISEASE])
        );
    }

    #[test]
    fn wild_matches_backtracks_when_term_contains_literal_asterisk() {
        assert!(wild_matches("*hello", &wild_pattern("*lo")));
        assert!(wild_matches(
            "* : 363698007 = 123",
            &wild_pattern("*363698007*")
        ));
        assert!(!wild_matches("*hello", &wild_pattern("*world")));
    }

    #[test]
    fn wildcard_member_filter_reaches_inactive_only_refsets() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(concept(MI));
        let inactive_only_refset = SctId::compose(4200, ComponentType::Concept, None).unwrap();
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(9001),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active: false,
                module_id: constants::CORE_MODULE,
                refset_id: inactive_only_refset,
                referenced_component_id: MI,
            },
        });
        let store = b.build();

        assert_eq!(
            eval("^ * {{ M active = false }}", &store),
            HashSet::from([MI])
        );
        assert!(eval("^ * {{ M active = true }}", &store).is_empty());
    }

    #[test]
    fn top_and_bottom_terminate_and_match_on_cyclic_and_diamond_graphs() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(concept(FINDING));
        b.add_concept(concept(DISEASE));
        // Diamond/cycle: FINDING -> ROOT, DISEASE -> FINDING, ROOT -> DISEASE.
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, ROOT, DISEASE));
        let store = b.build();

        // Every concept in the 3-cycle has another concept in the cycle as both
        // ancestor and descendant, while singleton top/bottom keeps itself.
        assert!(eval("!!> *", &store).is_empty());
        assert!(eval("!!< *", &store).is_empty());
        assert_eq!(eval("!!> 404684003", &store), HashSet::from([FINDING]));
        assert_eq!(eval("!!< 404684003", &store), HashSet::from([FINDING]));

        // Multi-source BFS for `Operated` (`<`, `<<`, `>`, `>>`) must match
        // per-seed `evaluate_concept` exactly on cycles and multi-seed unions:
        // single seed in a 3-cycle excludes itself under strict `<`/`>`, while
        // two seeds in the cycle include each other and every cycle member.
        assert_eq!(
            eval("< (404684003)", &store),
            HashSet::from([ROOT, DISEASE])
        );
        assert_eq!(
            eval("> (404684003)", &store),
            HashSet::from([ROOT, DISEASE])
        );
        assert_eq!(
            eval("< (404684003 OR 64572001)", &store),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
        assert_eq!(
            eval("<< (*)", &store),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
        assert_eq!(
            eval(">> (*)", &store),
            HashSet::from([ROOT, FINDING, DISEASE])
        );
        assert_eq!(
            eval("<! (404684003 OR 64572001)", &store),
            HashSet::from([ROOT, DISEASE])
        );
        assert_eq!(
            eval(">! (404684003 OR 64572001)", &store),
            HashSet::from([ROOT, FINDING])
        );
    }

    #[test]
    fn refinements_dotted_and_typed_member_filters_ignore_inactive_and_stated_rows() {
        let attr = SctId::compose(9501, ComponentType::Concept, None).unwrap();
        let refset = SctId::compose(9502, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(concept(FINDING));
        b.add_concept(concept(DISEASE));
        b.add_concept(concept(attr));
        b.add_concept(concept(refset));

        // Inactive + stated relationships on FINDING -> DISEASE for forward, reverse,
        // dotted, and group refinements.
        for (item, active, char_type) in [
            (9511, false, constants::INFERRED_RELATIONSHIP),
            (9512, true, constants::STATED_RELATIONSHIP),
        ] {
            b.add_relationship(Relationship {
                id: SctId::compose(item, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active,
                module_id: constants::CORE_MODULE,
                source_id: FINDING,
                destination_id: DISEASE,
                relationship_group: 1,
                type_id: attr,
                characteristic_type_id: char_type,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
            b.add_relationship_concrete_value(RelationshipConcreteValue {
                id: SctId::compose(item + 10, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active,
                module_id: constants::CORE_MODULE,
                source_id: FINDING,
                value: ConcreteValue::Number("5".to_string()),
                relationship_group: 1,
                type_id: attr,
                characteristic_type_id: char_type,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
            b.add_relationship_concrete_value(RelationshipConcreteValue {
                id: SctId::compose(item + 20, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active,
                module_id: constants::CORE_MODULE,
                source_id: FINDING,
                value: ConcreteValue::String("mild".to_string()),
                relationship_group: 1,
                type_id: attr,
                characteristic_type_id: char_type,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
        }
        // Inactive typed refset row (SimpleMap) + active SimpleMap row.
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(9501),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active: false,
                module_id: constants::CORE_MODULE,
                refset_id: refset,
                referenced_component_id: FINDING,
            },
            map_target: "I21".to_string(),
        });
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(9502),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset,
                referenced_component_id: FINDING,
            },
            map_target: "J45".to_string(),
        });
        // Simple refset with an active and an inactive row on the same concept,
        // plus a Language refset referencing a Description (non-Concept), so
        // `member_row_matches` skips inactive rows when `states_active == false`
        // and `^R * {{ M ... }}` skips non-concept referenced components.
        let simple_rs = SctId::compose(9503, ComponentType::Concept, None).unwrap();
        let desc_id = SctId::compose(9504, ComponentType::Description, None).unwrap();
        b.add_concept(concept(simple_rs));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(9503),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active: false,
                module_id: constants::CORE_MODULE,
                refset_id: simple_rs,
                referenced_component_id: FINDING,
            },
        });
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(9504),
                effective_time: EffectiveTime::new_unchecked(20230101),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: simple_rs,
                referenced_component_id: FINDING,
            },
        });
        b.add_language_member(LanguageRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(9505),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: constants::US_ENGLISH_LANGUAGE_REFSET,
                referenced_component_id: desc_id,
            },
            acceptability_id: constants::PREFERRED,
        });
        let store = b.build();

        assert!(eval(&format!("{FINDING} . {attr}"), &store).is_empty());
        assert!(eval(&format!("{FINDING} : {attr} = {DISEASE}"), &store).is_empty());
        assert!(eval(&format!("{DISEASE} : R {attr} = {FINDING}"), &store).is_empty());
        assert!(eval(&format!("{FINDING} : {attr} = #5"), &store).is_empty());
        assert!(eval(&format!("{FINDING} : {attr} = \"mild\""), &store).is_empty());
        assert!(eval(&format!("{FINDING} : {{ {attr} = {DISEASE} }}"), &store).is_empty());
        assert!(eval(&format!("{FINDING} : {{ {attr} = #5 }}"), &store).is_empty());
        // Without `active` filter, inactive mapTarget "I21" is skipped; with `active = false`, it matches.
        assert!(eval(
            &format!("^ {refset} {{{{ M mapTarget = \"I21\" }}}}"),
            &store
        )
        .is_empty());
        assert_eq!(
            eval(
                &format!("^ {refset} {{{{ M active = false AND mapTarget = \"I21\" }}}}"),
                &store
            ),
            HashSet::from([FINDING])
        );
        // Inactive SimpleRefsetMember dated 20240101 is skipped without `active` filter.
        assert!(eval(
            &format!("^ {simple_rs} {{{{ M effectiveTime = \"20240101\" }}}}"),
            &store
        )
        .is_empty());
        // `^R * {{ M ... }}` skips Language refsets referencing descriptions.
        let r_wild = eval("^R * {{ M effectiveTime = \"20240101\" }}", &store);
        assert!(r_wild.contains(&refset));
        assert!(!r_wild.contains(&constants::US_ENGLISH_LANGUAGE_REFSET));
    }
    #[test]
    fn an_escaped_asterisk_is_a_literal_asterisk() {
        let matches = |pattern: &str, term: &str| wild_matches(term, &wild_pattern(pattern));
        assert!(matches(r"a\*b", "a*b"));
        assert!(!matches(r"a\*b", "axb"));
        assert!(!matches(r"a\*b", r"a\xb"));
        assert!(matches(r"a\\*", r"a\xyz"));
        assert!(matches(r"\\\*", r"\*"));
        assert!(matches("say \\\"*", "say \"x\""));
        // A hand-built pattern may end in a lone backslash.
        assert!(matches("a\\", "a\\"));

        // Through the parser, for each search type.
        for (query, text) in [
            (r#"* {{ term = wild:"a\*b" }}"#, r"a\*b"),
            (r#"* {{ term = wild:"a\\*" }}"#, r"a\\*"),
            (r#"* {{ term = wild:"a\"b" }}"#, r#"a\"b"#),
            (r#"* {{ term = exact:"a\*b" }}"#, "a*b"),
            (r#"* {{ term = "a\\b" }}"#, r"a\b"),
            (r#"* : 363698007 = "a\*b""#, "a*b"),
        ] {
            let parsed = format!("{:?}", parse(query).unwrap());
            assert!(parsed.contains(&format!("{text:?}")), "{query}: {parsed}");
        }
    }
    /// Products by their ingredients (role groups 1 and 2), after the official
    /// guide's "all values are in range" pattern (spec/10 rule 10).
    #[test]
    fn not_equals_compares_each_row_and_cardinality_counts_the_passes() {
        let id = |item| SctId::compose(item, ComponentType::Concept, None).unwrap();
        let (has, x, y) = (id(9701), id(9702), id(9703));
        let (only_x, x_and_y, only_y, bare) = (id(9711), id(9712), id(9713), id(9714));
        let mut b = SnapshotStore::builder();
        for c in [has, x, y, only_x, x_and_y, only_y, bare] {
            b.add_concept(concept(c));
        }
        for (item, source, destination, group) in [
            (9801, only_x, x, 1),
            (9802, x_and_y, x, 1),
            (9803, x_and_y, y, 2),
            (9804, only_y, y, 1),
        ] {
            b.add_relationship(Relationship {
                id: SctId::compose(item, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                source_id: source,
                destination_id: destination,
                relationship_group: group,
                type_id: has,
                characteristic_type_id: constants::INFERRED_RELATIONSHIP,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
        }
        let store = b.build();
        let all = format!("({only_x} OR {x_and_y} OR {only_y} OR {bare})");

        for (refinement, expected) in [
            (format!("{has} != {x}"), vec![x_and_y, only_y]),
            (format!("[0..0] {has} != {x}"), vec![only_x, bare]),
            (format!("[0..0] {has} = {x}"), vec![only_y, bare]),
            (format!("[0..0] {has} != {x} AND {has} = {x}"), vec![only_x]),
            (format!("[2..*] {has} != {x}"), vec![]),
            (format!("{{ {has} != {x} }}"), vec![x_and_y, only_y]),
            (format!("{{ [0..0] {has} != {x} }}"), vec![only_x, x_and_y]),
        ] {
            assert_eq!(
                eval(&format!("{all} : {refinement}"), &store),
                expected.into_iter().collect::<HashSet<_>>(),
                "{refinement}"
            );
        }
        // Reversed, the rows are those arriving, and the test is on sources.
        assert_eq!(
            eval(&format!("({x} OR {y}) : R {has} != {only_x}"), &store),
            HashSet::from([x, y])
        );
        assert_eq!(
            eval(
                &format!("({x} OR {y}) : [0..0] R {has} != {only_y}"),
                &store
            ),
            HashSet::new()
        );
        assert_eq!(
            eval(
                &format!("({x} OR {y}) : [2..*] R {has} != {only_x}"),
                &store
            ),
            HashSet::from([y])
        );
    }

    #[test]
    fn typed_search_term_sets_require_separators_and_evaluate_separated_terms() {
        const MAP_REFSET: SctId = SctId::new_unchecked(447562003);
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(DISEASE));
        b.add_concept(concept(MI));
        b.add_description(Description {
            id: SctId::compose(2001, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id: DISEASE,
            language_code: "en".to_string(),
            type_id: constants::SYNONYM,
            term: "red".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        b.add_description(Description {
            id: SctId::compose(2002, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id: MI,
            language_code: "en".to_string(),
            type_id: constants::SYNONYM,
            term: "blue".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000091").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: MAP_REFSET,
                referenced_component_id: DISEASE,
            },
            map_target: "A".to_string(),
        });
        b.add_simple_map_member(SimpleMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000092").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: MAP_REFSET,
                referenced_component_id: MI,
            },
            map_target: "B".to_string(),
        });
        let store = b.build();

        assert!(parse(r#"* {{ D term = ("red""blue") }}"#).is_err());
        assert!(parse(r#"^ 447562003 {{ M mapTarget = ("A"exact:"B") }}"#).is_err());

        let expected = HashSet::from([DISEASE, MI]);
        assert_eq!(eval(r#"* {{ D term = ("red" "blue") }}"#, &store), expected);
        assert_eq!(
            eval(r#"* {{ D term = ("red"/*c*/exact:"blue") }}"#, &store),
            expected
        );
        assert_eq!(
            eval(r#"^ 447562003 {{ M mapTarget = ("A" "B") }}"#, &store),
            expected
        );
        assert_eq!(
            eval(
                r#"^ 447562003 {{ M mapTarget = ("A"/*c*/exact:"B") }}"#,
                &store
            ),
            expected
        );
    }

    #[test]
    fn alternate_identifiers_resolve_via_scheme_alias_map() {
        use crate::{parse_with_aliases, SchemeAliasMap};
        use snomed_core::components::AlternateIdentifier;

        const SCHEME: SctId = SctId::new_unchecked(900000000000002006);
        const REFSET: SctId = SctId::new_unchecked(447562003);
        const MISSING_CONCEPT: SctId = SctId::new_unchecked(73211009);

        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000093").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: REFSET,
                referenced_component_id: MI,
            },
        });
        b.add_alternate_identifiers([
            AlternateIdentifier {
                alternate_identifier: "DIS-1".to_string(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                identifier_scheme_id: SCHEME,
                referenced_component_id: DISEASE,
            },
            AlternateIdentifier {
                alternate_identifier: "MI.1".to_string(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                identifier_scheme_id: SCHEME,
                referenced_component_id: MI,
            },
            AlternateIdentifier {
                alternate_identifier: "REF-1".to_string(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                identifier_scheme_id: SCHEME,
                referenced_component_id: REFSET,
            },
            AlternateIdentifier {
                alternate_identifier: "INACTIVE".to_string(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: false,
                module_id: constants::CORE_MODULE,
                identifier_scheme_id: SCHEME,
                referenced_component_id: FINDING,
            },
            AlternateIdentifier {
                alternate_identifier: "GHOST".to_string(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                identifier_scheme_id: SCHEME,
                referenced_component_id: MISSING_CONCEPT,
            },
        ]);
        let store = b.build();

        // Plain `parse` rejects unknown scheme aliases with a typed error.
        assert_eq!(
            parse("EXT#DIS-1"),
            Err(crate::EclError::UnknownAlternateIdentifierScheme {
                pos: 0,
                alias: "EXT".to_string(),
            })
        );

        let mut aliases = SchemeAliasMap::new();
        assert_eq!(aliases.insert("EXT", SCHEME), None);
        assert_eq!(aliases.insert("ext", SCHEME), Some(SCHEME));

        // Case-insensitive alias lookup, hierarchy operators, and |term|.
        let expr = parse_with_aliases("<< ext#DIS-1 |Disease|", &aliases).unwrap();
        assert_eq!(evaluate(&expr, &store), HashSet::from([DISEASE, MI]));

        // Absent or inactive alternate identifiers and concepts missing from
        // the store evaluate to the empty set (spec/10 rule 2).
        for query in ["EXT#MISSING", "EXT#INACTIVE", "EXT#GHOST"] {
            let expr = parse_with_aliases(query, &aliases).unwrap();
            assert!(evaluate(&expr, &store).is_empty(), "{query}");
        }

        // Works in `^`, `^R`, `^ {{ M }}`, and `^R {{ M }}` operands too.
        let expr = parse_with_aliases("^ EXT#REF-1", &aliases).unwrap();
        assert_eq!(evaluate(&expr, &store), HashSet::from([MI]));
        let expr = parse_with_aliases("^R EXT#MI.1", &aliases).unwrap();
        assert_eq!(evaluate(&expr, &store), HashSet::from([REFSET]));
        let expr = parse_with_aliases("^ EXT#REF-1 {{ M active = true }}", &aliases).unwrap();
        assert_eq!(evaluate(&expr, &store), HashSet::from([MI]));
        let expr = parse_with_aliases("^R EXT#MI.1 {{ M active = true }}", &aliases).unwrap();
        assert_eq!(evaluate(&expr, &store), HashSet::from([REFSET]));
        let expr = parse_with_aliases("^R EXT#MISSING {{ M active = true }}", &aliases).unwrap();
        assert!(evaluate(&expr, &store).is_empty());

        // Unexpected token in `parse_alt_identifier` is never reached from
        // normal parse, while unknown alias in a refset operand errors cleanly.
        assert_eq!(
            parse_with_aliases("^ OTHER#REF-1", &aliases),
            Err(crate::EclError::UnknownAlternateIdentifierScheme {
                pos: 2,
                alias: "OTHER".to_string(),
            })
        );
    }

    #[test]
    fn member_of_field_selection_returns_typed_values_and_projects_concepts() {
        const EXT_MAP_REFSET: SctId = SctId::new_unchecked(447562003);
        const ASSOC_REFSET: SctId = SctId::new_unchecked(900000000000527005);
        const SIMPLE_REFSET: SctId = SctId::new_unchecked(447563008);
        const LANG_REFSET: SctId = SctId::new_unchecked(900000000000509007);
        const MRCM_ATTR_DOMAIN_REFSET: SctId = SctId::new_unchecked(723561005);
        const MOD_DEP_REFSET: SctId = SctId::new_unchecked(900000000000534007);
        const MEMBER_ANN_REFSET: SctId = SctId::new_unchecked(1292992004);
        let desc_id = SctId::compose(3001, ComponentType::Description, None).unwrap();
        let ref_member_id = MemberId::parse("80000000-0000-4000-8000-000000000199").unwrap();

        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));

        // Active + inactive ExtendedMap rows (String, Integer, Component).
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000101").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: EXT_MAP_REFSET,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 2,
            map_rule: "TRUE".to_owned(),
            map_advice: "ALWAYS I21.9".to_owned(),
            map_target: "I21.9".to_owned(),
            correlation_id: FINDING,
            map_category_id: ROOT,
        });
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000102").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20230131),
                active: false,
                module_id: constants::CORE_MODULE,
                refset_id: EXT_MAP_REFSET,
                referenced_component_id: MI,
            },
            map_group: 1,
            map_priority: 1,
            map_rule: "OLD".to_owned(),
            map_advice: "OLD".to_owned(),
            map_target: "I20.0".to_owned(),
            correlation_id: FINDING,
            map_category_id: ROOT,
        });
        // Association row (Component targetComponentId).
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000103").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ASSOC_REFSET,
                referenced_component_id: DISEASE,
            },
            target_component_id: MI,
        });
        // Simple & Language rows (non-typed member_rows path + acceptabilityId).
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000104").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: SIMPLE_REFSET,
                referenced_component_id: MI,
            },
        });
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000105").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20230131),
                active: false,
                module_id: constants::CORE_MODULE,
                refset_id: SIMPLE_REFSET,
                referenced_component_id: MI,
            },
        });
        b.add_language_member(LanguageRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000106").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: LANG_REFSET,
                referenced_component_id: desc_id,
            },
            acceptability_id: constants::PREFERRED,
        });
        // Typed rows supplying Boolean (grouped), Time (sourceEffectiveTime),
        // and Member (referencedMemberId).
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000107").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: MRCM_ATTR_DOMAIN_REFSET,
                referenced_component_id: FINDING,
            },
            domain_id: ROOT,
            grouped: true,
            attribute_cardinality: "0..*".to_owned(),
            attribute_in_group_cardinality: "0..1".to_owned(),
            rule_strength_id: ROOT,
            content_type_id: ROOT,
        });
        b.add_module_dependency_member(ModuleDependencyRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000108").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: MOD_DEP_REFSET,
                referenced_component_id: constants::CORE_MODULE,
            },
            source_effective_time: EffectiveTime::new_unchecked(20240131),
            target_effective_time: EffectiveTime::new_unchecked(20230731),
        });
        b.add_member_annotation_member(MemberAnnotationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000109").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: MEMBER_ANN_REFSET,
                referenced_component_id: MI,
            },
            referenced_member_id: ref_member_id,
            language_dialect_code: "en".to_owned(),
            type_id: FINDING,
            value: "note".to_owned(),
        });
        let store = b.build();

        // Only a field selection has field rows.
        assert_eq!(
            evaluate_fields(&parse("*").unwrap(), &store),
            Err(EclError::NotAFieldSelection)
        );

        // Named fields on ExtendedMap (case-insensitive column name).
        let expr = parse("^ [maptarget, mapGroup] 447562003").unwrap();
        let rows = evaluate_fields(&expr, &store).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].fields.get("mapTarget"),
            Some(&FieldValue::String("I21.9".to_owned()))
        );
        assert_eq!(
            rows[0].fields.get("mapGroup"),
            Some(&FieldValue::Integer(1))
        );
        // A string/integer selection is rows, not a set of concepts
        // (spec/10 rule 23).
        assert_eq!(
            evaluate_concepts(&expr, &store),
            Err(EclError::FieldSelectionNotConceptValued)
        );

        // Trailing `{{ M active = false }}` reaches inactive typed rows.
        let inactive_expr =
            parse("^ [mapTarget] 447562003 {{ M active = false }} {{ M mapPriority = #1 }}")
                .unwrap();
        let inactive_rows = evaluate_fields(&inactive_expr, &store).unwrap();
        assert_eq!(inactive_rows.len(), 1);
        assert_eq!(
            inactive_rows[0].fields.get("mapTarget"),
            Some(&FieldValue::String("I20.0".to_owned()))
        );

        // Requesting a column absent from a row yields no row.
        assert!(
            evaluate_fields(&parse("^ [owlExpression] 447562003").unwrap(), &store)
                .unwrap()
                .is_empty()
        );
        assert!(
            evaluate_fields(&parse("^ [owlExpression] 447563008").unwrap(), &store)
                .unwrap()
                .is_empty()
        );

        // Concept-valued field selection composes with `evaluate` and `>>`.
        let assoc = parse("^ [targetComponentId] 900000000000527005").unwrap();
        assert_eq!(evaluate_concepts(&assoc, &store), Ok(HashSet::from([MI])));
        assert_eq!(
            eval(">> ^ [targetComponentId] 900000000000527005", &store),
            HashSet::from([MI, DISEASE, FINDING, ROOT])
        );

        // Simple and Language rows (including `active = false` and `acceptabilityId`).
        let simple_rows = evaluate_fields(
            &parse("^ [active] 447563008 {{ M active = false }}").unwrap(),
            &store,
        )
        .unwrap();
        assert_eq!(simple_rows.len(), 1);
        assert_eq!(
            simple_rows[0].fields.get("active"),
            Some(&FieldValue::Boolean(false))
        );
        let lang_rows = evaluate_fields(
            &parse("^ [acceptabilityId] 900000000000509007").unwrap(),
            &store,
        )
        .unwrap();
        assert_eq!(lang_rows.len(), 1);
        assert_eq!(
            lang_rows[0].fields.get("acceptabilityId"),
            Some(&FieldValue::Component(constants::PREFERRED))
        );

        // Wildcard `[*]` extracts Boolean, Time, and Member typed columns too.
        let mrcm_rows = evaluate_fields(&parse("^ [*] 723561005").unwrap(), &store).unwrap();
        assert_eq!(
            mrcm_rows[0].fields.get("grouped"),
            Some(&FieldValue::Boolean(true))
        );
        let dep_rows =
            evaluate_fields(&parse("^ [*] 900000000000534007").unwrap(), &store).unwrap();
        assert_eq!(
            dep_rows[0].fields.get("sourceEffectiveTime"),
            Some(&FieldValue::Time(EffectiveTime::new_unchecked(20240131)))
        );
        let ann_rows = evaluate_fields(&parse("^ [*] 1292992004").unwrap(), &store).unwrap();
        assert_eq!(
            ann_rows[0].fields.get("referencedMemberId"),
            Some(&FieldValue::Member(ref_member_id))
        );
    }
}
