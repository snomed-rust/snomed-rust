//! Benchmarks `classify` against a synthetic random-tree ontology sized
//! to match SNOMED CT International Edition's active-concept count
//! (~370k) — same generation shape as
//! `snomed-store/examples/benchmark_synthetic_release.rs` (a
//! hand-rolled xorshift64* PRNG for reproducibility, zero dependencies),
//! for the same reason: no real, licensed SNOMED CT axiom content is
//! available in this environment.
//!
//! **Shape matters here more than usual.** A straight-line `SubClassOf`
//! chain of N concepts has O(N²) *inherent* subsumption pairs (concept i
//! really is transitively subsumed by all i-1 ancestors) — that's not a
//! flaw in the completion algorithm, it's just not what SNOMED CT's
//! actual hierarchy looks like (shallow, wide, ~10-30 ancestors per
//! concept in practice). A random tree represents real hierarchy shape
//! far better, without that inherent per-concept `O(N)` blowup —
//! generating one this way is in fact what caught a real quadratic-time
//! bug in `complete.rs`'s event loop during development (see its module
//! comment: an early version cloned whole subsumer sets per event); a
//! chain-shaped benchmark would have hidden that bug behind "well,
//! chains are just slow".
//!
//! Run: `cargo run --release --example benchmark_synthetic_ontology -p
//! snomed-classify` (override size with `N`).

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use snomed_classify::classify;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_owl::{Axiom, ClassExpression};
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12_i32;
        x ^= x << 25_i32;
        x ^= x >> 27_i32;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, bound: u64) -> u64 {
        self.next_u64().checked_rem(bound).unwrap_or(0)
    }
}

fn id(item: u64) -> Result<SctId, snomed_core::sctid::SctIdError> {
    SctId::compose(item, ComponentType::Concept, None)
}

fn offset_id(i: u64) -> Result<SctId, Box<dyn std::error::Error>> {
    let item = 1000_u64.checked_add(i).ok_or("concept item overflow")?;
    Ok(id(item)?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // RCA-IN-3: absent only (N is unset); a set but malformed value is an error.
    let n: u64 = match std::env::var("N") {
        Err(std::env::VarError::NotPresent) => 370_000,
        Err(e) => return Err(format!("N: {e}").into()),
        Ok(s) => s.parse().map_err(|e| format!("N `{s}`: {e}"))?,
    };
    let mut rng = Rng(42);
    let role = id(999_998)?;
    let mut axioms = Vec::new();
    for i in 2..=n {
        let bound = i.checked_sub(1).ok_or("bound underflow")?;
        let parent = rng.below(bound).checked_add(1).ok_or("parent overflow")?;
        axioms.push(Axiom::SubClassOf {
            sub: ClassExpression::Concept(offset_id(i)?),
            sup: ClassExpression::Concept(offset_id(parent)?),
        });
    }
    // 1 in 20 concepts also asserts an existential to a random earlier
    // concept, exercising CR2/CR3 at scale.
    for i in 2..=n {
        if i % 20 == 0 {
            let bound = i.checked_sub(1).ok_or("bound underflow")?;
            let filler = rng.below(bound).checked_add(1).ok_or("filler overflow")?;
            axioms.push(Axiom::SubClassOf {
                sub: ClassExpression::Concept(offset_id(i)?),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: role,
                    filler: Box::new(ClassExpression::Concept(offset_id(filler)?)),
                },
            });
        }
    }
    axioms.push(Axiom::SubClassOf {
        sub: ClassExpression::ObjectSomeValuesFrom {
            attribute: role,
            filler: Box::new(ClassExpression::Concept(id(1001)?)),
        },
        sup: ClassExpression::Concept(id(999_999)?),
    });

    let start = Instant::now();
    let report = classify(&axioms);
    let elapsed = start.elapsed();
    println!(
        "N={n} axioms={} elapsed={elapsed:?} skipped={}",
        axioms.len(),
        report.skipped.len()
    );
    let mut total_subsumers = 0usize;
    let mut max_subsumers = 0usize;
    for i in 1..=n {
        let count = report.classification.subsumers(offset_id(i)?).count();
        total_subsumers = total_subsumers
            .checked_add(count)
            .ok_or("subsumer total overflow")?;
        max_subsumers = max_subsumers.max(count);
    }
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        clippy::float_arithmetic,
        reason = "RCA-EXC-2: human-readable display average for benchmark stdout"
    )]
    let avg_subsumers = total_subsumers as f64 / n as f64;
    println!("avg subsumers/concept = {avg_subsumers:.1}, max = {max_subsumers}");
    Ok(())
}
