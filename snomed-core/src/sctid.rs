//! SCTID parsing, validation, and generation per `spec/04-sctid.md`.

use std::fmt;
use std::str::FromStr;

use crate::verhoeff;

/// The component type encoded in an SCTID's partition identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComponentType {
    Concept,
    Description,
    Relationship,
}

impl fmt::Display for ComponentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ComponentType::Concept => "Concept",
            ComponentType::Description => "Description",
            ComponentType::Relationship => "Relationship",
        })
    }
}

/// Errors from SCTID parsing or generation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SctIdError {
    /// Length outside 6..=18 digits.
    InvalidLength(usize),
    /// A character other than an ASCII digit.
    NonDigit,
    /// The decimal rendering may not start with zero.
    LeadingZero,
    /// Verhoeff check digit mismatch.
    CheckDigit,
    /// Partition identifier not one of 00, 01, 02, 10, 11, 12.
    InvalidPartition(u8),
    /// Item identifier must be >= 1.
    ZeroItemIdentifier,
    /// Namespace must be exactly 7 digits (0..=9_999_999).
    InvalidNamespace(u32),
}

impl fmt::Display for SctIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SctIdError::InvalidLength(n) => {
                write!(f, "SCTID must be 6..=18 digits, got {n}")
            }
            SctIdError::NonDigit => write!(f, "SCTID must contain only ASCII digits"),
            SctIdError::LeadingZero => write!(f, "SCTID must not have a leading zero"),
            SctIdError::CheckDigit => write!(f, "SCTID Verhoeff check digit is invalid"),
            SctIdError::InvalidPartition(p) => {
                write!(f, "invalid SCTID partition identifier {p:02}")
            }
            SctIdError::ZeroItemIdentifier => {
                write!(f, "SCTID item identifier must be >= 1")
            }
            SctIdError::InvalidNamespace(ns) => {
                write!(f, "SCTID namespace must fit in 7 digits, got {ns}")
            }
        }
    }
}

impl std::error::Error for SctIdError {}

/// A validated SNOMED CT identifier.
///
/// Construction via [`SctId::parse`], [`FromStr`], or [`SctId::compose`]
/// guarantees the invariants of `spec/04-sctid.md`. The `const`
/// [`SctId::new_unchecked`] exists for well-known constants and tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SctId(u64);

impl SctId {
    /// Wraps a raw value without validation. Prefer [`SctId::parse`]; this
    /// exists for compile-time constants of known-valid ids.
    pub const fn new_unchecked(raw: u64) -> Self {
        SctId(raw)
    }

