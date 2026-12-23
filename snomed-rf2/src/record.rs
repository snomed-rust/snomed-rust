//! The [`Rf2Record`] trait: any row type parseable from an RF2 file, plus
//! field-parsing helpers shared by component and refset records.

use snomed_core::concrete_value::ConcreteValue;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;

use crate::error::FieldError;

/// Another header that published editions use for a record type's columns
/// (spec/01, "File format rules").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderVariant {
    /// The header columns, in file order.
    pub header: &'static [&'static str],
    /// For each column of [`Rf2Record::HEADER`], in order, its position in
    /// `header`.
    pub order: &'static [usize],
}

/// A typed RF2 row. Implementors declare their exact header and how to build
/// themselves from one row's tab-separated fields (already split;
/// implementations check that there is one field per header column, so direct
/// calls never panic).
pub trait Rf2Record: Sized {
    /// The exact expected header columns, in order.
    const HEADER: &'static [&'static str];

    /// Other headers accepted for the same columns. [`crate::Rf2Reader`]
    /// puts each row into [`Self::HEADER`] order before
    /// [`Self::parse_fields`] sees it.
    const HEADER_VARIANTS: &'static [HeaderVariant] = &[];

    /// Parses one data row. Returns [`FieldError`] rather than panicking
    /// if `fields.len() != Self::HEADER.len()` or any column fails validation.
    fn parse_fields(fields: &[&str]) -> Result<Self, FieldError>;
}

/// The columns of a caller-supplied row as an array of the length the caller
/// destructures, so direct public calls to [`Rf2Record::parse_fields`] never
/// panic on short slices or silently drop trailing columns.
pub(crate) fn columns<'f, 'a, const N: usize>(
    fields: &'f [&'a str],
) -> Result<&'f [&'a str; N], FieldError> {
    fields.try_into().map_err(|_| column_count(N, fields.len()))
}

pub(crate) fn column_count(expected: usize, found: usize) -> FieldError {
    FieldError::new("row", format!("expected {expected} columns, found {found}"))
}

pub fn parse_sctid(value: &str, column: &'static str) -> Result<SctId, FieldError> {
    SctId::parse(value).map_err(|e| FieldError::new(column, e.to_string()))
}

/// Parses a component `id` and checks that its partition names the
/// component type the file holds — spec/05, spec/06, and spec/07 rule 1
/// ("`id` MUST carry a concept/description/relationship partition
/// identifier"). A row whose id belongs to a different component type is a
/// malformed file, not a merely unusual one: everything downstream keys on
/// that id, so accepting it would file a description under a concept id.
pub fn parse_component_sctid(
    value: &str,
    column: &'static str,
    expected: ComponentType,
) -> Result<SctId, FieldError> {
    let id = parse_sctid(value, column)?;
    match id.component_type() {
        Some(found) if found == expected => Ok(id),
        // `parse_sctid` already rejected every partition outside the six
        // valid ones, so `component_type()` is always `Some` here; the arm
        // exists because the type system can't say so.
        found => Err(FieldError::new(
            column,
            format!(
                "partition {:02} identifies a {} id, but this is a {} file",
                id.partition(),
                found.map_or("unknown component", |c| match c {
                    ComponentType::Concept => "concept",
                    ComponentType::Description => "description",
                    ComponentType::Relationship => "relationship",
                }),
                match expected {
                    ComponentType::Concept => "concept",
                    ComponentType::Description => "description",
                    ComponentType::Relationship => "relationship",
                }
            ),
        )),
    }
}

pub fn parse_effective_time(
    value: &str,
    column: &'static str,
) -> Result<EffectiveTime, FieldError> {
    EffectiveTime::parse(value).map_err(|e| FieldError::new(column, e.to_string()))
}

pub fn parse_active(value: &str, column: &'static str) -> Result<bool, FieldError> {
    match value {
        "1" => Ok(true),
        "0" => Ok(false),
        other => Err(FieldError::new(
            column,
            format!("expected 0 or 1, got `{other}`"),
        )),
    }
}

pub fn parse_u32(value: &str, column: &'static str) -> Result<u32, FieldError> {
    match value.parse() {
        // `str::parse` also takes a leading `+`, which RF2 integers do not have.
        Ok(number) if !value.starts_with('+') => Ok(number),
        _ => Err(FieldError::new(
            column,
            format!("expected an unsigned integer, got `{value}`"),
        )),
    }
}

