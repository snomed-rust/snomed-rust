//! Repeated descendant queries over a seeded multi-parent DAG (spec/09).
#![forbid(unsafe_code)]

use criterion::{criterion_group, criterion_main, BatchSize, Criterion, SamplingMode, Throughput};
use snomed_benches::{synthetic_release, Rng};
use snomed_core::constants::IS_A;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_store::SnapshotStoreBuilder;
use std::hint::black_box;

const CONCEPTS: u64 = 5_000;

fn build_fixture_parts() -> (
    snomed_benches::SyntheticRelease,
    Vec<snomed_core::components::Relationship>,
) {
    let release = synthetic_release(CONCEPTS);
    let ids = &release.concept_ids;
    let mut rng = Rng::new(0xdeca_deca_deca_dece);
    // Give every fourth non-root concept a distinct second, earlier parent so
    // the DAG has multi-parent diamonds on top of the `snomed-fake` hierarchy.
    let mut seen_source = std::collections::HashSet::new();
    let extra: Vec<_> = release
        .relationships
        .iter()
        .filter(|edge| edge.type_id == IS_A && seen_source.insert(edge.source_id))
        .enumerate()
        .filter(|(idx, _)| idx % 4 == 0)
        .filter_map(|(idx, edge)| {
            let pos = ids.iter().position(|&id| id == edge.source_id)?;
            if pos < 2 {
                return None;
            }
            let mut second = edge.clone();
            let mut parent = rng.below(pos as u64) as usize;
            if ids[parent] == edge.destination_id {
                parent = (parent + 1) % pos;
            }
            second.destination_id = ids[parent];
            second.id = SctId::compose(500_000 + idx as u64, ComponentType::Relationship, None)
                .expect("valid synthetic relationship");
            Some(second)
        })
        .collect();
    (release, extra)
}

fn builder_from(
    release: &snomed_benches::SyntheticRelease,
    extra: &[snomed_core::components::Relationship],
) -> SnapshotStoreBuilder {
    let mut builder = SnapshotStoreBuilder::new();
    builder.add_concepts(release.concepts.clone());
    builder.add_descriptions(release.descriptions.clone());
    builder.add_relationships(extra.iter().cloned());
    builder.add_relationships(release.relationships.clone());
    builder.add_language_members(release.language_members.clone());
    builder.add_simple_members(release.simple_members.clone());
    builder
}

fn hierarchy(c: &mut Criterion) {
    let (release, extra) = build_fixture_parts();
    let mut group = c.benchmark_group("hierarchy");
    group.sample_size(20).sampling_mode(SamplingMode::Flat);
    group.bench_function("build_indexes", |b| {
        b.iter_batched(
            || builder_from(&release, &extra),
            |builder| black_box(black_box(builder).build()),
            BatchSize::PerIteration,
        );
    });

    let store = builder_from(&release, &extra).build();
    let ids = &release.concept_ids;
    assert!(
        ids.iter().any(|&id| store.parents(id).len() >= 2),
        "multi-parent DAG fixture must have at least one multi-parent concept"
    );
    let root = ids[0];
    let root_descendants = store.descendants(root).len();
    assert_eq!(root_descendants, store.concepts().count() - 1);
    let subtree = *ids
        .iter()
        .find(|&&id| id != root && (20..=80).contains(&store.descendants(id).len()))
        .expect("fake hierarchy has a mid-sized subtree");
    let subtree_size = store.descendants(subtree).len();

    group.throughput(Throughput::Elements(1));
    for (name, id, size) in [
        ("root", root, root_descendants),
        ("subtree", subtree, subtree_size),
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
