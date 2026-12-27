//! The worklist completion (saturation) algorithm — rules CR1–CR5 of
//! `spec/13-classification.md` — run over a [`NormalizedTBox`].
//!
//! Completion spends its time looking ids up, so concepts and roles are
//! numbered from 0 first. Facts about a concept are then rows of a `Vec`, and
//! the sets hold four-byte ids.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{BuildHasherDefault, Hash, Hasher};

use crate::normalize::NormalizedTBox;
use crate::types::{ConceptId, RoleId};

/// A concept's or role's number, in the order first seen.
type Id = u32;

/// Hashes [`Id`]s with one multiplication each. The ids are consecutive
/// numbers chosen here, not values from the input, so no input can be made to
/// collide, which is what the standard library's slower default protects
/// against.
#[derive(Default)]
struct IdHasher(u64);

/// 2^64 divided by the golden ratio, whose multiples spread most evenly. It is
/// below 2^64, so no product with a `u64` overflows a `u128`.
const MULTIPLIER: u128 = 0x9E37_79B9_7F4A_7C15;

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u32(u32::from(byte));
        }
    }

    fn write_u32(&mut self, id: u32) {
        // Both halves of the exact product, because a hash table uses both
        // ends of what it is given and each half mixes one of them well.
        let product = u128::from(self.0 ^ u64::from(id)) * MULTIPLIER;
        let [a, b, c, d, e, f, g, h, high @ ..] = product.to_le_bytes();
        self.0 = u64::from_le_bytes([a, b, c, d, e, f, g, h]) ^ u64::from_le_bytes(high);
    }
}

type IdSet<T> = HashSet<T, BuildHasherDefault<IdHasher>>;
type IdMap<T, V> = HashMap<T, V, BuildHasherDefault<IdHasher>>;

/// Numbers the distinct values it is given.
struct Numbering<T> {
    ids: HashMap<T, Id>,
    values: Vec<T>,
    next: Id,
}

impl<T: Copy + Eq + Hash> Numbering<T> {
    fn new() -> Self {
        Numbering {
            ids: HashMap::new(),
            values: Vec::new(),
            next: 0,
        }
    }

    fn id(&mut self, value: T) -> Id {
        *self.ids.entry(value).or_insert_with(|| {
            let id = self.next;
            self.values.push(value);
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "RCA-EXC-2: at most one per concept or role held in memory, themselves numbered with u32"
            )]
            {
                self.next += 1;
            }
            id
        })
    }
}

/// One `T` per [`Id`], growing as ids are used.
struct Table<T>(Vec<T>);

impl<T: Default> Table<T> {
    fn new() -> Self {
        Table(Vec::new())
    }

    fn get(&self, id: Id) -> Option<&T> {
        self.0.get(slot(id))
    }

    fn change<R>(&mut self, id: Id, change: impl FnOnce(&mut T) -> R) -> Option<R> {
        let slot = slot(id);
        while self.0.len() <= slot {
            self.0.push(T::default());
        }
        self.0.get_mut(slot).map(change)
    }
}

/// An [`Id`] as an index; every target this can run on has room for it.
fn slot(id: Id) -> usize {
    usize::try_from(id).unwrap_or(usize::MAX)
}

/// Index by role, retaining insertion order within each role (spec/13 rule 3).
type Links = IdMap<Id, Vec<Id>>;

fn link(links: &mut Links, r: Id, c: Id) {
    links.entry(r).or_default().push(c);
}

fn linked(links: Option<&Links>, r: Id) -> impl Iterator<Item = Id> + '_ {
    links
        .and_then(|row| row.get(&r))
        .into_iter()
        .flatten()
        .copied()
}

