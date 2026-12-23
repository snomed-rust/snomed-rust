//! `effectiveTime` values (`YYYYMMDD`) per `spec/09-versioning.md`.

use std::fmt;
use std::str::FromStr;

/// Error parsing an RF2 effective time.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EffectiveTimeError {
    /// Not exactly 8 ASCII digits.
    Format,
    /// Month or day out of range.
    Range,
}

impl fmt::Display for EffectiveTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EffectiveTimeError::Format => write!(f, "effectiveTime must be 8 digits (YYYYMMDD)"),
            EffectiveTimeError::Range => write!(f, "effectiveTime month/day out of range"),
        }
    }
}

impl std::error::Error for EffectiveTimeError {}

/// An RF2 `effectiveTime`: a `YYYYMMDD` date.
///
/// Stored as the raw integer (e.g. `20190731`), so ordinary integer ordering
/// is chronological ordering — the property `spec/09-versioning.md` relies
/// on for snapshot construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EffectiveTime(u32);

impl EffectiveTime {
    /// Wraps a raw `YYYYMMDD` integer without range checks. Prefer `parse`.
    pub const fn new_unchecked(yyyymmdd: u32) -> Self {
        EffectiveTime(yyyymmdd)
    }

    /// Parses `YYYYMMDD`, checking month lengths and Gregorian leap years
    /// as required by `spec/09-versioning.md`.
    pub fn parse(s: &str) -> Result<Self, EffectiveTimeError> {
        if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(EffectiveTimeError::Format);
        }
        // Exactly eight decimal digits (validated above) always fit in
        // `u32`, so no fallible integer parse remains here.
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: s is 8 ASCII digits, max 99_999_999 < u32::MAX"
        )]
        let v = s
            .bytes()
            .fold(0_u32, |value, digit| value * 10 + u32::from(digit - b'0'));
        let date = Self(v);
        let last_day = match date.month() {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                let year = date.year();
                let leap = year.is_multiple_of(4)
                    && (!year.is_multiple_of(100) || year.is_multiple_of(400));
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => return Err(EffectiveTimeError::Range),
        };
        if !(1..=last_day).contains(&date.day()) {
            return Err(EffectiveTimeError::Range);
        }
        Ok(date)
    }

    pub const fn as_u32(self) -> u32 {
        self.0
    }

    #[expect(
        clippy::integer_division,
        reason = "RCA-EXC-2: YYYYMMDD decimal digit extraction by non-zero power of 10"
    )]
    pub const fn year(self) -> u32 {
        self.0 / 10_000
    }

    #[expect(
        clippy::integer_division,
        reason = "RCA-EXC-2: YYYYMMDD decimal digit extraction by non-zero power of 10"
    )]
    pub const fn month(self) -> u32 {
        (self.0 / 100) % 100
    }

    pub const fn day(self) -> u32 {
        self.0 % 100
    }
}

impl fmt::Display for EffectiveTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:08}", self.0)
    }
}

impl FromStr for EffectiveTime {
    type Err = EffectiveTimeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        EffectiveTime::parse(s)
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_orders() {
        let a = EffectiveTime::parse("20190731").unwrap();
        let b = EffectiveTime::parse("20200131").unwrap();
        assert!(a < b);
        assert_eq!(a.year(), 2019);
        assert_eq!(a.month(), 7);
        assert_eq!(a.day(), 31);
        assert_eq!(a.to_string(), "20190731");
        assert_eq!(a.as_u32(), 20190731);
    }

    #[test]
    fn rejects_bad_values() {
        assert_eq!(
            EffectiveTime::parse("2019073"),
            Err(EffectiveTimeError::Format)
        );
        assert_eq!(
            EffectiveTime::parse("2019o731"),
            Err(EffectiveTimeError::Format)
        );
        assert_eq!(
            EffectiveTime::parse("20191331"),
            Err(EffectiveTimeError::Range)
        );
        assert_eq!(
            EffectiveTime::parse("20190700"),
            Err(EffectiveTimeError::Range)
        );
    }

    #[test]
    fn enforces_month_lengths_and_gregorian_leap_years() {
        for (index, last_day) in [
            31_i32, 28_i32, 31_i32, 30_i32, 31_i32, 30_i32, 31_i32, 31_i32, 30_i32, 31_i32, 30_i32,
            31_i32,
        ]
        .into_iter()
        .enumerate()
        {
            let month = index + 1;
            let valid = format!("2023{month:02}{last_day:02}");
            assert_eq!(EffectiveTime::parse(&valid).unwrap().to_string(), valid);
            let invalid = format!("2023{month:02}{:02}", last_day + 1_i32);
            assert_eq!(
                EffectiveTime::parse(&invalid),
                Err(EffectiveTimeError::Range),
                "{invalid}"
            );
        }
        for valid in ["20000229", "20240229"] {
            assert_eq!(EffectiveTime::parse(valid).unwrap().to_string(), valid);
        }
        for invalid in ["19000229", "21000229", "20240230"] {
            assert_eq!(
                EffectiveTime::parse(invalid),
                Err(EffectiveTimeError::Range),
                "{invalid}"
            );
        }
    }

    #[test]
    fn conversion_trait_and_error_messages_are_stable() {
        let time: EffectiveTime = "20240131".parse().unwrap();
        assert_eq!(time, EffectiveTime::new_unchecked(20240131));
        assert_eq!(
            EffectiveTimeError::Format.to_string(),
            "effectiveTime must be 8 digits (YYYYMMDD)"
        );
        assert_eq!(
            EffectiveTimeError::Range.to_string(),
            "effectiveTime month/day out of range"
        );
    }
}
