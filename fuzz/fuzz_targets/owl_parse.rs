//! Fuzzes the OWL functional-syntax parser (`spec/12-owl.md`): every input
//! either parses into an axiom or fails with a typed error.
//!
//! An accepted axiom is also checked against the grammar it came through:
//! the n-ary productions have at least two operands, every SCTID is valid,
//! nesting stays within the depth cap, literals are a quote-free string
//! with a `prefix:local` datatype, and the axiom consumed the whole input.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_core::sctid::SctId;
use snomed_owl::{parse, Axiom, ClassExpression, Literal, ObjectPropertyExpression, OwlError};

/// spec/12 rule 5's cap on class-expression nesting.
const MAX_NESTING_DEPTH: usize = 100;

/// Rule 1: a reference is accepted only if `SctId::parse` accepts it.
fn check_id(id: SctId) {
    assert_eq!(SctId::parse(&id.to_string()), Ok(id), "{id}");
}

/// `word := ALPHA *(ALPHA / DIGIT / "_")`.
fn is_word(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `literal := stringLiteral "^^" prefixedName`.
fn check_literal(literal: &Literal) {
    assert!(!literal.value.contains('"'), "{literal:?}");
    let (prefix, local) = literal
        .datatype
        .split_once(':')
        .expect("a datatype is a prefixed name");
    assert!(is_word(prefix) && is_word(local), "{literal:?}");
}

/// The expression's depth (a bare reference is 1), after checking it.
fn check_expression(expression: &ClassExpression) -> usize {
    match expression {
        ClassExpression::Concept(id) => {
            check_id(*id);
            1
        }
        ClassExpression::ObjectIntersectionOf(operands) => {
            assert!(operands.len() >= 2, "ObjectIntersectionOf arity");
            1 + operands.iter().map(check_expression).max().unwrap_or(0)
        }
        ClassExpression::ObjectSomeValuesFrom { attribute, filler } => {
            check_id(*attribute);
            1 + check_expression(filler)
        }
        ClassExpression::DataHasValue { attribute, value } => {
            check_id(*attribute);
            check_literal(value);
            1
        }
    }
}

fn check_top_level(expression: &ClassExpression) {
    let depth = check_expression(expression);
    assert!(depth <= MAX_NESTING_DEPTH, "depth {depth} passed the cap");
}

fn check_axiom(axiom: &Axiom) {
    match axiom {
        Axiom::SubClassOf { sub, sup } => {
            check_top_level(sub);
            check_top_level(sup);
        }
        Axiom::EquivalentClasses(operands) => {
            assert!(operands.len() >= 2, "EquivalentClasses arity");
            operands.iter().for_each(check_top_level);
        }
        Axiom::SubObjectPropertyOf { sub, sup } => {
            match sub {
                ObjectPropertyExpression::Named(id) => check_id(*id),
                ObjectPropertyExpression::Chain(links) => {
                    assert!(links.len() >= 2, "ObjectPropertyChain arity");
                    links.iter().copied().for_each(check_id);
                }
            }
            check_id(*sup);
        }
        Axiom::SubDataPropertyOf { sub, sup } => {
            check_id(*sub);
            check_id(*sup);
        }
        Axiom::TransitiveObjectProperty(id) | Axiom::ReflexiveObjectProperty(id) => check_id(*id),
    }
}

fuzz_target!(|data: &str| {
    let Ok(axiom) = parse(data) else { return };
    assert_eq!(parse(data).ok().as_ref(), Some(&axiom));
    check_axiom(&axiom);

    // An accepted axiom consumed all its input: one more token after it is
    // trailing input, reported where that token starts (`pos` counts
    // characters, not bytes).
    let extended = format!("{data} )");
    assert_eq!(
        parse(&extended),
        Err(OwlError::TrailingInput {
            pos: data.chars().count() + 1
        }),
        "{extended:?}"
    );
});