/// Precomputed lookup indices over a [`NormalizedTBox`], so each worklist
/// event only touches the rules it could possibly trigger.
struct Indices {
    /// NF1 rules, referenced by index from `nf1_by_pair`.
    nf1_rules: Vec<(Vec<Id>, Id)>,
    /// `A -> [B]` for NF1 rules with the one conjunct `A`.
    nf1_by_only: Table<Vec<Id>>,
    /// conjunct -> partner -> indices of the NF1 rules with both, where the
    /// partner is the rule's rarest other conjunct. Definitions under one
    /// parent all have that parent as a conjunct, so looking them up by the
    /// parent alone would try every definition on every concept below it.
    nf1_by_pair: Table<IdMap<Id, Vec<usize>>>,
    /// `A -> [(r, B)]` for NF2 rules `A ⊑ ∃r.B`.
    nf2_by_source: Table<Vec<(Id, Id)>>,
    /// `A -> [(r, B)]` for NF3 rules `∃r.A ⊑ B`.
    nf3_by_filler: Table<Vec<(Id, Id)>>,
    /// `r -> [(A, B)]` for the same rules.
    nf3_by_role: Table<Vec<(Id, Id)>>,
    /// `r -> [s]` for role hierarchy `r ⊑ s`.
    role_hierarchy: Table<Vec<Id>>,
    /// `r -> [(s, t)]` for role composition `r ∘ s ⊑ t`.
    composition_by_first: Table<Vec<(Id, Id)>>,
    /// `s -> [(r, t)]` for the same rules.
    composition_by_second: Table<Vec<(Id, Id)>>,
    /// Every `r` with `r ∘ r ⊑ r`, which the two tables above leave out.
    transitive: IdSet<Id>,
}

impl Indices {
    fn build(
        tbox: &NormalizedTBox,
        concepts: &mut Numbering<ConceptId>,
        roles: &mut Numbering<RoleId>,
    ) -> Self {
        let mut indices = Indices {
            nf1_rules: Vec::with_capacity(tbox.nf1.len()),
            nf1_by_only: Table::new(),
            nf1_by_pair: Table::new(),
            nf2_by_source: Table::new(),
            nf3_by_filler: Table::new(),
            nf3_by_role: Table::new(),
            role_hierarchy: Table::new(),
            composition_by_first: Table::new(),
            composition_by_second: Table::new(),
            transitive: IdSet::default(),
        };
        let mut rules_with: Table<u64> = Table::new();
        for (conjuncts, b) in &tbox.nf1 {
            let conjuncts: Vec<Id> = conjuncts.iter().map(|&c| concepts.id(c)).collect();
            for &c in &conjuncts {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "RCA-EXC-2: at most one per conjunct held in memory, far below u64::MAX"
                )]
                rules_with.change(c, |count| *count += 1);
            }
            indices.nf1_rules.push((conjuncts, concepts.id(*b)));
        }
        for (rule, (conjuncts, b)) in indices.nf1_rules.iter().enumerate() {
            for (i, &c) in conjuncts.iter().enumerate() {
                let others = conjuncts.iter().enumerate().filter(|&(j, _)| j != i);
                let rarest = others.map(|(_, &other)| (rules_with.get(other), other));
                match rarest.min() {
                    Some((_, partner)) => {
                        indices.nf1_by_pair.change(c, |partners| {
                            partners.entry(partner).or_default().push(rule);
                        });
                    }
                    None => {
                        indices.nf1_by_only.change(c, |targets| targets.push(*b));
                    }
                }
            }
        }
        for &(a, r, b) in &tbox.nf2 {
            let (a, r, b) = (concepts.id(a), roles.id(r), concepts.id(b));
            indices.nf2_by_source.change(a, |rules| rules.push((r, b)));
        }
        for &(r, a, b) in &tbox.nf3 {
            let (r, a, b) = (roles.id(r), concepts.id(a), concepts.id(b));
            indices.nf3_by_filler.change(a, |rules| rules.push((r, b)));
            indices.nf3_by_role.change(r, |rules| rules.push((a, b)));
        }
        for &(r, s) in &tbox.role_hierarchy {
            let (r, s) = (roles.id(RoleId::Named(r)), roles.id(RoleId::Named(s)));
            indices.role_hierarchy.change(r, |supers| supers.push(s));
        }
        for &(r, s, t) in &tbox.role_composition {
            let (r, s, t) = (roles.id(r), roles.id(s), roles.id(t));
            if r == s && s == t {
                indices.transitive.insert(r);
                continue;
            }
            let by_first = &mut indices.composition_by_first;
            by_first.change(r, |rules| rules.push((s, t)));
            let by_second = &mut indices.composition_by_second;
            by_second.change(s, |rules| rules.push((r, t)));
        }
        indices
    }
}

