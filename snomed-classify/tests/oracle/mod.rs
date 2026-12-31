//! Checks classification and normal forms against an independent reasoner.
//!
//! Coverage shows that lines ran, not that answers are right. Here random
//! axiom sets are answered twice: by this crate, and by a reasoner that
//! applies the EL rules of spec/13 directly to the class expressions, with
//! no normalization, until nothing changes. It is slow and easy to check.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "RCA-EXC-5: integration test helpers on small generated numbers"
)]

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use snomed_classify::{classify, necessary_normal_form, NecessaryNormalForm};
use snomed_core::sctid::SctId;
use snomed_owl::{Axiom, ClassExpression, ObjectPropertyExpression};

const ROLE_GROUP: u64 = 609096000;

/// Enough to fail on each defect this suite was written for. Raise it when
/// changing the reasoner.
const SEEDS: u64 = 250;

/// xorshift64*: a fixed sequence, so a failing seed can be replayed.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13_i32;
        self.0 ^= self.0 >> 7_i32;
        self.0 ^= self.0 << 17_i32;
        (self.0 >> 11) % limit
    }
}

fn concept(n: u64) -> SctId {
    SctId::new_unchecked(1000 + n)
}

fn role(n: u64) -> SctId {
    SctId::new_unchecked(100 + n)
}

fn some(attribute: SctId, filler: ClassExpression) -> ClassExpression {
    ClassExpression::ObjectSomeValuesFrom {
        attribute,
        filler: Box::new(filler),
    }
}

fn all_of(mut operands: Vec<ClassExpression>) -> ClassExpression {
    if operands.len() == 1 {
        operands.remove(0)
    } else {
        ClassExpression::ObjectIntersectionOf(operands)
    }
}

fn is_a(sub: SctId, sup: ClassExpression) -> Axiom {
    Axiom::SubClassOf {
        sub: ClassExpression::Concept(sub),
        sup,
    }
}

fn random_expression(
    random: &mut Random,
    depth: u64,
    concepts: u64,
    roles: u64,
) -> ClassExpression {
    match random.below(if depth == 0 { 1 } else { 4 }) {
        0 | 1 => ClassExpression::Concept(concept(random.below(concepts))),
        2 => some(
            role(random.below(roles)),
            random_expression(random, depth - 1, concepts, roles),
        ),
        _ => ClassExpression::ObjectIntersectionOf(
            (0..2 + random.below(2))
                .map(|_| random_expression(random, depth - 1, concepts, roles))
                .collect(),
        ),
    }
}

fn random_role_axioms(random: &mut Random, roles: u64) -> Vec<Axiom> {
    (0..random.below(5))
        .map(|_| {
            let sup = role(random.below(roles));
            let sub = match random.below(4) {
                0 => return Axiom::TransitiveObjectProperty(sup),
                1 | 2 => ObjectPropertyExpression::Named(role(random.below(roles))),
                _ => ObjectPropertyExpression::Chain(
                    (0..2 + random.below(2))
                        .map(|_| role(random.below(roles)))
                        .collect(),
                ),
            };
            Axiom::SubObjectPropertyOf { sub, sup }
        })
        .collect()
}

