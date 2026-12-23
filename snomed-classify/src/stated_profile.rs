//! Extracts each named concept's own stated parents/attributes directly
//! from the `Axiom` tree, per `spec/14-necessary-normal-form.md`'s
//! "Stated profile extraction" section.
//!
//! Deliberately independent of `normalize.rs`: that module flattens
//! everything into fresh-named NF1–NF3 rules for completion, which loses
//! the original nesting shape `609096000 |Role group|` recognition needs.
//! This walker never introduces fresh names — it only ever reads the
//! axioms as written.

use std::collections::{BTreeSet, HashMap};

use snomed_core::constants::ROLE_GROUP;
use snomed_core::sctid::SctId;
use snomed_owl::{Axiom, ClassExpression};

use crate::skipped::SkippedConstruct;

/// One attribute: `(type_id, destination_id)`.
pub(crate) type Attribute = (SctId, SctId);

/// A concept's own stated profile — never includes anything inherited or
/// entailed, only what its own `SubClassOf`/`EquivalentClasses` axioms say
/// directly.
#[derive(Debug, Default, Clone)]
pub(crate) struct StatedProfile {
    /// Attributes stated outside a `609096000` existential
    /// (`relationshipGroup 0`).
    pub(crate) ungrouped: Vec<Attribute>,
    /// Each inner `Vec` is one role group's attributes.
    pub(crate) groups: Vec<Vec<Attribute>>,
    /// Something the axioms state is missing here (and is in `skipped`).
    pub(crate) incomplete: bool,
}

/// Attributes concluded by one general concept inclusion step, attached to
/// an internal classification probe so every concept entailed under the
/// premise receives them (spec/14 rule 7).
#[derive(Debug, Default, Clone)]
pub(crate) struct GciProfile {
    pub(crate) target: crate::normalize::ProbeTarget,
    /// Ungrouped attributes (`relationshipGroup 0`).
    pub(crate) ungrouped: Vec<Attribute>,
    /// Each inner `Vec` is one role group's attributes.
    pub(crate) groups: Vec<Vec<Attribute>>,
    /// Something the axiom concludes is missing here.
    pub(crate) incomplete: bool,
}

pub(crate) fn extract_stated_profiles(
    axioms: &[Axiom],
) -> (
    HashMap<SctId, StatedProfile>,
    Vec<GciProfile>,
    Vec<SkippedConstruct>,
) {
    let mut profiles: HashMap<SctId, StatedProfile> = HashMap::new();
    let mut gci_profiles = Vec::new();
    let mut skipped = Vec::new();

    for (axiom_index, axiom) in axioms.iter().enumerate() {
        match axiom {
            Axiom::SubClassOf {
                sub: ClassExpression::Concept(id),
                sup,
            } => {
                add_conjuncts(*id, sup, &mut profiles, &mut skipped);
            }
            Axiom::SubClassOf { sup, .. } => {
                record_gci((axiom_index, 0), sup, &mut gci_profiles, &mut skipped);
            }
            Axiom::EquivalentClasses(ops) => {
                // With no named operand, each cycle step is a GCI premise for
                // the next operand (0 or 1 operand entails nothing).
                if !ops
                    .iter()
                    .any(|op| matches!(op, ClassExpression::Concept(_)))
                {
                    if let [first, second, tail @ ..] = ops.as_slice() {
                        for (step, sup) in std::iter::once(second)
                            .chain(tail.iter())
                            .chain(std::iter::once(first))
                            .enumerate()
                        {
                            record_gci((axiom_index, step), sup, &mut gci_profiles, &mut skipped);
                        }
                    }
                }
                for (i, op) in ops.iter().enumerate() {
                    let ClassExpression::Concept(id) = op else {
                        continue;
                    };
                    for (j, other) in ops.iter().enumerate() {
                        if i != j {
                            add_conjuncts(*id, other, &mut profiles, &mut skipped);
                        }
                    }
                }
            }
            // Role hierarchy/composition, reflexivity, data properties:
            // none of these contribute to a concept's own attribute
            // profile; classify()'s own normalization already reports
            // the ones it can't model (reflexive/data properties).
            _ => {}
        }
    }

    (profiles, gci_profiles, skipped)
}

