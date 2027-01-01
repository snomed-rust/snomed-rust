//! spec/09 rule 5: two rows claiming one version of one thing are resolved
//! deterministically, and `validate` reports them.

use snomed_core::components::{
    AlternateIdentifier, Concept, Description, Relationship, RelationshipConcreteValue,
};
use snomed_core::constants;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_core::ConcreteValue;
use snomed_rf2::refset::{RefsetMemberCore, SimpleMapRefsetMember};
use snomed_store::SnapshotStore;

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn id(item: u64) -> SctId {
    SctId::compose(item, ComponentType::Concept, None).unwrap()
}

fn concept(time: u32, active: bool) -> Concept {
    Concept {
        id: id(1001),
        effective_time: EffectiveTime::new_unchecked(time),
        active,
        module_id: constants::CORE_MODULE,
        definition_status_id: constants::PRIMITIVE,
    }
}

fn member(target: &str) -> SimpleMapRefsetMember {
    SimpleMapRefsetMember {
        core: RefsetMemberCore {
            id: MemberId::from_u128(7),
            effective_time: EffectiveTime::new_unchecked(20240131),
            active: true,
            module_id: constants::CORE_MODULE,
            refset_id: id(2001),
            referenced_component_id: id(1001),
        },
        map_target: target.to_owned(),
    }
}

fn identifier(component: u64) -> AlternateIdentifier {
    AlternateIdentifier {
        alternate_identifier: "CODE-1".to_owned(),
        effective_time: EffectiveTime::new_unchecked(20240131),
        active: true,
        module_id: constants::CORE_MODULE,
        identifier_scheme_id: id(3001),
        referenced_component_id: id(component),
    }
}

/// Every order gives the same findings.
fn concept_findings(rows: &[Concept]) -> Vec<SctId> {
    let forward = rows.iter().cloned();
    let backward = rows.iter().rev().cloned();
    let findings = |rows: Vec<Concept>| {
        let mut builder = SnapshotStore::builder();
        builder.add_concepts(rows);
        builder.build().validate().contradictory_component_ids
    };
    let first = findings(forward.collect());
    assert_eq!(first, findings(backward.collect()));
    first
}

#[test]
fn two_different_rows_for_one_version_are_reported() {
    let rows = [concept(20240131, true), concept(20240131, false)];
    assert_eq!(concept_findings(&rows), [id(1001)]);

    let mut builder = SnapshotStore::builder();
    builder.add_concepts(rows);
    let report = builder.build().validate();
    assert!(!report.is_clean());
    assert!(report.issue_count() >= 1);
}

#[test]
fn repeated_rows_and_superseded_versions_are_not_contradictions() {
    let same = [concept(20240131, true), concept(20240131, true)];
    assert_eq!(concept_findings(&same), []);
    // Two editions disagreeing about an old version that a later row replaces.
    let superseded = [
        concept(20240131, true),
        concept(20240131, false),
        concept(20250131, true),
    ];
    assert_eq!(concept_findings(&superseded), []);
}

#[test]
fn member_and_identifier_contradictions_are_reported() {
    let mut builder = SnapshotStore::builder();
    builder.add_simple_map_member(member("I21.9"));
    builder.add_simple_map_member(member("J45.9"));
    builder.add_alternate_identifier(identifier(1001));
    builder.add_alternate_identifier(identifier(1002));
    let report = builder.build().validate();
    assert_eq!(report.contradictory_member_ids, [MemberId::from_u128(7)]);
    assert_eq!(
        report.contradictory_alternate_identifiers,
        [(id(3001), "CODE-1".to_owned())]
    );
}

