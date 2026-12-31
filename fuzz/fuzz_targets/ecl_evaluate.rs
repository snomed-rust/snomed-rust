//! Fuzzes ECL evaluation (`spec/10-ecl.md`) against a fixed store.
//!
//! Any expression the parser accepts must be evaluable without panicking,
//! and evaluation must be deterministic — the fixture store never changes
//! between the two calls.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;
use snomed_ecl::{
    evaluate, evaluate_concepts, evaluate_fields, parse, ExpressionConstraint, FieldValue,
};
use snomed_store::SnapshotStore;

static STORE: OnceLock<SnapshotStore> = OnceLock::new();

fuzz_target!(|data: &str| {
    let Ok(expr) = parse(data) else { return };
    let store = STORE.get_or_init(snomed_fuzz::fixture_store);
    let first = evaluate(&expr, store);
    let second = evaluate(&expr, store);
    assert_eq!(first, second, "evaluation must be deterministic");
    // Field-selection evaluation must be deterministic, sorted, and agree with
    // `evaluate` on SCTID-valued projections (spec/10, spec/09 rules 5–6).
    let rows_first = evaluate_fields(&expr, store);
    let rows_second = evaluate_fields(&expr, store);
    assert_eq!(
        rows_first, rows_second,
        "evaluate_fields must be deterministic"
    );
    // Only a field selection has rows, and member rows that select equal
    // values are each kept.
    assert_eq!(
        rows_first.is_ok(),
        matches!(expr, ExpressionConstraint::MemberFieldSelection { .. })
    );
    let rows_first = rows_first.unwrap_or_else(|_| Vec::new());
    assert!(rows_first.is_sorted());
    // `evaluate_concepts` refuses exactly the selections that are not a set
    // of concepts (spec/10 rule 23).
    assert_eq!(
        evaluate_concepts(&expr, store).is_ok(),
        expr.is_concept_valued()
    );
    if matches!(
        expr,
        snomed_ecl::ExpressionConstraint::MemberFieldSelection { .. }
    ) {
        let projected: std::collections::HashSet<_> = rows_first
            .iter()
            .flat_map(|row| row.fields.values())
            .filter_map(|v| match v {
                FieldValue::Component(id) => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(first, projected);
    }
    // A published snapshot has no unassigned times (spec/10). Adding
    // that exclusion to a concept filter cannot change its result.
    if let snomed_ecl::ExpressionConstraint::ConceptFilter { mut filters, inner } = expr {
        use snomed_ecl::ast::{ConceptFilterKind, EffectiveTimeFilter, TimeComparisonOp};
        filters.push(ConceptFilterKind::EffectiveTime(EffectiveTimeFilter {
            operator: TimeComparisonOp::NotEq,
            values: Vec::new(),
        }));
        let filtered = snomed_ecl::ExpressionConstraint::ConceptFilter { inner, filters };
        assert_eq!(first, evaluate(&filtered, store));
    }
});
