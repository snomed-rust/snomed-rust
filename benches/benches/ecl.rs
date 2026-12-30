//! ECL benchmarks (`spec/10-ecl.md`): parsing is per-query and cheap;
//! evaluation walks the hierarchy and is what a terminology server pays for
//! on every request.

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion};
use snomed_benches::synthetic_release;
use snomed_core::constants;
use snomed_ecl::{evaluate, parse};
use snomed_store::SnapshotStoreBuilder;

const CONCEPTS: u64 = 5_000;

/// Representative constraints: a bare concept, each hierarchy operator, a
/// refinement, a conjunction, an exclusion, and `^ *`.
///
/// `member_of_wildcard` is here rather than in a group of its own because
/// it needs no fixture change: the synthetic release's Language refset
/// members are exactly the "every refset in the substrate" union `^ *`
/// walks (spec/10 rule 16), so it measures real work on the existing
/// generator — and the existing baselines stay comparable
/// (`spec/rust-bench.md` rule 3).
fn expressions(root: &str, mid: &str, member: &str) -> Vec<(&'static str, String)> {
    vec![
        ("self", root.to_string()),
        ("member_of_wildcard", "^ *".to_string()),
        ("refset_containing_any", format!("^R {member}")),
        ("refset_containing_any_set", format!("^R (<< {root})")),
        ("descendant_or_self", format!("<< {root}")),
        ("descendant", format!("< {root}")),
        ("ancestor_or_self", format!(">> {mid}")),
        ("ancestor", format!("> {mid}")),
        ("conjunction", format!("<< {root} AND << {mid}")),
        ("exclusion", format!("<< {root} MINUS << {mid}")),
        ("disjunction", format!("<< {mid} OR << {root}")),
    ]
}

/// Description filter constraints, whose cost profile differs from the
/// hierarchy operators above: they visit every candidate's descriptions
/// and do string work per description, so they scale with description
/// count rather than hierarchy depth (`spec/10-ecl-filters.md`).
fn filter_expressions(
    root: &str,
    word: &str,
    two_words: &str,
    exact_synonym: &str,
) -> Vec<(&'static str, String)> {
    vec![
        (
            "term_match",
            format!("<< {root} {{{{ D term = \"{word}\" }}}}"),
        ),
        (
            "term_match_two_words",
            format!("<< {root} {{{{ D term = \"{two_words}\" }}}}"),
        ),
        (
            "term_wild",
            format!("<< {root} {{{{ D term = wild:\"*(disorder)\" }}}}"),
        ),
        (
            "term_exact",
            format!("<< {root} {{{{ D term = exact:\"{exact_synonym}\" }}}}"),
        ),
        ("type_token", format!("<< {root} {{{{ D type = fsn }}}}")),
        ("language", format!("<< {root} {{{{ D language = en }}}}")),
        (
            "dialect_preferred",
            format!(
                "<< {root} {{{{ D dialectId = {} (preferred) }}}}",
                snomed_core::constants::US_ENGLISH_LANGUAGE_REFSET
            ),
        ),
        (
            "conjunction",
            format!("<< {root} {{{{ D type = syn, term = \"{word}\", language = en }}}}"),
        ),
        // The expression-valued kinds: their value is evaluated once per
        // query, and these guard that it stays that way (spec/10 rule 0).
        (
            "type_id_expression",
            format!("<< {root} {{{{ D typeId = (900000000000003001 OR 900000000000013009) }}}}"),
        ),
        (
            "module_id_expression",
            format!("<< {root} {{{{ D moduleId = << 900000000000207008 }}}}"),
        ),
    ]
}

/// Refinements, whose cost the description filters' benchmark doesn't
/// cover: an attribute constraint evaluates its attribute-name and value
/// expressions once per query, and matches every candidate's
/// relationships against them (`spec/10-ecl.md`).
fn refinement_expressions(root: &str, attr: &str, value: &str) -> Vec<(&'static str, String)> {
    vec![
        ("attribute", format!("<< {root} : {attr} = {value}")),
        (
            "attribute_hierarchy_value",
            format!("<< {root} : {attr} = << {value}"),
        ),
        ("negated", format!("<< {root} : {attr} != {value}")),
        (
            "conjunction",
            format!("<< {root} : {attr} = {value} AND {attr} = << {value}"),
        ),
        ("group", format!("<< {root} : {{ {attr} = {value} }}")),
        (
            "nested_value",
            format!("<< {root} : {attr} = (<< {root} : {attr} = *)"),
        ),
    ]
}

