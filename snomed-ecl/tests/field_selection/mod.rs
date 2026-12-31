//! spec/10 rules 22-23: which reference set columns `^ [..]` can name, what
//! `[*]` expands to, and when a selection is a set of concepts.

use std::collections::{BTreeSet, HashSet};

use snomed_core::components::Concept;
use snomed_core::constants;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_ecl::{
    evaluate, evaluate_concepts, evaluate_fields, parse, EclError, ExpressionConstraint,
    FieldSelection, FieldValue,
};
use snomed_rf2::refset::*;
use snomed_store::SnapshotStore;

/// Every column the evaluator can produce, with whether it holds a component
/// id.
const COLUMNS: [(&str, bool); 45] = [
    ("id", false),
    ("effectiveTime", false),
    ("active", false),
    ("moduleId", true),
    ("refsetId", true),
    ("referencedComponentId", true),
    ("acceptabilityId", true),
    ("mapTarget", false),
    ("correlationId", true),
    ("mapGroup", false),
    ("mapPriority", false),
    ("mapRule", false),
    ("mapAdvice", false),
    ("mapCategoryId", true),
    ("targetComponentId", true),
    ("valueId", true),
    ("owlExpression", false),
    ("order", false),
    ("mrcmRuleRefsetId", true),
    ("attributeDescription", true),
    ("attributeType", true),
    ("attributeOrder", false),
    ("descriptionFormat", true),
    ("descriptionLength", false),
    ("domainConstraint", false),
    ("parentDomain", false),
    ("proximalPrimitiveConstraint", false),
    ("proximalPrimitiveRefinement", false),
    ("domainTemplateForPrecoordination", false),
    ("domainTemplateForPostcoordination", false),
    ("guideURL", false),
    ("domainId", true),
    ("ruleStrengthId", true),
    ("contentTypeId", true),
    ("grouped", false),
    ("attributeCardinality", false),
    ("attributeInGroupCardinality", false),
    ("sourceEffectiveTime", false),
    ("targetEffectiveTime", false),
    ("rangeConstraint", false),
    ("attributeRule", false),
    ("languageDialectCode", false),
    ("referencedMemberId", false),
    ("typeId", true),
    ("value", false),
];

const METADATA: [&str; 5] = ["id", "effectiveTime", "active", "moduleId", "refsetId"];

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn concept_id(item: u64) -> SctId {
    SctId::compose(item, ComponentType::Concept, None).unwrap()
}

fn member() -> SctId {
    concept_id(1000)
}

/// The reference set holding the `n`th row type.
fn refset(n: u64) -> SctId {
    concept_id(2000_u64.saturating_add(n))
}

fn core(n: u64) -> RefsetMemberCore {
    RefsetMemberCore {
        id: MemberId::from_u128(u128::from(n)),
        effective_time: EffectiveTime::new_unchecked(20240131),
        active: true,
        module_id: constants::CORE_MODULE,
        refset_id: refset(n),
        referenced_component_id: member(),
    }
}

fn extended_map(row: u64, target: &str) -> ExtendedMapRefsetMember {
    let mut core = core(6);
    core.id = MemberId::from_u128(u128::from(row));
    ExtendedMapRefsetMember {
        core,
        map_group: 1,
        map_priority: 1,
        map_rule: "TRUE".to_owned(),
        map_advice: "ALWAYS".to_owned(),
        map_target: target.to_owned(),
        correlation_id: concept_id(1001),
        map_category_id: concept_id(1002),
    }
}

