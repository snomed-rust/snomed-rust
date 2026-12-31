//! The crate's one integration-test binary.

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

mod cardinality;
mod field_selection;
mod member_filter;
mod oracle;
mod stack_depth;