pub fn parse_nonempty(value: &str, column: &'static str) -> Result<String, FieldError> {
    if value.is_empty() {
        Err(FieldError::new(column, "must not be empty"))
    } else {
        Ok(value.to_string())
    }
}

pub fn parse_concrete_value(
    value: &str,
    column: &'static str,
) -> Result<ConcreteValue, FieldError> {
    ConcreteValue::parse(value).map_err(|e| FieldError::new(column, e.to_string()))
}

/// Parses a refset member's `id` column — a UUID, RF2's second identity
/// scheme (8-4-4-4-12 hex, case-insensitive on input; `spec/08` rule 1). The
/// canonical lowercase form is a property of [`MemberId`] rather than
/// something callers normalize.
pub fn parse_member_id(value: &str, column: &'static str) -> Result<MemberId, FieldError> {
    MemberId::parse(value)
        .map_err(|_| FieldError::new(column, format!("expected a UUID, got `{value}`")))
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_id_validation() {
        // Case-insensitive in, canonical lowercase out (spec/08) — the
        // column parser adds the RF2 column name to the error, the
        // canonical form comes from `MemberId` itself.
        assert_eq!(
            parse_member_id("800AA109-431F-4407-A431-6FE65E9DB160", "id")
                .unwrap()
                .to_string(),
            "800aa109-431f-4407-a431-6fe65e9db160"
        );
        let err = parse_member_id("800aa109431f4407a4316fe65e9db160", "id").unwrap_err();
        assert_eq!(err.column, "id");
        assert!(parse_member_id("800aa109-431f-4407-a431-6fe65e9db16z", "id").is_err());
    }

    #[test]
    fn component_id_partition_must_match_its_file() {
        // spec/05, spec/06, spec/07 rule 1: a component file's `id` column
        // carries that component type's partition, and only that one.
        let concept = SctId::compose(1001, ComponentType::Concept, None).unwrap();
        let description = SctId::compose(1001, ComponentType::Description, None).unwrap();

        assert_eq!(
            parse_component_sctid(&concept.to_string(), "id", ComponentType::Concept),
            Ok(concept)
        );
        let err = parse_component_sctid(&description.to_string(), "id", ComponentType::Concept)
            .expect_err("a description id in a concept file must be rejected");
        assert_eq!(err.column, "id");
        assert!(
            err.message.contains("description id") && err.message.contains("concept file"),
            "the message must name both what was found and what was expected, got: {}",
            err.message
        );

        // A malformed id still fails as a malformed id, not as a partition
        // mismatch — the SCTID rules run first.
        assert!(parse_component_sctid("nope", "id", ComponentType::Concept).is_err());
    }

    #[test]
    fn active_parsing() {
        assert_eq!(parse_active("1", "active"), Ok(true));
        assert_eq!(parse_active("0", "active"), Ok(false));
        assert!(parse_active("true", "active").is_err());
    }

    #[test]
    fn shared_field_parsers_report_their_column() {
        assert_eq!(parse_u32("12", "group"), Ok(12));
        assert!(parse_u32("+12", "group").is_err());
        assert_eq!(parse_nonempty("value", "term"), Ok("value".to_string()));
        assert_eq!(
            parse_concrete_value("#1.50", "value"),
            Ok(ConcreteValue::Number("1.50".to_string()))
        );

        for error in [
            parse_effective_time("20241340", "effectiveTime").unwrap_err(),
            parse_u32("-1", "group").unwrap_err(),
            parse_nonempty("", "term").unwrap_err(),
            parse_concrete_value("plain", "value").unwrap_err(),
        ] {
            assert!(!error.column.is_empty());
            assert!(!error.message.is_empty());
        }
    }

    #[test]
    fn partition_mismatch_messages_name_all_component_types() {
        let ids = [
            (ComponentType::Concept, "concept"),
            (ComponentType::Description, "description"),
            (ComponentType::Relationship, "relationship"),
        ];
        for (found, found_name) in ids {
            let id = SctId::compose(2001, found, None).unwrap();
            for (expected, expected_name) in ids {
                if found == expected {
                    assert_eq!(
                        parse_component_sctid(&id.to_string(), "id", expected),
                        Ok(id)
                    );
                } else {
                    let error = parse_component_sctid(&id.to_string(), "id", expected).unwrap_err();
                    assert!(error.message.contains(found_name));
                    assert!(error.message.contains(expected_name));
                }
            }
        }
    }
}
