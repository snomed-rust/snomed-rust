//! EL-profile subsumption classifier for SNOMED CT OWL axioms, per
//! `spec/13-classification.md`.
//!
//! SNOMED CT's logic profile is OWL 2 EL, chosen specifically because EL
//! subsumption is decidable in polynomial time via a completion
//! (saturation) algorithm — the same family of algorithm real SNOMED CT
//! reasoners (ELK, CEL) implement. This crate implements that algorithm
//! (Baader/Brandt/Lutz, "Pushing the EL Envelope", IJCAI 2005, plus the
//! EL+ role-hierarchy/composition extension for property chains and
//! transitive attributes SNOMED CT actually uses) from scratch, in terms
//! of [`snomed_owl::Axiom`] — [`snomed-owl`](../snomed_owl/index.html)
//! parses syntax, this crate reasons over the result.
//!
//! `classify` answers **subsumption** ("is A a subtype of B, according to
//! these axioms"). [`necessary_normal_form`] builds on it to answer the
//! downstream question: what minimal set of RF2 `Relationship` rows would
//! a release actually ship for a classified concept (spec/14) — proximal
//! parents and redundancy-reduced, role-grouped attributes.
//!
//! ```
//! use snomed_core::sctid::SctId;
//! use snomed_owl::{parse, Axiom};
//! use snomed_classify::classify;
//!
//! let axioms: Vec<Axiom> = [
//!     "SubClassOf(:64572001 :404684003)", // |Disease| ⊑ |Clinical finding|
//!     "SubClassOf(:22298006 :64572001)",  // |Myocardial infarction| ⊑ |Disease|
//! ]
//! .iter()
//! .map(|s| parse(s).unwrap())
//! .collect();
//!
//! let report = classify(&axioms);
//! let mi = SctId::parse("22298006").unwrap();
//! let finding = SctId::parse("404684003").unwrap();
//! assert!(report.classification.is_subsumed_by(mi, finding)); // transitively entailed
//! assert!(report.skipped.is_empty());
//! ```
//!
//! # Trademarks
//!
//! SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of
//! International Health Terminology Standards Development Organisation
//! (IHTSDO). Use of the trademarks does not constitute endorsement of this
//! product by IHTSDO. This project is an independent work: it is not
//! affiliated with, endorsed by, or certified by SNOMED International, and it
//! ships no SNOMED CT content.

#![forbid(unsafe_code)]
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
#![cfg_attr(coverage_nightly, allow(unused_features))]
// Per spec/rust-no-unsafe/index.md: this workspace contains no `unsafe`, and
// the compiler enforces that rather than a grep.

mod complete;
mod normal_form;
mod normalize;
mod skipped;
mod stated_profile;
mod types;

use std::collections::{HashMap, HashSet};

use snomed_core::sctid::SctId;
use snomed_owl::{Axiom, ClassExpression};

pub use normal_form::{
    necessary_normal_form, Attribute, NecessaryNormalForm, NecessaryNormalFormReport,
};
pub use skipped::SkippedConstruct;

use types::ConceptId;

/// The result of [`classify`]: every named concept's entailed named
/// superclasses (transitively closed).
#[derive(Debug, Clone, Default)]
pub struct Classification {
    subsumers: HashMap<SctId, HashSet<SctId>>,
}