enum Event {
    /// `S(X)` gained `A`, and whether CR3 was the rule that added it.
    Subsumer(Id, Id, bool),
    /// `R(r)` gained `(X, Y)`, and whether that was by `r ∘ r ⊑ r`.
    RolePair(Id, Id, Id, bool),
}

/// The sets `S(X)` (subsumers, including `X` itself) and `R(r)` (links),
/// the latter by source and by target for CR3's and CR4's lookups.
struct Completion {
    subsumers: Table<IdSet<Id>>,
    successors: Table<Links>,
    predecessors: Table<Links>,
    /// `successors` without the links that transitivity added (spec/13 rule
    /// 4), for transitive roles only.
    steps: Table<Links>,
    links: IdSet<(Id, Id, Id)>,
    queue: VecDeque<Event>,
}

impl Completion {
    fn add_subsumer(&mut self, x: Id, a: Id, by_cr3: bool) {
        if self.subsumers.change(x, |supers| supers.insert(a)) == Some(true) {
            self.queue.push_back(Event::Subsumer(x, a, by_cr3));
        }
    }

    fn add_link(&mut self, r: Id, x: Id, y: Id, by_transitivity: bool) {
        if self.links.insert((r, x, y)) {
            self.successors.change(x, |links| link(links, r, y));
            self.predecessors.change(y, |links| link(links, r, x));
            let event = Event::RolePair(r, x, y, by_transitivity);
            self.queue.push_back(event);
        }
    }
}

/// The finished `S(X)` sets.
pub(crate) struct Subsumers {
    concepts: Vec<ConceptId>,
    subsumers: Table<IdSet<Id>>,
}

