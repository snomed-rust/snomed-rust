//! FHIR terminology operation benchmarks (`spec/11-fhir.md`): `$lookup`,
//! `$subsumes`, and `$expand` as a server would call them.

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use snomed_benches::{synthetic_store, Rng};
use snomed_core::constants;
use snomed_core::sctid::SctId;
use snomed_fhir::{expand, lookup, subsumes, ExpandOptions};

const CONCEPTS: u64 = 20_000;
const SAMPLE: usize = 200;
use snomed_fhir::SNOMED_CT_SYSTEM as SYSTEM;

fn bench_fhir(c: &mut Criterion) {
    let (store, ids) = synthetic_store(CONCEPTS);
    let mut rng = Rng::new(0xf417_f417_f417_f417);
    let sample: Vec<SctId> = (0..SAMPLE)
        .map(|_| ids[rng.below(ids.len() as u64) as usize])
        .collect();
    let root = ids[0];

    let mut group = c.benchmark_group("fhir");
    group.throughput(Throughput::Elements(SAMPLE as u64));
    group.bench_function("lookup", |b| {
        b.iter(|| {
            for id in &sample {
                // `display`/`designation` are output fields, not property
                // codes: naming them here would return
                // `UnsupportedProperty` immediately and time an error path
                // instead of the lookup. They come back in every result.
                let result = lookup(
                    &store,
                    SYSTEM,
                    black_box(*id),
                    None,
                    Some(constants::US_ENGLISH_LANGUAGE_REFSET),
                    &["inactive", "moduleId", "parent"],
                    None,
                )
                .expect("every sampled id is a concept in the store");
                black_box(result);
            }
        })
    });
    group.bench_function("subsumes", |b| {
        b.iter(|| {
            for id in &sample {
                black_box(
                    subsumes(&store, SYSTEM, black_box(root), black_box(*id))
                        .expect("every sampled id is in the store"),
                );
            }
        })
    });
    group.finish();

    let url = format!("http://snomed.info/sct?fhir_vs=isa/{root}");
    let mut group = c.benchmark_group("fhir_expand");
    group.sample_size(20);
    // Guard both the page and the work before paging (spec/rust-bench.md
    // rule 2). In 0..20_000, 11_111 decimal labels start with the digit 1.
    for (name, filter, expected) in [
        ("isa_first_page", None, 20_000),
        ("isa_filtered", Some("concept 1"), 11_111),
    ] {
        let options = ExpandOptions {
            active_only: true,
            filter,
            count: Some(100),
            ..ExpandOptions::default()
        };
        let page = expand(&store, &url, &options).expect("valid implicit value set");
        assert_eq!(page.total, expected, "{name} fixture changed");
        assert_eq!(page.contains.len(), 100);
        group.bench_function(name, |b| {
            b.iter(|| {
                black_box(
                    expand(black_box(&store), black_box(&url), black_box(&options))
                        .expect("valid implicit value set")
                        .contains
                        .len(),
                )
            })
        });
    }
    group.finish();
}

criterion_group!(benches, bench_fhir);
criterion_main!(benches);
