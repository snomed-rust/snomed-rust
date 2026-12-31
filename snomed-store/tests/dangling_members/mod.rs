//! spec/08 rule 6: `validate` reports reference set members that point at
//! something the store does not hold.

use snomed_core::components::{Concept, Description, Relationship, RelationshipConcreteValue};
use snomed_core::constants;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_core::ConcreteValue;
use snomed_rf2::refset::{MemberAnnotationRefsetMember, RefsetMemberCore, SimpleRefsetMember};
use snomed_store::{SnapshotStore, SnapshotStoreBuilder};

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn sctid(item: u64, kind: ComponentType) -> SctId {
    SctId::compose(item, kind, None).unwrap()
}

fn concept_id(item: u64) -> SctId {
    sctid(item, ComponentType::Concept)
}

const TIME: EffectiveTime = EffectiveTime::new_unchecked(20240131);

fn core(n: u128, referenced_component_id: SctId, active: bool) -> RefsetMemberCore {
    RefsetMemberCore {
        id: MemberId::from_u128(n),
        effective_time: TIME,
        active,
        module_id: constants::CORE_MODULE,
        refset_id: concept_id(2001),
        referenced_component_id,
    }
}

fn simple(n: u128, target: SctId, active: bool) -> SimpleRefsetMember {
    SimpleRefsetMember {
        core: core(n, target, active),
    }
}

/// One component of each kind a member can name.
fn components() -> (SnapshotStoreBuilder, [SctId; 4]) {
    // The root needs no IS-A parent, so it brings no finding of its own.
    let concept = constants::ROOT_CONCEPT;
    let description = sctid(1002, ComponentType::Description);
    let relationship = sctid(1003, ComponentType::Relationship);
    let value = sctid(1004, ComponentType::Relationship);
    let mut builder = SnapshotStore::builder();
    builder.add_concept(Concept {
        id: concept,
        effective_time: TIME,
        active: true,
        module_id: constants::CORE_MODULE,
        definition_status_id: constants::PRIMITIVE,
    });
    builder.add_description(Description {
        id: description,
        effective_time: TIME,
        active: true,
        module_id: constants::CORE_MODULE,
        concept_id: concept,
        language_code: "en".to_owned(),
        type_id: constants::SYNONYM,
        term: "term".to_owned(),
        case_significance_id: constants::CASE_INSENSITIVE,
    });
    builder.add_relationship(Relationship {
        id: relationship,
        effective_time: TIME,
        active: true,
        module_id: constants::CORE_MODULE,
        source_id: concept,
        destination_id: concept,
        relationship_group: 0,
        type_id: concept,
        characteristic_type_id: constants::INFERRED_RELATIONSHIP,
        modifier_id: constants::EXISTENTIAL_MODIFIER,
    });
    builder.add_relationship_concrete_value(RelationshipConcreteValue {
        id: value,
        effective_time: TIME,
        active: true,
        module_id: constants::CORE_MODULE,
        source_id: concept,
        value: ConcreteValue::Number("1".to_owned()),
        relationship_group: 0,
        type_id: concept,
        characteristic_type_id: constants::INFERRED_RELATIONSHIP,
        modifier_id: constants::EXISTENTIAL_MODIFIER,
    });
    (builder, [concept, description, relationship, value])
}

fn annotation(n: u128, referenced_member_id: u128, target: SctId) -> MemberAnnotationRefsetMember {
    MemberAnnotationRefsetMember {
        core: core(n, target, true),
        referenced_member_id: MemberId::from_u128(referenced_member_id),
        language_dialect_code: String::new(),
        type_id: target,
        value: "note".to_owned(),
    }
}

#[test]
fn a_member_naming_a_loaded_component_of_any_kind_is_clean() {
    let (mut builder, targets) = components();
    for (n, target) in (1_u128..).zip(targets) {
        builder.add_simple_member(simple(n, target, true));
    }
    builder.add_member_annotation_member(annotation(9, 1, targets[0]));
    let report = builder.build().validate();
    assert!(report.is_clean(), "{report:?}");
}

#[test]
fn a_member_naming_nothing_loaded_is_reported_active_or_not() {
    let (mut builder, _) = components();
    let missing = [
        concept_id(5001),
        sctid(5002, ComponentType::Description),
        sctid(5003, ComponentType::Relationship),
    ];
    // Added in descending member order; reported ascending.
    builder.add_simple_member(simple(3, missing[2], true));
    builder.add_simple_member(simple(2, missing[1], false));
    builder.add_simple_member(simple(1, missing[0], true));
    let report = builder.build().validate();
    assert_eq!(
        report.dangling_member_components,
        [1, 2, 3].map(MemberId::from_u128)
    );
    assert!(!report.is_clean());
    assert_eq!(report.issue_count(), 3);
}

#[test]
fn an_annotation_of_a_member_that_is_not_loaded_is_reported() {
    let (mut builder, [concept, ..]) = components();
    builder.add_member_annotation_member(annotation(9, 404, concept));
    let report = builder.build().validate();
    assert_eq!(report.dangling_annotation_members, [MemberId::from_u128(9)]);
    assert_eq!(report.dangling_member_components, []);
    assert!(!report.is_clean());
    assert_eq!(report.issue_count(), 1);
}
