//! Builds a store straight from a generated release's rows — no files — and
//! runs ECL queries and a classification over it.
//!
//! Run: `cargo run --example fake_ecl -p snomed-fake`

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md: an example is a crate root.

use std::error::Error;

use snomed_classify::classify;
use snomed_core::constants;
use snomed_fake::{generate, FakeOptions};
use snomed_store::SnapshotStoreBuilder;

fn main() -> Result<(), Box<dyn Error>> {
    let options = FakeOptions {
        concepts: 1_000,
        defined_percent: 30,
        ..FakeOptions::default()
    };
    let release = generate(&options)?;

    // A FakeRelease holds the same typed rows the RF2 readers produce, so
    // it feeds a builder directly.
    let mut builder = SnapshotStoreBuilder::new();
    builder.add_concepts(release.concepts.iter().cloned());
    builder.add_descriptions(release.descriptions.iter().cloned());
    builder.add_relationships(release.relationships.iter().cloned());
    builder.add_language_members(release.language_members.iter().cloned());
    builder.add_simple_members(release.simple_members.iter().cloned());
    builder.add_owl_expression_members(release.owl_members.iter().cloned());
    let store = builder.build();

    // Pick a top-level hierarchy and an attribute type from the release.
    let top = store
        .children(constants::ROOT_CONCEPT)
        .iter()
        .copied()
        .find(|&id| {
            store
                .fsn(id)
                .is_some_and(|d| d.term.ends_with("(disorder)"))
        })
        .ok_or("no disorder hierarchy")?;
    let attribute = release
        .relationships
        .iter()
        .find(|r| r.type_id != constants::IS_A)
        .map(|r| r.type_id)
        .ok_or("no attribute relationships")?;

    let refset = release
        .simple_members
        .first()
        .map(|member| member.core.refset_id)
        .ok_or("no simple refset members")?;

    for expression in [
        format!("<< {top}"),
        format!("< {top} : {attribute} = *"),
        format!("^ {refset}"),
    ] {
        let parsed = snomed_ecl::parse(&expression)?;
        let matches = snomed_ecl::evaluate(&parsed, &store);
        println!("{expression:40} {} match(es)", matches.len());
    }

    // The OWL axioms classify with nothing skipped (spec/15 rule 4), and
    // every inferred IS-A is an entailed subsumption.
    let report = classify(&release.axioms);
    println!(
        "classified {} concept(s), {} construct(s) skipped",
        report.classification.concepts().count(),
        report.skipped.len()
    );
    let entailed = release
        .relationships
        .iter()
        .filter(|r| r.type_id == constants::IS_A)
        .all(|r| {
            report
                .classification
                .is_subsumed_by(r.source_id, r.destination_id)
        });
    println!("every inferred IS-A is entailed: {entailed}");
    Ok(())
}