/// The slow reasoner's answer: each named concept's other named subsumers.
fn slow_subsumers(axioms: &[Axiom]) -> BTreeMap<SctId, BTreeSet<SctId>> {
    fn collect<'a>(e: &'a ClassExpression, into: &mut Vec<&'a ClassExpression>) {
        if !into.contains(&e) {
            into.push(e);
        }
        match e {
            ClassExpression::ObjectIntersectionOf(operands) => {
                operands.iter().for_each(|operand| collect(operand, into));
            }
            ClassExpression::ObjectSomeValuesFrom { filler, .. } => collect(filler, into),
            _ => {}
        }
    }

    let mut inclusions = Vec::new();
    let mut chains: Vec<(Vec<SctId>, SctId)> = Vec::new();
    for axiom in axioms {
        match axiom {
            Axiom::SubClassOf { sub, sup } => inclusions.push((sub, sup)),
            Axiom::EquivalentClasses(operands) => {
                for a in operands {
                    inclusions.extend(operands.iter().map(|b| (a, b)));
                }
            }
            Axiom::SubObjectPropertyOf { sub, sup } => chains.push(match sub {
                ObjectPropertyExpression::Named(r) => (vec![*r], *sup),
                ObjectPropertyExpression::Chain(ids) => (ids.clone(), *sup),
            }),
            Axiom::TransitiveObjectProperty(r) => chains.push((vec![*r, *r], *r)),
            _ => {}
        }
    }
    let mut expressions = Vec::new();
    for (sub, sup) in &inclusions {
        collect(sub, &mut expressions);
        collect(sup, &mut expressions);
    }
    let position: HashMap<String, usize> = expressions
        .iter()
        .enumerate()
        .map(|(i, e)| (format!("{e:?}"), i))
        .collect();
    let index = |e: &ClassExpression| position[&format!("{e:?}")];
    let inclusions: Vec<(usize, usize)> = inclusions
        .iter()
        .map(|(sub, sup)| (index(sub), index(sup)))
        .collect();

    let n = expressions.len();
    // `below[x]` holds y when x ⊑ y; `links` holds (r, x, y) when x ⊑ ∃r.y.
    let mut below: Vec<HashSet<usize>> = (0..n).map(|x| HashSet::from([x])).collect();
    let mut links: HashSet<(SctId, usize, usize)> = HashSet::new();
    loop {
        let mut changed = false;
        for x in 0..n {
            for &(sub, sup) in &inclusions {
                changed |= below[x].contains(&sub) && below[x].insert(sup);
            }
            for (i, e) in expressions.iter().enumerate() {
                match e {
                    ClassExpression::ObjectIntersectionOf(operands) => {
                        let operands: Vec<usize> = operands.iter().map(index).collect();
                        if below[x].contains(&i) {
                            for operand in operands {
                                changed |= below[x].insert(operand);
                            }
                        } else if operands.iter().all(|operand| below[x].contains(operand)) {
                            changed |= below[x].insert(i);
                        }
                    }
                    ClassExpression::ObjectSomeValuesFrom { attribute, filler } => {
                        let filler = index(filler);
                        if below[x].contains(&i) {
                            changed |= links.insert((*attribute, x, filler));
                        } else if (0..n).any(|y| {
                            below[y].contains(&filler) && links.contains(&(*attribute, x, y))
                        }) {
                            changed |= below[x].insert(i);
                        }
                    }
                    _ => {}
                }
            }
        }
        for (roles, sup) in &chains {
            let mut pairs: HashSet<(usize, usize)> = (0..n).map(|x| (x, x)).collect();
            for r in roles {
                pairs = links
                    .iter()
                    .filter(|(attribute, ..)| attribute == r)
                    .flat_map(|&(_, x, y)| {
                        pairs
                            .iter()
                            .filter(move |&&(_, end)| end == x)
                            .map(move |&(start, _)| (start, y))
                    })
                    .collect();
            }
            for (x, y) in pairs {
                changed |= links.insert((*sup, x, y));
            }
        }
        if !changed {
            break;
        }
    }

    let named = |i: usize| match expressions[i] {
        ClassExpression::Concept(id) => Some(*id),
        _ => None,
    };
    (0..n)
        .filter_map(|x| {
            let id = named(x)?;
            let supers = below[x].iter().filter_map(|&y| named(y));
            Some((id, supers.filter(|&sup| sup != id).collect()))
        })
        .collect()
}

