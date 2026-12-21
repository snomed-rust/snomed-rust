//! The generator's typed errors (spec/15 rule 6).

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use snomed_core::sctid::SctIdError;

/// Why a random release could not be generated or written.
///
/// ```
/// use snomed_random::{generate, RandomError, RandomOptions};
///
/// let mut options = RandomOptions::default();
/// options.defined_percent = 150;
/// match generate(&options) {
///     Err(RandomError::Percent { option, value }) => {
///         assert_eq!((option, value), ("defined_percent", 150));
///     }
///     other => panic!("expected a percentage error, got {other:?}"),
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum RandomError {
    /// A count option is larger than the generator allows (spec/15 rule 6).
    TooLarge {
        /// The option's name, as in [`crate::RandomOptions`].
        option: &'static str,
        /// The value given.
        value: u64,
        /// The largest value accepted.
        max: u64,
    },
    /// `top_level` is zero while `concepts` is not: generated concepts need
    /// a top-level concept to descend from.
    NoTopLevel,
    /// A percentage option is above 100.
    Percent {
        /// The option's name, as in [`crate::RandomOptions`].
        option: &'static str,
        /// The value given.
        value: u8,
    },
    /// An item identifier did not compose into a valid SCTID (spec/04):
    /// `first_item` is zero, or the item range runs past 15 digits.
    Id(SctIdError),
    /// Writing a release file failed; `path` names the file.
    Io {
        /// The file being written.
        path: PathBuf,
        /// The underlying error. An existing file reports
        /// [`io::ErrorKind::AlreadyExists`] (spec/15 rule 7).
        source: io::Error,
    },
}

impl fmt::Display for RandomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RandomError::TooLarge { option, value, max } => {
                write!(f, "`{option}` is {value}, above the maximum {max}")
            }
            RandomError::NoTopLevel => {
                write!(f, "`top_level` must be at least 1 when `concepts` is not 0")
            }
            RandomError::Percent { option, value } => {
                write!(f, "`{option}` is {value}, but a percentage is at most 100")
            }
            RandomError::Id(error) => write!(f, "invalid generated SCTID: {error}"),
            RandomError::Io { path, source } => {
                write!(f, "cannot write {}: {source}", path.display())
            }
        }
    }
}

impl Error for RandomError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RandomError::Id(error) => Some(error),
            RandomError::Io { source, .. } => Some(source),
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
        let cases: Vec<(RandomError, &str, bool)> = vec![
            (
                RandomError::TooLarge {
                    option: "concepts",
                    value: 9,
                    max: 8,
                },
                "`concepts` is 9, above the maximum 8",
                false,
            ),
            (
                RandomError::NoTopLevel,
                "`top_level` must be at least 1",
                false,
            ),
            (
                RandomError::Percent {
                    option: "defined_percent",
                    value: 101,
                },
                "`defined_percent` is 101",
                false,
            ),
            (
                RandomError::Id(SctIdError::ZeroItemIdentifier),
                "invalid generated SCTID",
                true,
            ),
            (
                RandomError::Io {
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
