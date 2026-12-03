//! Fuzzes the SCTID accessors over *unvalidated* ids (`spec/04-sctid.md`
//! rule 5): `new_unchecked` accepts any `u64`, and no accessor may panic on
//! one — including values with too few digits to hold a partition.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_core::sctid::SctId;

fuzz_target!(|raw: u64| {
    let id = SctId::new_unchecked(raw);
    let partition = id.partition();
    let component_type = id.component_type();
    let long = id.is_long_format();
    let namespace = id.namespace();
    let item = id.item_identifier();
    assert_eq!(u64::from(id.check_digit()), raw % 10);

    // Read the reference values from the decimal spelling (spec/04 rule 5).
    let digits = raw.to_string();
    let n = digits.len();
    let expected_partition = if n >= 3 {
        digits[n - 3..n - 1].parse::<u8>().unwrap()
    } else {
        99
    };
    assert_eq!(partition, expected_partition);
    assert_eq!(
        component_type.is_some(),
        matches!(partition, 0..=2 | 10..=12)
    );
    assert_eq!(long, matches!(partition, 10..=12));
    let expected_namespace = (long && n >= 10).then(|| digits[n - 10..n - 3].parse().unwrap());
    assert_eq!(namespace, expected_namespace);
    let expected_item = match partition {
        0..=2 if n > 3 => digits[..n - 3].parse().unwrap(),
        10..=12 if n > 10 => digits[..n - 10].parse().unwrap(),
        _ => 0,
    };
    assert_eq!(item, expected_item);
});