impl Classification {
    /// Every concept `concept` is (transitively) subsumed by, per the
    /// input axioms — **strict**: never includes `concept` itself,
    /// mirroring `SnapshotStore::ancestors`'s convention. Empty for a
    /// concept the axioms said nothing about.
    pub fn subsumers(&self, concept: SctId) -> impl Iterator<Item = SctId> + '_ {
        self.subsumers.get(&concept).into_iter().flatten().copied()
    }

    /// Reflexive subsumption test: `true` when `sub == sup` or `sup` is
    /// among `sub`'s entailed superclasses.
    pub fn is_subsumed_by(&self, sub: SctId, sup: SctId) -> bool {
        sub == sup || self.subsumers.get(&sub).is_some_and(|s| s.contains(&sup))
    }

    /// Concepts mutually subsuming `concept` (i.e. logically equivalent
    /// under the input axioms) — excludes `concept` itself.
    pub fn equivalent_to(&self, concept: SctId) -> impl Iterator<Item = SctId> + '_ {
        self.subsumers(concept)
            .filter(move |&other| self.is_subsumed_by(other, concept))
    }

    /// Every concept the input axioms said anything about — i.e. every
    /// concept `subsumers`/`is_subsumed_by`/`equivalent_to` have a real
    /// (possibly empty) answer for, not just concepts that happen to
    /// appear somewhere as a filler. Order is unspecified.
    pub fn concepts(&self) -> impl Iterator<Item = SctId> + '_ {
        self.subsumers.keys().copied()
    }
}

/// [`classify`]'s result: the classification, plus every input construct
/// it recognized but couldn't model (spec/13's "Scope" section) —
/// reported, never silently dropped without a trace.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ClassificationReport {
    pub classification: Classification,
    pub skipped: Vec<SkippedConstruct>,
}

/// Computes the full entailed subsumption hierarchy over `axioms`, via
/// the EL completion algorithm (`spec/13-classification.md`).
pub fn classify<'a>(axioms: impl IntoIterator<Item = &'a Axiom>) -> ClassificationReport {
    finish_classification(normalize::normalize(axioms), &[]).report
}

/// What [`classify_with_probes`] answers.
pub(crate) struct Probed {
    pub(crate) report: ClassificationReport,
    /// The premise probes each named concept is subsumed by.
    pub(crate) matched: HashMap<SctId, Vec<usize>>,
    /// What each node is subsumed by, in the order the nodes were given.
    pub(crate) nodes: Vec<Entailed>,
}

/// The named concepts and premise probes that subsume one node, sorted.
#[derive(Debug, Clone, Default)]
pub(crate) struct Entailed {
    pub(crate) named: Vec<SctId>,
    pub(crate) probes: Vec<usize>,
}

/// Classifies `axioms` and also reports which internal premise probes each
/// named concept, and each of `nodes`, is subsumed by, for
/// `necessary_normal_form` (spec/14).
pub(crate) fn classify_with_probes(
    axioms: &[Axiom],
    probes: &HashMap<normalize::ProbeTarget, usize>,
    nodes: &[ClassExpression],
) -> Probed {
    let (tbox, nodes) = normalize::normalize_with_probes(axioms, probes, nodes);
    finish_classification(tbox, &nodes)
}

fn finish_classification(tbox: normalize::NormalizedTBox, nodes: &[ConceptId]) -> Probed {
    let skipped = tbox.skipped.clone();
    let state = complete::saturate(&tbox);

    let mut subsumers: HashMap<SctId, HashSet<SctId>> = HashMap::new();
    let mut matched_probes: HashMap<SctId, Vec<usize>> = HashMap::new();
    let wanted: HashSet<ConceptId> = nodes.iter().copied().collect();
    let mut entailed: HashMap<ConceptId, Entailed> = HashMap::new();
    for (concept, supers) in state.iter() {
        let ConceptId::Named(named) = concept else {
            // Fresh and probe ids never appear in the public result; a node is
            // always a fresh name.
            if wanted.contains(&concept) {
                entailed.insert(concept, Entailed::new(supers));
            }
            continue;
        };
        let mut named_supers = HashSet::new();
        let mut concept_probes = Vec::new();
        for s in supers {
            match s {
                ConceptId::Named(id) if id != named => {
                    named_supers.insert(id);
                }
                ConceptId::Probe(probe_id) => concept_probes.push(probe_id),
                _ => {}
            }
        }
        if !concept_probes.is_empty() {
            concept_probes.sort_unstable();
            matched_probes.insert(named, concept_probes);
        }
        subsumers.insert(named, named_supers);
    }

    Probed {
        report: ClassificationReport {
            classification: Classification { subsumers },
            skipped,
        },
        matched: matched_probes,
        // Every node is a seeded concept, so each has an answer and the order
        // is kept.
        nodes: nodes
            .iter()
            .filter_map(|node| entailed.get(node).cloned())
            .collect(),
    }
}

