//! Deterministic synthetic fixtures for the criterion benchmarks, per
//! `spec/rust-bench.md`.
//!
//! No real SNOMED CT content appears here (CLAUDE.md rule 3): the data is
//! fictional but structurally RF2-shaped — real SCTIDs (Verhoeff-checked via
//! [`SctId::compose`]), real column layouts, a real acyclic IS-A hierarchy —
//! so the numbers reflect the code paths a real release exercises.
//!
//! Everything is seeded, so two runs of the same benchmark see byte-identical
//! input and criterion's comparison against the previous run is meaningful.

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use snomed_core::components::{Concept, Description, Relationship};
use snomed_core::constants;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_fake::{generate, FakeOptions};
use snomed_owl::Axiom;
use snomed_rf2::reader::read_all;
use snomed_rf2::refset::{LanguageRefsetMember, SimpleRefsetMember};
use snomed_store::{SnapshotStore, SnapshotStoreBuilder};

const DATE: &str = "20250801";

/// A minimal xorshift64* PRNG, matching the one in
/// `snomed-store/examples/benchmark_synthetic_release.rs`.
/// Determinism, not cryptographic quality, is what a benchmark needs.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A value in `0..bound`. `bound` must be nonzero.
    pub fn below(&mut self, bound: u64) -> u64 {
        self.next_u64() % bound
    }
}

/// One synthetic release's rows parsed from `snomed-fake`, plus the concept
/// ids in deterministic order (`concept_ids[0]` is `138875005 |SNOMED CT
/// Concept|`) so benchmarks can sample query targets.
pub struct SyntheticRelease {
    pub concepts: Vec<Concept>,
    pub descriptions: Vec<Description>,
    pub relationships: Vec<Relationship>,
    pub language_members: Vec<LanguageRefsetMember>,
    pub simple_members: Vec<SimpleRefsetMember>,
    pub concept_ids: Vec<SctId>,
}

/// Generates a seeded, deterministic fictional Snapshot release via
/// [`snomed_fake::generate`] with `concept_count` concepts below the
/// top-level hierarchies, then parses its RF2 files in memory.
pub fn synthetic_release(concept_count: u64) -> SyntheticRelease {
    let options = FakeOptions {
        seed: 42,
        concepts: concept_count,
        top_level: 8,
        attribute_types: 4,
        refsets: 2,
        attribute_percent: 50,
        defined_percent: 10,
        ..FakeOptions::default()
    };
    let fake = generate(&options).expect("valid benchmark FakeOptions");
    let mut concepts: Vec<Concept> = Vec::new();
    let mut descriptions = Vec::new();
    let mut relationships = Vec::new();
    let mut language_members = Vec::new();
    let mut simple_members = Vec::new();
    for file in fake.files() {
        let name = file.path.as_str();
        let bytes = file.contents.as_bytes();
        if name.contains("sct2_Concept_Snapshot") {
            concepts = read_all(bytes).expect("valid fake concepts");
        } else if name.contains("sct2_Description_Snapshot") {
            descriptions = read_all(bytes).expect("valid fake descriptions");
        } else if name.contains("sct2_Relationship_Snapshot") {
            relationships = read_all(bytes).expect("valid fake relationships");
        } else if name.contains("LanguageSnapshot") {
            language_members = read_all(bytes).expect("valid fake language members");
        } else if name.contains("SimpleSnapshot") {
            simple_members = read_all(bytes).expect("valid fake simple members");
        }
    }
    let mut concept_ids: Vec<SctId> = concepts.iter().map(|c| c.id).collect();
    // Place the root concept at index 0 so callers can rely on `ids[0]`.
    if let Some(pos) = concept_ids
        .iter()
        .position(|&id| id == constants::ROOT_CONCEPT)
    {
        concept_ids.swap(0, pos);
    }
    SyntheticRelease {
        concepts,
        descriptions,
        relationships,
        language_members,
        simple_members,
        concept_ids,
    }
}

/// Feeds a synthetic release through [`SnapshotStoreBuilder`], returning the
/// built store together with the concept ids (`ids[0]` is `ROOT_CONCEPT`).
pub fn synthetic_store(concept_count: u64) -> (SnapshotStore, Vec<SctId>) {
    let release = synthetic_release(concept_count);
    let ids = release.concept_ids.clone();
    let mut builder = SnapshotStoreBuilder::new();
    builder.add_concepts(release.concepts);
    builder.add_descriptions(release.descriptions);
    builder.add_relationships(release.relationships);
    builder.add_language_members(release.language_members);
    builder.add_simple_members(release.simple_members);
    (builder.build(), ids)
}

/// A synthetic `sct2_Concept` file body (header + rows) as RF2 text, for
/// benchmarking the reader without touching the filesystem.
pub fn concept_file_text(rows: &[Concept]) -> String {
    let mut s = String::from("id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n");
    for row in rows {
        let active = u8::from(row.active);
        s.push_str(&format!(
            "{}\t{DATE}\t{active}\t{}\t{}\n",
            row.id, row.module_id, row.definition_status_id
        ));
    }
    s
}

/// A synthetic `sct2_Description` file body as RF2 text.
pub fn description_file_text(rows: &[Description]) -> String {
    let mut s = String::from(
        "id\teffectiveTime\tactive\tmoduleId\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId\n",
    );
    for row in rows {
        let active = u8::from(row.active);
        s.push_str(&format!(
            "{}\t{DATE}\t{active}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            row.id,
            row.module_id,
            row.concept_id,
            row.language_code,
            row.type_id,
            row.term,
            row.case_significance_id
        ));
    }
    s
}

