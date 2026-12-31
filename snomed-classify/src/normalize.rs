//! Structural transformation from `snomed_owl::Axiom`s into the EL normal
//! forms (NF1–NF3, role hierarchy, role composition) `spec/13-classification.md`
//! defines.

use std::collections::{HashMap, HashSet};

use snomed_core::sctid::SctId;
use snomed_owl::{Axiom, ClassExpression, ObjectPropertyExpression};

use crate::skipped::SkippedConstruct;
use crate::types::{ConceptId, RoleId};

/// Identifies a subsumption step `(axiom_index, step)` that can carry an
/// internal premise probe during normalization.
pub(crate) type ProbeTarget = (usize, usize);

/// Maximum class-expression nesting depth normalized recursively (matching
/// `snomed-owl`'s parser limit). Deeper hand-built `Axiom`s are reported
/// via [`SkippedConstruct::ExcessiveNesting`] rather than overflowing the
/// call stack (spec/13 rule 1).
const MAX_EXPRESSION_DEPTH: usize = 100;

/// The normalized TBox, plus every concept/role id (named or fresh) that
/// needs a seeded entry in the completion state.
#[derive(Debug, Default)]
pub(crate) struct NormalizedTBox {
    /// `A1 ⊓ ... ⊓ An ⊑ B` rules (NF1).
    pub(crate) nf1: Vec<(Vec<ConceptId>, ConceptId)>,
    /// `A ⊑ ∃r.B` rules (NF2), as `(A, r, B)`.
    pub(crate) nf2: Vec<(ConceptId, RoleId, ConceptId)>,
    /// `∃r.A ⊑ B` rules (NF3), as `(r, A, B)`. Each `B` is the fresh name
    /// of its one `∃r.A`, which `complete.rs` relies on (spec/13 rule 3).
    pub(crate) nf3: Vec<(RoleId, ConceptId, ConceptId)>,
    /// `r ⊑ s` role hierarchy axioms.
    pub(crate) role_hierarchy: Vec<(SctId, SctId)>,
    /// `r ∘ s ⊑ t` role composition axioms.
    pub(crate) role_composition: Vec<(RoleId, RoleId, RoleId)>,
    /// Every concept id (named, fresh, or probe) that appeared anywhere —
    /// the seed set for completion.
    pub(crate) all_concepts: HashSet<ConceptId>,
    pub(crate) skipped: Vec<SkippedConstruct>,
}

struct Normalizer {
    tbox: NormalizedTBox,
    next_fresh_concept: u32,
    next_fresh_role: u32,
    /// One atom per distinct `DataHasValue(attribute, literal)` class, keyed
    /// by `(attribute, value, datatype)` exactly as written (spec/13).
    data_atoms: HashMap<(SctId, String, String), ConceptId>,
    /// The fresh name of each distinct `∃attribute.filler` (spec/13 rule 2).
    existentials: HashMap<(RoleId, ConceptId), ConceptId>,
    /// The fresh name of each distinct intersection, keyed by its sorted,
    /// de-duplicated conjuncts (spec/13 rule 2).
    intersections: HashMap<Vec<ConceptId>, ConceptId>,
}

pub(crate) fn normalize<'a>(axioms: impl IntoIterator<Item = &'a Axiom>) -> NormalizedTBox {
    normalize_inner(axioms, &HashMap::new(), &[]).0
}

/// Also names the conjunction of each of `nodes`, so that completion answers
/// what it is subsumed by. A name the axioms already gave that expression is
/// reused (spec/13 rule 2), and a new one changes no named concept's answer.
pub(crate) fn normalize_with_probes(
    axioms: &[Axiom],
    probes: &HashMap<ProbeTarget, usize>,
    nodes: &[ClassExpression],
) -> (NormalizedTBox, Vec<ConceptId>) {
    normalize_inner(axioms, probes, nodes)
}

