//! Any `FakeOptions` generate or fail with a typed error, never panic, and
//! what is generated is deterministic and validates clean (spec/15).

#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::collections::BTreeSet;

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use snomed_classify::necessary_normal_form;
use snomed_core::constants;
use snomed_core::time::EffectiveTime;
use snomed_fake::{generate, FakeOptions, MAX_CONCEPTS, MAX_METADATA, MAX_RELEASES};
use snomed_store::SnapshotStoreBuilder;

#[derive(Debug, Arbitrary)]
struct Input {
    seed: u64,
    concepts: u64,
    top_level: u64,
    attribute_types: u64,
    refsets: u64,
    attribute_percent: u8,
    defined_percent: u8,
    first_item: u64,
    effective_time: u32,
    releases: u64,
}

/// Keeps a value above its maximum, which must be refused, and folds an
/// accepted one into a range cheap enough to generate.
fn bounded(value: u64, max: u64, cheap: u64) -> u64 {
    if value > max {
        value
    } else {
        value % cheap
    }
}

fuzz_target!(|input: Input| {
    let options = FakeOptions {
        seed: input.seed,
        concepts: bounded(input.concepts, MAX_CONCEPTS, 200),
        top_level: bounded(input.top_level, MAX_METADATA, 20),
        attribute_types: bounded(input.attribute_types, MAX_METADATA, 8),
        refsets: bounded(input.refsets, MAX_METADATA, 4),
        attribute_percent: input.attribute_percent,
        defined_percent: input.defined_percent,
        first_item: input.first_item,
        effective_time: EffectiveTime::new_unchecked(input.effective_time),
        releases: bounded(input.releases, MAX_RELEASES, 5),
    };

    let Ok(release) = generate(&options) else {
        return;
    };
    assert_eq!(generate(&options).ok().as_ref(), Some(&release));

    let ids: BTreeSet<_> = release.concepts.iter().map(|row| row.id).collect();
    for row in release
        .descriptions
        .iter()
        .chain(&release.superseded.descriptions)
    {
        assert!(ids.contains(&row.case_significance_id));
    }

    // Rules 4 and 9: the active relationships are the normal form of the active
    // axioms, in the latest version too.
    let axioms: Vec<_> = release
        .owl_members
        .iter()
        .filter(|m| m.core.active)
        .map(|m| snomed_owl::parse(&m.owl_expression).expect("a generated axiom parses"))
        .collect();
    let mut expected = BTreeSet::new();
    for (&source, form) in &necessary_normal_form(&axioms).forms {
        expected.extend(form.is_a.iter().map(|&p| (source, 0, constants::IS_A, p)));
        expected.extend(
            form.attributes
                .iter()
                .map(|a| (source, a.group, a.type_id, a.destination_id)),
        );
    }
    let actual: BTreeSet<_> = release
        .relationships
        .iter()
        .filter(|r| r.active)
        .map(|r| {
            (
                r.source_id,
                r.relationship_group,
                r.type_id,
                r.destination_id,
            )
        })
        .collect();
    assert_eq!(actual, expected, "{options:?}");

    let mut builder = SnapshotStoreBuilder::new();
    builder.add_concepts(release.concepts.iter().cloned());
    builder.add_descriptions(release.descriptions.iter().cloned());
    builder.add_relationships(release.relationships.iter().cloned());
    builder.add_language_members(release.language_members.iter().cloned());
    builder.add_simple_members(release.simple_members.iter().cloned());
    builder.add_owl_expression_members(release.owl_members.iter().cloned());
    let report = builder.build().validate();
    assert!(report.is_clean(), "{options:?}: {report:?}");
});