#[test]
fn every_component_type_is_reported() {
    let time = EffectiveTime::new_unchecked(20240131);
    let description = |term: &str| Description {
        id: id(4001),
        effective_time: time,
        active: true,
        module_id: constants::CORE_MODULE,
        concept_id: id(1001),
        language_code: "en".to_owned(),
        type_id: constants::SYNONYM,
        term: term.to_owned(),
        case_significance_id: constants::CASE_INSENSITIVE,
    };
    let relationship = |group| Relationship {
        id: id(4002),
        effective_time: time,
        active: true,
        module_id: constants::CORE_MODULE,
        source_id: id(1001),
        destination_id: id(1001),
        relationship_group: group,
        type_id: id(1002),
        characteristic_type_id: constants::INFERRED_RELATIONSHIP,
        modifier_id: constants::EXISTENTIAL_MODIFIER,
    };
    let value = |number: &str| RelationshipConcreteValue {
        id: id(4003),
        effective_time: time,
        active: true,
        module_id: constants::CORE_MODULE,
        source_id: id(1001),
        value: ConcreteValue::Number(number.to_owned()),
        relationship_group: 0,
        type_id: id(1002),
        characteristic_type_id: constants::INFERRED_RELATIONSHIP,
        modifier_id: constants::EXISTENTIAL_MODIFIER,
    };
    let pairs = || {
        let mut builder = SnapshotStore::builder();
        builder.add_descriptions([description("one"), description("two")]);
        builder.add_relationships([relationship(1), relationship(2)]);
        builder.add_relationship_concrete_values([value("1"), value("2")]);
        builder
    };
    let report = pairs().build().validate();
    assert_eq!(
        report.contradictory_component_ids,
        [id(4001), id(4002), id(4003)]
    );

    // A later row of each type supersedes the disagreement.
    let later = EffectiveTime::new_unchecked(20240731);
    let mut builder = pairs();
    builder.add_description(Description {
        effective_time: later,
        ..description("three")
    });
    builder.add_relationship(Relationship {
        effective_time: later,
        ..relationship(3)
    });
    builder.add_relationship_concrete_value(RelationshipConcreteValue {
        effective_time: later,
        ..value("3")
    });
    assert_eq!(builder.build().validate().contradictory_component_ids, []);
}

#[test]
fn each_kind_of_finding_alone_makes_a_report_unclean() {
    let mut members = SnapshotStore::builder();
    members.add_simple_map_member(member("I21.9"));
    members.add_simple_map_member(member("J45.9"));
    // Inactive, so the member names something and nothing else is wrong.
    members.add_concept(concept(20240131, false));
    let mut identifiers = SnapshotStore::builder();
    identifiers.add_alternate_identifier(identifier(1001));
    identifiers.add_alternate_identifier(identifier(1002));
    for builder in [members, identifiers] {
        let report = builder.build().validate();
        assert!(!report.is_clean());
        assert_eq!(report.issue_count(), 1);
    }
}

#[test]
fn a_superseded_member_or_identifier_contradiction_is_not_reported() {
    let mut builder = SnapshotStore::builder();
    builder.add_simple_map_member(member("I21.9"));
    builder.add_simple_map_member(member("J45.9"));
    builder.add_alternate_identifier(identifier(1001));
    builder.add_alternate_identifier(identifier(1002));
    let mut later = member("K35.8");
    later.core.effective_time = EffectiveTime::new_unchecked(20250131);
    builder.add_simple_map_member(later);
    let mut later = identifier(1003);
    later.effective_time = EffectiveTime::new_unchecked(20250131);
    builder.add_alternate_identifier(later);
    let report = builder.build().validate();
    assert_eq!(report.contradictory_member_ids, []);
    assert_eq!(report.contradictory_alternate_identifiers, []);
}

/// One id can name two types of component through this API. Each type's rows
/// are judged against its own kept version, whatever order they arrive in.
#[test]
fn a_superseded_contradiction_is_not_charged_to_another_type_with_the_same_id() {
    let relationship = |time: u32, active: bool| Relationship {
        id: id(1001),
        effective_time: EffectiveTime::new_unchecked(time),
        active,
        module_id: constants::CORE_MODULE,
        source_id: id(1001),
        destination_id: id(1001),
        relationship_group: 0,
        type_id: id(1001),
        characteristic_type_id: constants::INFERRED_RELATIONSHIP,
        modifier_id: constants::EXISTENTIAL_MODIFIER,
    };
    let rows = [
        relationship(20240131, true),
        relationship(20240131, false),
        relationship(20240731, true),
    ];
    let findings = |rows: Vec<Relationship>| {
        let mut builder = SnapshotStore::builder();
        // A concept row at the date the relationship rows disagreed on.
        builder.add_concept(concept(20240131, true));
        builder.add_relationships(rows);
        builder.build().validate().contradictory_component_ids
    };
    assert_eq!(findings(rows.to_vec()), []);
    assert_eq!(findings(rows.iter().rev().cloned().collect()), []);
}