fn normalize_inner<'a>(
    axioms: impl IntoIterator<Item = &'a Axiom>,
    probes: &HashMap<ProbeTarget, usize>,
    nodes: &[ClassExpression],
) -> (NormalizedTBox, Vec<ConceptId>) {
    let mut n = Normalizer {
        tbox: NormalizedTBox::default(),
        next_fresh_concept: 0,
        next_fresh_role: 0,
        data_atoms: HashMap::new(),
        existentials: HashMap::new(),
        intersections: HashMap::new(),
    };
    for (index, axiom) in axioms.into_iter().enumerate() {
        n.add_axiom(index, axiom, probes);
    }
    let nodes = nodes
        .iter()
        .map(|node| n.normalize_concept_to_id(node, 0))
        .collect();
    n.reuse_existential_names();
    (n.tbox, nodes)
}

impl Normalizer {
    fn fresh_concept(&mut self) -> ConceptId {
        let id = ConceptId::Fresh(self.next_fresh_concept);
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: fresh concept count is bounded by input AST node count (< u32::MAX)"
        )]
        {
            self.next_fresh_concept += 1;
        }
        self.seed(id);
        id
    }

    /// The atom standing for `DataHasValue(attribute, value)`: concrete
    /// values are not reasoned about, but the restriction is never dropped.
    /// Dropping it from a premise (`B ⊓ DataHasValue(..) ⊑ A` becoming
    /// `B ⊑ A`) would entail subsumptions the axioms do not (spec/13). An
    /// identical restriction is the identical class, so occurrences share
    /// one atom; anything else (another literal, a data-property hierarchy)
    /// never relates to it — sound, and incomplete only for concrete values.
    /// Every occurrence is still reported as skipped.
    fn data_atom(&mut self, attribute: SctId, value: &snomed_owl::Literal) -> ConceptId {
        self.tbox
            .skipped
            .push(SkippedConstruct::ConcreteValue { attribute });
        let key = (attribute, value.value.clone(), value.datatype.clone());
        if let Some(&atom) = self.data_atoms.get(&key) {
            return atom;
        }
        let atom = self.fresh_concept();
        self.data_atoms.insert(key, atom);
        atom
    }

    fn fresh_role(&mut self) -> RoleId {
        let id = RoleId::Fresh(self.next_fresh_role);
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: fresh role count is bounded by input chain length (< u32::MAX)"
        )]
        {
            self.next_fresh_role += 1;
        }
        id
    }

    /// Turns `A ⊑ ∃r.B` into `A ⊑ F` where `F` is the fresh name of `∃r.B`
    /// (spec/13 rule 2). A concept that is already an `F` then learns nothing
    /// new from being an `A`, instead of gaining one more link to `B`. Runs
    /// last, because a later axiom may be the one that names `∃r.B`.
    fn reuse_existential_names(&mut self) {
        for (a, r, b) in std::mem::take(&mut self.tbox.nf2) {
            match self.existentials.get(&(r, b)) {
                Some(&f) if f != a => self.tbox.nf1.push((vec![a], f)),
                _ => self.tbox.nf2.push((a, r, b)),
            }
        }
    }

    fn seed(&mut self, id: ConceptId) {
        self.tbox.all_concepts.insert(id);
    }

    fn named(&mut self, id: SctId) -> ConceptId {
        let c = ConceptId::Named(id);
        self.seed(c);
        c
    }

    fn add_axiom(
        &mut self,
        axiom_index: usize,
        axiom: &Axiom,
        probes: &HashMap<ProbeTarget, usize>,
    ) {
        match axiom {
            Axiom::SubClassOf { sub, sup } => {
                self.add_subclass_of(sub, sup, probes.get(&(axiom_index, 0)).copied());
            }
            Axiom::EquivalentClasses(ops) => {
                // A cycle of pairwise SubClassOf axioms is sufficient for
                // full mutual subsumption — the completion algorithm's
                // own transitive rule-firing does the rest (spec/13).
                let next = ops.iter().cycle().skip(1);
                for (i, (sub, sup)) in ops.iter().zip(next).enumerate() {
                    self.add_subclass_of(sub, sup, probes.get(&(axiom_index, i)).copied());
                }
            }
            Axiom::SubObjectPropertyOf { sub, sup } => match sub {
                ObjectPropertyExpression::Named(r) => {
                    self.tbox.role_hierarchy.push((*r, *sup));
                }
                ObjectPropertyExpression::Chain(ids) => self.add_role_chain(ids, *sup),
            },
            Axiom::SubDataPropertyOf { sub, .. } => {
                self.tbox.skipped.push(SkippedConstruct::DataProperty(*sub));
            }
            Axiom::TransitiveObjectProperty(r) => {
                let rid = RoleId::Named(*r);
                self.tbox.role_composition.push((rid, rid, rid));
            }
            Axiom::ReflexiveObjectProperty(r) => {
                self.tbox
                    .skipped
                    .push(SkippedConstruct::ReflexiveProperty(*r));
            }
        }
    }

    /// Folds an `ObjectPropertyChain` of any length into binary role
    /// compositions, introducing fresh intermediate roles as needed
    /// (length 2 — SNOMED's only observed real usage, spec/12 — needs
    /// none).
    ///
    /// `snomed-owl`'s parser rejects a chain with fewer than two operands,
    /// but `Axiom` is a public type a caller can build by hand, so the
    /// degenerate lengths are handled rather than left to panic
    /// (spec/13 rule 1): one operand is exactly a role hierarchy axiom,
    /// and zero operands say nothing at all and are reported as skipped.
    fn add_role_chain(&mut self, ids: &[SctId], target: SctId) {
        match ids {
            [] => {
                self.tbox
                    .skipped
                    .push(SkippedConstruct::EmptyRoleChain(target));
            }
            [only] => {
                self.tbox.role_hierarchy.push((*only, target));
            }
            [first, middle @ .., last] => {
                let mut acc = RoleId::Named(*first);
                for &next in middle {
                    let fresh = self.fresh_role();
                    self.tbox
                        .role_composition
                        .push((acc, RoleId::Named(next), fresh));
                    acc = fresh;
                }
                self.tbox
                    .role_composition
                    .push((acc, RoleId::Named(*last), RoleId::Named(target)));
            }
        }
    }

    fn add_subclass_of(
        &mut self,
        sub: &ClassExpression,
        sup: &ClassExpression,
        probe: Option<usize>,
    ) {
        let conjuncts = self.normalize_conjuncts(sub);
        if conjuncts.is_empty() {
            // Only an empty intersection has no conjuncts (spec/13 scope).
            self.tbox.skipped.push(SkippedConstruct::EmptyIntersection);
            return;
        }
        if let Some(probe_id) = probe {
            let target = ConceptId::Probe(probe_id);
            self.seed(target);
            self.tbox.nf1.push((conjuncts.clone(), target));
        }
        self.emit_subsumption(&conjuncts, sup, 0);
    }

    /// Flattens a top-level `ObjectIntersectionOf` into its conjunct
    /// concept ids (recursively normalizing each operand); any other
    /// expression normalizes to a single-element list.
    fn normalize_conjuncts(&mut self, expr: &ClassExpression) -> Vec<ConceptId> {
        match expr {
            ClassExpression::ObjectIntersectionOf(ops) => ops
                .iter()
                .map(|op| self.normalize_concept_to_id(op, 1))
                .collect(),
            other => vec![self.normalize_concept_to_id(other, 0)],
        }
    }

    /// Converts any class expression into a single concept id, defining
    /// a fresh name equivalent to it (in both directions) when it isn't
    /// already a plain concept reference. Identical expressions share one
    /// name: with one per occurrence, every concept stating a common
    /// attribute value would be a subsumee of every copy (spec/13 rule 2).
    fn normalize_concept_to_id(&mut self, expr: &ClassExpression, depth: usize) -> ConceptId {
        if depth >= MAX_EXPRESSION_DEPTH {
            self.tbox.skipped.push(SkippedConstruct::ExcessiveNesting {
                limit: MAX_EXPRESSION_DEPTH,
            });
            return self.fresh_concept();
        }
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: depth < MAX_EXPRESSION_DEPTH = 100 checked immediately above"
        )]
        let next_depth = depth + 1;
        match expr {
            ClassExpression::Concept(id) => self.named(*id),
            ClassExpression::ObjectIntersectionOf(ops) => {
                let mut conjuncts: Vec<ConceptId> = ops
                    .iter()
                    .map(|op| self.normalize_concept_to_id(op, next_depth))
                    .collect();
                conjuncts.sort_unstable();
                conjuncts.dedup();
                match conjuncts.as_slice() {
                    [] => {
                        // A hand-built empty intersection: an opaque atom.
                        self.tbox.skipped.push(SkippedConstruct::EmptyIntersection);
                        self.fresh_concept()
                    }
                    [single] => *single,
                    _ => {
                        if let Some(&shared) = self.intersections.get(&conjuncts) {
                            return shared;
                        }
                        let fresh = self.fresh_concept();
                        self.intersections.insert(conjuncts.clone(), fresh);
                        self.tbox.nf1.push((conjuncts.clone(), fresh)); // conjunction ⊑ F
                        for c in conjuncts {
                            self.tbox.nf1.push((vec![fresh], c)); // F ⊑ each conjunct
                        }
                        fresh
                    }
                }
            }
            ClassExpression::ObjectSomeValuesFrom { attribute, filler } => {
                let filler_id = self.normalize_concept_to_id(filler, next_depth);
                let role = RoleId::Named(*attribute);
                if let Some(&shared) = self.existentials.get(&(role, filler_id)) {
                    return shared;
                }
                let fresh = self.fresh_concept();
                self.existentials.insert((role, filler_id), fresh);
                self.tbox.nf2.push((fresh, role, filler_id)); // F ⊑ ∃r.D
                self.tbox.nf3.push((role, filler_id, fresh)); // ∃r.D ⊑ F
                fresh
            }
            ClassExpression::DataHasValue { attribute, value } => self.data_atom(*attribute, value),
        }
    }

    /// Distributes `sup` (a class expression appearing on the right of a
    /// `SubClassOf`, or reached recursively while distributing a
    /// top-level intersection) into NF1/NF2 rules keyed by `conjuncts`.
    fn emit_subsumption(&mut self, conjuncts: &[ConceptId], sup: &ClassExpression, depth: usize) {
        if depth >= MAX_EXPRESSION_DEPTH {
            self.tbox.skipped.push(SkippedConstruct::ExcessiveNesting {
                limit: MAX_EXPRESSION_DEPTH,
            });
            return;
        }
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: depth < MAX_EXPRESSION_DEPTH = 100 checked immediately above"
        )]
        let next_depth = depth + 1;
        match sup {
            ClassExpression::Concept(id) => {
                let target = self.named(*id);
                self.tbox.nf1.push((conjuncts.to_vec(), target));
            }
            ClassExpression::ObjectIntersectionOf(ops) => {
                // Stating a wide left side once per operand made completion
                // cubic in the width, so name it once. Only the conjunction
                // -> name direction is needed: nothing derives the conjuncts
                // back from this name.
                let name;
                let conjuncts = if conjuncts.len() > 1 && ops.len() > 1 {
                    let fresh = self.fresh_concept();
                    self.tbox.nf1.push((conjuncts.to_vec(), fresh));
                    name = [fresh];
                    &name[..]
                } else {
                    conjuncts
                };
                for op in ops {
                    self.emit_subsumption(conjuncts, op, next_depth);
                }
            }
            ClassExpression::ObjectSomeValuesFrom { attribute, filler } => {
                let filler_id = self.normalize_concept_to_id(filler, next_depth);
                let role = RoleId::Named(*attribute);
                let source = match conjuncts {
                    [single] => *single,
                    _ => {
                        // Multiple conjuncts on the left, existential on
                        // the right: NF2 needs a single source concept,
                        // so introduce one standing for "all conjuncts
                        // hold". Only the conjunction -> fresh direction
                        // is needed here (nothing needs to derive the
                        // conjuncts back out of this particular fresh
                        // name).
                        let fresh = self.fresh_concept();
                        self.tbox.nf1.push((conjuncts.to_vec(), fresh));
                        fresh
                    }
                };
                self.tbox.nf2.push((source, role, filler_id));
            }
            ClassExpression::DataHasValue { attribute, value } => {
                let atom = self.data_atom(*attribute, value);
                self.tbox.nf1.push((conjuncts.to_vec(), atom));
            }
        }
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

    fn concrete(attribute: SctId) -> ClassExpression {
        ClassExpression::DataHasValue {
            attribute,
            value: Literal {
                value: "1".to_string(),
                datatype: "xsd:integer".to_string(),
            },
        }
    }

    /// Concepts that state the same nested expression share one fresh name
    /// per distinct sub-expression. One name per occurrence would make every
    /// concept a subsumee of every copy, which is quadratic (spec/13 rule 2).
    /// One wide axiom must not repeat its left side for each conjunct on its
    /// right, which made completion cubic in the width.
    #[test]
    fn a_wide_left_side_is_stated_once() {
        const WIDTH: u64 = 100;
        let concepts = |first: u64| {
            ClassExpression::ObjectIntersectionOf(
                (first..)
                    .take(100)
                    .map(|item| ClassExpression::Concept(id(item)))
                    .collect(),
            )
        };
        let tbox = normalize(&[Axiom::SubClassOf {
            sub: concepts(1000),
            sup: concepts(2000),
        }]);
        let stated = tbox.nf1.iter().try_fold(0_usize, |total, (conjuncts, _)| {
            total.checked_add(conjuncts.len())
        });
        assert_eq!(stated, Some(200));
        assert_eq!(u64::try_from(tbox.nf1.len()), Ok(WIDTH + 1));
    }

    #[test]
    fn identical_nested_expressions_share_one_fresh_name() {
        let named = |item| ClassExpression::Concept(id(item));
        let some = |attribute, filler| ClassExpression::ObjectSomeValuesFrom {
            attribute: id(attribute),
            filler: Box::new(filler),
        };
        let both = |a, b| ClassExpression::ObjectIntersectionOf(vec![a, b]);
        let site = || some(2001, named(3001));
        let method = || some(2002, named(3002));
        let fresh = |axioms: &[Axiom]| {
            normalize(axioms)
                .all_concepts
                .iter()
                .filter(|c| matches!(c, ConceptId::Fresh(_)))
                .count()
        };
        let concepts = |filler: &dyn Fn(u64) -> ClassExpression| -> Vec<Axiom> {
            (0..50)
                .map(|i| Axiom::SubClassOf {
                    sub: named(1000 + i),
                    sup: some(2000, filler(i)),
                })
                .collect()
        };

        assert_eq!(fresh(&concepts(&|_| site())), 1);
        // Two existentials and their intersection, whatever the operand order
        // and however often an operand is repeated.
        let grouped = concepts(&|i| match i % 3 {
            0 => both(site(), method()),
            1 => both(method(), site()),
            _ => both(both(site(), site()), method()),
        });
        assert_eq!(fresh(&grouped), 3);
        // A different value is a different expression.
        assert_eq!(fresh(&concepts(&|i| some(2001, named(3000 + i)))), 50);
    }

    /// A hand-built empty `ObjectIntersectionOf` (owl:Thing) as a whole
    /// premise says nothing classifiable; as a filler it becomes a fresh
    /// atom. Neither panics (spec/13 rule 1).
    #[test]
    fn empty_intersections_normalize_without_rules_or_panics() {
        let a = id(1005);
        let role = id(2002);
        let premise_only = normalize(&[Axiom::SubClassOf {
            sub: ClassExpression::ObjectIntersectionOf(vec![]),
            sup: ClassExpression::Concept(a),
        }]);
        assert!(premise_only.nf1.is_empty());

        let filler = normalize(&[Axiom::SubClassOf {
            sub: ClassExpression::Concept(a),
            sup: ClassExpression::ObjectSomeValuesFrom {
                attribute: role,
                filler: Box::new(ClassExpression::ObjectIntersectionOf(vec![])),
            },
        }]);
        assert_eq!(filler.nf2.len(), 1);
        assert!(matches!(filler.nf2[0].2, ConceptId::Fresh(_)));
    }

    #[test]
    fn normalizes_long_and_degenerate_public_ast_shapes_without_panicking() {
        let a = id(1001);
        let b = id(1002);
        let c = id(1003);
        let d = id(1004);
        let role = id(2001);
        let axioms = vec![
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Chain(vec![]),
                sup: role,
            },
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Chain(vec![a]),
                sup: role,
            },
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Chain(vec![a, b, c, d]),
                sup: role,
            },
            Axiom::SubClassOf {
                sub: concrete(role),
                sup: ClassExpression::Concept(a),
            },
            Axiom::SubClassOf {
                sub: ClassExpression::ObjectIntersectionOf(vec![
                    ClassExpression::Concept(a),
                    ClassExpression::Concept(b),
                ]),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: role,
                    filler: Box::new(ClassExpression::Concept(c)),
                },
            },
            Axiom::SubClassOf {
                sub: ClassExpression::Concept(a),
                sup: concrete(role),
            },
            Axiom::SubClassOf {
                sub: ClassExpression::Concept(a),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: role,
                    filler: Box::new(ClassExpression::ObjectIntersectionOf(vec![concrete(role)])),
                },
            },
            Axiom::SubClassOf {
                sub: ClassExpression::Concept(a),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: role,
                    filler: Box::new(ClassExpression::ObjectIntersectionOf(vec![
                        ClassExpression::Concept(b),
                        concrete(role),
                    ])),
                },
            },
        ];

        let normalized = normalize(&axioms);
        assert_eq!(normalized.role_composition.len(), 3);
        assert!(!normalized.nf1.is_empty());
        assert!(!normalized.nf2.is_empty());
        assert!(normalized.skipped.len() >= 3);
    }

    #[test]
    fn deeply_nested_hand_built_axioms_report_excessive_nesting_without_stack_overflow() {
        let a = id(8101);
        let b = id(8102);
        let role = id(8103);

        // Deep existential chain on the left (`normalize_concept_to_id`).
        let mut deep_left = ClassExpression::Concept(a);
        for _ in 0..=MAX_EXPRESSION_DEPTH {
            deep_left = ClassExpression::ObjectSomeValuesFrom {
                attribute: role,
                filler: Box::new(deep_left),
            };
        }

        // Deep nested intersection on the right (`emit_subsumption`).
        let mut deep_right = ClassExpression::Concept(b);
        for _ in 0..=MAX_EXPRESSION_DEPTH {
            deep_right = ClassExpression::ObjectIntersectionOf(vec![deep_right]);
        }

        let normalized = normalize(&[
            Axiom::SubClassOf {
                sub: deep_left,
                sup: ClassExpression::Concept(b),
            },
            Axiom::SubClassOf {
                sub: ClassExpression::Concept(a),
                sup: deep_right,
            },
        ]);
        let nesting_skips = normalized
            .skipped
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    SkippedConstruct::ExcessiveNesting {
                        limit: MAX_EXPRESSION_DEPTH
                    }
                )
            })
            .count();
        assert_eq!(nesting_skips, 2);
    }
}
