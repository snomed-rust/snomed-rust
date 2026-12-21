//! Generates a random release, writes it as an RF2 Snapshot directory, and
//! reads it back the way any consumer would — then prints what it found.
//!
//! Run: `cargo run --example random_release -p snomed-random -- [dir] [concepts] [seed]`
//!
//! With no arguments it writes 2,000 concepts with seed 1 to a fresh
//! directory under the system temp dir and leaves it there for you to
//! inspect (or to point `snomed load` / `snomed ecl` at).

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md: an example is a crate root.

use std::error::Error;
use std::path::PathBuf;

use snomed_core::constants;
use snomed_random::{generate, RandomOptions};
use snomed_rf2::release_type::ReleaseType;
use snomed_store::SnapshotStoreBuilder;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().map_or_else(
        || std::env::temp_dir().join(format!("snomed-random-example-{}", std::process::id())),
        PathBuf::from,
    );
    let options = RandomOptions {
        concepts: args.next().map_or(Ok(2_000), |n| n.parse())?,
        seed: args.next().map_or(Ok(1), |n| n.parse())?,
        ..RandomOptions::default()
    };

    // 1. Generate: pure, in memory, deterministic for these options.
    let release = generate(&options)?;

    // 2. Write: six RF2 files under <dir>/Snapshot/, never overwriting.
    for path in release.write_snapshot(&dir)? {
        println!("wrote {}", path.display());
    }

    // 3. Load it back through snomed-store, exactly as a real release loads.
    let mut builder = SnapshotStoreBuilder::new();
    let report = builder.load_release_dir(&dir, ReleaseType::Snapshot)?;
    let store = builder.build();
    println!(
        "loaded {} file(s), skipped {}; {} concepts",
        report.loaded.len(),
        report.skipped.len(),
        store.concept_count()
    );

    // 4. It is a well-formed release (spec/15 rule 3).
    let validation = store.validate();
    println!("validate: {} issue(s)", validation.issue_count());

    // 5. Hierarchy queries work as on real content. Show each top-level
    //    hierarchy (a child of the root with concepts below it — metadata,
    //    attribute types, and refsets have none) and how many it holds.
    for &top in store.children(constants::ROOT_CONCEPT) {
        let size = store.descendants(top).len();
        if size > 0 {
            let name = store.fsn(top).map_or("?", |d| d.term.as_str());
            println!("  {top}  {name}: {size} descendant(s)");
        }
    }
    Ok(())
}