/// Extracts modeled ungrouped/grouped attributes from a GCI conclusion and
/// reports any existential conclusion whose filler shape cannot be modeled.
/// Iterative so hand-built expressions of arbitrary depth never overflow the
/// call stack (spec/13 rule 1).
fn record_gci(
    target: crate::normalize::ProbeTarget,
    conclusion: &ClassExpression,
    gci_profiles: &mut Vec<GciProfile>,
    skipped: &mut Vec<SkippedConstruct>,
) {
    let mut gci = GciProfile {
        target,
        ungrouped: Vec::new(),
        groups: Vec::new(),
        incomplete: false,
    };
    let already_skipped = skipped.len();
    let mut pending = vec![conclusion];
    while let Some(expr) = pending.pop() {
        match expr {
            ClassExpression::ObjectIntersectionOf(ops) => pending.extend(ops.iter().rev()),
            ClassExpression::ObjectSomeValuesFrom { attribute, filler }
                if *attribute == ROLE_GROUP =>
            {
                match extract_group_attributes(filler, skipped) {
                    Some(attrs) => gci.groups.push(attrs),
                    None => report_unmodeled_gci_group(filler, skipped),
                }
            }
            ClassExpression::ObjectSomeValuesFrom { attribute, filler } => match filler.as_ref() {
                ClassExpression::Concept(value) => gci.ungrouped.push((*attribute, *value)),
                _ => skipped.push(SkippedConstruct::GeneralInclusionAttribute {
                    attribute: *attribute,
                }),
            },
            // Classification already reports concrete values.
            ClassExpression::DataHasValue { .. } => gci.incomplete = true,
            // Named classes arrive via subsumption.
            ClassExpression::Concept(_) => {}
        }
    }
    gci.incomplete |= skipped.len() != already_skipped;
    if gci.incomplete || !gci.ungrouped.is_empty() || !gci.groups.is_empty() {
        gci_profiles.push(gci);
    }
}

/// Reports every inner attribute restricted inside an unmodeled `609096000`
/// GCI role group, or `609096000` itself if the filler has no inner object
/// attribute. Iterative per spec/13 rule 1.
fn report_unmodeled_gci_group(filler: &ClassExpression, skipped: &mut Vec<SkippedConstruct>) {
    let mut pending = vec![filler];
    let mut attributes = BTreeSet::new();
    while let Some(expr) = pending.pop() {
        match expr {
            ClassExpression::ObjectIntersectionOf(ops) => pending.extend(ops.iter().rev()),
            ClassExpression::ObjectSomeValuesFrom { attribute, filler }
                if *attribute == ROLE_GROUP =>
            {
                pending.push(filler);
            }
            ClassExpression::ObjectSomeValuesFrom { attribute, .. } => {
                attributes.insert(*attribute);
            }
            ClassExpression::Concept(_) | ClassExpression::DataHasValue { .. } => {}
        }
    }
    if attributes.is_empty() {
        skipped.push(SkippedConstruct::GeneralInclusionAttribute {
            attribute: ROLE_GROUP,
        });
    } else {
        skipped.extend(
            attributes
                .into_iter()
                .map(|attribute| SkippedConstruct::GeneralInclusionAttribute { attribute }),
        );
    }
}

/// Flattens one level of `ObjectIntersectionOf` in `expr` (or treats
/// `expr` itself as the sole conjunct) and merges each conjunct into
/// `concept`'s profile.
fn add_conjuncts(
    concept: SctId,
    expr: &ClassExpression,
    profiles: &mut HashMap<SctId, StatedProfile>,
    skipped: &mut Vec<SkippedConstruct>,
) {
    let already_skipped = skipped.len();
    match expr {
        ClassExpression::ObjectIntersectionOf(ops) => {
            for op in ops {
                add_conjunct(concept, op, profiles, skipped);
            }
        }
        other => add_conjunct(concept, other, profiles, skipped),
    }
    if skipped.len() != already_skipped {
        profiles.entry(concept).or_default().incomplete = true;
    }
}

fn add_conjunct(
    concept: SctId,
    expr: &ClassExpression,
    profiles: &mut HashMap<SctId, StatedProfile>,
    skipped: &mut Vec<SkippedConstruct>,
) {
    match expr {
        // Parents come from classification, not from here (spec/14 rule 1).
        ClassExpression::Concept(_) => {}
        ClassExpression::ObjectSomeValuesFrom { attribute, filler } if *attribute == ROLE_GROUP => {
            match extract_group_attributes(filler, skipped) {
                Some(attrs) => profiles.entry(concept).or_default().groups.push(attrs),
                None => skipped.push(SkippedConstruct::UnmodeledAttributeShape { concept }),
            }
        }
        ClassExpression::ObjectSomeValuesFrom { attribute, filler } => match filler.as_ref() {
            ClassExpression::Concept(value) => profiles
                .entry(concept)
                .or_default()
                .ungrouped
                .push((*attribute, *value)),
            _ => skipped.push(SkippedConstruct::UnmodeledAttributeShape { concept }),
        },
        ClassExpression::DataHasValue { attribute, .. } => {
            skipped.push(SkippedConstruct::ConcreteValue {
                attribute: *attribute,
            });
        }
        ClassExpression::ObjectIntersectionOf(_) => {
            // A nested intersection outside a role group (e.g. inside
            // another existential's filler) isn't a shape spec/14 models.
            skipped.push(SkippedConstruct::UnmodeledAttributeShape { concept });
        }
    }
}

