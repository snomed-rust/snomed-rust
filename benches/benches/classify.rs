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
use snomed_core::sctid::{ComponentType, SctId};
use snomed_owl::{Axiom, ClassExpression, ObjectPropertyExpression};

// A chain can parse but have no effect on the generated concepts. Compare
// with the same fixture minus its chain before timing (spec/rust-bench.md rule 2).
fn check_chain_reduction(axioms: &[Axiom], concepts: u64, expected: usize) {
    let (chain, rest) = axioms.split_first().expect("synthetic property chain");
    assert!(matches!(
        chain,
        Axiom::SubObjectPropertyOf {
            sub: ObjectPropertyExpression::Chain(ids),
            ..
        } if ids.len() == 2
    ));
    let with = necessary_normal_form(axioms);
    let without = necessary_normal_form(rest);
    for report in [&with, &without] {
        assert!(report.skipped.is_empty());
        assert!(report.incomplete.is_empty());
        assert_eq!(report.forms.len() as u64, concepts);
    }
    let reduced = with
        .forms
        .iter()
        .filter(|(id, form)| form.attributes.len() < without.forms[id].attributes.len())
        .count();
    assert_eq!(reduced, expected, "review the property-chain workload");
}

fn bench_classify(c: &mut Criterion) {
    let mut group = c.benchmark_group("classify");
    group.sample_size(10);
    for (concepts, reduced) in [(500, 70), (2_000, 356), (8_000, 1_663)] {
        let axioms = synthetic_axioms(concepts);
        check_chain_reduction(&axioms, concepts, reduced);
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

fn concept(item: u64) -> SctId {
    SctId::compose(item, ComponentType::Concept, None).unwrap()
}

/// Many different roles on one source and filler exercise both link indexes.
fn bench_distinct_roles(c: &mut Criterion) {
    let mut group = c.benchmark_group("classify_distinct_roles");
    group.sample_size(10);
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

/// A chain of parts with one transitive property (spec/13 rule 4).
/// A general concept inclusion marks every node that reaches the end.
fn bench_transitive_chain(c: &mut Criterion) {
    use ClassExpression::{Concept, ObjectSomeValuesFrom};
    let mut group = c.benchmark_group("classify_transitive_chain");
    group.sample_size(10);
    let part_of = concept(5000);
    let marker = concept(5001);
    let part_of_node = |id| ObjectSomeValuesFrom {
        attribute: part_of,
        filler: Box::new(Concept(id)),
    };
    for links in [200u64, 800] {
        let nodes: Vec<_> = (1000..=1000 + links).map(concept).collect();
        let last = *nodes.last().unwrap();
        let mut axioms = vec![Axiom::TransitiveObjectProperty(part_of)];
        axioms.extend(nodes.windows(2).map(|pair| Axiom::SubClassOf {
            sub: Concept(pair[0]),
            sup: part_of_node(pair[1]),
        }));
        axioms.push(Axiom::SubClassOf {
            sub: part_of_node(last),
            sup: Concept(marker),
        });

        // Without transitivity only the direct predecessor reaches the end.
        // This also catches a star accidentally generated in place of a chain.
        for (input, expected) in [(&axioms[1..], 1), (&axioms[..], links)] {
            let report = classify(input);
            assert!(report.skipped.is_empty());
            let marked = |id| report.classification.is_subsumed_by(id, marker);
            assert!(!marked(last));
            assert_eq!(
                nodes.iter().filter(|&&id| marked(id)).count() as u64,
                expected,
                "review the {links}-link transitive workload"
            );
        }
        group.throughput(Throughput::Elements(axioms.len() as u64));
        group.bench_with_input(BenchmarkId::new("classify", links), &axioms, |b, input| {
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
    bench_distinct_roles,
    bench_transitive_chain
);
criterion_main!(benches);