#[test]
fn classification_matches_a_slow_reasoner() {
    for seed in 1..=SEEDS {
        let mut random = Random::new(seed);
        let (concepts, roles) = (3 + random.below(5), 1 + random.below(3));
        let mut axioms: Vec<Axiom> = (0..2 + random.below(6))
            .map(|_| match random.below(4) {
                0 => Axiom::EquivalentClasses(
                    (0..2 + random.below(2))
                        .map(|_| random_expression(&mut random, 2, concepts, roles))
                        .collect(),
                ),
                1 => Axiom::SubClassOf {
                    sub: random_expression(&mut random, 2, concepts, roles),
                    sup: random_expression(&mut random, 2, concepts, roles),
                },
                _ => is_a(
                    concept(random.below(concepts)),
                    random_expression(&mut random, 3, concepts, roles),
                ),
            })
            .collect();
        axioms.extend(random_role_axioms(&mut random, roles));

        let classification = classify(&axioms).classification;
        let found: BTreeMap<SctId, BTreeSet<SctId>> = classification
            .concepts()
            .map(|c| (c, classification.subsumers(c).collect()))
            .collect();
        assert_eq!(found, slow_subsumers(&axioms), "seed {seed}: {axioms:?}");
    }
}

/// A normal form as class expressions, one per parent, ungrouped attribute,
/// and role group.
fn as_expressions(form: &NecessaryNormalForm) -> Vec<ClassExpression> {
    let mut expressions: Vec<ClassExpression> = form
        .is_a
        .iter()
        .map(|&parent| ClassExpression::Concept(parent))
        .collect();
    let mut groups: BTreeMap<u32, Vec<ClassExpression>> = BTreeMap::new();
    for attribute in &form.attributes {
        let value = ClassExpression::Concept(attribute.destination_id);
        let restriction = some(attribute.type_id, value);
        if attribute.group == 0 {
            expressions.push(restriction);
        } else {
            groups.entry(attribute.group).or_default().push(restriction);
        }
    }
    let role_group = SctId::new_unchecked(ROLE_GROUP);
    expressions.extend(groups.into_values().map(|g| some(role_group, all_of(g))));
    expressions
}

/// Which of `questions` ("is this concept subsumed by this expression?") the
/// axioms entail. Each expression gets a name, so that classification, which
/// the test above checks, can answer.
fn entailed(axioms: &[Axiom], questions: &[(SctId, ClassExpression)]) -> Vec<bool> {
    let name = |i: usize| SctId::new_unchecked(900_000 + u64::try_from(i).unwrap());
    let mut named = axioms.to_vec();
    named.extend(questions.iter().enumerate().map(|(i, (_, expression))| {
        Axiom::EquivalentClasses(vec![ClassExpression::Concept(name(i)), expression.clone()])
    }));
    let classification = classify(&named).classification;
    questions
        .iter()
        .enumerate()
        .map(|(i, &(c, _))| classification.is_subsumed_by(c, name(i)))
        .collect()
}

fn reachable(edges: &[(SctId, SctId)], from: SctId) -> BTreeSet<SctId> {
    let mut seen = BTreeSet::new();
    let mut pending = vec![from];
    while let Some(next) = pending.pop() {
        for &(_, sup) in edges.iter().filter(|&&(sub, _)| sub == next) {
            if seen.insert(sup) {
                pending.push(sup);
            }
        }
    }
    seen
}

/// spec/14 rule 9: takes the attribute concepts out of `forms` (their IS-A
/// rows are not class axioms) and checks that their parents lead to every
/// strict super-attribute, or an equivalent of it, and to nothing else.
fn check_attribute_parents(
    seed: u64,
    role_axioms: &[Axiom],
    forms: &mut BTreeMap<SctId, NecessaryNormalForm>,
) {
    let stated: Vec<(SctId, SctId)> = role_axioms
        .iter()
        .filter_map(|axiom| match axiom {
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Named(sub),
                sup,
            } => Some((*sub, *sup)),
            _ => None,
        })
        .collect();
    let attributes: BTreeSet<SctId> = stated.iter().flat_map(|&(sub, sup)| [sub, sup]).collect();
    let listed: Vec<(SctId, SctId)> = attributes
        .iter()
        .flat_map(|c| {
            let form = forms.remove(c).unwrap();
            assert!(form.attributes.is_empty(), "seed {seed}: {c}");
            form.is_a.into_iter().map(|parent| (*c, parent))
        })
        .collect();
    let implies = |sub, sup| reachable(&stated, sub).contains(&sup);
    for &c in &attributes {
        let found = reachable(&listed, c);
        assert!(
            found.iter().all(|&sup| implies(c, sup) && !implies(sup, c)),
            "seed {seed}: {c} lists a parent that {stated:?} does not give"
        );
        for sup in reachable(&stated, c) {
            assert!(
                implies(sup, c)
                    || found.contains(&sup)
                    || found.iter().any(|&f| implies(f, sup) && implies(sup, f)),
                "seed {seed}: {c} lost its parent {sup} of {stated:?}"
            );
        }
    }
}

