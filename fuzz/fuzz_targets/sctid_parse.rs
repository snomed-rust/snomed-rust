//! Fuzzes SCTID parsing (`spec/04-sctid.md`) and refset member id parsing
//! (`spec/08-refset-files.md` rule 1) — the workspace's two identifier
//! schemes.
//!
//! Beyond "must not panic", this checks the normative invariants: an
//! accepted SCTID renders back to the exact input, re-parses to the same
//! value, has one of the six valid partitions, and recomposes from its own
//! parts; an accepted member id renders as the input in lowercase and
//! round-trips through both its text and its integer form.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::SctId;

fn check_member_id(data: &str) {
    let Ok(member) = MemberId::parse(data) else {
        return;
    };
    // spec/08 rule 1: 8-4-4-4-12 hex, case-insensitive on input, one
    // canonical lowercase rendering.
    let rendered = member.to_string();
    assert_eq!(rendered, data.to_ascii_lowercase(), "canonical rendering");
    assert_eq!(MemberId::parse(&rendered), Ok(member), "text round-trip");
    assert_eq!(MemberId::from_u128(member.as_u128()), member);
}

fuzz_target!(|data: &str| {
    check_member_id(data);

    let Ok(id) = SctId::parse(data) else { return };

    // Rule 1/3: an accepted id is exactly its decimal rendering (no leading
    // zero was accepted, nothing was trimmed).
    assert_eq!(id.to_string(), data, "parse must not alter the digits");
    assert_eq!(
        SctId::parse(&id.to_string()),
        Ok(id),
        "parse must round-trip"
    );

    // Rule 1: only the six partitions survive parsing.
    let partition = id.partition();
    assert!(
        matches!(partition, 0..=2 | 10..=12),
        "parse accepted partition {partition}"
    );
    let component = id.component_type().expect("a valid partition has a type");

    if id.is_long_format() {
        // Rule 2: long format is >= 11 digits and carries a 7-digit namespace.
        assert!(data.len() >= 11);
        let namespace = id.namespace().expect("long format has a namespace");
        assert!(namespace <= 9_999_999);
    } else {
        assert_eq!(id.namespace(), None);
    }

    // Rule 1 (6-digit minimum) leaves at least one item identifier digit,
    // and a leading zero is impossible, so the item identifier is >= 1.
    assert!(id.item_identifier() >= 1);
    assert_eq!(u64::from(id.check_digit()), id.as_u64() % 10);

    // Rule 4: the parts determine the id — recomposing them (which
    // recomputes the Verhoeff check digit) gives back the same id.
    assert_eq!(
        SctId::compose(id.item_identifier(), component, id.namespace()),
        Ok(id),
        "compose must invert the accessors"
    );
});
