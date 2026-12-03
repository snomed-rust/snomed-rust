//! Fuzzes `effectiveTime` parsing (`spec/09-versioning.md`): accepted values
//! are 8 digits, round-trip through `Display`, and order as integers.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_core::time::EffectiveTime;

fuzz_target!(|data: &str| {
    let Ok(time) = EffectiveTime::parse(data) else {
        return;
    };
    assert_eq!(time.to_string(), data);
    assert_eq!(EffectiveTime::parse(&time.to_string()), Ok(time));
    assert!((1..=12).contains(&time.month()));
    assert!((1..=31).contains(&time.day()));
    if time.day() == 31 {
        assert!(matches!(time.month(), 1 | 3 | 5 | 7 | 8 | 10 | 12));
    }
    if time.month() == 2 {
        assert!(time.day() <= 29);
        if time.day() == 29 {
            assert_eq!(time.year() % 4, 0);
            assert!(!matches!(time.year() % 400, 100 | 200 | 300));
        }
    }
    // Integer ordering is chronological ordering — the property snapshot
    // construction relies on.
    assert_eq!(
        time.as_u32(),
        time.year() * 10_000 + time.month() * 100 + time.day()
    );
});