/// `dottedExpressionConstraint` (spec/10 rule 15), and the reverse-flag
/// refinement it is sugar for, over the same relationships — so the two
/// implementations of one semantics can be compared directly rather than
/// assumed to cost the same.
fn dotted_expressions(root: &str, attr: &str) -> Vec<(&'static str, String)> {
    vec![
        ("dotted", format!("<< {root} . {attr}")),
        ("dotted_chain", format!("<< {root} . {attr} . {attr}")),
        ("dotted_wildcard_attribute", format!("<< {root} . *")),
        (
            "reverse_flag_equivalent",
            format!("* : R {attr} = << {root}"),
        ),
    ]
}

fn bench_ecl(c: &mut Criterion) {
    let release = synthetic_release(CONCEPTS);
    let ids = release.concept_ids.clone();
    let member = release
        .simple_members
        .first()
        .expect("fake release emits simple refset members")
        .core
        .referenced_component_id
        .to_string();
    let attr_rel = release
        .relationships
        .iter()
        .find(|r| r.type_id != constants::IS_A && r.relationship_group > 0)
        .expect("fake release emits grouped attribute relationships");
    let attribute = attr_rel.type_id.to_string();
    let attr_value = attr_rel.destination_id.to_string();
    let sample_synonym = release
        .descriptions
        .iter()
        .find(|d| d.type_id == constants::SYNONYM && d.term.split_whitespace().count() >= 2)
        .expect("fake release emits multi-word synonyms")
        .term
        .clone();
    let mut words = sample_synonym.split_whitespace();
    let word = words.next().expect("first word").to_lowercase();
    let second = words.next().expect("second word").to_lowercase();
    let two_words = format!("{word} {second}");

    let mut builder = SnapshotStoreBuilder::new();
    builder.add_concepts(release.concepts);
    builder.add_descriptions(release.descriptions);
    builder.add_relationships(release.relationships);
    builder.add_language_members(release.language_members);
    builder.add_simple_members(release.simple_members);
    let store = builder.build();

    let root = ids[0].to_string();
    let mid = ids
        .iter()
        .find(|&&id| {
            id != ids[0] && !store.descendants(id).is_empty() && !store.ancestors(id).is_empty()
        })
        .expect("fake hierarchy has an interior concept")
        .to_string();
    let cases = expressions(&root, &mid, &member);

    let mut group = c.benchmark_group("ecl_parse");
    for (name, text) in &cases {
        group.bench_function(*name, |b| b.iter(|| black_box(parse(black_box(text)))));
    }
    group.finish();

    let mut group = c.benchmark_group("ecl_evaluate");
    group.sample_size(30);
    for (name, text) in &cases {
        let expr = parse(text).expect("benchmark expression parses");
        // spec/rust-bench.md rule 2. `^R` in particular reads a
        // concept-only index that stays empty unless the generator emits
        // Simple refset members, and an empty lookup times fast and looks
        // fine.
        assert!(
            !evaluate(&expr, &store).is_empty(),
            "`{text}` matches nothing, so `{name}` would measure an empty result"
        );
        group.bench_function(*name, |b| {
            b.iter(|| black_box(evaluate(black_box(&expr), black_box(&store)).len()))
        });
    }
    group.finish();

    // Name an attribute type and filler the release actually uses, so these
    // measure attribute matching rather than its absence.
    let refinements = refinement_expressions(&root, &attribute, &attr_value);
    let mut group = c.benchmark_group("ecl_refinements");
    group.sample_size(20);
    for (name, text) in &refinements {
        let expr = parse(text).expect("benchmark refinement parses");
        assert!(
            !evaluate(&expr, &store).is_empty(),
            "`{text}` matches nothing, so `{name}` would measure an empty refinement"
        );
        group.bench_function(*name, |b| {
            b.iter(|| black_box(evaluate(black_box(&expr), black_box(&store)).len()))
        });
    }
    group.finish();

    let dotted = dotted_expressions(&root, &attribute);
    let mut group = c.benchmark_group("ecl_dotted");
    group.sample_size(20);
    for (name, text) in &dotted {
        let expr = parse(text).expect("benchmark dotted expression parses");
        assert!(
            !evaluate(&expr, &store).is_empty(),
            "`{text}` matches nothing, so `{name}` would measure an empty traversal"
        );
        group.bench_function(*name, |b| {
            b.iter(|| black_box(evaluate(black_box(&expr), black_box(&store)).len()))
        });
    }
    group.finish();

    let filters = filter_expressions(&root, &word, &two_words, &sample_synonym);
    let mut group = c.benchmark_group("ecl_description_filters");
    group.sample_size(20);
    for (name, text) in &filters {
        let expr = parse(text).expect("benchmark filter parses");
        assert!(
            !evaluate(&expr, &store).is_empty(),
            "`{text}` matches nothing, so `{name}` would measure an empty filter"
        );
        group.bench_function(*name, |b| {
            b.iter(|| black_box(evaluate(black_box(&expr), black_box(&store)).len()))
        });
    }
    group.finish();
}

criterion_group!(benches, bench_ecl);
criterion_main!(benches);
