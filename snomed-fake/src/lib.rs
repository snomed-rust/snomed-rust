//! Fake, synthetic SNOMED CT-shaped releases (spec/15).
//!
//! SNOMED CT release content is licensed, and this workspace never ships any
//! (CLAUDE.md rule 3). That leaves anyone without a licence — and every test
//! suite, benchmark, demo, and tutorial — with nothing realistic to run on.
//! This crate fills that gap: [`generate`] builds a **seeded, deterministic,
//! entirely fictional** release that looks and behaves like the real thing,
//! and [`FakeRelease::write_snapshot`] writes it as an RF2 Snapshot
//! directory that `snomed_store` loads, validates, classifies, and queries
//! exactly as it would an International Edition.
//!
//! # Quick start
//!
//! Generate, write, load, and query a release in a few lines:
//!
//! ```
//! use snomed_fake::{generate, FakeOptions};
//! use snomed_rf2::release_type::ReleaseType;
//! use snomed_store::SnapshotStoreBuilder;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut options = FakeOptions::default();
//! options.concepts = 500;
//! options.seed = 7;
//! let release = generate(&options)?;
//!
//! let dir = std::env::temp_dir().join(format!("snomed-fake-doc-{}", std::process::id()));
//! # let _ = std::fs::remove_dir_all(&dir);
//! let written = release.write_snapshot(&dir)?;
//! assert_eq!(written.len(), 6);
//!
//! let mut builder = SnapshotStoreBuilder::new();
//! let report = builder.load_release_dir(&dir, ReleaseType::Snapshot)?;
//! assert!(report.skipped.is_empty());
//! let store = builder.build();
//! assert!(store.validate().is_clean()); // spec/15 rule 3
//! # std::fs::remove_dir_all(&dir)?;
//! # Ok(())
//! # }
//! ```
//!
//! Or, without writing Rust, from the `snomed` binary (`snomed-cli`):
//!
//! ```sh
//! snomed fake ./fake-release --concepts 5000 --seed 42
//! snomed validate ./fake-release
//! snomed ecl ./fake-release "<< 138875005"
//! ```
//!
//! # What a release contains
//!
//! | Rows | Where they come from |
//! |---|---|
//! | Concepts | the root `138875005`, 13 well-known metadata concepts, then `top_level` hierarchies, `concepts` concepts below them, `attribute_types` attribute types, and `refsets` simple refsets |
//! | Descriptions | one fully specified name (`<term> (<tag>)`) and one synonym (`<term>`) per concept, made up from this crate's own word lists |
//! | OWL axiom refset | one `SubClassOf` or `EquivalentClasses` axiom per concept but the root: a parent, and for some concepts a role group of one or two attributes |
//! | Inferred relationships | [`snomed_classify::necessary_normal_form`] of those axioms — so the stated and inferred views agree by construction (spec/15 rule 4) |
//! | Language refset | every description preferred in US English |
//! | Simple refsets | each hierarchy concept joins each generated refset with probability 1/4 |
//!
//! [`FakeRelease`] holds every row as the same typed records
//! (`snomed_core::components`, `snomed_rf2::refset`) the readers produce, so
//! a release can also go straight into a builder with no files at all:
//!
//! ```
//! use snomed_fake::{generate, FakeOptions};
//! use snomed_store::SnapshotStoreBuilder;
//!
//! let release = generate(&FakeOptions::default()).unwrap();
//! let mut builder = SnapshotStoreBuilder::new();
//! builder.add_concepts(release.concepts.iter().cloned());
//! builder.add_descriptions(release.descriptions.iter().cloned());
//! builder.add_relationships(release.relationships.iter().cloned());
//! let store = builder.build();
//! assert_eq!(store.concept_count(), release.concepts.len());
//! ```
//!
//! # Guarantees
//!
//! spec/15 is the normative statement; in short:
//!
//! - **Deterministic** (rule 1): the same [`FakeOptions`] give
//!   byte-identical files in every process and on every platform. The only
//!   randomness is [`Rng`], seeded from [`FakeOptions::seed`].
//! - **Fictional** (rule 2): no term comes from a release; generated SCTIDs
//!   start at [`FakeOptions::first_item`] (default [`DEFAULT_FIRST_ITEM`]).
//!   Pick your own range if the release will sit beside real content.
//! - **Valid** (rules 3-5): it loads with nothing skipped, validates clean,
//!   classifies with nothing skipped, and its OWL text parses back to the
//!   exact axioms the relationships were computed from.
//! - **Typed errors, no panics** (rule 6): every option value either
//!   generates or returns a [`FakeError`].
//! - **No overwriting** (rule 7): [`FakeRelease::write_snapshot`] refuses
//!   to replace an existing file.
//!
//! # Trademarks
//!
//! SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of
//! International Health Terminology Standards Development Organisation
//! (IHTSDO). Use of the trademarks does not constitute endorsement of this
//! product by IHTSDO. This project is an independent work: it is not
//! affiliated with, endorsed by, or certified by SNOMED International, and it
//! ships no SNOMED CT content.

#![forbid(unsafe_code)]
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
#![cfg_attr(coverage_nightly, allow(unused_features))]
// Per spec/rust-no-unsafe/index.md: this workspace contains no `unsafe`, and
// the compiler enforces that rather than a grep.

// Module map: `generate` plans concepts and builds every row; `terms` makes
// up the words; `rf2` renders and writes the files; `rng` is the single
// source of randomness; `error` is the one error type.
mod error;
mod generate;
mod history;
mod rf2;
mod rng;
mod terms;

pub use error::FakeError;
pub use generate::{
    generate, FakeOptions, FakeRelease, DEFAULT_FIRST_ITEM, MAX_CONCEPTS, MAX_ITEM, MAX_METADATA,
    MAX_RELEASES,
};
pub use history::Superseded;
pub use rf2::ReleaseFile;
pub use rng::Rng;