    /// The identifier as an integer.
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// Parses and fully validates a decimal SCTID string.
    pub fn parse(s: &str) -> Result<Self, SctIdError> {
        let len = s.len();
        if !(6..=18).contains(&len) {
            return Err(SctIdError::InvalidLength(len));
        }
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(SctIdError::NonDigit);
        }
        if s.starts_with('0') {
            return Err(SctIdError::LeadingZero);
        }
        if !verhoeff::validate(s) {
            return Err(SctIdError::CheckDigit);
        }
        // At most 18 decimal digits (validated above), so this cannot
        // overflow `u64`; folding avoids retaining an impossible parse
        // error branch in the validated path.
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: s is 6..=18 ASCII digits, max 10^18 - 1 < u64::MAX"
        )]
        let id = SctId(
            s.bytes()
                .fold(0_u64, |value, digit| value * 10 + u64::from(digit - b'0')),
        );
        // Validate the partition and (for long format) the minimum length:
        // item(>=1) + namespace(7) + partition(2) + check(1) = 11.
        // The length check above guarantees at least 6 digits, so the
        // partition digits are always present here.
        match id.partition() {
            0..=2 => {}
            10..=12 => {
                if len < 11 {
                    return Err(SctIdError::InvalidLength(len));
                }
            }
            other => return Err(SctIdError::InvalidPartition(other)),
        }
        Ok(id)
    }

    /// Composes a valid SCTID from its parts, appending the computed
    /// Verhoeff check digit. `namespace: None` yields short (International)
    /// format; `Some(ns)` yields long (extension) format.
    ///
    /// Note: short-format ids must reach the 6-digit minimum, so `item`
    /// needs at least 3 digits (>= 100; use >= 1000 in tests).
    pub fn compose(
        item: u64,
        component: ComponentType,
        namespace: Option<u32>,
    ) -> Result<Self, SctIdError> {
        if item == 0 {
            return Err(SctIdError::ZeroItemIdentifier);
        }
        let type_digit = match component {
            ComponentType::Concept => 0_i32,
            ComponentType::Description => 1_i32,
            ComponentType::Relationship => 2_i32,
        };
        let payload = match namespace {
            None => format!("{item}0{type_digit}"),
            Some(ns) => {
                if ns > 9_999_999 {
                    return Err(SctIdError::InvalidNamespace(ns));
                }
                format!("{item}{ns:07}1{type_digit}")
            }
        };
        #[expect(
            clippy::expect_used,
            reason = "RCA-EXC-2: payload is formatted exclusively from non-empty ASCII decimal digits"
        )]
        let check = verhoeff::check_digit(&payload).expect("payload is all digits");
        SctId::parse(&format!("{payload}{check}"))
    }

    /// Sentinel returned by [`SctId::partition`] when the rendered digits are
    /// too short to contain a partition identifier at all. `99` is not one of
    /// the six valid partitions, so every partition-derived accessor treats it
    /// exactly like any other invalid partition.
    const NO_PARTITION: u8 = 99;

    /// The two partition identifier digits, e.g. `00` or `11`.
    ///
    /// Ids built with [`SctId::new_unchecked`] need not have a partition at
    /// all (`SctId::new_unchecked(7)` has no digits to spare); those report
    /// `99`, which no valid SCTID uses.
    pub fn partition(self) -> u8 {
        if self.0 < 100 {
            return Self::NO_PARTITION;
        }
        // The two decimal digits immediately before the check digit fit in u8.
        #[expect(
            clippy::integer_division,
            reason = "RCA-EXC-2: decimal digit extraction by non-zero power of 10"
        )]
        let [partition, ..] = ((self.0 / 10) % 100).to_le_bytes();
        partition
    }

    /// The component type encoded in the partition identifier.
    ///
    /// Returns `None` if this id was built with [`SctId::new_unchecked`]
    /// from a value with an unknown partition.
    pub fn component_type(self) -> Option<ComponentType> {
        match self.partition() {
            0 | 10 => Some(ComponentType::Concept),
            1 | 11 => Some(ComponentType::Description),
            2 | 12 => Some(ComponentType::Relationship),
            _ => None,
        }
    }

    /// True for long-format (extension namespace) identifiers.
    pub fn is_long_format(self) -> bool {
        matches!(self.partition(), 10..=12)
    }

    /// The 7-digit extension namespace, or `None` for short-format ids.
    ///
    /// Also `None` when an id built with [`SctId::new_unchecked`] claims a
    /// long-format partition but is too short to hold a namespace.
    pub fn namespace(self) -> Option<u32> {
        // Seven namespace digits plus the partition and check digit require
        // at least ten digits, even when reading an unchecked id.
        if self.0 < 1_000_000_000 || !self.is_long_format() {
            return None;
        }
        #[expect(
            clippy::integer_division,
            reason = "RCA-EXC-2: decimal digit extraction by non-zero power of 10"
        )]
        let namespace = (self.0 / 1_000) % 10_000_000;
        u32::try_from(namespace).ok()
    }

    /// The item identifier (leading digits before namespace/partition/check).
    ///
    /// Returns `0` for an unchecked id with an unknown partition or with
    /// no digits before the suffix.
    pub fn item_identifier(self) -> u64 {
        #[expect(
            clippy::integer_division,
            reason = "RCA-EXC-2: decimal digit extraction by non-zero power of 10"
        )]
        match self.partition() {
            0..=2 => self.0 / 1_000,
            10..=12 => self.0 / 10_000_000_000,
            _ => 0,
        }
    }

    /// The trailing Verhoeff check digit.
    pub fn check_digit(self) -> u8 {
        // `% 10` is below 10, so the value is in the lowest byte; destructuring the
        // byte array has no failure path and no lossy cast (RCA-CONV-2).
        let [check, ..] = (self.0 % 10).to_le_bytes();
        check
    }
}