/// One row of every reference set type, all for the same component.
fn store() -> SnapshotStore {
    let other = concept_id(1003);
    let text = || "text".to_owned();
    let mut b = SnapshotStore::builder();
    for id in [member(), other] {
        b.add_concept(Concept {
            id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        });
    }
    b.add_simple_member(SimpleRefsetMember { core: core(1) });
    b.add_language_member(LanguageRefsetMember {
        core: core(2),
        acceptability_id: constants::PREFERRED,
    });
    b.add_association_member(AssociationRefsetMember {
        core: core(3),
        target_component_id: other,
    });
    b.add_attribute_value_member(AttributeValueRefsetMember {
        core: core(4),
        value_id: other,
    });
    b.add_simple_map_member(SimpleMapRefsetMember {
        core: core(5),
        map_target: "J45.9".to_owned(),
    });
    b.add_extended_map_member(extended_map(6, "J45.9"));
    b.add_owl_expression_member(OwlExpressionRefsetMember {
        core: core(7),
        owl_expression: text(),
    });
    b.add_module_dependency_member(ModuleDependencyRefsetMember {
        core: core(8),
        source_effective_time: EffectiveTime::new_unchecked(20240131),
        target_effective_time: EffectiveTime::new_unchecked(20230731),
    });
    b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
        core: core(9),
        attribute_description_id: other,
        attribute_type_id: other,
        attribute_order: 0,
    });
    b.add_description_type_member(DescriptionTypeRefsetMember {
        core: core(10),
        description_format_id: other,
        description_length: 255,
    });
    b.add_mrcm_domain_member(MrcmDomainRefsetMember {
        core: core(11),
        domain_constraint: text(),
        parent_domain: text(),
        proximal_primitive_constraint: text(),
        proximal_primitive_refinement: text(),
        domain_template_for_precoordination: text(),
        domain_template_for_postcoordination: text(),
        guide_url: text(),
    });
    b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
        core: core(12),
        domain_id: other,
        grouped: true,
        attribute_cardinality: "0..*".to_owned(),
        attribute_in_group_cardinality: "0..1".to_owned(),
        rule_strength_id: other,
        content_type_id: other,
    });
    b.add_mrcm_attribute_range_member(MrcmAttributeRangeRefsetMember {
        core: core(13),
        range_constraint: text(),
        attribute_rule: text(),
        rule_strength_id: other,
        content_type_id: other,
    });
    b.add_mrcm_module_scope_member(MrcmModuleScopeRefsetMember {
        core: core(14),
        mrcm_rule_refset_id: other,
    });
    b.add_ordered_component_member(OrderedComponentRefsetMember {
        core: core(15),
        order: 1,
    });
    b.add_ordered_association_member(OrderedAssociationRefsetMember {
        core: core(16),
        target_component_id: other,
        order: 2,
    });
    b.add_component_annotation_member(ComponentAnnotationRefsetMember {
        core: core(17),
        language_dialect_code: "en".to_owned(),
        type_id: other,
        value: text(),
    });
    b.add_member_annotation_member(MemberAnnotationRefsetMember {
        core: core(18),
        referenced_member_id: MemberId::from_u128(1),
        language_dialect_code: "en".to_owned(),
        type_id: other,
        value: text(),
    });
    b.build()
}

#[test]
fn an_unknown_field_name_is_a_typed_parse_error() {
    for (query, name, pos) in [
        ("^ [mapTaget] 447562003", "mapTaget", 3),
        ("^ [referencedComponentID, bogus] 447562003", "bogus", 26),
        ("< ^ [mapGroup, map] 447562003", "map", 15),
    ] {
        assert_eq!(
            parse(query),
            Err(EclError::UnknownRefsetFieldName {
                pos,
                name: name.to_owned()
            }),
            "{query}"
        );
    }
}

#[test]
fn field_names_match_case_insensitively_and_are_stored_canonically() {
    for (name, _) in COLUMNS {
        for spelled in [name.to_string(), name.to_uppercase(), name.to_lowercase()] {
            let expr = parse(&format!("^ [{spelled}] 447562003")).unwrap();
            let ExpressionConstraint::MemberFieldSelection { fields, .. } = expr else {
                panic!("{spelled}: not a field selection");
            };
            assert_eq!(fields, FieldSelection::Fields(vec![name.to_owned()]));
        }
    }
}

#[test]
fn every_known_field_name_is_a_column_evaluate_fields_returns() {
    let store = store();
    for (name, _) in COLUMNS {
        let rows = evaluate_fields(&parse(&format!("^ [{name}] *")).unwrap(), &store).unwrap();
        assert!(!rows.is_empty(), "{name}");
        for row in rows {
            assert_eq!(row.fields.keys().collect::<Vec<_>>(), [name]);
        }
    }
}

#[test]
fn the_wildcard_selects_only_non_metadata_fields() {
    let store = store();
    let rows = evaluate_fields(&parse("^ [*] *").unwrap(), &store).unwrap();
    assert_eq!(rows.len(), 18);
    let seen: BTreeSet<&str> = rows
        .iter()
        .flat_map(|row| row.fields.keys().map(String::as_str))
        .collect();
    let expected: BTreeSet<&str> = COLUMNS
        .iter()
        .map(|&(name, _)| name)
        .filter(|name| !METADATA.contains(name))
        .collect();
    assert_eq!(seen, expected);
    // A simple reference set has one non-metadata column, so the refset and
    // module ids no longer appear beside its members.
    let simple = parse(&format!("^ [*] {}", refset(1))).unwrap();
    assert_eq!(evaluate(&simple, &store), HashSet::from([member()]));
}

#[test]
fn only_one_concept_valued_field_is_a_set_of_concepts() {
    let store = store();
    let concept_valued = |query: &str| {
        let expr = parse(query).unwrap();
        let result = evaluate_concepts(&expr, &store);
        assert_eq!(result.is_ok(), expr.is_concept_valued(), "{query}");
        match result {
            Ok(set) => {
                assert_eq!(set, evaluate(&expr, &store), "{query}");
                true
            }
            Err(error) => {
                assert_eq!(error, EclError::FieldSelectionNotConceptValued);
                false
            }
        }
    };
    for (name, component) in COLUMNS {
        assert_eq!(
            concept_valued(&format!("^ [{name}] *")),
            component,
            "{name}"
        );
    }
    assert!(concept_valued("^ *"));
    assert!(!concept_valued("^ [*] *"));
    assert!(!concept_valued("^ [moduleId, refsetId] *"));
    assert!(!concept_valued("^ [mapTarget, referencedComponentId] *"));
}