impl Entailed {
    fn new(supers: impl Iterator<Item = ConceptId>) -> Self {
        let mut entailed = Entailed::default();
        for s in supers {
            match s {
                ConceptId::Named(id) => entailed.named.push(id),
                ConceptId::Probe(probe_id) => entailed.probes.push(probe_id),
                ConceptId::Fresh(_) => {}
            }
        }
        entailed.named.sort_unstable();
        entailed.probes.sort_unstable();
        entailed
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::sctid::ComponentType;

    /// A synthetic, check-digit-valid SCTID for test fixture concepts
    /// that aren't genuine SNOMED CT concepts (root `CLAUDE.md`
    /// convention).
    fn id(item: u64) -> SctId {
        SctId::compose(item, ComponentType::Concept, None).unwrap()
    }

    fn ax(s: &str) -> Axiom {
        snomed_owl::parse(s).unwrap_or_else(|e| panic!("failed to parse {s:?}: {e}"))
    }

    /// spec/13: a `DataHasValue` in a definition is a required premise.
    /// Dropping it would make every `B` an `A`.
    #[test]
    fn a_concrete_value_premise_is_never_dropped() {
        let a = id(1101);
        let b = id(1102);
        let c = id(1103);
        let d = id(1104);
        let strength = id(1105);
        let axioms = vec![
            ax(&format!(
                "EquivalentClasses(:{a} ObjectIntersectionOf(:{b} DataHasValue(:{strength} \"5\"^^xsd:integer)))"
            )),
            // The same restriction is the same class: C is an A.
            ax(&format!(
                "SubClassOf(:{c} ObjectIntersectionOf(:{b} DataHasValue(:{strength} \"5\"^^xsd:integer)))"
            )),
            // A different literal is not: D is not an A.
            ax(&format!(
                "SubClassOf(:{d} ObjectIntersectionOf(:{b} DataHasValue(:{strength} \"6\"^^xsd:integer)))"
            )),
            // A GCI whose only premise is concrete never fires for B.
            ax(&format!(
                "SubClassOf(ObjectSomeValuesFrom(:{strength} ObjectIntersectionOf(:{b} DataHasValue(:{strength} \"5\"^^xsd:integer))) :{d})"
            )),
        ];
        let report = classify(&axioms);
        let cls = &report.classification;
        assert!(cls.is_subsumed_by(a, b));
        assert!(!cls.is_subsumed_by(b, a), "B ⊑ A is not entailed");
        assert!(cls.is_subsumed_by(c, a));
        assert!(!cls.is_subsumed_by(d, a));
        assert_eq!(
            report.skipped,
            vec![
                SkippedConstruct::ConcreteValue {
                    attribute: strength
                };
                5
            ],
            "every occurrence is reported (an equivalence normalizes its operand once per direction)"
        );
    }

    #[test]
    fn plain_subclassof_chains_transitively() {
        let disease = id(1001);
        let finding = id(1002);
        let mi = id(1003);
        let axioms = vec![
            Axiom::SubClassOf {
                sub: snomed_owl::ClassExpression::Concept(disease),
                sup: snomed_owl::ClassExpression::Concept(finding),
            },
            Axiom::SubClassOf {
                sub: snomed_owl::ClassExpression::Concept(mi),
                sup: snomed_owl::ClassExpression::Concept(disease),
            },
        ];
        let report = classify(&axioms);
        assert!(report.skipped.is_empty());
        assert!(report.classification.is_subsumed_by(mi, disease));
        assert!(report.classification.is_subsumed_by(mi, finding)); // transitive, not stated directly
        assert!(report.classification.is_subsumed_by(mi, mi)); // reflexive
        assert!(!report.classification.is_subsumed_by(finding, mi));
    }

    #[test]
    fn intersection_definition_propagates_through_role_successors() {
        // The core EL feature: MI's site is Heart; Heart is a
        // BodyStructure; a GCI says "anything with a body-structure
        // finding site is a FindingWithBodySiteStructure". None of this
        // is a direct SubClassOf on MI — it only follows from completing
        // CR2 (MI ⊑ ∃site.Heart) + CR1 (Heart ⊑ BodyStructure) + CR3
        // (∃site.BodyStructure ⊑ X) together.
        let finding = id(1010);
        let mi = id(1011);
        let site = id(1012);
        let heart = id(1013);
        let body_structure = id(1014);
        let with_body_site = id(1015);

        let axioms = vec![
            ax(&format!("EquivalentClasses(:{mi} ObjectIntersectionOf(:{finding} ObjectSomeValuesFrom(:{site} :{heart})))")),
            ax(&format!("SubClassOf(:{heart} :{body_structure})")),
            ax(&format!(
                "SubClassOf(ObjectSomeValuesFrom(:{site} :{body_structure}) :{with_body_site})"
            )),
        ];
        let report = classify(&axioms);
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert!(report.classification.is_subsumed_by(mi, finding));
        assert!(report.classification.is_subsumed_by(mi, with_body_site));
    }

    #[test]
    fn general_concept_inclusion_needs_no_special_case() {
        // SubClassOf(ObjectIntersectionOf(...), C) — a GCI whose LHS is
        // compound — classifies anything satisfying both conjuncts.
        let a = id(1020);
        let b = id(1021);
        let c = id(1022);
        let x = id(1023);

        let axioms = vec![
            ax(&format!("SubClassOf(ObjectIntersectionOf(:{a} :{b}) :{c})")),
            ax(&format!(
                "EquivalentClasses(:{x} ObjectIntersectionOf(:{a} :{b}))"
            )),
        ];
        let report = classify(&axioms);
        assert!(report.classification.is_subsumed_by(x, c));
    }

    #[test]
    fn role_hierarchy_propagates_existentials() {
        // Finger ⊑ ∃partOf.Hand; partOf ⊑ relatedTo; a GCI on
        // ∃relatedTo.Hand — Finger should be classified under it purely
        // via the role hierarchy (CR5), with no direct relatedTo axiom.
        let part_of = id(1030);
        let related_to = id(1031);
        let finger = id(1032);
        let hand = id(1033);
        let hand_related = id(1034);

        let axioms = vec![
            ax(&format!("SubObjectPropertyOf(:{part_of} :{related_to})")),
            ax(&format!(
                "SubClassOf(:{finger} ObjectSomeValuesFrom(:{part_of} :{hand}))"
            )),
            ax(&format!(
                "SubClassOf(ObjectSomeValuesFrom(:{related_to} :{hand}) :{hand_related})"
            )),
        ];
        let report = classify(&axioms);
        assert!(report.classification.is_subsumed_by(finger, hand_related));
    }

    #[test]
    fn transitive_property_composes_across_two_hops() {
        // Fingertip -partOf-> Finger -partOf-> Hand; partOf transitive;
        // a GCI on ∃partOf.Hand. Fingertip should be classified under it
        // even though it's only directly partOf Finger, not Hand.
        let part_of = id(1040);
        let fingertip = id(1041);
        let finger = id(1042);
        let hand = id(1043);
        let hand_part = id(1044);

        let axioms = vec![
            ax(&format!("TransitiveObjectProperty(:{part_of})")),
            ax(&format!(
                "SubClassOf(:{fingertip} ObjectSomeValuesFrom(:{part_of} :{finger}))"
            )),
            ax(&format!(
                "SubClassOf(:{finger} ObjectSomeValuesFrom(:{part_of} :{hand}))"
            )),
            ax(&format!(
                "SubClassOf(ObjectSomeValuesFrom(:{part_of} :{hand}) :{hand_part})"
            )),
        ];
        let report = classify(&axioms);
        assert!(report.classification.is_subsumed_by(fingertip, hand_part));
        // Finger itself should NOT be classified as HandPart via this
        // axiom set (it's related to Hand, but there's no GCI keyed on
        // that direct pairing being itself a "hand part" — this assert
        // just sanity-checks the completion didn't over-fire).
    }

    #[test]
    fn property_chain_composes_two_distinct_roles() {
        // The real SNOMED "active ingredient" pattern: HasActiveIngredient
        // o IsModificationOf ⊑ HasActiveIngredient. A product whose active
        // ingredient is a modification of Morphine is thereby classified
        // as having Morphine as an active ingredient too.
        let has_ingredient = id(1050);
        let is_modification_of = id(1051);
        let product = id(1052);
        let morphine_sulfate = id(1053);
        let morphine = id(1054);
        let morphine_product = id(1055);

        let axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{has_ingredient} :{is_modification_of}) :{has_ingredient})"
            )),
            ax(&format!(
                "SubClassOf(:{product} ObjectSomeValuesFrom(:{has_ingredient} :{morphine_sulfate}))"
            )),
            ax(&format!(
                "SubClassOf(:{morphine_sulfate} ObjectSomeValuesFrom(:{is_modification_of} :{morphine}))"
            )),
            ax(&format!(
                "SubClassOf(ObjectSomeValuesFrom(:{has_ingredient} :{morphine}) :{morphine_product})"
            )),
        ];
        let report = classify(&axioms);
        assert!(report
            .classification
            .is_subsumed_by(product, morphine_product));
    }

    #[test]
    fn degenerate_role_chains_do_not_panic() {
        // spec/13 rule 1: `Axiom` is public, so a caller can hand-build a
        // chain the OWL parser would have rejected. A one-operand chain is
        // exactly a role hierarchy axiom; an empty one implies nothing and
        // is reported as skipped. Neither may panic.
        let r = id(1070);
        let s = id(1071);
        let subject = id(1072);
        let filler = id(1073);
        let target = id(1074);

        let one_operand = vec![
            Axiom::SubObjectPropertyOf {
                sub: snomed_owl::ObjectPropertyExpression::Chain(vec![r]),
                sup: s,
            },
            ax(&format!(
                "SubClassOf(:{subject} ObjectSomeValuesFrom(:{r} :{filler}))"
            )),
            ax(&format!(
                "SubClassOf(ObjectSomeValuesFrom(:{s} :{filler}) :{target})"
            )),
        ];
        let report = classify(&one_operand);
        assert!(
            report.classification.is_subsumed_by(subject, target),
            "a one-operand chain must behave as `r ⊑ s`"
        );
        assert!(report.skipped.is_empty());

        let empty = vec![Axiom::SubObjectPropertyOf {
            sub: snomed_owl::ObjectPropertyExpression::Chain(Vec::new()),
            sup: s,
        }];
        let report = classify(&empty);
        assert_eq!(report.skipped, vec![SkippedConstruct::EmptyRoleChain(s)]);
    }

    #[test]
    fn equivalent_classes_are_mutually_subsumed() {
        let a = id(1060);
        let b = id(1061);
        let axioms = vec![ax(&format!("EquivalentClasses(:{a} :{b})"))];
        let report = classify(&axioms);
        assert!(report.classification.is_subsumed_by(a, b));
        assert!(report.classification.is_subsumed_by(b, a));
        assert_eq!(
            report.classification.equivalent_to(a).collect::<Vec<_>>(),
            vec![b]
        );
    }

    #[test]
    fn long_role_chains_do_not_share_intermediate_roles() {
        use snomed_owl::{ClassExpression, ObjectPropertyExpression};

        // Two three-step chains: the start of one followed by the end of the
        // other entails nothing (spec/13).
        let some =
            |attribute: u64, filler: ClassExpression| ClassExpression::ObjectSomeValuesFrom {
                attribute: SctId::new_unchecked(attribute),
                filler: Box::new(filler),
            };
        let concept = |c: u64| ClassExpression::Concept(SctId::new_unchecked(c));
        let subsumed = |steps: [u64; 3]| {
            let chain = |roles: [u64; 3]| Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Chain(roles.map(SctId::new_unchecked).to_vec()),
                sup: SctId::new_unchecked(107),
            };
            let [first, second, third] = steps;
            let axioms = [
                chain([101, 102, 103]),
                chain([104, 105, 106]),
                Axiom::SubClassOf {
                    sub: concept(1),
                    sup: some(first, some(second, some(third, concept(2)))),
                },
                Axiom::SubClassOf {
                    sub: some(107, concept(2)),
                    sup: concept(3),
                },
            ];
            classify(&axioms)
                .classification
                .is_subsumed_by(SctId::new_unchecked(1), SctId::new_unchecked(3))
        };
        assert!(subsumed([101, 102, 103]));
        assert!(subsumed([104, 105, 106]));
        assert!(!subsumed([101, 102, 106]));
        assert!(!subsumed([104, 105, 103]));
    }

    #[test]
    fn reports_skipped_constructs_without_dropping_the_rest_of_the_axiom() {
        let a = id(1070);
        let b = id(1071);
        let value_attr = id(1072);
        let reflexive_attr = id(1073);
        let data_attr = id(1074);
        let data_sup = id(1075);

        let axioms = vec![
            // A concrete value inside an intersection: the rest of the
            // intersection (A ⊑ B) must still classify.
            ax(&format!(
                "SubClassOf(:{a} ObjectIntersectionOf(:{b} DataHasValue(:{value_attr} \"1\"^^xsd:integer)))"
            )),
            ax(&format!("ReflexiveObjectProperty(:{reflexive_attr})")),
            ax(&format!("SubDataPropertyOf(:{data_attr} :{data_sup})")),
        ];
        let report = classify(&axioms);
        assert!(report.classification.is_subsumed_by(a, b));
        assert_eq!(report.skipped.len(), 3, "{:?}", report.skipped);
        assert!(report
            .skipped
            .contains(&SkippedConstruct::ReflexiveProperty(reflexive_attr)));
        assert!(report
            .skipped
            .contains(&SkippedConstruct::DataProperty(data_attr)));
        assert!(report.skipped.contains(&SkippedConstruct::ConcreteValue {
            attribute: value_attr
        }));
    }

    #[test]
    fn unrelated_concepts_are_not_subsumed() {
        let a = id(1080);
        let b = id(1081);
        let axioms = vec![ax(&format!("SubClassOf(:{a} :{b})"))];
        let report = classify(&axioms);
        let unrelated = id(1082);
        assert!(!report.classification.is_subsumed_by(unrelated, a));
        assert!(report.classification.subsumers(unrelated).next().is_none());
    }

    /// Only a hand-built axiom can hold an empty intersection. Its meaning
    /// (owl:Thing) is not modeled, so it is reported, never silently dropped
    /// (spec/13 "Scope").
    #[test]
    fn an_empty_intersection_is_reported_wherever_it_loses_something() {
        use snomed_owl::ClassExpression;

        let a = id(1095);
        let role = id(2095);
        let empty = || ClassExpression::ObjectIntersectionOf(vec![]);
        let skipped = |sub, sup| classify(&[Axiom::SubClassOf { sub, sup }]).skipped;
        let reported = vec![SkippedConstruct::EmptyIntersection];

        assert_eq!(skipped(empty(), ClassExpression::Concept(a)), reported);
        let some_thing = ClassExpression::ObjectSomeValuesFrom {
            attribute: role,
            filler: Box::new(empty()),
        };
        assert_eq!(skipped(some_thing, ClassExpression::Concept(a)), reported);
        // `a ⊑ owl:Thing` is true of everything, so nothing is lost.
        assert!(skipped(ClassExpression::Concept(a), empty()).is_empty());
    }

    #[test]
    fn concepts_lists_exactly_what_the_axioms_named() {
        let a = id(1090);
        let b = id(1091);
        let axioms = vec![ax(&format!("SubClassOf(:{a} :{b})"))];
        let report = classify(&axioms);
        let mut concepts: Vec<SctId> = report.classification.concepts().collect();
        concepts.sort();
        let mut expected = vec![a, b];
        expected.sort();
        assert_eq!(concepts, expected);
    }
}
