//! Checks ECL answers against an independent, slow evaluator.
//!
//! Coverage shows that lines ran, not that answers are right. Here random
//! queries are answered twice over small random releases: by this crate, from
//! the query's text, and by an evaluator that reads spec/10 literally and
//! scans every row for every question. It shares no code with the crate and
//! is meant to be easy to check.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unreachable,
    clippy::unwrap_used,
    reason = "RCA-EXC-5: integration test helpers on small generated numbers"
)]

mod query;
mod world;

use std::collections::BTreeSet;

use query::Query;
use snomed_core::sctid::SctId;
use world::{Random, World};

/// Raise these when changing the evaluator.
const WORLDS: u64 = 150;
const QUERIES: usize = 40;

/// spec/10: every operator, refinement, and filter this suite generates.
#[test]
fn answers_match_a_literal_reading_of_the_specification() {
    let (mut asked, mut nonempty) = (0_usize, 0_usize);
    for seed in 1..=WORLDS {
        let mut random = Random::new(seed);
        let (world, store) = World::new(&mut random);
        for n in 0..QUERIES {
            let query = Query::random(&mut random, &world, 3);
            let text = query.text();
            let parsed = snomed_ecl::parse(&text)
                .unwrap_or_else(|error| panic!("seed {seed}, query {n}: {error}: {text}"));
            let found: BTreeSet<SctId> =
                snomed_ecl::evaluate(&parsed, &store).into_iter().collect();
            let expected = query.answer(&world);
            assert_eq!(found, expected, "seed {seed}, query {n}: {text}");
            asked += 1;
            nonempty += usize::from(!expected.is_empty());
        }
    }
    // A suite of empty answers would agree about nothing.
    assert!(
        nonempty * 3 > asked,
        "only {nonempty} of {asked} had an answer"
    );
}
