//! A small random release: the rows, and the latest version of each.

use snomed_core::components::{Concept, Description, Relationship, RelationshipConcreteValue};
use snomed_core::concrete_value::ConcreteValue;
use snomed_core::constants;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_core::MemberId;
use snomed_rf2::refset::{
    AssociationRefsetMember, LanguageRefsetMember, RefsetMemberCore, SimpleRefsetMember,
};
use snomed_store::SnapshotStore;

/// xorshift64*: a fixed sequence, so a failing seed can be replayed.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13_i32;
        self.0 ^= self.0 >> 7_i32;
        self.0 ^= self.0 << 17_i32;
        usize::try_from((self.0 >> 11) % u64::try_from(limit).unwrap()).unwrap()
    }

    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    pub fn pick<T: Clone>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())].clone()
    }
}

/// Well-known concepts the queries name; each is also part of the graph.
pub const METADATA: [SctId; 13] = [
    constants::PRIMITIVE,
    constants::DEFINED,
    constants::FULLY_SPECIFIED_NAME,
    constants::SYNONYM,
    constants::CORE_MODULE,
    constants::MODEL_COMPONENT_MODULE,
    constants::HISTORICAL_ASSOCIATION_REFSET,
    constants::SAME_AS_ASSOCIATION_REFSET,
    constants::REPLACED_BY_ASSOCIATION_REFSET,
    constants::WAS_A_ASSOCIATION_REFSET,
    constants::MOVED_TO_ASSOCIATION_REFSET,
    constants::US_ENGLISH_LANGUAGE_REFSET,
    constants::GB_ENGLISH_LANGUAGE_REFSET,
];
pub const ASSOCIATIONS: [SctId; 4] = [
    constants::SAME_AS_ASSOCIATION_REFSET,
    constants::REPLACED_BY_ASSOCIATION_REFSET,
    constants::WAS_A_ASSOCIATION_REFSET,
    constants::MOVED_TO_ASSOCIATION_REFSET,
];
pub const DATES: [u32; 4] = [20200131, 20210131, 20220131, 20230131];
pub const TERMS: [&str; 6] = [
    "Heart attack (disorder)",
    "heart-lung block",
    "Left/right hand",
    "Attack of heart",
    "Hand * mark",
    "É coli",
];
/// Concrete numbers as written, and ten times their value.
pub const NUMBERS: [(&str, i64); 7] = [
    ("1", 10),
    ("1.0", 10),
    ("2.5", 25),
    ("-1", -10),
    ("0", 0),
    ("-0", 0),
    ("10", 100),
];
pub const STRINGS: [&str; 3] = ["mild", "250mg", "Mild"];

pub struct World {
    pub ids: Vec<SctId>,
    pub attributes: Vec<SctId>,
    pub refsets: Vec<SctId>,
    pub concepts: Vec<Concept>,
    pub descriptions: Vec<Description>,
    pub relationships: Vec<Relationship>,
    pub values: Vec<RelationshipConcreteValue>,
    pub simple: Vec<SimpleRefsetMember>,
    pub associations: Vec<AssociationRefsetMember>,
    pub languages: Vec<LanguageRefsetMember>,
}

pub fn id(item: usize, kind: ComponentType) -> SctId {
    SctId::compose(u64::try_from(item).unwrap(), kind, None).unwrap()
}

fn date(random: &mut Random) -> EffectiveTime {
    EffectiveTime::new_unchecked(random.pick(&DATES))
}

/// One or two versions of a row on different dates, in either order. The
/// store gets all of them; `latest` keeps the one that must win (spec/09).
fn versions<T: Clone>(
    random: &mut Random,
    latest: &mut Vec<T>,
    mut make: impl FnMut(&mut Random) -> T,
    time: impl Fn(&mut T) -> &mut EffectiveTime,
    mut add: impl FnMut(T),
) {
    let mut rows = vec![make(random)];
    if random.one_in(3) {
        let mut other = make(random);
        if *time(&mut other) != *time(&mut rows[0]) {
            rows.push(other);
        }
    }
    let newest = rows.iter_mut().map(|row| *time(row)).max().unwrap();
    latest.extend(
        rows.iter()
            .find(|row| *time(&mut (*row).clone()) == newest)
            .cloned(),
    );
    rows.into_iter().for_each(&mut add);
}

fn core(
    random: &mut Random,
    member: usize,
    refset_id: SctId,
    referenced_component_id: SctId,
) -> RefsetMemberCore {
    RefsetMemberCore {
        id: MemberId::from_u128(u128::try_from(member).unwrap()),
        effective_time: date(random),
        active: !random.one_in(4),
        module_id: module(random),
        refset_id,
        referenced_component_id,
    }
}

fn module(random: &mut Random) -> SctId {
    random.pick(&[constants::CORE_MODULE, constants::MODEL_COMPONENT_MODULE])
}

fn characteristic(random: &mut Random) -> SctId {
    if random.one_in(8) {
        constants::STATED_RELATIONSHIP
    } else {
        constants::INFERRED_RELATIONSHIP
    }
}