#[test]
fn a_nested_selection_must_name_one_concept_valued_field() {
    for query in [
        "< ^ [mapTarget] 447562003",
        "!!> ^ [mapTarget] 447562003",
        "<< ^ [moduleId, referencedComponentId] 447562003",
        "^ [*] 447562003 OR *",
        "* AND ^ [id] 447562003",
        "* MINUS ^ [active] 447562003",
        "* : 116676008 = ^ [mapGroup] 447562003",
        "* : ^ [mapGroup] 447562003 = *",
        "^ (^ [mapTarget] 447562003)",
        "^R (^ [mapTarget] 447562003)",
        "(^ [mapTarget] 447562003) . 116676008",
        "(^ [mapTarget] 447562003) {{ C active = true }}",
        "^ [mapTarget] 447562003 {{ D term = \"a\" }}",
        "^ [mapTarget] 447562003 {{ +HISTORY }}",
        "* {{ +HISTORY (^ [mapTarget] 447562003) }}",
        "^ 447562003 {{ M moduleId = (^ [*] 447562003) }}",
        "^ [mapTarget] (^ [mapTarget] 447562003)",
        "^ [mapTarget] 447562003 {{ M moduleId = (^ [*] 447562003) }}",
    ] {
        assert!(
            matches!(parse(query), Err(EclError::NestedFieldSelection { .. })),
            "{query}: {:?}",
            parse(query)
        );
    }
    for query in [
        "< ^ [targetComponentId] 447562003",
        "^ [referencedComponentId] 447562003 AND *",
        "* : 116676008 = ^ [valueId] 447562003",
        "^ (^ [refsetId] 447562003)",
        "^ [mapTarget] 447562003",
        "(^ [mapTarget] 447562003)",
        "^ [mapTarget, mapGroup] 447562003 {{ M active = true }}",
        "^ [mapTarget] (^ [refsetId] 447562003)",
    ] {
        assert!(parse(query).is_ok(), "{query}: {:?}", parse(query));
    }
    // The position is that of the offending `^`.
    assert_eq!(
        parse("^ [mapTarget] (^ [mapRule] 447562003)"),
        Err(EclError::NestedFieldSelection { pos: 15 })
    );
}

#[test]
fn equal_rows_are_kept_one_per_member_row() {
    let mut b = SnapshotStore::builder();
    b.add_extended_map_member(extended_map(100, "J45.9"));
    b.add_extended_map_member(extended_map(101, "J45.9"));
    let store = b.build();
    let rows = evaluate_fields(&parse("^ [mapTarget] *").unwrap(), &store).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], rows[1]);
}

#[test]
fn field_values_display_as_rf2_column_text() {
    let id = concept_id(1000);
    for (value, text) in [
        (FieldValue::Component(id), id.to_string()),
        (FieldValue::String("J45.9".to_owned()), "J45.9".to_owned()),
        (FieldValue::Integer(7), "7".to_owned()),
        (FieldValue::Boolean(true), "1".to_owned()),
        (FieldValue::Boolean(false), "0".to_owned()),
        (
            FieldValue::Time(EffectiveTime::new_unchecked(20240131)),
            "20240131".to_owned(),
        ),
        (
            FieldValue::Member(MemberId::from_u128(1)),
            "00000000-0000-0000-0000-000000000001".to_owned(),
        ),
    ] {
        assert_eq!(value.to_string(), text);
    }
}

/// `evaluate` answers with concepts only, so a value that is not a component id
/// never appears in its result (spec/10 rule 23).
#[test]
fn evaluate_leaves_values_that_are_not_component_ids_out() {
    let mut builder = SnapshotStore::builder();
    builder.add_simple_map_member(SimpleMapRefsetMember {
        core: core(1),
        map_target: "I21.9".to_string(),
    });
    let store = builder.build();
    let expr = parse(&format!("^ [mapTarget] {}", refset(1))).unwrap();
    assert_eq!(evaluate_fields(&expr, &store).unwrap().len(), 1);
    assert_eq!(evaluate(&expr, &store), HashSet::new());
}

/// Two active rows for one description keep their own values (spec/10 rule 22).
#[test]
fn acceptability_is_read_from_the_row_itself() {
    let mut builder = SnapshotStore::builder();
    for (n, acceptability_id) in [(1, constants::PREFERRED), (2, constants::ACCEPTABLE)] {
        builder.add_language_member(LanguageRefsetMember {
            core: RefsetMemberCore {
                refset_id: refset(1),
                ..core(n)
            },
            acceptability_id,
        });
    }
    let store = builder.build();
    let expr = parse(&format!("^ [acceptabilityId] {}", refset(1))).unwrap();
    let values: HashSet<SctId> = evaluate(&expr, &store);
    assert_eq!(
        values,
        HashSet::from([constants::PREFERRED, constants::ACCEPTABLE])
    );
}
