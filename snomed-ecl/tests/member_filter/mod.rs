//! spec/10 rule 18: `{{ M referencedComponentId = .. }}`.

use std::collections::HashSet;

use snomed_core::components::Concept;
use snomed_core::constants;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_ecl::{evaluate, parse};
use snomed_rf2::refset::{AssociationRefsetMember, RefsetMemberCore};
use snomed_store::SnapshotStore;

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn concept_id(item: u64) -> SctId {
    SctId::compose(item, ComponentType::Concept, None).unwrap()
}

#[test]
fn referenced_component_id_restricts_the_rows() {
    let [refset, first, second, target, other] = [1000, 1001, 1002, 1003, 1004].map(concept_id);
    let mut b = SnapshotStore::builder();
    for id in [refset, first, second, target, other] {
        b.add_concept(Concept {
            id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        });
    }
    for (row, source, destination) in [(1, first, target), (2, second, other)] {
        b.add_association_member(AssociationRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(row),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset,
                referenced_component_id: source,
            },
            target_component_id: destination,
        });
    }
    let store = b.build();
    let eval = |query: String| evaluate(&parse(&query).unwrap(), &store);

    assert_eq!(
        eval(format!(
            "^ {refset} {{{{ M referencedComponentId = {first} }}}}"
        )),
        HashSet::from([first])
    );
    assert_eq!(
        eval(format!(
            "^ {refset} {{{{ M referencedComponentId != {first} }}}}"
        )),
        HashSet::from([second])
    );
    // The shape of official example 10.1.4.
    assert_eq!(
        eval(format!(
            "^ [targetComponentId] {refset} {{{{ M referencedComponentId = {second} |Term| }}}}"
        )),
        HashSet::from([other])
    );
    // Together with a type-specific column: both must hold on one row.
    assert_eq!(
        eval(format!(
            "^ {refset} {{{{ M referencedComponentId = {first}, targetComponentId = {other} }}}}"
        )),
        HashSet::new()
    );
    assert_eq!(
        eval(format!("^R * {{{{ M referencedComponentId = {second} }}}}")),
        HashSet::from([refset])
    );
}
