//! Classification benchmarks (`spec/13-classification.md`,
//! `spec/14-necessary-normal-form.md`): the EL completion algorithm is the
//! most expensive thing this workspace does, and normal form generation runs
//! on top of its output.

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use snomed_benches::{one_attribute_axioms, shared_value_axioms, synthetic_axioms};
use snomed_classify::{classify, necessary_normal_form};

fn bench_classify(c: &mut Criterion) {
    let mut group = c.benchmark_group("classify");
    group.sample_size(10);
    for concepts in [500u64, 2_000, 8_000] {
        let axioms = synthetic_axioms(concepts);
        group.throughput(Throughput::Elements(axioms.len() as u64));
        group.bench_with_input(
            BenchmarkId::new("classify", concepts),
            &axioms,
            |b, axioms| {
                b.iter(|| {
                    black_box(
                        classify(black_box(axioms))
                            .classification
                            .concepts()
                            .count(),
                    )
                })
            },
        );
        group.bench_with_input(
            BenchmarkId::new("necessary_normal_form", concepts),
            &axioms,
            |b, axioms| b.iter(|| black_box(necessary_normal_form(black_box(axioms)).forms.len())),
        );
    }
    group.finish();
}

/// Many concepts stating one attribute value, the shape that is quadratic
/// if normalization names each occurrence separately (spec/13 rule 2).
fn bench_shared_value(c: &mut Criterion) {
    let mut group = c.benchmark_group("classify_shared_value");
    group.sample_size(10);
    for concepts in [2_000u64, 8_000] {
        let axioms = shared_value_axioms(concepts);
        group.throughput(Throughput::Elements(axioms.len() as u64));
        group.bench_with_input(
            BenchmarkId::new("classify", concepts),
            &axioms,
            |b, axioms| {
                b.iter(|| {
                    black_box(
                        classify(black_box(axioms))
                            .classification
                            .concepts()
                            .count(),
                    )
                })
            },
        );
    }
    group.finish();
}

/// Every concept defined through one attribute type, the shape that is cubic
/// if completion repeats links it does not need (spec/13 rule 3).
fn bench_one_attribute(c: &mut Criterion) {
    let mut group = c.benchmark_group("classify_one_attribute");
    group.sample_size(10);
    for concepts in [200u64, 800] {
        let axioms = one_attribute_axioms(concepts);
        group.throughput(Throughput::Elements(axioms.len() as u64));
        group.bench_with_input(
            BenchmarkId::new("classify", concepts),
            &axioms,
            |b, axioms| {
                b.iter(|| {
                    black_box(
                        classify(black_box(axioms))
                            .classification
                            .concepts()
                            .count(),
                    )
                })
            },
        );
    }
    group.finish();
}

/// Many different roles on one source and filler exercise both link indexes.
fn bench_distinct_roles(c: &mut Criterion) {
    use snomed_core::sctid::{ComponentType, SctId};
    use snomed_owl::{Axiom, ClassExpression};
    let mut group = c.benchmark_group("classify_distinct_roles");
    group.sample_size(10);
    let concept = |n| SctId::compose(n, ComponentType::Concept, None).unwrap();
    for n in [4_000u64, 16_000, 32_000] {
        let axioms: Vec<_> = (0..n)
            .map(|i| Axiom::SubClassOf {
                sub: ClassExpression::Concept(concept(1000)),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: concept(5000 + i),
                    filler: Box::new(ClassExpression::Concept(concept(1001))),
                },
            })
            .collect();
        assert!(classify(&axioms).skipped.is_empty());
        group.throughput(Throughput::Elements(n));
        group.bench_with_input(BenchmarkId::new("classify", n), &axioms, |b, input| {
            b.iter(|| classify(black_box(input)))
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_classify,
    bench_shared_value,
    bench_one_attribute,
    bench_distinct_roles
);
criterion_main!(benches);
