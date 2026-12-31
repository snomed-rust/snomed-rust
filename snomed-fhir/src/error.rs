//! Errors from `snomed-fhir` operations, per `spec/11-fhir.md`.

use std::fmt;

use snomed_core::sctid::SctId;

/// An error from a FHIR terminology operation. Not a full FHIR
/// `OperationOutcome` — this crate hands the hosting server a plain Rust
/// error to translate into one, per spec/11's "not an HTTP server" scope.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FhirError {
    /// `system` was anything other than `http://snomed.info/sct`
    /// (spec/11 rule 1 — this crate is single-system by design).
    UnsupportedSystem(String),
    /// A code the operation needs doesn't resolve to a concept in the
    /// store (spec/11 rule 3 — not a panic, a normal "not found" outcome).
    UnknownCode(SctId),
    /// A compose `in`/`not-in` filter names a reference set the snapshot holds
    /// nothing about (spec/11 rule 11). Matching against it would answer as
    /// if the set were empty, so `not-in`, or `in` under `exclude`, would
    /// silently remove nothing.
    UnknownRefset(SctId),
    /// A `$lookup` `property` this crate cannot compute yet (spec/11
    /// rule 4 — rejected by name, never silently dropped). Owned rather
    /// than `&'static str` since the rejected name comes from caller
    /// input, not a fixed set this crate controls.
    UnsupportedProperty(String),
    /// `normalForm`/`normalFormTerse` was requested from `lookup` without
    /// a `nnf_report` (spec/11 — these properties need a caller-supplied
    /// `NecessaryNormalFormReport`, computed once over the whole release
    /// rather than per `$lookup` call). Distinct from
    /// [`FhirError::UnsupportedProperty`]: the property genuinely *is*
    /// supported, it just needs input this particular call didn't supply.
    MissingClassification(String),
    /// `normalForm`/`normalFormTerse` was requested for a concept whose
    /// necessary normal form omits something, such as a concrete strength
    /// (spec/11, `NecessaryNormalFormReport::incomplete`). The expression
    /// would not tell the concept from others, so it is refused.
    IncompleteNormalForm(SctId),
    /// A `$expand` `url` that isn't one of the five implicit value set
    /// forms spec/11 documents (all five are implemented, including the
    /// bare `?fhir_vs=refset` form).
    UnsupportedValueSet(String),
    /// A `$expand` `url` whose percent-encoding is malformed: a `%` not
    /// followed by two hex digits, or an escape sequence that decodes to
    /// invalid UTF-8. A URL is percent-encoded by definition (RFC 3986),
    /// so this is a malformed URL rather than an unsupported value set —
    /// a distinction a hosting server wants when deciding what to tell
    /// its client.
    MalformedUrlEncoding(String),
    /// The `ecl/` form of an implicit value set failed to parse as ECL —
    /// wraps `snomed_ecl::EclError`'s message rather than the error type
    /// itself, so this crate's error type doesn't leak `snomed-ecl` as a
    /// public dependency of its public API.
    InvalidEcl(String),
    /// `$expand` paging parameters that cannot be applied: `offset` is past
    /// the total, or `offset + count` overflows. Supplied values are
    /// rejected, never clamped (RCA-IN-1/5); a client error (HTTP 400).
    InvalidPaging(String),
}

impl fmt::Display for FhirError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FhirError::UnsupportedSystem(system) => {
                write!(
                    f,
                    "unsupported system `{system}` (snomed-fhir only supports http://snomed.info/sct)"
                )
            }
            FhirError::UnknownCode(id) => write!(f, "unknown code `{id}`"),
            FhirError::UnknownRefset(id) => {
                write!(
                    f,
                    "unknown reference set `{id}`: the snapshot has no rows for it"
                )
            }
            FhirError::MalformedUrlEncoding(url) => {
                write!(f, "malformed percent-encoding in url `{url}`")
            }
            FhirError::UnsupportedProperty(property) => {
                write!(f, "property `{property}` is not yet supported by $lookup")
            }
            FhirError::MissingClassification(property) => {
                write!(
                    f,
                    "property `{property}` requires a NecessaryNormalFormReport; \
                     pass one via `lookup`'s `nnf_report` parameter"
                )
            }
            FhirError::IncompleteNormalForm(id) => {
                write!(
                    f,
                    "the normal form of `{id}` would omit part of its definition \
                     (a concrete value or an unmodeled attribute)"
                )
            }
            FhirError::UnsupportedValueSet(url) => {
                write!(f, "`{url}` is not a supported implicit value set")
            }
            FhirError::InvalidPaging(message) => write!(f, "invalid paging: {message}"),
            FhirError::InvalidEcl(message) => {
                write!(f, "invalid ECL in implicit value set: {message}")
            }
        }
    }
}

impl std::error::Error for FhirError {}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_variant_names_the_failed_input() {
        let id = SctId::new_unchecked(138875005);
        let cases = [
            (
                FhirError::UnsupportedSystem("urn:other".to_owned()),
                "unsupported system `urn:other`",
            ),
            (FhirError::UnknownCode(id), "unknown code `138875005`"),
            (
                FhirError::UnknownRefset(id),
                "unknown reference set `138875005`",
            ),
            (
                FhirError::UnsupportedProperty("inactive".to_owned()),
                "property `inactive` is not yet supported",
            ),
            (
                FhirError::MissingClassification("normalForm".to_owned()),
                "property `normalForm` requires a NecessaryNormalFormReport",
            ),
            (
                FhirError::IncompleteNormalForm(id),
                "the normal form of `138875005` would omit",
            ),
            (
                FhirError::UnsupportedValueSet("bad-url".to_owned()),
                "`bad-url` is not a supported implicit value set",
            ),
            (
                FhirError::MalformedUrlEncoding("bad%".to_owned()),
                "malformed percent-encoding in url `bad%`",
            ),
            (
                FhirError::InvalidPaging("offset 9 is past the end".to_owned()),
                "invalid paging: offset 9 is past the end",
            ),
            (
                FhirError::InvalidEcl("unexpected token".to_owned()),
                "invalid ECL in implicit value set: unexpected token",
            ),
        ];
        for (error, expected) in cases {
            assert!(error.to_string().contains(expected), "{error}");
        }
    }
}