/// A synthetic `sct2_Relationship` file body as RF2 text.
pub fn relationship_file_text(rows: &[Relationship]) -> String {
    let mut s = String::from(
        "id\teffectiveTime\tactive\tmoduleId\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n",
    );
    for row in rows {
        let active = u8::from(row.active);
        s.push_str(&format!(
            "{}\t{DATE}\t{active}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            row.id,
            row.module_id,
            row.source_id,
            row.destination_id,
            row.relationship_group,
            row.type_id,
            row.characteristic_type_id,
            row.modifier_id
        ));
    }
    s
}

/// A synthetic OWL axiom set of `concept_count` concepts: a primitive
/// IS-A chain plus, every fourth concept, a fully defined concept with a
/// role-grouped attribute — enough shape to exercise the EL completion
/// rules rather than just the taxonomy.
pub fn synthetic_axioms(concept_count: u64) -> Vec<Axiom> {
    let mut rng = Rng::new(0xc1a5_51f1_c1a5_51f1);
    let mut item = 200_000u64;
    let mut ids = Vec::with_capacity(concept_count as usize);
    let mut axioms = Vec::with_capacity(concept_count as usize);

    let attribute = SctId::compose(199_999, ComponentType::Concept, None).expect("valid item");
    let part_of = SctId::compose(199_998, ComponentType::Concept, None).expect("valid item");

    // One property chain, so necessary normal form's second pass actually
    // runs (spec/14 rule 3). Without it `property_chains` is empty, the
    // pass is skipped entirely, and a benchmark of "NNF" measures only
    // the first pass — which is exactly the mistake this line fixes.
    axioms.push(
        snomed_owl::parse(&format!(
            "SubObjectPropertyOf(ObjectPropertyChain(:{attribute} :{part_of}) :{attribute})"
        ))
        .expect("generated axiom parses"),
    );

    for i in 0..concept_count {
        item += 1;
        let id = SctId::compose(item, ComponentType::Concept, None).expect("valid item");
        ids.push(id);
        if i == 0 {
            continue;
        }
        // Every third concept is part of an earlier one, giving the
        // chain's node graph edges to traverse.
        if i % 3 == 0 {
            let whole = ids[rng.below(i) as usize];
            axioms.push(
                snomed_owl::parse(&format!(
                    "SubClassOf(:{id} ObjectSomeValuesFrom(:{part_of} :{whole}))"
                ))
                .expect("generated axiom parses"),
            );
        }
        let parent = ids[rng.below(i) as usize];
        let text = if i % 4 == 0 {
            let filler = ids[rng.below(i) as usize];
            // A single-attribute role group is a bare
            // `ObjectSomeValuesFrom` inside the group, not a one-operand
            // `ObjectIntersectionOf` — OWL 2 requires two operands there.
            format!(
                "EquivalentClasses(:{id} ObjectIntersectionOf(:{parent} \
                 ObjectSomeValuesFrom(:{role_group} \
                 ObjectSomeValuesFrom(:{attribute} :{filler}))))",
                role_group = constants::ROLE_GROUP,
            )
        } else {
            format!("SubClassOf(:{id} :{parent})")
        };
        axioms.push(snomed_owl::parse(&text).expect("generated axiom parses"));
    }

    axioms
}

/// `concept_count` concepts, each fully defined by one role-grouped value of
/// one attribute, with an earlier concept as the value. Most turn out to
/// subsume many others, so the answer itself is large.
pub fn one_attribute_axioms(concept_count: u64) -> Vec<Axiom> {
    let mut rng = Rng::new(0xc1a5_51f1_c1a5_51f1);
    let attribute = SctId::compose(199_999, ComponentType::Concept, None).expect("valid item");
    let mut ids = vec![constants::ROOT_CONCEPT];
    let mut axioms = Vec::with_capacity(concept_count as usize);
    for i in 1..=concept_count {
        let id = SctId::compose(200_000 + i, ComponentType::Concept, None).expect("valid item");
        let parent = ids[rng.below(i) as usize];
        let value = ids[rng.below(i) as usize];
        axioms.push(
            snomed_owl::parse(&format!(
                "EquivalentClasses(:{id} ObjectIntersectionOf(:{parent} \
                 ObjectSomeValuesFrom(:{role_group} \
                 ObjectSomeValuesFrom(:{attribute} :{value}))))",
                role_group = constants::ROLE_GROUP,
            ))
            .expect("generated axiom parses"),
        );
        ids.push(id);
    }
    axioms
}

/// `concept_count` sibling concepts that all state the same role-grouped
/// attribute value, as concepts sharing a finding site do.
pub fn shared_value_axioms(concept_count: u64) -> Vec<Axiom> {
    let attribute = SctId::compose(199_999, ComponentType::Concept, None).expect("valid item");
    let value = SctId::compose(199_998, ComponentType::Concept, None).expect("valid item");
    (0..concept_count)
        .map(|i| {
            let id = SctId::compose(200_000 + i, ComponentType::Concept, None).expect("valid item");
            snomed_owl::parse(&format!(
                "SubClassOf(:{id} ObjectIntersectionOf(:{root} \
                 ObjectSomeValuesFrom(:{role_group} \
                 ObjectSomeValuesFrom(:{attribute} :{value}))))",
                root = constants::ROOT_CONCEPT,
                role_group = constants::ROLE_GROUP,
            ))
            .expect("generated axiom parses")
        })
        .collect()
}
