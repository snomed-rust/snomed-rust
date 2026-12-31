//! spec/10 rules 10 and 24: a cardinality counts non-redundant attributes.

use std::collections::HashSet;

use snomed_core::components::{Concept, Relationship, RelationshipConcreteValue};
use snomed_core::constants;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_core::ConcreteValue;
use snomed_ecl::{evaluate, parse};
use snomed_store::{SnapshotStore, SnapshotStoreBuilder};

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn id(item: u64) -> SctId {
    SctId::compose(item, ComponentType::Concept, None).unwrap()
}

const FINDING: u64 = 1001;
const SITE: u64 = 1002;
const PART_SITE: u64 = 1003;
const FOREARM: u64 = 1004;
const RADIUS: u64 = 1005;
const HAND: u64 = 1006;
const MORPHOLOGY: u64 = 1007;
const FRACTURE: u64 = 1008;
const STRENGTH: u64 = 1009;

#[derive(Default)]
struct Release {
    store: SnapshotStoreBuilder,
    rows: u64,
}

impl Release {
    #[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
    fn row(&mut self, source: u64, group: u32, type_id: SctId, destination: SctId) {
        self.rows = self.rows.saturating_add(1);
        self.store.add_relationship(Relationship {
            id: SctId::compose(
                5000_u64.saturating_add(self.rows),
                ComponentType::Relationship,
                None,
            )
            .unwrap(),
            effective_time: EffectiveTime::new_unchecked(20240131),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: id(source),
            destination_id: destination,
            relationship_group: group,
            type_id,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
    }

    fn attribute(&mut self, source: u64, group: u32, attribute: u64, value: u64) {
        self.row(source, group, id(attribute), id(value));
    }

    #[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
    fn number(&mut self, source: u64, group: u32, attribute: u64, number: &str) {
        self.rows = self.rows.saturating_add(1);
        self.store
            .add_relationship_concrete_value(RelationshipConcreteValue {
                id: SctId::compose(
                    5000_u64.saturating_add(self.rows),
                    ComponentType::Relationship,
                    None,
                )
                .unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                source_id: id(source),
                value: ConcreteValue::Number(number.to_owned()),
                relationship_group: group,
                type_id: id(attribute),
                characteristic_type_id: constants::INFERRED_RELATIONSHIP,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
    }

    /// RADIUS is a FOREARM part, PART_SITE is a kind of SITE.
    fn build(mut self) -> SnapshotStore {
        for item in 1001..=1009 {
            self.store.add_concept(Concept {
                id: id(item),
                effective_time: EffectiveTime::new_unchecked(20240131),
                active: true,
                module_id: constants::CORE_MODULE,
                definition_status_id: constants::PRIMITIVE,
            });
        }
        self.row(RADIUS, 0, constants::IS_A, id(FOREARM));
        self.row(PART_SITE, 0, constants::IS_A, id(SITE));
        self.store.build()
    }
}

/// Whether FINDING satisfies `refinement`.
#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn holds(store: &SnapshotStore, focus: u64, refinement: &str) -> bool {
    let text = format!("{} : {refinement}", id(focus));
    evaluate(&parse(&text).unwrap(), store) == HashSet::from([id(focus)])
}

#[test]
fn a_more_general_value_in_the_same_group_is_not_counted() {
    let mut release = Release::default();
    release.attribute(FINDING, 0, SITE, FOREARM);
    release.attribute(FINDING, 0, SITE, RADIUS);
    let store = release.build();
    let site = id(SITE);

    assert!(holds(&store, FINDING, &format!("[1..1] {site} = *")));
    assert!(!holds(&store, FINDING, &format!("[2..*] {site} = *")));
    // Whether the attribute exists at all is asked of every row.
    let forearm = id(FOREARM);
    assert!(holds(&store, FINDING, &format!("{site} = {forearm}")));
    assert!(!holds(
        &store,
        FINDING,
        &format!("[0..0] {site} = {forearm}")
    ));
    // A redundant row is not counted as a match either.
    assert!(!holds(
        &store,
        FINDING,
        &format!("[1..1] {site} = {forearm}")
    ));
}

#[test]
fn a_more_general_attribute_type_is_redundant_too() {
    let mut release = Release::default();
    release.attribute(FINDING, 0, SITE, FOREARM);
    release.attribute(FINDING, 0, PART_SITE, RADIUS);
    let store = release.build();

    let sites = format!("<< {}", id(SITE));
    assert!(holds(&store, FINDING, &format!("[1..1] {sites} = *")));
}

#[test]
fn a_role_group_covered_by_another_is_not_counted() {
    let mut release = Release::default();
    release.attribute(FINDING, 1, SITE, FOREARM);
    release.attribute(FINDING, 2, SITE, RADIUS);
    release.attribute(FINDING, 2, MORPHOLOGY, FRACTURE);
    let store = release.build();
    let site = id(SITE);

    assert!(holds(&store, FINDING, &format!("[1..1] {site} = *")));
    assert!(holds(&store, FINDING, &format!("[1..1] {{ {site} = * }}")));
}

#[test]
fn equal_attributes_count_once_per_distinct_group() {
    let mut release = Release::default();
    release.attribute(FINDING, 1, MORPHOLOGY, FRACTURE);
    release.attribute(FINDING, 1, SITE, RADIUS);
    release.attribute(FINDING, 2, MORPHOLOGY, FRACTURE);
    release.attribute(FINDING, 2, SITE, HAND);
    // Group 3 repeats group 2 exactly, and one of its rows twice.
    release.attribute(FINDING, 3, MORPHOLOGY, FRACTURE);
    release.attribute(FINDING, 3, SITE, HAND);
    release.attribute(FINDING, 3, SITE, HAND);
    let store = release.build();
    let morphology = id(MORPHOLOGY);

    assert!(holds(&store, FINDING, &format!("[2..2] {morphology} = *")));
    assert!(holds(
        &store,
        FINDING,
        &format!("[2..2] {{ {morphology} = * }}")
    ));
}

#[test]
fn equal_concrete_values_in_one_group_count_once() {
    let mut release = Release::default();
    release.number(FINDING, 0, STRENGTH, "5");
    release.number(FINDING, 0, STRENGTH, "5.0");
    release.number(FINDING, 0, STRENGTH, "7");
    let store = release.build();
    let strength = id(STRENGTH);

    assert!(holds(&store, FINDING, &format!("[2..2] {strength} > #0")));
}

#[test]
fn a_reverse_cardinality_counts_source_concepts() {
    let mut release = Release::default();
    release.attribute(FINDING, 1, SITE, HAND);
    release.attribute(FINDING, 1, MORPHOLOGY, FRACTURE);
    release.attribute(FINDING, 2, SITE, HAND);
    let store = release.build();
    let site = id(SITE);

    assert!(holds(&store, HAND, &format!("[1..1] R {site} = *")));
}