/// A role group's filler is either one `ObjectSomeValuesFrom(r, v)`
/// (single-attribute group) or an `ObjectIntersectionOf` of attributes.
/// Inside an `ObjectIntersectionOf`, `DataHasValue` conjuncts (common in
/// Clinical Drug strength groups) are reported via
/// [`SkippedConstruct::ConcreteValue`] without discarding the group's valid
/// object attributes. Returns `None` for empty groups or any other
/// unmodeled attribute shape.
fn extract_group_attributes(
    filler: &ClassExpression,
    skipped: &mut Vec<SkippedConstruct>,
) -> Option<Vec<Attribute>> {
    match filler {
        ClassExpression::ObjectSomeValuesFrom { attribute, filler } => match filler.as_ref() {
            ClassExpression::Concept(value) => Some(vec![(*attribute, *value)]),
            _ => None,
        },
        ClassExpression::ObjectIntersectionOf(ops) => {
            let mut attrs = Vec::with_capacity(ops.len());
            let mut concrete = Vec::new();
            for op in ops {
                match op {
                    ClassExpression::ObjectSomeValuesFrom { attribute, filler } => {
                        match filler.as_ref() {
                            ClassExpression::Concept(value) => attrs.push((*attribute, *value)),
                            _ => return None,
                        }
                    }
                    ClassExpression::DataHasValue { attribute, .. } => {
                        concrete.push(SkippedConstruct::ConcreteValue {
                            attribute: *attribute,
                        });
                    }
                    _ => return None,
                }
            }
            if attrs.is_empty() {
                return None;
            }
            skipped.extend(concrete);
            Some(attrs)
        }
        _ => None,
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::sctid::ComponentType;
    use snomed_owl::Literal;

    fn id(item: u64) -> SctId {
        SctId::compose(item, ComponentType::Concept, None).unwrap()
    }

    #[test]
    fn malformed_public_ast_attribute_shapes_are_reported_without_panicking() {
        let concept = id(9101);
        let attribute = id(9102);
        let value = id(9103);
        let nested = ClassExpression::ObjectIntersectionOf(vec![ClassExpression::Concept(value)]);
        let existential = |filler| ClassExpression::ObjectSomeValuesFrom {
            attribute,
            filler: Box::new(filler),
        };
        let mut profiles = HashMap::new();
        let mut skipped = Vec::new();

        add_conjunct(
            concept,
            &existential(nested.clone()),
            &mut profiles,
            &mut skipped,
        );
        add_conjunct(
            concept,
            &ClassExpression::DataHasValue {
                attribute,
                value: Literal {
                    value: "1".into(),
                    datatype: "xsd:integer".into(),
                },
            },
            &mut profiles,
            &mut skipped,
        );
        add_conjunct(concept, &nested, &mut profiles, &mut skipped);

        assert_eq!(skipped.len(), 3);
        assert_eq!(
            extract_group_attributes(&existential(nested.clone()), &mut skipped),
            None
        );
        assert_eq!(
            extract_group_attributes(
                &ClassExpression::ObjectIntersectionOf(vec![existential(nested)]),
                &mut skipped
            ),
            None
        );
        assert_eq!(
            extract_group_attributes(
                &ClassExpression::ObjectIntersectionOf(vec![ClassExpression::Concept(value)]),
                &mut skipped
            ),
            None
        );
        // Empty role group is rejected as unmodeled rather than kept empty.
        assert_eq!(
            extract_group_attributes(&ClassExpression::ObjectIntersectionOf(vec![]), &mut skipped),
            None
        );

        // Mixed role group (object attributes + DataHasValue, as in SNOMED CT
        // Clinical Drug axioms) keeps the object attributes and reports the
        // concrete value as skipped.
        let strength = id(9104);
        let mut mixed_skipped = Vec::new();
        let mixed = ClassExpression::ObjectIntersectionOf(vec![
            existential(ClassExpression::Concept(value)),
            ClassExpression::DataHasValue {
                attribute: strength,
                value: Literal {
                    value: "500".into(),
                    datatype: "xsd:decimal".into(),
                },
            },
        ]);
        assert_eq!(
            extract_group_attributes(&mixed, &mut mixed_skipped),
            Some(vec![(attribute, value)])
        );
        assert_eq!(
            mixed_skipped,
            vec![SkippedConstruct::ConcreteValue {
                attribute: strength
            }]
        );
    }
}
