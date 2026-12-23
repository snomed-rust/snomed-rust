//! The crate's integration tests, linked as one binary because that is
//! faster to build than one binary per file. Add a suite as a module here.

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md: an integration-test binary is a crate root.

mod checked_arithmetic;
mod crate_roots;
mod crypto_inventory;
#[cfg(feature = "ecl")]
mod ecl;
#[cfg(all(feature = "fhir", feature = "classify"))]
mod end_to_end;
mod features;
#[cfg(feature = "store")]
mod history;
mod spec_citations;
mod workflows;
