//! Fuzzes EL classification and necessary normal form generation
//! (`spec/13-classification.md`, `spec/14-necessary-normal-form.md`) over
//! whatever axioms the OWL parser accepts, one per input line.
//!
//! The completion algorithm is the most reachable place for a
//! non-terminating or panicking loop, and the invariants below are the ones
//! spec/13 states: the subsumer sets are transitively closed and strict.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::collections::{HashMap, HashSet};

use libfuzzer_sys::fuzz_target;
use snomed_classify::{classify, necessary_normal_form};
use snomed_core::constants::ROLE_GROUP;
use snomed_owl::{Axiom, ClassExpression, ObjectPropertyExpression};

fuzz_target!(|data: &str| {
    let axioms: Vec<_> = data
        .lines()
        .filter_map(|line| snomed_owl::parse(line).ok())
        .collect();
    if axioms.is_empty() {
        return;
    }

    let report = classify(&axioms);
    let classification = &report.classification;
    // Changing role insertion order may change the worklist, but the
    // resulting set of subsumers for each concept must stay the same.
    let reversed = classify(&axioms.iter().rev().cloned().collect::<Vec<_>>());
    for concept in classification.concepts().collect::<Vec<_>>() {
        let subsumers: HashSet<_> = classification.subsumers(concept).collect();
        assert_eq!(
            subsumers,
            reversed
                .classification
                .subsumers(concept)
                .collect::<HashSet<_>>()
        );
        assert!(
            !subsumers.contains(&concept),
            "subsumers must be strict (never the concept itself)"
        );
        assert!(classification.is_subsumed_by(concept, concept));
        for sup in &subsumers {
            // Transitively closed: a subsumer's subsumers are subsumers too,
            // except for the concept itself (which equivalence cycles reach).
            for transitive in classification.subsumers(*sup) {
                assert!(
                    transitive == concept || subsumers.contains(&transitive),
                    "subsumer sets must be transitively closed"
                );
            }
        }
    }

    // spec/14 rules 1, 2, 3, 5, and 7: the normal form's parents are strict
    // entailed subsumers (never equivalent concepts), mutually
    // non-redundant, and never empty for a concept that has any strict
    // entailed subsumer — an equivalence class of parents must not
    // eliminate itself. Concepts with a stated or matched GCI plain object
    // attribute retain an ungrouped attribute. A stated role group with
    // a plain object attribute also needs a surviving numbered group.
    let mut concepts_with_group = HashSet::new();
    let mut concepts_with_expected_attr = HashSet::new();
    let mut gci_object_premises: Vec<Vec<snomed_core::SctId>> = Vec::new();
    for axiom in &axioms {
        match axiom {
            Axiom::SubClassOf {
                sub: ClassExpression::Concept(c),
                sup: ClassExpression::ObjectSomeValuesFrom { attribute, filler },
            } if *attribute != ROLE_GROUP
                && matches!(filler.as_ref(), ClassExpression::Concept(_)) =>
            {
                concepts_with_expected_attr.insert(*c);
            }
            Axiom::SubClassOf {
                sub: ClassExpression::Concept(c),
                sup: ClassExpression::ObjectSomeValuesFrom { attribute, filler },
            } if *attribute == ROLE_GROUP
                && matches!(filler.as_ref(),
                    ClassExpression::ObjectSomeValuesFrom { attribute, filler }
                    if *attribute != ROLE_GROUP && matches!(filler.as_ref(), ClassExpression::Concept(_))
                ) =>
            {
                concepts_with_group.insert(*c);
            }
            Axiom::SubClassOf {
                sub: ClassExpression::ObjectIntersectionOf(ops),
                sup: ClassExpression::ObjectSomeValuesFrom { attribute, filler },
            } if !ops.is_empty()
                && *attribute != ROLE_GROUP
                && matches!(filler.as_ref(), ClassExpression::Concept(_)) =>
            {
                let premise_ids: Vec<_> = ops
                    .iter()
                    .filter_map(|op| match op {
                        ClassExpression::Concept(id) => Some(*id),
                        _ => None,
                    })
                    .collect();
                if premise_ids.len() == ops.len() {
                    gci_object_premises.push(premise_ids);
                }
            }
            _ => {}
        }
    }
    let nnf = necessary_normal_form(&axioms);
    for concept in concepts_with_group {
        if let Some(form) = nnf.forms.get(&concept) {
            assert!(form.attributes.iter().any(|attr| attr.group != 0));
        }
    }
    for concept in concepts_with_expected_attr {
        if let Some(form) = nnf.forms.get(&concept) {
            assert!(
                form.attributes.iter().any(|attr| attr.group == 0),
                "a concept with a stated object attribute must retain an ungrouped attribute"
            );
        }
    }
    for premise_ids in gci_object_premises {
        for (&concept, form) in &nnf.forms {
            if premise_ids
                .iter()
                .all(|&sup| classification.is_subsumed_by(concept, sup))
            {
                assert!(
                    form.attributes.iter().any(|attr| attr.group == 0),
                    "a concept satisfying a GCI premise with an object attribute conclusion must emit an ungrouped attribute"
                );
            }
        }
    }
    // Class and attribute supertypes form one IS-A hierarchy (spec/14 rule 9).
    let mut super_attributes: HashMap<_, Vec<_>> = HashMap::new();
    for axiom in &axioms {
        match axiom {
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Named(sub),
                sup,
            }
            | Axiom::SubDataPropertyOf { sub, sup } => {
                super_attributes.entry(*sub).or_default().push(*sup);
            }
            _ => {}
        }
    }
    let supers: HashMap<_, HashSet<_>> = nnf
        .forms
        .keys()
        .map(|&concept| {
            let mut seen = HashSet::new();
            let mut pending = vec![concept];
            while let Some(next) = pending.pop() {
                for sup in classification
                    .subsumers(next)
                    .chain(super_attributes.get(&next).into_iter().flatten().copied())
                {
                    if seen.insert(sup) {
                        pending.push(sup);
                    }
                }
            }
            (concept, seen)
        })
        .collect();
    let is_a = |sub, sup| supers.get(&sub).is_some_and(|all| all.contains(&sup));
    for (&concept, form) in &nnf.forms {
        let strict_subsumers: HashSet<_> = supers[&concept]
            .iter()
            .copied()
            .filter(|&sup| sup != concept && !is_a(sup, concept))
            .collect();
        for &parent in &form.is_a {
            assert!(
                strict_subsumers.contains(&parent),
                "a normal form parent must be a strict entailed subsumer"
            );
        }
        assert!(
            strict_subsumers.is_empty() == form.is_a.is_empty(),
            "a concept with strict entailed subsumers must keep at least one parent"
        );
        for &p in &form.is_a {
            for &q in &form.is_a {
                if p != q {
                    assert!(
                        !is_a(q, p),
                        "a normal form parent must not be implied by another"
                    );
                }
            }
        }
        // spec/14: attributes are sorted, deduplicated within each group, and
        // numbered contiguously (optional 0, then 1..=k with no gaps).
        assert!(
            form.attributes.windows(2).all(|w| {
                (w[0].group, w[0].type_id, w[0].destination_id)
                    < (w[1].group, w[1].type_id, w[1].destination_id)
            }),
            "normal form attributes must be strictly ordered with no duplicates"
        );
        let mut expected_group = 0u32;
        for attr in &form.attributes {
            if attr.group != expected_group {
                assert_eq!(
                    attr.group,
                    expected_group + 1,
                    "role groups must be numbered contiguously starting at 1"
                );
                expected_group = attr.group;
            }
        }
    }

    // spec/09 rule 5 & spec/14: necessary normal form generation is
    // deterministic regardless of input axiom order.
    let mut reversed = axioms;
    reversed.reverse();
    let nnf_reversed = necessary_normal_form(&reversed);
    assert_eq!(
        nnf.forms, nnf_reversed.forms,
        "necessary normal form must be independent of axiom order"
    );
});
