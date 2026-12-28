//! Any `FakeOptions` generate or fail with a typed error, never panic, and
//! what is generated is deterministic and validates clean (spec/15).

#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::collections::{BTreeMap, BTreeSet};

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use snomed_classify::necessary_normal_form;
use snomed_core::constants;
use snomed_core::time::EffectiveTime;
use snomed_fake::{generate, FakeOptions, FakeRelease, MAX_CONCEPTS, MAX_METADATA, MAX_RELEASES};
use snomed_rf2::release_type::ReleaseType;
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

// spec/15 rule 9. Derive the two smaller views from serialized Full
// rows independently of the generator's current and superseded vectors.
fn check_views(release: &FakeRelease) {
    let date = release.effective_time.to_string();
    let full = release.files_of(ReleaseType::Full);
    let snapshot = release.files();
    let delta = release.files_of(ReleaseType::Delta);
    assert_eq!((full.len(), snapshot.len(), delta.len()), (6, 6, 6));
    for ((all, current), changes) in full.iter().zip(&snapshot).zip(&delta) {
        let mut versions = BTreeMap::new();
        let mut changed = Vec::new();
        let mut lines = all.contents.lines();
        let header = lines.next().unwrap();
        for line in lines {
            let mut columns = line.split('\t');
            let id = columns.next().unwrap();
            let time = columns.next().unwrap();
            assert!(time <= date.as_str());
            let history = versions.entry(id).or_insert_with(BTreeMap::new);
            assert!(history.insert(time, line).is_none());
            if time == date {
                changed.push(line);
            }
        }
        let latest = versions
            .values()
            .map(|rows| *rows.last_key_value().unwrap().1)
            .collect();
        for (file, mut expected) in [(current, latest), (changes, changed)] {
            let mut rows = file.contents.lines();
            assert_eq!(rows.next(), Some(header));
            let mut actual: Vec<_> = rows.collect();
            actual.sort_unstable();
            expected.sort_unstable();
            assert_eq!(actual, expected, "{}", file.path);
        }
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
    check_views(&release);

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