/// spec/14: a normal form together with subsumption implies everything else.
/// Every part of a form must follow from the axioms, and axioms rebuilt from
/// the forms must imply every attribute the original ones do.
/// General concept inclusions: premises that name no concept, or one and an
/// attribute, concluding an attribute, a role group, or a concept.
fn random_general_inclusions(random: &mut Random, concepts: u64, roles: u64) -> Vec<Axiom> {
    let restriction = |random: &mut Random| {
        let value = ClassExpression::Concept(concept(random.below(concepts)));
        some(role(random.below(roles)), value)
    };
    let group = |inner| some(SctId::new_unchecked(ROLE_GROUP), inner);
    (0..1 + random.below(3))
        .map(|_| {
            let mut premise = vec![restriction(random)];
            match random.below(6) {
                0 => premise.push(ClassExpression::Concept(concept(random.below(concepts)))),
                1 => premise.push(restriction(random)),
                2 => premise = vec![group(all_of(premise))],
                _ => {}
            }
            let sup = match random.below(8) {
                0 => group(restriction(random)),
                1 | 2 => ClassExpression::Concept(concept(random.below(concepts))),
                _ => restriction(random),
            };
            Axiom::SubClassOf {
                sub: all_of(premise),
                sup,
            }
        })
        .collect()
}

#[test]
fn normal_forms_lose_and_invent_nothing() {
    for (seed, mixed) in (1..=SEEDS).flat_map(|seed| [(seed, false), (seed, true)]) {
        check_normal_forms(seed, mixed, false);
    }
}

/// spec/14 rules 7, 8, and 10.
#[test]
fn normal_forms_under_general_inclusions_lose_and_invent_nothing() {
    for (seed, mixed) in (1..=SEEDS).flat_map(|seed| [(seed, false), (seed, true)]) {
        check_normal_forms(seed, mixed, true);
    }
}

