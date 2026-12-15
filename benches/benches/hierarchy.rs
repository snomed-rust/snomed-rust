//! Repeated descendant queries over a seeded multi-parent DAG (spec/09).
#![forbid(unsafe_code)]

use criterion::{criterion_group, criterion_main, BatchSize, Criterion, SamplingMode, Throughput};
use snomed_benches::{synthetic_release, Rng};
use snomed_core::constants::IS_A;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_store::SnapshotStoreBuilder;
use std::hint::black_box;

const CONCEPTS: u64 = 20_000;

fn fixture() -> (SnapshotStoreBuilder, Vec<SctId>) {
    let release = synthetic_release(CONCEPTS);
    let ids = release.concept_ids;
    let mut rng = Rng::new(0xdeca_deca_deca_dece);
    // The generator emits one IS-A per non-root concept, in creation order.
    // Give every fourth such concept a distinct second, earlier parent.
    let extra = release
        .relationships
        .iter()
        .filter(|edge| edge.type_id == IS_A)
        .zip(1..CONCEPTS)
        .filter(|(_, i)| i % 4 == 0)
        .map(|(edge, i)| {
            let mut second = edge.clone();
            let mut parent = rng.below(i) as usize;
            if ids[parent] == edge.destination_id {
                parent = (parent + 1) % i as usize;
            }
            second.destination_id = ids[parent];
            second.id = SctId::compose(500_000 + i, ComponentType::Relationship, None)
                .expect("valid synthetic relationship");
            second
        });
    let mut builder = SnapshotStoreBuilder::new();
    builder.add_concepts(release.concepts);
    builder.add_descriptions(release.descriptions);
    builder.add_relationships(extra);
    builder.add_relationships(release.relationships);
    builder.add_language_members(release.language_members);
    builder.add_simple_members(release.simple_members);
    (builder, ids)
}

fn hierarchy(c: &mut Criterion) {
    let mut group = c.benchmark_group("hierarchy");
    group.sample_size(20).sampling_mode(SamplingMode::Flat);
    group.bench_function("build_indexes", |b| {
        b.iter_batched(
            || fixture().0,
            |builder| black_box(black_box(builder).build()),
            BatchSize::PerIteration,
        );
    });

    let (builder, ids) = fixture();
    let store = builder.build();
    assert_eq!(store.parents(ids[4]).len(), 2);
    group.throughput(Throughput::Elements(1));
    for (name, id, size) in [
        ("root", ids[0], CONCEPTS as usize - 1),
        ("subtree", ids[244], 32),
    ] {
        assert_eq!(store.descendants(id).len(), size);
        group.bench_function(name, |b| {
            b.iter(|| black_box(store.descendants(black_box(id))));
        });
    }
    group.finish();
}

criterion_group!(benches, hierarchy);
criterion_main!(benches);