impl fmt::Display for SctId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for SctId {
    type Err = SctIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        SctId::parse(s)
    }
}

impl From<SctId> for u64 {
    fn from(id: SctId) -> u64 {
        id.0
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_root_concept() {
        let id = SctId::parse("138875005").unwrap();
        assert_eq!(id.as_u64(), 138875005);
        assert_eq!(id.partition(), 0);
        assert_eq!(id.component_type(), Some(ComponentType::Concept));
        assert_eq!(id.namespace(), None);
        assert!(!id.is_long_format());
        assert_eq!(id.item_identifier(), 138875);
        assert_eq!(id.check_digit(), 5);
    }

    #[test]
    fn rejects_bad_inputs() {
        assert_eq!(SctId::parse("12345"), Err(SctIdError::InvalidLength(5)));
        assert_eq!(
            SctId::parse("1234567890123456789"),
            Err(SctIdError::InvalidLength(19))
        );
        assert_eq!(SctId::parse("12x680003"), Err(SctIdError::NonDigit));
        assert_eq!(SctId::parse("016680003"), Err(SctIdError::LeadingZero));
        assert_eq!(SctId::parse("116680004"), Err(SctIdError::CheckDigit));
    }

    #[test]
    fn rejects_unknown_partition() {
        // Compose digits with partition 03 and a correct check digit so the
        // partition test is what fires.
        let payload = "11668003";
        let check = crate::verhoeff::check_digit(payload).unwrap();
        let s = format!("{payload}{check}");
        assert_eq!(SctId::parse(&s), Err(SctIdError::InvalidPartition(3)));
    }

    #[test]
    fn rejects_too_short_long_format_and_conversion_traits_round_trip() {
        let payload = "123410";
        let check = crate::verhoeff::check_digit(payload).unwrap();
        let text = format!("{payload}{check}");
        assert_eq!(
            text.parse::<SctId>(),
            Err(SctIdError::InvalidLength(text.len()))
        );

        let id = SctId::parse("138875005").unwrap();
        assert_eq!(u64::from(id), 138875005);
    }

    #[test]
    fn composes_short_format() {
        let id = SctId::compose(116680, ComponentType::Concept, None).unwrap();
        assert_eq!(id.to_string(), "116680003"); // |is a|
        let d = SctId::compose(1234, ComponentType::Description, None).unwrap();
        assert_eq!(d.component_type(), Some(ComponentType::Description));
        let r = SctId::compose(1234, ComponentType::Relationship, None).unwrap();
        assert_eq!(r.component_type(), Some(ComponentType::Relationship));
    }

    #[test]
    fn composes_long_format() {
        let id = SctId::compose(42, ComponentType::Concept, Some(1000124)).unwrap();
        assert!(id.is_long_format());
        assert_eq!(id.namespace(), Some(1000124));
        assert_eq!(id.item_identifier(), 42);
        assert_eq!(id.component_type(), Some(ComponentType::Concept));
        // Round-trips through parse.
        assert_eq!(SctId::parse(&id.to_string()), Ok(id));
    }

    #[test]
    fn accepts_the_shortest_long_format_id_and_the_largest_namespace() {
        // One item digit, seven namespace, two partition, one check digit.
        let id = SctId::compose(1, ComponentType::Concept, Some(9_999_999)).unwrap();
        assert_eq!(id.to_string().len(), 11);
        assert_eq!((id.item_identifier(), id.namespace()), (1, Some(9_999_999)));
        assert_eq!(SctId::parse(&id.to_string()), Ok(id));
        // Three digits are the fewest that hold a partition and a check digit.
        assert_eq!(SctId::new_unchecked(100).partition(), 10);
        assert_eq!(SctId::new_unchecked(99).partition(), 99);
    }

    #[test]
    fn accessors_never_panic_on_unchecked_ids() {
        // `new_unchecked` accepts anything; the accessors must report "no
        // partition" rather than index past the start of the digits
        // (spec/04-sctid.md rule 5).
        for raw in [0, 7, 12, 99, 112, 999, 1_000_000_000_000_000_000] {
            let id = SctId::new_unchecked(raw);
            let _ = id.partition();
            let _ = id.component_type();
            let _ = id.is_long_format();
            let _ = id.namespace();
            let _ = id.item_identifier();
            let _ = id.check_digit();
        }
        let tiny = SctId::new_unchecked(7);
        assert_eq!(tiny.partition(), 99);
        assert_eq!(tiny.component_type(), None);
        assert!(!tiny.is_long_format());
        assert_eq!(tiny.namespace(), None);
        assert_eq!(tiny.item_identifier(), 0);
        // Partition digits "11" claim long format with no room for a
        // namespace: no namespace and no item identifier, but no panic.
        let short_long_format = SctId::new_unchecked(112);
        assert!(short_long_format.is_long_format());
        assert_eq!(short_long_format.namespace(), None);
        assert_eq!(short_long_format.item_identifier(), 0);
        assert_eq!(SctId::new_unchecked(999_999_112).namespace(), None);
        let namespace_without_item = SctId::new_unchecked(1_000_000_112);
        assert_eq!(namespace_without_item.namespace(), Some(1_000_000));
        assert_eq!(namespace_without_item.item_identifier(), 0);
    }

    #[test]
    fn unchecked_partition_accessors_recognize_only_the_six_defined_partitions() {
        for partition in 0..=99_u8 {
            let id = SctId::new_unchecked(420_123_456_000 + u64::from(partition) * 10 + 7);
            let component = match partition {
                0 | 10 => Some(ComponentType::Concept),
                1 | 11 => Some(ComponentType::Description),
                2 | 12 => Some(ComponentType::Relationship),
                _ => None,
            };
            assert_eq!(id.partition(), partition);
            assert_eq!(id.component_type(), component, "partition {partition:02}");
            assert_eq!(id.is_long_format(), (10..=12).contains(&partition));
            assert_eq!(
                id.namespace(),
                (10..=12).contains(&partition).then_some(123456)
            );
            let item = match partition {
                0..=2 => 420_123_456,
                10..=12 => 42,
                _ => 0,
            };
            assert_eq!(id.item_identifier(), item, "partition {partition:02}");
        }
    }

    #[test]
    fn compose_rejects_bad_parts() {
        assert_eq!(
            SctId::compose(0, ComponentType::Concept, None),
            Err(SctIdError::ZeroItemIdentifier)
        );
        assert_eq!(
            SctId::compose(1, ComponentType::Concept, Some(10_000_000)),
            Err(SctIdError::InvalidNamespace(10_000_000))
        );
    }

    #[test]
    fn component_and_error_displays_cover_every_public_variant() {
        assert_eq!(ComponentType::Concept.to_string(), "Concept");
        assert_eq!(ComponentType::Description.to_string(), "Description");
        assert_eq!(ComponentType::Relationship.to_string(), "Relationship");

        let cases = [
            SctIdError::InvalidLength(2),
            SctIdError::NonDigit,
            SctIdError::LeadingZero,
            SctIdError::CheckDigit,
            SctIdError::InvalidPartition(99),
            SctIdError::ZeroItemIdentifier,
            SctIdError::InvalidNamespace(10_000_000),
        ];
        for error in cases {
            assert!(!error.to_string().is_empty());
        }
    }
}