/// One random axiom set. With `general`, concepts the report calls
/// incomplete are not asked about: a role group cannot nest another.
fn check_normal_forms(seed: u64, mixed: bool, general: bool) {
    let mut random = Random::new(seed);
    let (concepts, roles) = (3 + random.below(5), 1 + random.below(3));
    let (grouping, cyclic) = (random.below(2) == 0, random.below(2) == 0);
    let role_axioms = random_role_axioms(&mut random, roles);
    let mut axioms = role_axioms.clone();
    for c in 1..concepts {
        for _ in 0..1 + random.below(2) {
            let limit = if cyclic { concepts } else { c };
            let mut operands = vec![ClassExpression::Concept(concept(random.below(limit)))];
            for _ in 0..random.below(4) {
                let mut attribute = || {
                    let value = ClassExpression::Concept(concept(random.below(limit)));
                    some(role(random.below(roles)), value)
                };
                let attributes = vec![attribute(), attribute()];
                let grouped = if mixed {
                    random.below(2) == 0
                } else {
                    grouping
                };
                if grouped {
                    operands.push(some(SctId::new_unchecked(ROLE_GROUP), all_of(attributes)));
                } else {
                    operands.extend(attributes);
                }
            }
            axioms.push(if random.below(3) == 0 {
                Axiom::EquivalentClasses(vec![
                    ClassExpression::Concept(concept(c)),
                    all_of(operands),
                ])
            } else {
                is_a(concept(c), all_of(operands))
            });
        }
    }
    if general {
        axioms.extend(random_general_inclusions(&mut random, concepts, roles));
    }

    let report = necessary_normal_form(&axioms);
    let mut forms: BTreeMap<SctId, NecessaryNormalForm> = report.forms.into_iter().collect();
    check_attribute_parents(seed, &role_axioms, &mut forms);
    let classification = classify(&axioms).classification;
    let mut rebuilt = role_axioms;
    let mut claims = Vec::new();
    for (&c, form) in &forms {
        for expression in as_expressions(form) {
            claims.push((c, expression.clone()));
            rebuilt.push(is_a(c, expression));
        }
        // RF2 states equivalence through definition status, not IS-A rows.
        for same in classification.equivalent_to(c) {
            rebuilt.push(is_a(c, ClassExpression::Concept(same)));
        }
    }
    assert!(
        entailed(&axioms, &claims).into_iter().all(|holds| holds),
        "seed {seed}: a form says more than {axioms:?}"
    );

    let mut questions = Vec::new();
    for &c in forms.keys().filter(|c| !report.incomplete.contains(c)) {
        for r in 0..roles {
            for value in 0..concepts {
                let restriction = some(role(r), ClassExpression::Concept(concept(value)));
                questions.push((c, restriction.clone()));
                let group = some(SctId::new_unchecked(ROLE_GROUP), restriction);
                questions.push((c, group));
            }
        }
    }
    let replay = format!("seed {seed}, mixed={mixed}, general={general}");
    let held = check_same_answers(&axioms, &rebuilt, &questions, &replay);
    // Quadratic in the answers, so a sample of the seeds.
    if general && seed.is_multiple_of(10) {
        let pairs = pairs_of_grouped(&questions, &held);
        check_same_answers(&axioms, &rebuilt, &pairs, &replay);
    }
}

/// Asks both axiom sets each question, and returns the answers.
fn check_same_answers(
    axioms: &[Axiom],
    rebuilt: &[Axiom],
    questions: &[(SctId, ClassExpression)],
    replay: &str,
) -> Vec<bool> {
    let before = entailed(axioms, questions);
    let after = entailed(rebuilt, questions);
    for ((question, before), after) in questions.iter().zip(&before).zip(after) {
        assert!(
            *before == after,
            "{replay}: {question:?} was {before} and is now {after} for {axioms:?}"
        );
    }
    before
}

/// The questions whether a concept has two attributes in one group, not merely
/// in two: every pair of the grouped questions it answered yes to.
fn pairs_of_grouped(
    questions: &[(SctId, ClassExpression)],
    held: &[bool],
) -> Vec<(SctId, ClassExpression)> {
    let mut inner: BTreeMap<SctId, Vec<&ClassExpression>> = BTreeMap::new();
    for ((c, question), _) in questions.iter().zip(held).filter(|(_, &held)| held) {
        if let ClassExpression::ObjectSomeValuesFrom { attribute, filler } = question {
            if attribute.as_u64() == ROLE_GROUP {
                inner.entry(*c).or_default().push(filler);
            }
        }
    }
    let mut pairs = Vec::new();
    for (c, restrictions) in inner {
        for (i, &one) in restrictions.iter().enumerate() {
            for &other in restrictions.iter().skip(i + 1) {
                let pair = all_of(vec![one.clone(), other.clone()]);
                pairs.push((c, some(SctId::new_unchecked(ROLE_GROUP), pair)));
            }
        }
    }
    pairs
}

#[test]
fn direct_and_grouped_restrictions_survive_reconstruction() {
    let a = concept(1);
    let b = concept(2);
    let plain = some(role(0), ClassExpression::Concept(b));
    let grouped = some(SctId::new_unchecked(ROLE_GROUP), plain.clone());
    let axioms = vec![is_a(a, all_of(vec![plain.clone(), grouped.clone()]))];
    let report = necessary_normal_form(&axioms);
    let rebuilt: Vec<_> = as_expressions(&report.forms[&a])
        .into_iter()
        .map(|e| is_a(a, e))
        .collect();
    assert_eq!(
        entailed(&rebuilt, &[(a, plain), (a, grouped)]),
        [true, true]
    );
}
