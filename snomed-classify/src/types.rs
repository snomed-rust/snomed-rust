//! Internal identifiers used during normalization and completion, per
//! `spec/13-classification.md`.

use snomed_core::sctid::SctId;

/// A concept name in the normalized TBox: a real SNOMED CT concept from
/// the input axioms, a fresh name synthesized during structural
/// transformation to stand in for a nested class expression (e.g. an
/// `ObjectSomeValuesFrom` used as an intersection's conjunct), or an
/// internal premise probe synthesized for `necessary_normal_form` to detect
/// which named concepts satisfy a GCI premise. Fresh and probe ids never
/// appear in [`crate::Classification`]'s public API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum ConceptId {
    Named(SctId),
    Fresh(u32),
    Probe(usize),
}

/// A role (object property) name: either a real SNOMED CT attribute, or
/// a name synthesized while folding a property chain of length > 2 into
/// binary compositions (spec/13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum RoleId {
    Named(SctId),
    Fresh(u32),
}
