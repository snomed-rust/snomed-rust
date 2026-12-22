//! The generator's typed errors (spec/15 rule 6).

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use snomed_core::sctid::{SctId, SctIdError};
use snomed_core::time::EffectiveTime;

/// Why a fake release could not be generated or written.
///
/// ```
/// use snomed_fake::{generate, FakeError, FakeOptions};
///
/// let mut options = FakeOptions::default();
/// options.defined_percent = 150;
/// match generate(&options) {
///     Err(FakeError::Percent { option, value }) => {
///         assert_eq!((option, value), ("defined_percent", 150));
///     }
///     other => panic!("expected a percentage error, got {other:?}"),
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum FakeError {
    /// A count option is larger than the generator allows (spec/15 rule 6).
    TooLarge {
        /// The option's name, as in [`crate::FakeOptions`].
        option: &'static str,
        /// The value given.
        value: u64,
        /// The largest value accepted.
        max: u64,
    },
    /// `top_level` is zero while `concepts` is not: generated concepts need
    /// a top-level concept to descend from.
    NoTopLevel,
    /// `releases` is zero: a release has at least one version.
    NoReleases,
    /// `effective_time` is not a calendar date (possible only through
    /// `EffectiveTime::new_unchecked`).
    InvalidDate(EffectiveTime),
    /// The later versions' dates would pass the year 9999.
    DateOutOfRange,
    /// A percentage option is above 100.
    Percent {
        /// The option's name, as in [`crate::FakeOptions`].
        option: &'static str,
        /// The value given.
        value: u8,
    },
    /// An item identifier did not compose into a valid SCTID (spec/04):
    /// `first_item` is below 100 (too few digits), or the item range runs past 15 digits.
    Id(SctIdError),
    /// The range from `first_item` reaches an id the release already uses:
    /// the root or a metadata concept.
    ReservedId(SctId),
    /// Writing a release file failed; `path` names the file.
    Io {
        /// The file being written.
        path: PathBuf,
        /// The underlying error. An existing file reports
        /// [`io::ErrorKind::AlreadyExists`] (spec/15 rule 7).
        source: io::Error,
    },
}

impl fmt::Display for FakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FakeError::TooLarge { option, value, max } => {
                write!(f, "`{option}` is {value}, above the maximum {max}")
            }
            FakeError::NoTopLevel => {
                write!(f, "`top_level` must be at least 1 when `concepts` is not 0")
            }
            FakeError::NoReleases => write!(f, "`releases` must be at least 1"),
            FakeError::InvalidDate(date) => {
                write!(f, "`effective_time` {date} is not a date")
            }
            FakeError::DateOutOfRange => write!(
                f,
                "`releases` reaches past the year 9999 from `effective_time`"
            ),
            FakeError::Percent { option, value } => {
                write!(f, "`{option}` is {value}, but a percentage is at most 100")
            }
            FakeError::Id(error) => write!(f, "invalid generated SCTID: {error}"),
            FakeError::ReservedId(id) => write!(
                f,
                "`first_item` reaches {id}, which the release already uses for a fixed concept"
            ),
            FakeError::Io { path, source } => {
                write!(f, "cannot write {}: {source}", path.display())
            }
        }
    }
}

impl Error for FakeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            FakeError::Id(error) => Some(error),
            FakeError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_names_its_cause() {
        let cases: Vec<(FakeError, &str, bool)> = vec![
            (
                FakeError::TooLarge {
                    option: "concepts",
                    value: 9,
                    max: 8,
                },
                "`concepts` is 9, above the maximum 8",
                false,
            ),
            (
                FakeError::NoTopLevel,
                "`top_level` must be at least 1",
                false,
            ),
            (
                FakeError::NoReleases,
                "`releases` must be at least 1",
                false,
            ),
            (FakeError::DateOutOfRange, "past the year 9999", false),
            (
                FakeError::InvalidDate(EffectiveTime::new_unchecked(5)),
                "is not a date",
                false,
            ),
            (
                FakeError::ReservedId(snomed_core::constants::IS_A),
                "reaches 116680003",
                false,
            ),
            (
                FakeError::Percent {
                    option: "defined_percent",
                    value: 101,
                },
                "`defined_percent` is 101",
                false,
            ),
            (
                FakeError::Id(SctIdError::ZeroItemIdentifier),
                "invalid generated SCTID",
                true,
            ),
            (
                FakeError::Io {
                    path: PathBuf::from("x.txt"),
                    source: io::Error::from(io::ErrorKind::AlreadyExists),
                },
                "cannot write x.txt",
                true,
            ),
        ];
        for (error, text, has_source) in cases {
            assert!(error.to_string().contains(text), "{error}");
            assert_eq!(error.source().is_some(), has_source, "{error}");
        }
    }
}