impl World {
    pub fn new(random: &mut Random) -> (Self, SnapshotStore) {
        let ordinary = 4 + random.below(7);
        let mut ids: Vec<SctId> = (0..ordinary)
            .map(|n| id(1000 + n, ComponentType::Concept))
            .collect();
        let attributes: Vec<SctId> = (0..3)
            .map(|n| id(2000 + n, ComponentType::Concept))
            .collect();
        let mut refsets: Vec<SctId> = (0..2)
            .map(|n| id(3000 + n, ComponentType::Concept))
            .collect();
        ids.extend(attributes.iter().chain(&refsets).copied());
        ids.extend(METADATA);
        refsets.extend(ASSOCIATIONS);
        refsets.extend([
            constants::US_ENGLISH_LANGUAGE_REFSET,
            constants::GB_ENGLISH_LANGUAGE_REFSET,
        ]);
        let mut world = World {
            ids,
            attributes,
            refsets,
            concepts: Vec::new(),
            descriptions: Vec::new(),
            relationships: Vec::new(),
            values: Vec::new(),
            simple: Vec::new(),
            associations: Vec::new(),
            languages: Vec::new(),
        };
        let store = world.fill(random);
        (world, store)
    }

    fn fill(&mut self, random: &mut Random) -> SnapshotStore {
        let mut builder = SnapshotStore::builder();
        let ids = self.ids.clone();
        for &concept in &ids {
            // An id that only other rows name (spec/10 rule 2).
            if random.one_in(12) {
                continue;
            }
            versions(
                random,
                &mut self.concepts,
                |random| Concept {
                    id: concept,
                    effective_time: date(random),
                    active: !random.one_in(5),
                    module_id: module(random),
                    definition_status_id: random.pick(&[constants::PRIMITIVE, constants::DEFINED]),
                },
                |row| &mut row.effective_time,
                |row| {
                    builder.add_concept(row);
                },
            );
        }
        for n in 0..ids.len() * 2 {
            // Mostly upward, so cycles are present but not everywhere.
            let (a, b) = (random.below(ids.len()), random.below(ids.len()));
            let (source, destination) = if random.one_in(12) {
                (a, b)
            } else {
                (a.max(b), a.min(b))
            };
            if a == b {
                continue;
            }
            let type_id = if random.one_in(2) {
                constants::IS_A
            } else {
                random.pick(&self.attributes)
            };
            versions(
                random,
                &mut self.relationships,
                |random| Relationship {
                    id: id(1000 + n, ComponentType::Relationship),
                    effective_time: date(random),
                    active: !random.one_in(6),
                    module_id: constants::CORE_MODULE,
                    source_id: ids[source],
                    destination_id: ids[destination],
                    relationship_group: u32::try_from(random.below(3)).unwrap(),
                    type_id,
                    characteristic_type_id: characteristic(random),
                    modifier_id: constants::EXISTENTIAL_MODIFIER,
                },
                |row| &mut row.effective_time,
                |row| {
                    builder.add_relationship(row);
                },
            );
        }
        for n in 0..ids.len() {
            let (source_id, type_id) = (random.pick(&ids), random.pick(&self.attributes));
            versions(
                random,
                &mut self.values,
                |random| RelationshipConcreteValue {
                    id: id(5000 + n, ComponentType::Relationship),
                    effective_time: date(random),
                    active: !random.one_in(6),
                    module_id: constants::CORE_MODULE,
                    source_id,
                    value: if random.one_in(3) {
                        ConcreteValue::String(random.pick(&STRINGS).to_owned())
                    } else {
                        ConcreteValue::Number(random.pick(&NUMBERS).0.to_owned())
                    },
                    relationship_group: u32::try_from(random.below(3)).unwrap(),
                    type_id,
                    characteristic_type_id: characteristic(random),
                    modifier_id: constants::EXISTENTIAL_MODIFIER,
                },
                |row| &mut row.effective_time,
                |row| {
                    builder.add_relationship_concrete_value(row);
                },
            );
        }
        for n in 0..ids.len() {
            let (description, concept_id) =
                (id(1000 + n, ComponentType::Description), random.pick(&ids));
            versions(
                random,
                &mut self.descriptions,
                |random| Description {
                    id: description,
                    effective_time: date(random),
                    active: !random.one_in(4),
                    module_id: module(random),
                    concept_id,
                    language_code: random.pick(&["en", "fr"]).to_owned(),
                    type_id: random.pick(&[constants::FULLY_SPECIFIED_NAME, constants::SYNONYM]),
                    term: random.pick(&TERMS).to_owned(),
                    case_significance_id: constants::CASE_INSENSITIVE,
                },
                |row| &mut row.effective_time,
                |row| {
                    builder.add_description(row);
                },
            );
            for (m, dialect) in [
                constants::US_ENGLISH_LANGUAGE_REFSET,
                constants::GB_ENGLISH_LANGUAGE_REFSET,
            ]
            .into_iter()
            .enumerate()
            {
                if random.one_in(2) {
                    continue;
                }
                versions(
                    random,
                    &mut self.languages,
                    |random| LanguageRefsetMember {
                        core: core(random, 1000 + 2 * n + m, dialect, description),
                        acceptability_id: random
                            .pick(&[constants::PREFERRED, constants::ACCEPTABLE]),
                    },
                    |row| &mut row.core.effective_time,
                    |row| {
                        builder.add_language_member(row);
                    },
                );
            }
        }
        for n in 0..ids.len() {
            let (refset, component) = (self.refsets[random.below(2)], random.pick(&ids));
            versions(
                random,
                &mut self.simple,
                |random| SimpleRefsetMember {
                    core: core(random, 2000 + n, refset, component),
                },
                |row| &mut row.core.effective_time,
                |row| {
                    builder.add_simple_member(row);
                },
            );
            let (refset, component) = (random.pick(&ASSOCIATIONS), random.pick(&ids));
            versions(
                random,
                &mut self.associations,
                |random| AssociationRefsetMember {
                    core: core(random, 3000 + n, refset, component),
                    target_component_id: random.pick(&ids),
                },
                |row| &mut row.core.effective_time,
                |row| {
                    builder.add_association_member(row);
                },
            );
        }
        builder.build()
    }
}
