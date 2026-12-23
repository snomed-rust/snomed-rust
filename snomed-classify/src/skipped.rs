//! Constructs `classify` recognizes but doesn't model, per
//! `spec/13-classification.md`'s "Scope" section. Every occurrence is
//! reported, never silently dropped without a trace.

use std::fmt;

use snomed_core::sctid::SctId;

/// `#[non_exhaustive]` per `spec/rust-api-stability.md`: this enum grows
/// every time a construct is recognized but not modeled, and a consumer
/// only ever reports what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SkippedConstruct {
    /// A `ReflexiveObjectProperty` axiom — reflexivity isn't modeled.
    ReflexiveProperty(SctId),
    /// A `SubDataPropertyOf` axiom — data (concrete-value) property
    /// hierarchy isn't modeled.
    DataProperty(SctId),
    /// A `DataHasValue` on `attribute`: classification keeps it as an
    /// opaque atom (never a dropped premise, spec/13), and normal forms
    /// omit it (spec/14).
    ConcreteValue { attribute: SctId },
    /// A `SubObjectPropertyOf` whose sub-property is an
    /// `ObjectPropertyChain` with no operands, naming the super-property
    /// it would have implied. `snomed-owl`'s parser rejects this shape;
    /// only a hand-built [`snomed_owl::Axiom`] can produce it.
    EmptyRoleChain(SctId),
    /// A hand-built `ObjectIntersectionOf` with no operands, as (part of) a
    /// premise or as a filler. It means owl:Thing, which is not modeled, so
    /// subsumptions that depend on it are missing. `snomed-owl`'s parser
    /// rejects this shape.
    EmptyIntersection,
    /// A stated axiom shape `necessary_normal_form` couldn't turn into a
    /// `(type, value)` attribute pair — e.g. a role group or ungrouped
    /// existential whose filler isn't a plain concept (spec/14). `concept`
    /// is the named subject whose stated profile the shape appeared in.
    UnmodeledAttributeShape { concept: SctId },
    /// A concept with more role groups than a `u32` group number can
    /// number (RCA-NONE-2: refused, not renumbered or truncated). Its
    /// necessary normal form is omitted.
    UnnumberableGroups { concept: SctId },
    /// A hand-built class expression nested deeper than the normalizer's
    /// recursion bound (`spec/13` rule 1): replaced by an opaque atom on
    /// the left (sound) or skipped on the right so normalization never
    /// overflows the call stack.
    ExcessiveNesting { limit: usize },
    /// An existential restriction on `attribute` concluded from a compound
    /// premise (a general concept inclusion) whose filler shape is not
    /// modeled by necessary normal forms (e.g. a non-plain filler or invalid
    /// role group). Classification uses it, but `necessary_normal_form`
    /// omits it from the covered concepts' attributes (`spec/14` rule 7).
    GeneralInclusionAttribute { attribute: SctId },
}

impl fmt::Display for SkippedConstruct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkippedConstruct::ReflexiveProperty(id) => {
                write!(f, "ReflexiveObjectProperty(:{id}) is not modeled")
            }
            SkippedConstruct::DataProperty(id) => {
                write!(f, "SubDataPropertyOf involving :{id} is not modeled")
            }
            SkippedConstruct::ConcreteValue { attribute } => {
                write!(
                    f,
                    "DataHasValue on attribute :{attribute} is opaque (concrete values aren't classified)"
                )
            }
            SkippedConstruct::EmptyRoleChain(target) => {
                write!(
                    f,
                    "an empty ObjectPropertyChain under :{target} implies nothing and was dropped"
                )
            }
            SkippedConstruct::EmptyIntersection => {
                write!(
                    f,
                    "an empty ObjectIntersectionOf (owl:Thing) is not modeled"
                )
            }
            SkippedConstruct::UnnumberableGroups { concept } => {
                write!(
                    f,
                    ":{concept} has more role groups than a u32 group number can count, so its necessary normal form was omitted"
                )
            }
            SkippedConstruct::UnmodeledAttributeShape { concept } => {
                write!(
                    f,
                    "a stated attribute of :{concept} has an unmodeled shape (not a plain concept filler) and was dropped from its necessary normal form"
                )
            }
            SkippedConstruct::GeneralInclusionAttribute { attribute } => {
                write!(
                    f,
                    "attribute :{attribute} follows from a compound premise with an unmodeled shape, so normal forms of the concepts it applies to omit it"
                )
            }
            SkippedConstruct::ExcessiveNesting { limit } => {
                write!(
                    f,
                    "a class expression exceeded the {limit}-level nesting limit and was treated as opaque"
                )
            }
        }
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::sctid::ComponentType;

    #[test]
    fn every_skipped_construct_explains_what_was_omitted() {
        let id = SctId::compose(1001, ComponentType::Concept, None).unwrap();
        let values = [
            SkippedConstruct::ReflexiveProperty(id),
            SkippedConstruct::DataProperty(id),
            SkippedConstruct::ConcreteValue { attribute: id },
            SkippedConstruct::EmptyRoleChain(id),
            SkippedConstruct::UnmodeledAttributeShape { concept: id },
            SkippedConstruct::UnnumberableGroups { concept: id },
            SkippedConstruct::GeneralInclusionAttribute { attribute: id },
        ];
        for value in values {
            let message = value.to_string();
            assert!(message.contains(&id.to_string()));
            assert!(!message.is_empty());
        }
        assert!(SkippedConstruct::EmptyIntersection
            .to_string()
            .contains("owl:Thing"));
        assert!(SkippedConstruct::ExcessiveNesting { limit: 100 }
            .to_string()
            .contains("100"));
    }
}