impl Subsumers {
    /// Each concept with its subsumers, itself included.
    pub(crate) fn iter(
        &self,
    ) -> impl Iterator<Item = (ConceptId, impl Iterator<Item = ConceptId> + '_)> + '_ {
        let sets = self.concepts.iter().zip(&self.subsumers.0);
        sets.map(|(&concept, supers)| {
            let supers = supers.iter().filter_map(|&a| self.concepts.get(slot(a)));
            (concept, supers.copied())
        })
    }
}

pub(crate) fn saturate(tbox: &NormalizedTBox) -> Subsumers {
    let (concepts, completion) = complete(tbox);
    Subsumers {
        concepts: concepts.values,
        subsumers: completion.subsumers,
    }
}

fn complete(tbox: &NormalizedTBox) -> (Numbering<ConceptId>, Completion) {
    let mut concepts = Numbering::new();
    let indices = Indices::build(tbox, &mut concepts, &mut Numbering::new());
    let mut state = Completion {
        subsumers: Table::new(),
        successors: Table::new(),
        predecessors: Table::new(),
        steps: Table::new(),
        links: IdSet::default(),
        queue: VecDeque::new(),
    };
    for &c in &tbox.all_concepts {
        let c = concepts.id(c);
        state.add_subsumer(c, c, false);
    }

    // Every rule below has two phases: scan the *borrowed* state and indices
    // to collect the (typically small) list of facts this event adds, then
    // add them. Cloning `S(Y)` or a list of links up front would free the
    // borrow sooner, but costs as much as everything derived so far on every
    // event that touches it: an early version did that and took minutes on a
    // synthetic 20k-concept ontology. Don't reintroduce `.clone()` here.
    while let Some(event) = state.queue.pop_front() {
        match event {
            Event::Subsumer(x, a, by_cr3) => {
                // CR1
                for &b in indices.nf1_by_only.get(a).into_iter().flatten() {
                    state.add_subsumer(x, b, false);
                }
                if let (Some(partners), Some(sx)) =
                    (indices.nf1_by_pair.get(a), state.subsumers.get(x))
                {
                    // Whichever side is smaller drives the lookup.
                    let candidates: Vec<&Vec<usize>> = if sx.len() < partners.len() {
                        sx.iter().filter_map(|c| partners.get(c)).collect()
                    } else {
                        let present = partners.iter().filter(|(c, _)| sx.contains(c));
                        present.map(|(_, rules)| rules).collect()
                    };
                    let newly_entailed: Vec<Id> = candidates
                        .into_iter()
                        .flatten()
                        .filter_map(|&ri| indices.nf1_rules.get(ri))
                        .filter(|(conjuncts, _)| conjuncts.iter().all(|c| sx.contains(c)))
                        .map(|&(_, b)| b)
                        .collect();
                    for b in newly_entailed {
                        state.add_subsumer(x, b, false);
                    }
                }
                // CR2, unless `x` has a witness (spec/13 rule 3): CR3 adds `a`,
                // the name of `∃r.b`, because some `(x,y) ∈ R(r)` has
                // `b ∈ S(y)`, and that `y` already satisfies `a ⊑ ∃r.b`.
                for &(r, b) in indices.nf2_by_source.get(a).into_iter().flatten() {
                    let names = indices.nf3_by_filler.get(b);
                    if !(by_cr3 && names.is_some_and(|names| names.contains(&(r, a)))) {
                        state.add_link(r, x, b, false);
                    }
                }
                // CR3 (triggered by an S(Y) change, where X is the
                // successor: (w,x) ∈ R(r) for some w, r).
                for &(r, c) in indices.nf3_by_filler.get(a).into_iter().flatten() {
                    let sources: Vec<Id> = linked(state.predecessors.get(x), r).collect();
                    for w in sources {
                        state.add_subsumer(w, c, true);
                    }
                }
            }
            Event::RolePair(r, x, y, by_transitivity) => {
                // CR3 (triggered by an R(r) change).
                if let (Some(rules), Some(sy)) =
                    (indices.nf3_by_role.get(r), state.subsumers.get(y))
                {
                    // Whichever side is smaller drives the lookup.
                    let newly_entailed: Vec<Id> = if sy.len() < rules.len() {
                        sy.iter()
                            .filter_map(|&a| indices.nf3_by_filler.get(a))
                            .flatten()
                            .filter(|&&(role, _)| role == r)
                            .map(|&(_, c)| c)
                            .collect()
                    } else {
                        let entailed = rules.iter().filter(|(a, _)| sy.contains(a));
                        entailed.map(|&(_, c)| c).collect()
                    };
                    for c in newly_entailed {
                        state.add_subsumer(x, c, true);
                    }
                }
                // CR5: role hierarchy.
                for &s in indices.role_hierarchy.get(r).into_iter().flatten() {
                    state.add_link(s, x, y, false);
                }
                // CR4 forward: (x,y)∈R(r), (y,z)∈R(s), r∘s⊑t ⟹ (x,z)∈R(t).
                for &(s, t) in indices.composition_by_first.get(r).into_iter().flatten() {
                    let targets: Vec<Id> = linked(state.successors.get(y), s).collect();
                    for z in targets {
                        state.add_link(t, x, z, false);
                    }
                }
                // CR4 backward: (w,x)∈R(s), (x,y)∈R(r), s∘r⊑t ⟹ (w,y)∈R(t).
                for &(s, t) in indices.composition_by_second.get(r).into_iter().flatten() {
                    let sources: Vec<Id> = linked(state.predecessors.get(x), s).collect();
                    for w in sources {
                        state.add_link(t, w, y, false);
                    }
                }
                // CR4 for `r∘r⊑r`: every link it adds ends in a link it did
                // not add, so only those extend a link (spec/13 rule 4).
                if indices.transitive.contains(&r) {
                    if !by_transitivity {
                        state.steps.change(x, |links| link(links, r, y));
                        let sources: Vec<Id> = linked(state.predecessors.get(x), r).collect();
                        for w in sources {
                            state.add_link(r, w, y, true);
                        }
                    }
                    let targets: Vec<Id> = linked(state.steps.get(y), r).collect();
                    for z in targets {
                        state.add_link(r, x, z, true);
                    }
                }
            }
        }
    }

    (concepts, state)
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::sctid::{ComponentType, SctId};
    use snomed_owl::{Axiom, ClassExpression};

    #[test]
    fn distinct_roles_keep_their_own_targets_in_order() {
        let mut links = Links::default();
        for role in 0..4096 {
            link(&mut links, role, role);
            link(&mut links, role, 42);
        }
        for role in 0..4096 {
            assert!(linked(Some(&links), role).eq([role, 42]));
        }
    }

    /// Consecutive ids, which is what the sets hold, spread over the low bits
    /// that pick a bucket and the high bits that tell entries in one apart.
    #[test]
    fn consecutive_ids_hash_apart() {
        let hashes: Vec<u64> = (0..=u8::MAX)
            .map(|id| {
                let mut hasher = IdHasher::default();
                hasher.write(&[id]);
                assert_eq!(hasher.finish(), {
                    let mut same = IdHasher::default();
                    same.write_u32(u32::from(id));
                    same.finish()
                });
                hasher.finish()
            })
            .collect();
        let distinct = |bits: fn(u64) -> u64| {
            let bits: HashSet<u64> = hashes.iter().map(|&hash| bits(hash)).collect();
            bits.len()
        };
        assert!(distinct(|hash| hash & 0xFF) > 128);
        assert!(distinct(|hash| hash >> 57_i32) > 64);
    }

    /// Each concept is defined by a value that is the concept before it, so
    /// each is also every earlier one. The links stay one per definition and
    /// one per name; repeating them for every subsumer made classification
    /// cubic for concepts defined through one attribute (spec/13 rule 3).
    #[test]
    fn inherited_definitions_add_no_links() {
        const CONCEPTS: usize = 40;
        let id = |item| SctId::compose(item, ComponentType::Concept, None).unwrap();
        let root = ClassExpression::Concept(id(1000));
        let mut axioms = Vec::new();
        let mut value = root.clone();
        for item in (1001..).take(CONCEPTS) {
            let concept = ClassExpression::Concept(id(item));
            let restriction = ClassExpression::ObjectSomeValuesFrom {
                attribute: id(2000),
                filler: Box::new(value),
            };
            axioms.push(Axiom::EquivalentClasses(vec![
                concept.clone(),
                ClassExpression::ObjectIntersectionOf(vec![root.clone(), restriction]),
            ]));
            value = concept;
        }

        let (concepts, state) = complete(&crate::normalize::normalize(&axioms));

        let number = |item| concepts.ids[&ConceptId::Named(id(item))];
        let last = state.subsumers.get(number(1040)).unwrap();
        for item in (1000..).take(CONCEPTS) {
            assert!(last.contains(&number(item)));
        }
        let links = state.links.len();
        assert!(links <= 2 * CONCEPTS, "{links} links");
    }

    /// Each concept is part of the next, and being part of is transitive. Every
    /// pair is linked, but only the stated links extend others (spec/13 rule
    /// 4); extending by all of them made a long chain cubic.
    #[test]
    fn transitivity_extends_links_by_stated_ones_only() {
        const LINKS: usize = 40;
        let id = |item| SctId::compose(item, ComponentType::Concept, None).unwrap();
        let mut axioms = vec![Axiom::TransitiveObjectProperty(id(2000))];
        for item in (1000..).take(LINKS) {
            axioms.push(Axiom::SubClassOf {
                sub: ClassExpression::Concept(id(item)),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: id(2000),
                    filler: Box::new(ClassExpression::Concept(id(item + 1))),
                },
            });
        }

        let (_, state) = complete(&crate::normalize::normalize(&axioms));

        assert_eq!(state.links.len(), 820, "every pair");
        let concepts = u32::try_from(LINKS + 1).unwrap();
        let steps = (0..concepts).flat_map(|x| linked(state.steps.get(x), 0));
        assert_eq!(steps.count(), LINKS, "one per stated link");
    }
}
