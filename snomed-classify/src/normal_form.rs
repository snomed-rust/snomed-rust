//! Necessary normal form generation, per `spec/14-necessary-normal-form.md`:
//! reduces a classified ontology's entailed subsumption plus each
//! concept's stated attributes down to the minimal set that, together
//! with subsumption reasoning, implies everything else — the shape real
//! RF2 `Relationship` rows take.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use snomed_core::sctid::SctId;
use snomed_owl::{Axiom, ClassExpression, ObjectPropertyExpression};

use crate::skipped::SkippedConstruct;
use crate::stated_profile::{self, Attribute as RawAttribute, GciProfile, StatedProfile};
use crate::{classify_with_probes, normalize, Classification, Entailed};

/// One necessary-normal-form relationship: `group` is `0` for ungrouped
/// (spec/07's `relationshipGroup` convention), otherwise a group number
/// assigned `1..N` in a stable (sorted) order — this crate generates from
/// a single axiom set with no prior release to number against, so there's
/// no attempt to preserve any particular numbering scheme beyond that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attribute {
    pub group: u32,
    pub type_id: SctId,
    pub destination_id: SctId,
}

/// A concept's necessary normal form: its proximal (most specific
/// entailed, non-redundant) parents, and its redundancy-reduced
/// attributes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NecessaryNormalForm {
    pub is_a: Vec<SctId>,
    pub attributes: Vec<Attribute>,
}

/// [`necessary_normal_form`]'s result: one [`NecessaryNormalForm`] per
/// named concept the input axioms said anything about, plus every
/// construct recognized but not modeled (spec/14's scope), reported never
/// silently dropped.
#[derive(Debug, Clone)]
pub struct NecessaryNormalFormReport {
    pub forms: HashMap<SctId, NecessaryNormalForm>,
    pub skipped: Vec<SkippedConstruct>,
    /// Concepts whose form omits something the axioms say about them, stated
    /// or inherited: a concrete value, or an attribute of an unmodeled shape
    /// (spec/14 rule 8). Two such concepts can differ while their forms are
    /// equal.
    pub incomplete: HashSet<SctId>,
}

/// Computes the necessary normal form of every concept `axioms` mention,
/// via classification (spec/13) plus stated-profile redundancy
/// elimination (spec/14). `axioms` is read multiple times (classification,
/// stated-profile extraction, role hierarchy) — a slice, not a
/// single-pass iterator, unlike [`classify`](crate::classify).
pub fn necessary_normal_form(axioms: &[Axiom]) -> NecessaryNormalFormReport {
    let (mut profiles, mut gci_profiles, mut skipped) =
        stated_profile::extract_stated_profiles(axioms);
    let probes: HashMap<normalize::ProbeTarget, usize> = gci_profiles
        .iter()
        .enumerate()
        .map(|(probe_id, gci)| (gci.target, probe_id))
        .collect();
    let groups = distinct_groups(&profiles, &gci_profiles);
    let nodes: Vec<ClassExpression> = groups.iter().map(|group| conjunction(group)).collect();
    let probed = classify_with_probes(axioms, &probes, &nodes);
    complete_groups(&mut profiles, &mut gci_profiles, &groups, &probed.nodes);
    let (classification_report, matched_probes) = (probed.report, probed.matched);
    let classification = classification_report.classification;

    skipped.extend(classification_report.skipped.iter().copied());
    dedup_unordered(&mut skipped);

    let role_ancestors = role_ancestor_closure(axioms);

    let super_properties = super_properties(axioms);

    let mut concepts: Vec<SctId> = classification.concepts().collect();
    concepts.extend(profiles.keys().copied());
    for (&property, supers) in &super_properties {
        concepts.push(property);
        concepts.extend(supers);
    }
    concepts.sort_unstable();
    concepts.dedup();

    let proximal: HashMap<SctId, Vec<SctId>> = concepts
        .iter()
        .map(|&c| {
            let supers = classification.subsumers(c).collect();
            let implies = |p, q| classification.is_subsumed_by(p, q);
            (c, proximal_parents(c, supers, implies))
        })
        .collect();
    // What a form lists as IS-A: the class parents above, except where the
    // attribute hierarchy adds some (spec/14 rule 9). Attributes are still
    // inherited along class parents only.
    let attribute_parents = attribute_parents(&concepts, &classification, &super_properties);
    let is_a = |c: SctId| -> Vec<SctId> {
        attribute_parents
            .get(&c)
            .or_else(|| proximal.get(&c))
            .cloned()
            .unwrap_or(Vec::new())
    };

    let mut ctx = Context {
        profiles: &profiles,
        gci_profiles: &gci_profiles,
        matched_probes: &matched_probes,
        classification: &classification,
        role_ancestors: &role_ancestors,
        proximal: &proximal,
        cache: HashMap::new(),
    };

    // First pass: Rule 1 only (class and role inclusions). Rule 2 can't run
    // yet — it asks whether one attribute's filler reaches another's by
    // following a property, and that graph is made of the very forms this
    // pass produces (spec/14).
    let mut forms = HashMap::new();
    for &c in &concepts {
        let candidates = groups_for(c, &mut ctx);
        record_form(&mut forms, &mut skipped, c, finalize(is_a(c), candidates));
    }

    // Second pass: with the node graphs built, re-normalize the concepts
    // Rule 2 could possibly affect — those holding an attribute whose type
    // is (or is a subtype of) some chain's source type. Everything else
    // would recompute to the identical answer, so the reference
    // implementation skips it too. Inherited groups stay frozen at their
    // first-pass forms so second-pass results are order-independent
    // (spec/14, spec/09 rule 5).
    let chains = property_chains(axioms);
    if !chains.is_empty() {
        let graphs = NodeGraphs::build(&chains, &role_ancestors, &forms);
        let mut affected: Vec<SctId> = forms
            .iter()
            .filter(|(_, form)| {
                form.attributes.iter().any(|attribute| {
                    chains.iter().any(|chain| {
                        role_in_closure(attribute.type_id, chain.source, &role_ancestors)
                    })
                })
            })
            .map(|(&c, _)| c)
            .collect();
        affected.sort_unstable();

        for c in affected {
            let candidates = recompute_groups(c, &ctx, &chains, &graphs);
            record_form(&mut forms, &mut skipped, c, finalize(is_a(c), candidates));
        }
    }

    let omits = |c: SctId| {
        profiles.get(&c).is_some_and(|profile| profile.incomplete)
            || matched_probes
                .get(&c)
                .into_iter()
                .flatten()
                .filter_map(|&probe| gci_profiles.get(probe))
                .any(|gci| gci.incomplete)
    };
    let incomplete = concepts
        .iter()
        .copied()
        .filter(|&c| omits(c) || classification.subsumers(c).any(omits))
        .collect();

    NecessaryNormalFormReport {
        forms,
        skipped,
        incomplete,
    }
}

/// Every role group stated or concluded by an axiom, each once, in order.
fn distinct_groups(
    profiles: &HashMap<SctId, StatedProfile>,
    gci_profiles: &[GciProfile],
) -> Vec<Vec<RawAttribute>> {
    let groups: BTreeSet<&Vec<RawAttribute>> = profiles
        .values()
        .flat_map(|profile| &profile.groups)
        .chain(gci_profiles.iter().flat_map(|gci| &gci.groups))
        .collect();
    groups.into_iter().cloned().collect()
}

/// What a role group's filler says, as a class expression.
fn conjunction(group: &[RawAttribute]) -> ClassExpression {
    ClassExpression::ObjectIntersectionOf(
        group
            .iter()
            .map(
                |&(attribute, value)| ClassExpression::ObjectSomeValuesFrom {
                    attribute,
                    filler: Box::new(ClassExpression::Concept(value)),
                },
            )
            .collect(),
    )
}

/// spec/14 rule 10: adds to each role group what the axioms conclude about the
/// group itself, the ungrouped attributes of everything that subsumes it, and
/// marks as incomplete a profile whose group is also something a group cannot
/// hold. `entailed` answers for `groups`, in order.
fn complete_groups(
    profiles: &mut HashMap<SctId, StatedProfile>,
    gci_profiles: &mut [GciProfile],
    groups: &[Vec<RawAttribute>],
    entailed: &[Entailed],
) {
    let completed: HashMap<&Vec<RawAttribute>, (Vec<RawAttribute>, bool)> = groups
        .iter()
        .zip(entailed)
        .map(|(group, node)| {
            let mut added = Vec::new();
            let mut omits = false;
            for profile in node.named.iter().filter_map(|named| profiles.get(named)) {
                added.extend_from_slice(&profile.ungrouped);
                omits |= profile.incomplete || !profile.groups.is_empty();
            }
            for gci in node.probes.iter().filter_map(|&id| gci_profiles.get(id)) {
                added.extend_from_slice(&gci.ungrouped);
                omits |= gci.incomplete || !gci.groups.is_empty();
            }
            (group, (added, omits))
        })
        .collect();
    let stated = profiles
        .values_mut()
        .map(|profile| (&mut profile.groups, &mut profile.incomplete));
    let concluded = gci_profiles
        .iter_mut()
        .map(|gci| (&mut gci.groups, &mut gci.incomplete));
    for (profile_groups, incomplete) in stated.chain(concluded) {
        for group in profile_groups {
            let found = completed.get(group);
            group.extend(found.into_iter().flat_map(|(added, _)| added));
            *incomplete |= found.is_some_and(|&(_, omits)| omits);
        }
    }
}

/// Stores `c`'s form, or, when its groups could not be numbered, removes
/// any earlier form and reports the concept instead (RCA-CONV-1).
fn record_form(
    forms: &mut HashMap<SctId, NecessaryNormalForm>,
    skipped: &mut Vec<SkippedConstruct>,
    c: SctId,
    form: Option<NecessaryNormalForm>,
) {
    match form {
        Some(form) => {
            forms.insert(c, form);
        }
        None => {
            forms.remove(&c);
            skipped.push(SkippedConstruct::UnnumberableGroups { concept: c });
        }
    }
}

fn dedup_unordered<T: std::hash::Hash + Eq + Copy>(items: &mut Vec<T>) {
    let mut seen = HashSet::with_capacity(items.len());
    items.retain(|&item| seen.insert(item));
}

/// `p` survives as a proximal parent of `c` when `p` is strictly more
/// general than `c` and no other strict entailed supertype `q` of `c`
/// already implies `p` (spec/14 rules 1 and 3).
///
/// Concepts equivalent to `c` are excluded: keeping an equivalent as a
/// parent would eliminate strict supertypes and produce an IS-A cycle
/// detached from the hierarchy (spec/07 rule 2). Two *equivalent* strict
/// supertypes imply each other, so a naive "drop `p` when some `q` implies
/// it" would eliminate both and leave `c` with no parent at all (spec/14
/// rule 5); equivalent strict supertypes therefore keep their lowest SCTID
/// deterministically.
fn proximal_parents(
    c: SctId,
    supers: Vec<SctId>,
    is_subsumed_by: impl Fn(SctId, SctId) -> bool,
) -> Vec<SctId> {
    // The parents of the supertypes seen so far. Subsumption is transitive, so
    // what a dropped supertype implies, the one that replaced it implies too:
    // each need only be compared with these few, not with every other one.
    let mut proximal: Vec<SctId> = Vec::new();
    for p in supers {
        if is_subsumed_by(p, c) {
            continue;
        }
        // `q` makes `p` redundant when it implies `p`, unless `p` implies it
        // back: they are equivalent, and the lower id survives.
        let redundant = |q, p| is_subsumed_by(q, p) && (!is_subsumed_by(p, q) || q < p);
        if !proximal.iter().any(|&q| redundant(q, p)) {
            proximal.retain(|&q| !redundant(p, q));
            proximal.push(p);
        }
    }
    proximal
}

/// Each attribute's directly stated super-attributes, object and data
/// (spec/14 rule 9). A property chain states none, unless it has a single
/// operand and so is a plain hierarchy axiom (spec/13 rule 1).
fn super_properties(axioms: &[Axiom]) -> HashMap<SctId, Vec<SctId>> {
    let mut direct: HashMap<SctId, Vec<SctId>> = HashMap::new();
    for axiom in axioms {
        let (sub, sup) = match axiom {
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Named(sub),
                sup,
            }
            | Axiom::SubDataPropertyOf { sub, sup } => (*sub, *sup),
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Chain(ids),
                sup,
            } => match ids.as_slice() {
                [only] => (*only, *sup),
                _ => continue,
            },
            _ => continue,
        };
        direct.entry(sub).or_default().push(sup);
    }
    direct
}

/// The IS-A parents of every concept that is, or is subsumed by, an attribute
/// with a super-attribute: its class and attribute supertypes together,
/// reduced like any other parents (spec/14 rule 9). Every other concept's
/// class parents already are the answer, so it is absent here.
fn attribute_parents(
    concepts: &[SctId],
    classification: &Classification,
    super_properties: &HashMap<SctId, Vec<SctId>>,
) -> HashMap<SctId, Vec<SctId>> {
    let affected = concepts.iter().copied().filter(|c| {
        super_properties.contains_key(c)
            || classification
                .subsumers(*c)
                .any(|sup| super_properties.contains_key(&sup))
    });
    let supers: HashMap<SctId, HashSet<SctId>> = affected
        .map(|c| {
            let mut seen = HashSet::new();
            let mut pending = vec![c];
            while let Some(next) = pending.pop() {
                let attributes = super_properties.get(&next).into_iter().flatten().copied();
                pending.extend(
                    classification
                        .subsumers(next)
                        .chain(attributes)
                        .filter(|&sup| seen.insert(sup)),
                );
            }
            (c, seen)
        })
        .collect();
    let is_subsumed_by = |sub: SctId, sup: SctId| match supers.get(&sub) {
        Some(all) => sub == sup || all.contains(&sup),
        None => classification.is_subsumed_by(sub, sup),
    };
    supers
        .iter()
        .map(|(&c, all)| {
            let all = all.iter().copied().collect();
            (c, proximal_parents(c, all, is_subsumed_by))
        })
        .collect()
}

fn role_in_closure(
    role: SctId,
    ancestor: SctId,
    role_ancestors: &HashMap<SctId, HashSet<SctId>>,
) -> bool {
    role == ancestor
        || role_ancestors
            .get(&role)
            .is_some_and(|ancestors| ancestors.contains(&ancestor))
}

/// Transitive closure of `SubObjectPropertyOf`'s plain (non-chain) role
/// hierarchy edges, reflexive (`r` is its own ancestor) so callers never
/// need a separate `==` check alongside a closure lookup.
fn role_ancestor_closure(axioms: &[Axiom]) -> HashMap<SctId, HashSet<SctId>> {
    let tbox = normalize::normalize(axioms);
    let mut direct: HashMap<SctId, Vec<SctId>> = HashMap::new();
    for &(sub, sup) in &tbox.role_hierarchy {
        direct.entry(sub).or_default().push(sup);
    }

    let mut closure: HashMap<SctId, HashSet<SctId>> = HashMap::new();
    for &role in direct.keys() {
        let mut seen = HashSet::from([role]);
        let mut queue = vec![role];
        while let Some(r) = queue.pop() {
            for &next in direct.get(&r).map(Vec::as_slice).unwrap_or(&[]) {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
        }
        closure.insert(role, seen);
    }
    closure
}

/// One `SubObjectPropertyOf(ObjectPropertyChain(t s) r)` axiom, in the
/// reference implementation's names: `t ∘ s ⊑ r` (spec/14 Rule 2).
///
/// A `TransitiveObjectProperty(r)` axiom is the chain `r ∘ r ⊑ r`, and is
/// collected here as one — which is why transitive-property redundancy
/// needs no separate rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PropertyChain {
    source: SctId,
    destination: SctId,
    inferred: SctId,
}

/// Every property chain in `axioms`. Chains longer than two operands are
/// skipped: `snomed-classify` normalizes them for *classification* with
/// fresh intermediate roles (spec/13), but those fresh roles name nothing
/// a relationship can refer to, so they can't participate in the
/// relationship-level redundancy Rule 2 describes. SNOMED CT uses only
/// two-operand chains (spec/12).
fn property_chains(axioms: &[Axiom]) -> Vec<PropertyChain> {
    let mut chains = Vec::new();
    for axiom in axioms {
        match axiom {
            Axiom::SubObjectPropertyOf {
                sub: ObjectPropertyExpression::Chain(ids),
                sup,
            } => {
                if let [source, destination] = *ids.as_slice() {
                    chains.push(PropertyChain {
                        source,
                        destination,
                        inferred: *sup,
                    });
                }
            }
            Axiom::TransitiveObjectProperty(r) => chains.push(PropertyChain {
                source: *r,
                destination: *r,
                inferred: *r,
            }),
            _ => {}
        }
    }
    chains.sort_by_key(|c| (c.source, c.destination, c.inferred));
    chains.dedup();
    chains
}

/// Direct `concept --property--> filler` edges for every property that
/// appears as a chain's *destination*, taken from the first pass's normal
/// forms — the reference implementation's `NodeGraph` per traversable
/// property.
///
/// Only chain destinations need a graph: Rule 2 asks "does `D` reach `C`
/// via `s`", and `s` is always a chain's destination type.
#[derive(Debug, Default)]
struct NodeGraphs {
    edges: HashMap<(SctId, SctId), Vec<SctId>>,
    /// `concept --> filler` for every attribute, grouped or not, that can
    /// take part in any chain: what a Rule 2 removal can depend on.
    links: HashMap<SctId, Vec<SctId>>,
}

impl NodeGraphs {
    fn build(
        chains: &[PropertyChain],
        role_ancestors: &HashMap<SctId, HashSet<SctId>>,
        forms: &HashMap<SctId, NecessaryNormalForm>,
    ) -> Self {
        let traversable: HashSet<SctId> = chains.iter().map(|c| c.destination).collect();
        let mut edges: HashMap<(SctId, SctId), Vec<SctId>> = HashMap::new();
        let mut links: HashMap<SctId, Vec<SctId>> = HashMap::new();
        for (&concept, form) in forms {
            for attribute in &form.attributes {
                if chains.iter().any(|chain| {
                    role_in_closure(attribute.type_id, chain.source, role_ancestors)
                        || role_in_closure(attribute.type_id, chain.destination, role_ancestors)
                }) {
                    links
                        .entry(concept)
                        .or_default()
                        .push(attribute.destination_id);
                }
                // Only ungrouped (group 0) attributes participate in
                // property-chain traversal: a role-grouped attribute sits
                // inside `∃RoleGroup.(...)` and does not compose directly
                // with an outer `t ∘ s ⊑ r` chain (spec/14 rule 6).
                if attribute.group != 0 {
                    continue;
                }
                for &property in &traversable {
                    if role_in_closure(attribute.type_id, property, role_ancestors) {
                        edges
                            .entry((concept, property))
                            .or_default()
                            .push(attribute.destination_id);
                    }
                }
            }
        }
        for targets in edges.values_mut() {
            targets.sort_unstable();
            targets.dedup();
        }
        NodeGraphs { edges, links }
    }

    /// Whether following any chain-relevant attributes from `from`, however
    /// many, arrives at a member of `subject` (spec/14 rule 6).
    fn leads_to(&self, from: SctId, subject: &[SctId]) -> bool {
        let mut seen = HashSet::from([from]);
        let mut queue = vec![from];
        while let Some(node) = queue.pop() {
            if subject.contains(&node) {
                return true;
            }
            for &next in self.links.get(&node).into_iter().flatten() {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
        }
        false
    }

    /// Everything reachable from `from` by following at least one `property`
    /// edge (one hop when `transitive` is false; one or more hops when
    /// `transitive` is true), plus the concept-subsumption ancestors of
    /// every concept so reached (spec/14 rule 6).
    fn chain_closure(
        &self,
        from: SctId,
        property: SctId,
        transitive: bool,
        classification: &Classification,
    ) -> HashSet<SctId> {
        let mut reached = HashSet::new();
        let mut queue = Vec::new();
        for &next in self
            .edges
            .get(&(from, property))
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            reached.insert(next);
            if transitive {
                queue.push(next);
            }
        }
        while let Some(node) = queue.pop() {
            for &next in self
                .edges
                .get(&(node, property))
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                if reached.insert(next) {
                    queue.push(next);
                }
            }
        }
        let ancestors: Vec<SctId> = reached
            .iter()
            .flat_map(|&node| classification.subsumers(node))
            .collect();
        reached.extend(ancestors);
        reached
    }
}

/// What Rule 2 needs, on the second pass only.
#[derive(Debug, Clone, Copy)]
struct ChainRule<'a> {
    chains: &'a [PropertyChain],
    graphs: &'a NodeGraphs,
    /// The equivalence class whose attributes are being reduced.
    subject: &'a [SctId],
    /// Every pair of attributes asks about the same few fillers.
    found: &'a RefCell<Reachability>,
}

/// What [`NodeGraphs`] has answered so far for one subject.
#[derive(Debug, Default)]
struct Reachability {
    /// [`NodeGraphs::chain_closure`] by its first three arguments.
    closures: HashMap<(SctId, SctId, bool), HashSet<SctId>>,
    /// [`NodeGraphs::leads_to`] the subject.
    leads_back: HashMap<SctId, bool>,
}

struct Context<'a> {
    profiles: &'a HashMap<SctId, StatedProfile>,
    gci_profiles: &'a [GciProfile],
    matched_probes: &'a HashMap<SctId, Vec<usize>>,
    classification: &'a Classification,
    role_ancestors: &'a HashMap<SctId, HashSet<SctId>>,
    proximal: &'a HashMap<SctId, Vec<SctId>>,
    cache: HashMap<SctId, Vec<GroupCandidate>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupCandidate {
    /// `true` if this candidate originated as (or was inherited from) an
    /// ungrouped (`relationshipGroup 0`) stated attribute.
    group0: bool,
    fragments: Vec<RawAttribute>,
}

fn equivalence_class(c: SctId, classification: &Classification) -> Vec<SctId> {
    let mut class: Vec<SctId> = classification.equivalent_to(c).collect();
    class.push(c);
    class.sort_unstable();
    class.dedup();
    class
}

fn class_parents(class: &[SctId], proximal: &HashMap<SctId, Vec<SctId>>) -> Vec<SctId> {
    let mut parents: Vec<SctId> = class
        .iter()
        .flat_map(|member| proximal.get(member).into_iter().flatten().copied())
        .collect();
    parents.sort_unstable();
    parents.dedup();
    parents
}

fn push_profile_candidates(
    ungrouped: &[RawAttribute],
    groups: &[Vec<RawAttribute>],
    out: &mut Vec<GroupCandidate>,
) {
    out.extend(ungrouped.iter().map(|&attr| GroupCandidate {
        group0: true,
        fragments: vec![attr],
    }));
    out.extend(groups.iter().map(|group| GroupCandidate {
        group0: false,
        fragments: group.clone(),
    }));
}

fn combine_groups(
    class: &[SctId],
    inherited: impl IntoIterator<Item = GroupCandidate>,
    ctx: &Context<'_>,
) -> Vec<GroupCandidate> {
    let mut own = Vec::new();
    for profile in class.iter().filter_map(|member| ctx.profiles.get(member)) {
        push_profile_candidates(&profile.ungrouped, &profile.groups, &mut own);
    }

    let mut gci = Vec::new();
    let mut probe_ids: Vec<usize> = class
        .iter()
        .filter_map(|member| ctx.matched_probes.get(member))
        .flatten()
        .copied()
        .collect();
    probe_ids.sort_unstable();
    probe_ids.dedup();
    for profile in probe_ids.iter().filter_map(|&id| ctx.gci_profiles.get(id)) {
        push_profile_candidates(&profile.ungrouped, &profile.groups, &mut gci);
    }

    // Own groups win ties over inherited ones, and inherited ones over GCI
    // conclusions; within each tier the order is canonical, never the axioms'
    // (spec/14, spec/09 rule 5).
    let mut all = Vec::new();
    for mut tier in [own, inherited.into_iter().collect(), gci] {
        for group in &mut tier {
            group.fragments = reduce_fragments(
                std::mem::take(&mut group.fragments),
                ctx.role_ancestors,
                ctx.classification,
                None,
            );
        }
        tier.sort_by(|a, b| a.fragments.cmp(&b.fragments).then(b.group0.cmp(&a.group0)));
        tier.dedup();
        all.extend(tier);
    }
    reduce_by_implication(all, |a, b| {
        group_is_same_or_stronger(a, b, ctx.role_ancestors, ctx.classification, None)
    })
}

/// Computes (and caches) `c`'s first-pass redundancy-reduced attribute
/// groups: every equivalent member's stated groups plus each strict
/// proximal parent's already-reduced groups, combined via
/// [`combine_groups`].
///
/// Equivalent concepts are computed together as one class (spec/14 rule 3;
/// spec/09 rule 5). Every proximal parent is strictly more general than
/// the class, and strict subsumption is acyclic, so the walk terminates
/// without an in-progress guard. It keeps its own stack rather than
/// recursing: hierarchy depth is input, and must not be able to overflow
/// the call stack (spec/14 rule 3).
fn groups_for(c: SctId, ctx: &mut Context<'_>) -> Vec<GroupCandidate> {
    if let Some(cached) = ctx.cache.get(&c) {
        return cached.clone();
    }
    let mut candidates = Vec::new();
    let mut stack = vec![PendingClass::new(c, ctx)];
    while let Some(mut pending) = stack.pop() {
        if let Some(parent) = pending.unvisited.pop() {
            stack.push(pending);
            if !ctx.cache.contains_key(&parent) {
                stack.push(PendingClass::new(parent, ctx));
            }
            continue;
        }
        // Every parent is cached now. `c` is the bottom of the stack, so its
        // class is the last one computed and the one returned.
        let inherited = first_pass_groups(&pending.parents, ctx);
        candidates = combine_groups(&pending.class, inherited, ctx);
        for member in pending.class {
            ctx.cache.insert(member, candidates.clone());
        }
    }
    candidates
}

/// One equivalence class waiting in [`groups_for`] for its parents.
struct PendingClass {
    class: Vec<SctId>,
    parents: Vec<SctId>,
    unvisited: Vec<SctId>,
}

impl PendingClass {
    fn new(c: SctId, ctx: &Context<'_>) -> Self {
        let class = equivalence_class(c, ctx.classification);
        let parents = class_parents(&class, ctx.proximal);
        PendingClass {
            class,
            unvisited: parents.clone(),
            parents,
        }
    }
}

/// The cached first-pass groups of every concept in `parents`, in order.
fn first_pass_groups(parents: &[SctId], ctx: &Context<'_>) -> Vec<GroupCandidate> {
    parents
        .iter()
        .flat_map(|parent| ctx.cache.get(parent).into_iter().flatten().cloned())
        .collect()
}

/// Applies Rule 2 to `c`'s first-pass groups. It starts from that frozen
/// result, not from the stated and inherited groups: an attribute that Rule 1
/// already removed must not return as the witness for another removal,
/// because the node graphs do not contain it (spec/14 rule 6). Second-pass
/// results never depend on the order in which concepts are visited (spec/09
/// rule 5).
fn recompute_groups(
    c: SctId,
    ctx: &Context<'_>,
    chains: &[PropertyChain],
    graphs: &NodeGraphs,
) -> Vec<GroupCandidate> {
    let class = equivalence_class(c, ctx.classification);
    let rule = Some(ChainRule {
        chains,
        graphs,
        subject: &class,
        found: &RefCell::default(),
    });
    let mut groups = first_pass_groups(&[c], ctx);
    for group in &mut groups {
        group.fragments = reduce_fragments(
            std::mem::take(&mut group.fragments),
            ctx.role_ancestors,
            ctx.classification,
            rule,
        );
    }
    reduce_by_implication(groups, |a, b| {
        group_is_same_or_stronger(a, b, ctx.role_ancestors, ctx.classification, rule)
    })
}

/// Reduces redundant attributes *within* a single group using the same
/// Rules 1 and 2 that compare whole groups, deduplicating exact copies and
/// keeping one deterministic representative per implication cycle (spec/14
/// rule 6).
fn reduce_fragments(
    mut fragments: Vec<RawAttribute>,
    role_ancestors: &HashMap<SctId, HashSet<SctId>>,
    classification: &Classification,
    chains: Option<ChainRule<'_>>,
) -> Vec<RawAttribute> {
    fragments.sort_unstable();
    fragments.dedup();
    reduce_by_implication(fragments, |&stronger, &weaker| {
        fragment_is_same_or_stronger(stronger, weaker, role_ancestors, classification, chains)
    })
}

/// Drops any item implied transitively by a surviving witness, while keeping
/// the lowest-index representative from any implication cycle that has no
/// strictly stronger witness (`items` is already sorted in preference order).
fn reduce_by_implication<T>(items: Vec<T>, implies_step: impl Fn(&T, &T) -> bool) -> Vec<T> {
    if items.len() <= 1 {
        return items;
    }
    // Kosaraju's algorithm. A source component has no stronger witness.
    // Visit iteratively because the number of candidates is input-dependent.
    let mut forward = vec![Vec::new(); items.len()];
    let mut reverse = vec![Vec::new(); items.len()];
    for (i, (lhs, edges)) in items.iter().zip(&mut forward).enumerate() {
        for (j, (rhs, incoming)) in items.iter().zip(&mut reverse).enumerate() {
            if i != j && implies_step(lhs, rhs) {
                edges.push(j);
                incoming.push(i);
            }
        }
    }
    if forward.iter().all(Vec::is_empty) {
        return items;
    }
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    for start in 0..items.len() {
        if !seen.insert(start) {
            continue;
        }
        let mut stack = vec![(start, forward.get(start).into_iter().flatten())];
        while let Some((node, edges)) = stack.last_mut() {
            if let Some(&next) = edges.find(|&&n| seen.insert(n)) {
                stack.push((next, forward.get(next).into_iter().flatten()));
            } else {
                order.push(*node);
                stack.pop();
            }
        }
    }

    // In decreasing finish order, any incoming edge from outside this
    // component leads to one already assigned to a different start.
    let mut owner = HashMap::new();
    let mut keep = HashSet::new();
    for start in order.into_iter().rev() {
        if owner.contains_key(&start) {
            continue;
        }
        let mut first = start;
        let mut source = true;
        let mut pending = vec![start];
        owner.insert(start, start);
        while let Some(node) = pending.pop() {
            first = first.min(node);
            for &from in reverse.get(node).into_iter().flatten() {
                match owner.entry(from) {
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(start);
                        pending.push(from);
                    }
                    std::collections::hash_map::Entry::Occupied(entry) => {
                        source &= *entry.get() == start;
                    }
                }
            }
        }
        if source {
            keep.insert(first);
        }
    }
    items
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| keep.contains(&i).then_some(item))
        .collect()
}

/// `candidate` is same-or-stronger than `other` when every fragment in
/// `other` is made redundant by some fragment in `candidate` — `candidate`
/// may have extra fragments `other` doesn't need to cover.
fn group_is_same_or_stronger(
    candidate: &GroupCandidate,
    other: &GroupCandidate,
    role_ancestors: &HashMap<SctId, HashSet<SctId>>,
    classification: &Classification,
    chains: Option<ChainRule<'_>>,
) -> bool {
    candidate.group0 == other.group0
        && other.fragments.iter().all(|&weaker| {
            candidate.fragments.iter().any(|&stronger| {
                fragment_is_same_or_stronger(
                    stronger,
                    weaker,
                    role_ancestors,
                    classification,
                    chains,
                )
            })
        })
}

/// Whether `stronger` makes `weaker` redundant, by either of spec/14's two
/// rules. Named after the reference implementation's
/// `RelationshipFragment.isSameOrStrongerThan`, and following its
/// vocabulary: `stronger` is `B = (u, D)`, `weaker` is `A = (r, C)`.
///
/// **Rule 1 — class and role inclusions.** `A` is redundant when `u` is
/// `r` or a subtype of it, and `D` is `C` or a subtype of it.
///
/// **Rule 2 — property chains.** Given a chain `t ∘ s ⊑ p` with `p ⊑ r`,
/// `A` is redundant when `u ⊑ t` and `D` reaches `C` via at least one
/// ungrouped `s`-edge (transitively when `p ⊑ t` or `s` is transitive).
/// Those edges may be removed in turn, so `D` must not lead back to the
/// subject: two removals could then rest on each other (spec/14 rule 6).
/// Only available on the second pass, when `chains` is `Some` — the node
/// graphs it needs are built from the first pass's forms.
fn fragment_is_same_or_stronger(
    stronger: RawAttribute,
    weaker: RawAttribute,
    role_ancestors: &HashMap<SctId, HashSet<SctId>>,
    classification: &Classification,
    chains: Option<ChainRule<'_>>,
) -> bool {
    let (u, d) = stronger;
    let (r, c) = weaker;

    // Rule 1.
    if role_in_closure(u, r, role_ancestors) && (d == c || classification.is_subsumed_by(d, c)) {
        return true;
    }

    // Rule 2.
    let Some(ChainRule {
        chains,
        graphs,
        subject,
        found,
    }) = chains
    else {
        return false;
    };
    let mut found = found.borrow_mut();
    let reached = chains
        .iter()
        .filter(|chain| {
            role_in_closure(chain.inferred, r, role_ancestors)
                && role_in_closure(u, chain.source, role_ancestors)
        })
        .any(|chain| {
            let transitive = role_in_closure(chain.inferred, chain.source, role_ancestors)
                || chains.iter().any(|other| {
                    role_in_closure(chain.destination, other.source, role_ancestors)
                        && role_in_closure(chain.destination, other.destination, role_ancestors)
                        && role_in_closure(other.inferred, chain.destination, role_ancestors)
                });
            let closure = found
                .closures
                .entry((d, chain.destination, transitive))
                .or_insert_with(|| {
                    graphs.chain_closure(d, chain.destination, transitive, classification)
                });
            closure.contains(&c)
        });
    reached
        && !*found
            .leads_back
            .entry(d)
            .or_insert_with(|| graphs.leads_to(d, subject))
}

/// The 1-based group number of the `index`-th numbered group, or `None` when it does
/// not fit a `u32` (RCA-CONV-1). The caller reports the concept instead of renumbering.
fn group_number(index: usize) -> Option<u32> {
    u32::try_from(index).ok()?.checked_add(1)
}

/// `None` when a group cannot be numbered; see [`group_number`].
fn finalize(is_a: Vec<SctId>, candidates: Vec<GroupCandidate>) -> Option<NecessaryNormalForm> {
    finalize_numbered(is_a, candidates, group_number)
}

/// [`finalize`] with its group numbering supplied, so the refusal path is
/// testable without four billion groups.
fn finalize_numbered(
    mut is_a: Vec<SctId>,
    candidates: Vec<GroupCandidate>,
    number: impl Fn(usize) -> Option<u32>,
) -> Option<NecessaryNormalForm> {
    is_a.sort();
    is_a.dedup();

    let mut ungrouped: Vec<RawAttribute> = Vec::new();
    let mut numbered_groups: Vec<Vec<RawAttribute>> = Vec::new();
    for candidate in candidates {
        if candidate.group0 {
            ungrouped.extend(candidate.fragments);
        } else {
            numbered_groups.push(candidate.fragments);
        }
    }
    ungrouped.sort();

    // Stable, deterministic numbering: sort groups by their fragments.
    for group in &mut numbered_groups {
        group.sort();
    }
    numbered_groups.sort();

    let mut attributes: Vec<Attribute> = ungrouped
        .into_iter()
        .map(|(type_id, destination_id)| Attribute {
            group: 0,
            type_id,
            destination_id,
        })
        .collect();
    for (index, group) in numbered_groups.into_iter().enumerate() {
        let group_number = number(index)?;
        attributes.extend(
            group
                .into_iter()
                .map(|(type_id, destination_id)| Attribute {
                    group: group_number,
                    type_id,
                    destination_id,
                }),
        );
    }

    Some(NecessaryNormalForm { is_a, attributes })
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify;

    #[test]
    fn unnumberable_groups_replace_a_form_with_a_report() {
        let c = id(1098);
        let attribute = (id(1099), id(1100));
        let numbered = || {
            vec![GroupCandidate {
                group0: false,
                fragments: vec![attribute],
            }]
        };
        assert!(finalize_numbered(vec![], numbered(), |_| None).is_none());
        assert!(finalize_numbered(vec![], numbered(), group_number).is_some());

        let mut forms = HashMap::new();
        let mut skipped = Vec::new();
        record_form(&mut forms, &mut skipped, c, finalize(vec![], numbered()));
        assert!(forms.contains_key(&c));
        record_form(&mut forms, &mut skipped, c, None);
        assert!(forms.is_empty());
        assert_eq!(
            skipped,
            vec![SkippedConstruct::UnnumberableGroups { concept: c }]
        );
    }

    #[test]
    fn group_number_is_one_based_and_refuses_past_u32() {
        assert_eq!(group_number(0), Some(1));
        assert_eq!(group_number(usize::MAX), None);
        if let Ok(last) = usize::try_from(4_294_967_294_u64) {
            assert_eq!(group_number(last), Some(u32::MAX)); // last success
            assert_eq!(group_number(last + 1), None); // first failure
        }
    }
    use snomed_core::sctid::ComponentType;

    /// A synthetic, check-digit-valid SCTID for test fixture concepts
    /// that aren't genuine SNOMED CT concepts (root `CLAUDE.md` convention).
    fn id(item: u64) -> SctId {
        SctId::compose(item, ComponentType::Concept, None).unwrap()
    }

    fn ax(s: &str) -> Axiom {
        snomed_owl::parse(s).unwrap_or_else(|e| panic!("failed to parse {s:?}: {e}"))
    }

    fn axioms(strs: &[String]) -> Vec<Axiom> {
        strs.iter().map(|s| ax(s)).collect()
    }

    #[test]
    fn implication_reduction_matches_reachability_on_every_four_node_graph() {
        let nodes = [0_usize, 1, 2, 3];
        let edges: Vec<_> = nodes
            .into_iter()
            .flat_map(|i| nodes.map(|j| (i, j)))
            .filter(|(i, j)| i != j)
            .collect();
        for mask in 0..(1_u32 << edges.len()) {
            let mut reaches = [[false; 4]; 4];
            for (bit, &(i, j)) in edges.iter().enumerate() {
                reaches[i][j] = mask & (1 << bit) != 0;
            }
            let got = reduce_by_implication(nodes.to_vec(), |&a, &b| reaches[a][b]);
            for k in nodes {
                for i in nodes {
                    for j in nodes {
                        reaches[i][j] |= reaches[i][k] && reaches[k][j];
                    }
                }
            }
            let expected: Vec<_> = nodes
                .into_iter()
                .filter(|&i| {
                    !nodes
                        .iter()
                        .any(|&j| reaches[j][i] && (!reaches[i][j] || j < i))
                })
                .collect();
            assert_eq!(got, expected, "edges {mask:b}");
        }
    }

    /// spec/14 rule 10: what a general concept inclusion says about a role
    /// group itself belongs in that group, whether the group is stated,
    /// inherited, or concluded by another inclusion.
    #[test]
    fn general_inclusions_apply_inside_role_groups() {
        let [a, b, child, r, v, s, w, named, t, u, p, q] = [
            3101, 3102, 3103, 3104, 3105, 3106, 3107, 3108, 3109, 3110, 3111, 3112,
        ]
        .map(id);
        let some = |type_id, value| format!("ObjectSomeValuesFrom(:{type_id} :{value})");
        let grouped = |attributes: &str| format!("ObjectSomeValuesFrom(:609096000 {attributes})");
        let group = grouped(&some(r, v));
        let report = necessary_normal_form(&axioms(&[
            format!("SubClassOf(:{a} ObjectIntersectionOf(:{b} {group}))"),
            format!("SubClassOf(:{child} :{a})"),
            format!("SubClassOf({} {})", some(r, v), some(s, w)),
            // A named concept the group's conjunction satisfies.
            format!("SubClassOf({} :{named})", some(s, w)),
            format!("SubClassOf(:{named} {})", some(t, u)),
            // A group another inclusion concludes.
            format!("SubClassOf(ObjectIntersectionOf(:{p} :{q}) {group})"),
        ]));
        assert!(report.skipped.is_empty() && report.incomplete.is_empty());
        let expected = [(r, v), (s, w), (t, u)].map(|(type_id, destination_id)| Attribute {
            group: 1,
            type_id,
            destination_id,
        });
        assert_eq!(report.forms[&a].attributes, expected);
        assert_eq!(report.forms[&child].attributes, expected);

        let mut with_premise = axioms(&[
            format!("SubClassOf(ObjectIntersectionOf(:{p} :{q}) {group})"),
            format!("SubClassOf({} {})", some(r, v), some(s, w)),
            format!("SubClassOf(:{a} :{p})"),
        ]);
        with_premise.push(ax(&format!("SubClassOf(:{a} :{q})")));
        assert_eq!(
            necessary_normal_form(&with_premise).forms[&a].attributes,
            expected[..2]
        );
    }

    /// spec/14 rules 8 and 10: what the axioms say about a role group but a
    /// group cannot hold leaves the concept, and its descendants, incomplete.
    #[test]
    fn what_a_role_group_cannot_hold_marks_the_concept_incomplete() {
        let [a, child, r, v, s, w, named, other] =
            [3201, 3202, 3203, 3204, 3205, 3206, 3207, 3208].map(id);
        let some = |type_id, value: &dyn std::fmt::Display| {
            format!("ObjectSomeValuesFrom(:{type_id} {value})")
        };
        let value = |id: SctId| format!(":{id}");
        let premise = some(r, &value(v));
        let grouped = |attributes: &str| format!("ObjectSomeValuesFrom(:609096000 {attributes})");
        let concrete = format!("DataHasValue(:{s} \"5\"^^xsd:integer)");
        let conclusions = [
            // A role group cannot nest inside one.
            vec![format!(
                "SubClassOf({premise} {})",
                grouped(&some(s, &value(w)))
            )],
            vec![
                format!("SubClassOf({premise} :{named})"),
                format!("SubClassOf(:{named} {})", grouped(&some(s, &value(w)))),
            ],
            // Neither can these be written as rows at all.
            vec![format!(
                "SubClassOf({premise} {})",
                some(s, &some(s, &value(w)))
            )],
            vec![format!("SubClassOf({premise} {concrete})")],
            vec![
                format!("SubClassOf({premise} :{named})"),
                format!("SubClassOf(:{named} {concrete})"),
            ],
        ];
        for conclusion in conclusions {
            let mut stated = vec![
                format!("SubClassOf(:{a} {})", grouped(&premise)),
                format!("SubClassOf(:{child} :{a})"),
                format!("SubClassOf(:{other} {})", some(r, &value(w))),
            ];
            stated.extend(conclusion);
            let report = necessary_normal_form(&axioms(&stated));
            assert!(report.incomplete.contains(&a), "{stated:?}");
            assert!(report.incomplete.contains(&child), "{stated:?}");
            assert!(!report.incomplete.contains(&other), "{stated:?}");
        }
    }

    #[test]
    fn inherited_direct_restriction_and_gci_group_both_survive() {
        let [a, b, c, r, d] = [1001, 1002, 1003, 1004, 1005].map(id);
        let direct = format!("ObjectSomeValuesFrom(:{r} :{d})");
        let report = necessary_normal_form(&axioms(&[
            format!("SubClassOf(:{a} :{b})"),
            format!("SubClassOf(:{a} :{c})"),
            format!("SubClassOf(:{b} {direct})"),
            format!("SubClassOf(ObjectIntersectionOf(:{b} :{c}) ObjectSomeValuesFrom(:609096000 {direct}))"),
        ]));
        assert!(report.skipped.is_empty() && report.incomplete.is_empty());
        assert_eq!(
            report.forms[&a].attributes,
            [0, 1].map(|group| Attribute {
                group,
                type_id: r,
                destination_id: d,
            })
        );
    }

    /// Group inheritance walks the hierarchy with a heap-allocated stack, so
    /// a chain far deeper than any real one cannot overflow the call stack
    /// (spec/14 rule 3). Ids ascend toward the root, so the first concept
    /// visited needs the whole chain. The thread is small to keep the chain
    /// short: subsumption over a chain is inherently quadratic.
    #[test]
    fn a_deep_hierarchy_does_not_overflow_the_call_stack() {
        const DEPTH: u64 = 400;
        let mut axioms: Vec<Axiom> = (1000..1000 + DEPTH)
            .map(|i| ax(&format!("SubClassOf(:{} :{})", id(i), id(i + 1))))
            .collect();
        axioms.push(ax(&format!(
            "SubClassOf(:{} ObjectSomeValuesFrom(:{} :{}))",
            id(1000 + DEPTH),
            id(5000),
            id(6000)
        )));
        let forms = std::thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(move || necessary_normal_form(&axioms).forms)
            .unwrap()
            .join()
            .unwrap();
        let bottom = forms.get(&id(1000)).unwrap();
        assert_eq!(bottom.is_a, vec![id(1001)]);
        assert_eq!(bottom.attributes.len(), 1, "inherited down the whole chain");
    }

    #[test]
    fn proximal_parents_exclude_transitively_redundant_ancestors() {
        let a = id(2001);
        let b = id(2002);
        let c = id(2003);
        let input = axioms(&[
            format!("SubClassOf(:{a} :{b})"),
            format!("SubClassOf(:{b} :{c})"),
        ]);
        let report = necessary_normal_form(&input);

        // A is entailed to be a subtype of both B and C, but C is
        // redundant (implied transitively via B) — only B survives.
        let nnf_a = &report.forms[&a];
        assert_eq!(nnf_a.is_a, vec![b]);
        let nnf_b = &report.forms[&b];
        assert_eq!(nnf_b.is_a, vec![c]);
    }

    /// Two equivalent supertypes above a lower one, and one apart: whatever
    /// order they come in, the parents are the same.
    #[test]
    fn proximal_parents_do_not_depend_on_order() {
        let c = id(2000);
        let [low, same, other, apart] = [2001, 2002, 2003, 2004].map(id);
        let equivalent = [same, other];
        let implies = |a: SctId, b: SctId| {
            a == b
                || a == c
                || (a == low && equivalent.contains(&b))
                || (equivalent.contains(&a) && equivalent.contains(&b))
        };
        let expect = |supers: &[SctId], parents: &[SctId]| {
            for turn in 0..supers.len() {
                let mut supers = supers.to_vec();
                supers.rotate_left(turn);
                for _ in 0..2_u8 {
                    supers.reverse();
                    let mut found = proximal_parents(c, supers.clone(), implies);
                    found.sort_unstable();
                    assert_eq!(found, parents, "from {supers:?}");
                }
            }
        };
        expect(&[low, same, other, apart, c], &[low, apart]);
        expect(&[same, other, apart], &[same, apart]);
        expect(&[same, other], &[same]);
    }

    #[test]
    fn own_specific_attribute_makes_inherited_general_one_redundant() {
        // Parent has `site = General`; Child (a subtype of Parent) states
        // its own `site = Specific`, where Specific is a subtype of
        // General. Child's NNF must keep only the specific attribute —
        // the inherited general one is implied by it.
        let parent = id(2010);
        let child = id(2011);
        let site = id(2012);
        let general = id(2013);
        let specific = id(2014);
        let input = axioms(&[
            format!("SubClassOf(:{specific} :{general})"),
            format!("SubClassOf(:{parent} ObjectSomeValuesFrom(:{site} :{general}))"),
            format!("SubClassOf(:{child} :{parent})"),
            format!("SubClassOf(:{child} ObjectSomeValuesFrom(:{site} :{specific}))"),
        ]);
        let report = necessary_normal_form(&input);

        let nnf_child = &report.forms[&child];
        assert_eq!(
            nnf_child.attributes,
            vec![Attribute {
                group: 0,
                type_id: site,
                destination_id: specific
            }]
        );
    }

    #[test]
    fn role_hierarchy_makes_general_attribute_type_redundant() {
        // Parent has `genericAttr = V`; Child states its own
        // `specificAttr = V`, where specificAttr is a subtype (in the
        // role hierarchy) of genericAttr. Child's NNF keeps only the
        // specific-typed attribute.
        let parent = id(2020);
        let child = id(2021);
        let generic_attr = id(2022);
        let specific_attr = id(2023);
        let value = id(2024);
        let input = axioms(&[
            format!("SubObjectPropertyOf(:{specific_attr} :{generic_attr})"),
            format!("SubClassOf(:{parent} ObjectSomeValuesFrom(:{generic_attr} :{value}))"),
            format!("SubClassOf(:{child} :{parent})"),
            format!("SubClassOf(:{child} ObjectSomeValuesFrom(:{specific_attr} :{value}))"),
        ]);
        let report = necessary_normal_form(&input);

        let nnf_child = &report.forms[&child];
        assert_eq!(
            nnf_child.attributes,
            vec![Attribute {
                group: 0,
                type_id: specific_attr,
                destination_id: value
            }]
        );
    }

    #[test]
    fn role_group_is_reconstructed_from_the_owl_encoding() {
        // The real SNOMED OWL pattern (spec/12, spec/14): a role group is
        // ObjectSomeValuesFrom(RoleGroup, ObjectIntersectionOf(attrs...)).
        let concept = id(2030);
        let parent = id(2031);
        let finding_site = id(2032);
        let site_value = id(2033);
        let morphology = id(2034);
        let morphology_value = id(2035);
        let input = axioms(&[format!(
            "EquivalentClasses(:{concept} ObjectIntersectionOf(:{parent} \
             ObjectSomeValuesFrom(:609096000 ObjectIntersectionOf(\
             ObjectSomeValuesFrom(:{finding_site} :{site_value}) \
             ObjectSomeValuesFrom(:{morphology} :{morphology_value})))))"
        )]);
        let report = necessary_normal_form(&input);

        let nnf = &report.forms[&concept];
        assert_eq!(nnf.is_a, vec![parent]);
        let mut attrs = nnf.attributes.clone();
        attrs.sort_by_key(|a| a.type_id);
        assert_eq!(
            attrs,
            vec![
                Attribute {
                    group: 1,
                    type_id: finding_site,
                    destination_id: site_value
                },
                Attribute {
                    group: 1,
                    type_id: morphology,
                    destination_id: morphology_value
                },
            ]
        );
    }

    #[test]
    fn ungrouped_attribute_stays_group_zero() {
        // A top-level ObjectSomeValuesFrom, not wrapped in RoleGroup, is
        // an MRCM-never-grouped-style attribute — relationshipGroup 0.
        let concept = id(2040);
        let attr = id(2041);
        let value = id(2042);
        let input = axioms(&[format!(
            "SubClassOf(:{concept} ObjectSomeValuesFrom(:{attr} :{value}))"
        )]);
        let report = necessary_normal_form(&input);

        let nnf = &report.forms[&concept];
        assert_eq!(
            nnf.attributes,
            vec![Attribute {
                group: 0,
                type_id: attr,
                destination_id: value
            }]
        );
    }

    #[test]
    fn group_redundant_across_two_whole_groups_is_eliminated() {
        // Group 1 (inherited): { siteAttr = GeneralSite }.
        // Group 2 (own, more specific): { siteAttr = SpecificSite, extra = X }.
        // Since SpecificSite ⊑ GeneralSite, group 2 alone entails
        // everything group 1 requires — group 1 is fully redundant.
        let parent = id(2050);
        let child = id(2051);
        let site_attr = id(2052);
        let general_site = id(2053);
        let specific_site = id(2054);
        let extra_attr = id(2055);
        let extra_value = id(2056);
        let input = axioms(&[
            format!("SubClassOf(:{specific_site} :{general_site})"),
            format!(
                "SubClassOf(:{parent} ObjectSomeValuesFrom(:609096000 \
                 ObjectSomeValuesFrom(:{site_attr} :{general_site})))"
            ),
            format!("SubClassOf(:{child} :{parent})"),
            format!(
                "SubClassOf(:{child} ObjectSomeValuesFrom(:609096000 ObjectIntersectionOf(\
                 ObjectSomeValuesFrom(:{site_attr} :{specific_site}) \
                 ObjectSomeValuesFrom(:{extra_attr} :{extra_value}))))"
            ),
        ]);
        let report = necessary_normal_form(&input);

        let nnf_child = &report.forms[&child];
        let mut attrs = nnf_child.attributes.clone();
        attrs.sort_by_key(|a| a.type_id);
        assert_eq!(
            attrs,
            vec![
                Attribute {
                    group: 1,
                    type_id: site_attr,
                    destination_id: specific_site
                },
                Attribute {
                    group: 1,
                    type_id: extra_attr,
                    destination_id: extra_value
                },
            ]
        );
    }

    #[test]
    fn unmodeled_attribute_shape_is_reported_not_silently_dropped() {
        // A DataHasValue filler inside a role group isn't modeled.
        let concept = id(2060);
        let attr = id(2061);
        let value_attr = id(2062);
        let input = axioms(&[format!(
            "SubClassOf(:{concept} ObjectSomeValuesFrom(:609096000 \
             DataHasValue(:{value_attr} \"1\"^^xsd:integer)))"
        )]);
        let report = necessary_normal_form(&input);

        let nnf = &report.forms[&concept];
        assert!(nnf.attributes.is_empty());
        assert!(report
            .skipped
            .contains(&SkippedConstruct::UnmodeledAttributeShape { concept }));
        let _ = attr; // referenced for readability of the fixture only
    }

    #[test]
    fn gci_contributes_only_via_subsumption_never_a_direct_profile() {
        // SubClassOf(ObjectIntersectionOf(A, B), C) — a GCI. X, defined as
        // A AND B, is thereby entailed a subtype of C and inherits C's
        // stated attribute, purely through classification.
        let a = id(2070);
        let b = id(2071);
        let c = id(2072);
        let x = id(2073);
        let attr = id(2074);
        let value = id(2075);
        let input = axioms(&[
            format!("SubClassOf(ObjectIntersectionOf(:{a} :{b}) :{c})"),
            format!("SubClassOf(:{c} ObjectSomeValuesFrom(:{attr} :{value}))"),
            format!("EquivalentClasses(:{x} ObjectIntersectionOf(:{a} :{b}))"),
        ]);
        let report = necessary_normal_form(&input);

        let nnf_x = &report.forms[&x];
        assert!(nnf_x.is_a.contains(&c));
        assert_eq!(
            nnf_x.attributes,
            vec![Attribute {
                group: 0,
                type_id: attr,
                destination_id: value
            }]
        );
    }

    #[test]
    fn equivalent_concepts_share_strict_parents_and_inherited_attributes() {
        // spec/14 rule 3: `A` and `B` are equivalent and strictly below `P`.
        // Neither may become the other's proximal parent (which would form a
        // disconnected cycle and drop `P`), and both must keep `is_a = [P]`
        // and inherit attributes stated on `P` as well as on either member.
        let p = id(1093);
        let a = id(1094);
        let b = id(1095);
        let attr = id(1096);
        let value = id(1097);
        let parent_attr = id(1098);
        let parent_value = id(1099);
        let axioms = [
            ax(&format!(
                "SubClassOf(:{p} ObjectSomeValuesFrom(:{parent_attr} :{parent_value}))"
            )),
            ax(&format!(
                "EquivalentClasses(:{a} ObjectIntersectionOf(:{p} ObjectSomeValuesFrom(:{attr} :{value})))"
            )),
            ax(&format!("SubClassOf(:{b} :{a})")),
            ax(&format!("SubClassOf(:{a} :{b})")),
        ];
        let mut expected = vec![
            Attribute {
                group: 0,
                type_id: attr,
                destination_id: value,
            },
            Attribute {
                group: 0,
                type_id: parent_attr,
                destination_id: parent_value,
            },
        ];
        expected.sort_by_key(|x| (x.type_id, x.destination_id));
        for _ in 0_i32..30_i32 {
            let report = necessary_normal_form(&axioms);
            assert_eq!(report.forms[&a].is_a, vec![p]);
            assert_eq!(report.forms[&b].is_a, vec![p]);
            assert_eq!(report.forms[&a].attributes, expected);
            assert_eq!(report.forms[&b].attributes, expected);
        }
    }

    #[test]
    fn equivalent_parents_do_not_eliminate_each_other() {
        // spec/14 rule 5: `B` and `C` are equivalent, so each implies the
        // other. Dropping every implied parent would leave `A` with no
        // parent at all; exactly one representative (the lower SCTID)
        // must survive.
        let a = id(1090);
        let b = id(1091);
        let c = id(1092);
        assert!(b < c, "the test relies on b sorting before c");
        let report = necessary_normal_form(&[
            ax(&format!("EquivalentClasses(:{b} :{c})")),
            ax(&format!("SubClassOf(:{a} :{b})")),
        ]);
        assert_eq!(report.forms[&a].is_a, vec![b]);
    }

    #[test]
    fn a_property_chain_makes_a_more_general_attribute_redundant() {
        // spec/14 Rule 2, the reference implementation's second pass.
        // Given `findingSite ∘ partOf ⊑ findingSite`, a concept stating
        // both `findingSite = Hand` and `findingSite = UpperLimb` needs
        // only the first: Hand is part of UpperLimb, so the chain already
        // entails the second. Rule 1 cannot see this — neither attribute
        // subsumes the other by role hierarchy and concept subsumption.
        let finding_site = id(1200);
        let part_of = id(1201);
        let hand = id(1202);
        let upper_limb = id(1203);
        let disorder = id(1204);
        let hand_disorder = id(1205);

        let axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{finding_site} :{part_of}) :{finding_site})"
            )),
            // Hand is part of Upper limb — the edge the node graph needs,
            // and it must be in Hand's own normal form to be seen.
            ax(&format!(
                "SubClassOf(:{hand} ObjectSomeValuesFrom(:{part_of} :{upper_limb}))"
            )),
            ax(&format!(
                "EquivalentClasses(:{hand_disorder} ObjectIntersectionOf(:{disorder} \
                 ObjectSomeValuesFrom(:{finding_site} :{hand}) \
                 ObjectSomeValuesFrom(:{finding_site} :{upper_limb})))"
            )),
        ];

        let report = necessary_normal_form(&axioms);
        let form = &report.forms[&hand_disorder];
        let sites: Vec<SctId> = form
            .attributes
            .iter()
            .filter(|a| a.type_id == finding_site)
            .map(|a| a.destination_id)
            .collect();
        assert_eq!(
            sites,
            vec![hand],
            "the Upper limb site is implied by the Hand site through the chain"
        );
    }

    #[test]
    fn a_transitive_property_makes_a_reachable_attribute_redundant() {
        // A `TransitiveObjectProperty` is the chain `r ∘ r ⊑ r`, so it
        // needs no separate rule: stating both `partOf = Hand` and
        // `partOf = UpperLimb` when Hand is part of Upper limb keeps only
        // the more specific one.
        let part_of = id(1210);
        let hand = id(1211);
        let upper_limb = id(1212);
        let structure = id(1213);
        let thing = id(1214);

        let axioms = vec![
            ax(&format!("TransitiveObjectProperty(:{part_of})")),
            ax(&format!(
                "SubClassOf(:{hand} ObjectSomeValuesFrom(:{part_of} :{upper_limb}))"
            )),
            ax(&format!(
                "EquivalentClasses(:{thing} ObjectIntersectionOf(:{structure} \
                 ObjectSomeValuesFrom(:{part_of} :{hand}) \
                 ObjectSomeValuesFrom(:{part_of} :{upper_limb})))"
            )),
        ];

        let report = necessary_normal_form(&axioms);
        let parts: Vec<SctId> = report.forms[&thing]
            .attributes
            .iter()
            .filter(|a| a.type_id == part_of)
            .map(|a| a.destination_id)
            .collect();
        assert_eq!(parts, vec![hand]);
    }

    #[test]
    fn attributes_get_their_parents_from_the_attribute_hierarchy() {
        // spec/14 rule 9.
        let (top, object_top, data_top) = (id(1280), id(1281), id(1282));
        let (site, procedure_site, direct_site) = (id(1283), id(1284), id(1285));
        let (strength, by_class, value) = (id(1286), id(1287), id(1288));
        let (cycle_a, cycle_b) = (id(1289), id(1290));
        let axioms: Vec<Axiom> = [
            format!("SubClassOf(:{object_top} :{top})"),
            format!("SubClassOf(:{data_top} :{top})"),
            format!("SubObjectPropertyOf(:{site} :{object_top})"),
            format!("SubObjectPropertyOf(:{procedure_site} :{site})"),
            // Two supers, one implied by the other.
            format!("SubObjectPropertyOf(:{direct_site} :{procedure_site})"),
            format!("SubObjectPropertyOf(:{direct_site} :{object_top})"),
            // Chains and transitivity give no parent.
            format!("SubObjectPropertyOf(ObjectPropertyChain(:{site} :{strength}) :{site})"),
            format!("TransitiveObjectProperty(:{site})"),
            format!("SubDataPropertyOf(:{strength} :{data_top})"),
            // A class below an attribute, which is not given its attributes.
            format!("SubClassOf(:{by_class} :{site})"),
            format!("SubClassOf(:{object_top} ObjectSomeValuesFrom(:{site} :{value}))"),
            // A cycle through both hierarchies: neither is the other's parent.
            format!("SubClassOf(:{cycle_a} :{cycle_b})"),
            format!("SubClassOf(:{cycle_a} :{top})"),
            format!("SubObjectPropertyOf(:{cycle_b} :{cycle_a})"),
        ]
        .iter()
        .map(|text| ax(text))
        .collect();
        let mut axioms = axioms;
        let one_link = id(1291);
        axioms.push(Axiom::SubObjectPropertyOf {
            sub: ObjectPropertyExpression::Chain(vec![one_link]),
            sup: site,
        });
        let forms = necessary_normal_form(&axioms).forms;
        for (child, parents) in [
            (one_link, vec![site]),
            (top, vec![]),
            (object_top, vec![top]),
            (data_top, vec![top]),
            (site, vec![object_top]),
            (procedure_site, vec![site]),
            (direct_site, vec![procedure_site]),
            (strength, vec![data_top]),
            (by_class, vec![site]),
            (cycle_a, vec![top]),
            (cycle_b, vec![top]),
        ] {
            assert_eq!(forms[&child].is_a, parents, "{child}");
        }
        assert!(!forms[&object_top].attributes.is_empty());
        assert!(forms[&site].attributes.is_empty());
        let mut reversed = axioms;
        reversed.reverse();
        assert_eq!(necessary_normal_form(&reversed).forms, forms);
    }

    #[test]
    fn forms_that_omit_something_are_marked_with_their_descendants() {
        // spec/14 rule 8.
        let (drug, strong, stronger, plain) = (id(1250), id(1251), id(1252), id(1253));
        let (strength, ingredient, value) = (id(1254), id(1255), id(1256));
        let (by_rule, by_shape) = (id(1257), id(1258));
        let axioms = [
            ax(&format!(
                "SubClassOf(:{strong} ObjectIntersectionOf(:{drug} \
                 ObjectSomeValuesFrom(:609096000 ObjectIntersectionOf( \
                 ObjectSomeValuesFrom(:{ingredient} :{value}) \
                 DataHasValue(:{strength} \"5\"^^xsd:decimal)))))"
            )),
            ax(&format!("SubClassOf(:{stronger} :{strong})")),
            ax(&format!(
                "SubClassOf(:{plain} ObjectIntersectionOf(:{drug} \
                 ObjectSomeValuesFrom(:{ingredient} :{value})))"
            )),
            // Concluded from a compound premise that `by_rule` satisfies.
            ax(&format!(
                "SubClassOf(ObjectIntersectionOf(:{drug} \
                 ObjectSomeValuesFrom(:{ingredient} :{by_shape})) \
                 DataHasValue(:{strength} \"7\"^^xsd:decimal))"
            )),
            ax(&format!(
                "SubClassOf(:{by_rule} ObjectIntersectionOf(:{drug} \
                 ObjectSomeValuesFrom(:{ingredient} :{by_shape})))"
            )),
            ax(&format!(
                "SubClassOf(:{by_shape} ObjectSomeValuesFrom(:{ingredient} \
                 ObjectSomeValuesFrom(:{ingredient} :{value})))"
            )),
        ];
        let report = necessary_normal_form(&axioms);
        assert_eq!(
            report.incomplete,
            HashSet::from([strong, stronger, by_rule, by_shape])
        );
        assert!(report.forms.contains_key(&plain));
    }

    #[test]
    fn a_chain_follows_one_edge_unless_its_destination_is_transitive() {
        // `t ∘ s ⊑ r` says nothing about two `s` edges in a row. Another
        // chain that only starts or only ends with `s` does not make `s`
        // transitive (spec/14).
        let (t, s, r, q) = (id(1236), id(1237), id(1238), id(1239));
        let (a, b, c, d) = (id(1240), id(1241), id(1242), id(1243));
        let some = |x: SctId, role: SctId, y: SctId| {
            ax(&format!(
                "SubClassOf(:{x} ObjectSomeValuesFrom(:{role} :{y}))"
            ))
        };
        let chain = |first: SctId, second: SctId, sup: SctId| {
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{first} :{second}) :{sup})"
            ))
        };
        let keeps_r = |other: Axiom| {
            let axioms = [
                chain(t, s, r),
                other,
                some(a, t, b),
                some(a, r, d),
                some(b, s, c),
                some(c, s, d),
            ];
            necessary_normal_form(&axioms).forms[&a]
                .attributes
                .iter()
                .any(|attribute| attribute.type_id == r)
        };
        assert!(keeps_r(chain(s, q, s)));
        assert!(keeps_r(chain(q, s, s)));
        assert!(!keeps_r(chain(s, s, s)));
    }

    #[test]
    fn cyclic_parts_never_remove_each_others_justification() {
        // spec/14 rule 6. Each removal below would rest on an edge that the
        // same pass also removes.
        let part_of = id(1230);
        let (a, b, whole) = (id(1231), id(1232), id(1233));
        let parts = |axioms: &[Axiom], c: SctId| -> Vec<SctId> {
            necessary_normal_form(axioms).forms[&c]
                .attributes
                .iter()
                .map(|attribute| attribute.destination_id)
                .collect()
        };
        let transitive = ax(&format!("TransitiveObjectProperty(:{part_of})"));
        let part = |c: SctId, d: SctId| {
            ax(&format!(
                "SubClassOf(:{c} ObjectSomeValuesFrom(:{part_of} :{d}))"
            ))
        };

        // A concept that is part of itself.
        let own_part = [transitive.clone(), part(a, a), part(a, whole)];
        assert_eq!(parts(&own_part, a), vec![a, whole]);

        // Two concepts that are each part of the other.
        let mutual = [
            transitive.clone(),
            part(a, b),
            part(b, a),
            part(a, whole),
            part(b, whole),
        ];
        assert_eq!(parts(&mutual, a), vec![b, whole]);
        assert_eq!(parts(&mutual, b), vec![a, whole]);

        // An attribute the first pass removed is no witness in the second:
        // here `a` is part of `b` and `b` part of `a`, but `b`'s own row
        // is implied by a more specific one it inherits.
        let (c, sub) = (id(1235), |x: SctId, y: SctId| {
            ax(&format!("SubClassOf(:{x} :{y})"))
        });
        let inherited = [
            transitive.clone(),
            part(a, c),
            part(a, b),
            sub(b, a),
            part(b, a),
            sub(c, b),
        ];
        assert_eq!(parts(&inherited, a), vec![c]);

        // The cycle does not protect attributes of a concept outside it.
        let outside = id(1234);
        let mut from_outside = mutual.to_vec();
        from_outside.extend([part(outside, a), part(outside, whole)]);
        assert_eq!(parts(&from_outside, outside), vec![a]);
    }

    #[test]
    fn a_chain_does_not_eliminate_an_unreachable_attribute() {
        // The guard against over-elimination: same chain, but Hand is not
        // part of Foot, so both sites survive. Rule 2 must fire on
        // reachability, not on the chain's mere existence.
        let finding_site = id(1220);
        let part_of = id(1221);
        let hand = id(1222);
        let foot = id(1223);
        let disorder = id(1224);
        let odd_disorder = id(1225);

        let axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{finding_site} :{part_of}) :{finding_site})"
            )),
            ax(&format!(
                "EquivalentClasses(:{odd_disorder} ObjectIntersectionOf(:{disorder} \
                 ObjectSomeValuesFrom(:{finding_site} :{hand}) \
                 ObjectSomeValuesFrom(:{finding_site} :{foot})))"
            )),
        ];

        let mut sites: Vec<SctId> = necessary_normal_form(&axioms).forms[&odd_disorder]
            .attributes
            .iter()
            .filter(|a| a.type_id == finding_site)
            .map(|a| a.destination_id)
            .collect();
        sites.sort();
        let mut expected = vec![hand, foot];
        expected.sort();
        assert_eq!(sites, expected, "neither site implies the other");
    }

    #[test]
    fn graph_helpers_are_deterministic_for_duplicates_cycles_and_role_ancestors() {
        let role = id(1300);
        let role_parent = id(1301);
        let destination = id(1302);
        let inferred = id(1303);
        let a = id(1304);
        let b = id(1305);

        let mut duplicates = vec![(role, a), (role, a), (role_parent, b)];
        dedup_unordered(&mut duplicates);
        assert_eq!(duplicates, vec![(role, a), (role_parent, b)]);

        let role_axioms = vec![
            ax(&format!("SubObjectPropertyOf(:{role} :{role_parent})")),
            ax(&format!(
                "SubObjectPropertyOf(:{role_parent} :{destination})"
            )),
            ax(&format!("SubObjectPropertyOf(:{destination} :{role})")),
        ];
        let ancestors = role_ancestor_closure(&role_axioms);
        assert!(ancestors[&role].contains(&destination));

        let chain = Axiom::SubObjectPropertyOf {
            sub: snomed_owl::ObjectPropertyExpression::Chain(vec![role_parent, destination]),
            sup: inferred,
        };
        let chains = property_chains(&[
            Axiom::TransitiveObjectProperty(role),
            chain.clone(),
            chain,
            Axiom::TransitiveObjectProperty(role),
        ]);
        assert_eq!(chains.len(), 2);
        // A longer chain is not a relationship-level rule (spec/14).
        let long = Axiom::SubObjectPropertyOf {
            sub: snomed_owl::ObjectPropertyExpression::Chain(vec![role; 3]),
            sup: role,
        };
        assert!(property_chains(&[long]).is_empty());

        let graphs = NodeGraphs {
            edges: HashMap::from([((a, destination), vec![b]), ((b, destination), vec![a])]),
            links: HashMap::from([(a, vec![b]), (b, vec![a, inferred])]),
        };
        assert!(graphs.leads_to(a, &[a]));
        assert!(graphs.leads_to(a, &[role, inferred]));
        assert!(!graphs.leads_to(inferred, &[a, b]));
        assert!(!graphs.leads_to(a, &[role]));
        let classification = Classification {
            subsumers: HashMap::from([(b, HashSet::from([inferred]))]),
        };
        assert_eq!(
            graphs.chain_closure(a, destination, true, &classification),
            HashSet::from([a, b, inferred])
        );
        assert_eq!(
            graphs.chain_closure(a, destination, false, &classification),
            HashSet::from([b, inferred])
        );

        let concept = id(1306);
        let value = id(1307);
        let report = necessary_normal_form(&[
            ax(&format!("SubObjectPropertyOf(:{role} :{role_parent})")),
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{role_parent} :{destination}) :{inferred})"
            )),
            ax(&format!(
                "SubClassOf(:{concept} ObjectSomeValuesFrom(:{role} :{value}))"
            )),
        ]);
        assert!(report.forms.contains_key(&concept));
    }

    #[test]
    fn intra_group_redundancy_and_duplicates_are_eliminated() {
        let finding_site = id(1310);
        let part_of = id(1311);
        let hand = id(1312);
        let manus = id(1313);
        let upper_limb = id(1314);
        let disorder = id(1315);
        let hand_disorder = id(1316);
        assert!(hand < manus);

        let axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{finding_site} :{part_of}) :{finding_site})"
            )),
            ax(&format!("EquivalentClasses(:{hand} :{manus})")),
            ax(&format!(
                "SubClassOf(:{hand} ObjectSomeValuesFrom(:{part_of} :{upper_limb}))"
            )),
            // Duplicate `(finding_site, hand)`, equivalent `(finding_site, manus)`,
            // and chain-redundant `(finding_site, upper_limb)` inside one role group.
            ax(&format!(
                "SubClassOf(:{hand_disorder} ObjectIntersectionOf(:{disorder} \
                 ObjectSomeValuesFrom(:609096000 ObjectIntersectionOf(\
                   ObjectSomeValuesFrom(:{finding_site} :{hand}) \
                   ObjectSomeValuesFrom(:{finding_site} :{hand}) \
                   ObjectSomeValuesFrom(:{finding_site} :{manus}) \
                   ObjectSomeValuesFrom(:{finding_site} :{upper_limb})))))"
            )),
        ];

        let report = necessary_normal_form(&axioms);
        assert_eq!(
            report.forms[&hand_disorder].attributes,
            vec![Attribute {
                group: 1,
                type_id: finding_site,
                destination_id: hand,
            }]
        );
    }

    #[test]
    fn rule2_never_over_eliminates_zero_hop_non_transitive_or_grouped_edges() {
        // 1. Zero-hop non-entailment: `t ∘ s ⊑ r` (t != r) with no `s`-edges
        //    on `d` must NOT eliminate `(r, d)` using `(t, d)`.
        let t = id(1320);
        let s = id(1321);
        let r = id(1322);
        let d = id(1323);
        let e = id(1324);
        let c = id(1325);
        let x = id(1326);
        let axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{t} :{s}) :{r})"
            )),
            ax(&format!(
                "SubClassOf(:{x} ObjectIntersectionOf(\
                 ObjectSomeValuesFrom(:{t} :{d}) \
                 ObjectSomeValuesFrom(:{r} :{d})))"
            )),
        ];
        let attrs = &necessary_normal_form(&axioms).forms[&x].attributes;
        assert_eq!(attrs.len(), 2, "0-hop must not eliminate (r, d)");

        // 2. Non-transitive `s`: `D --s--> E --s--> C` under `t ∘ s ⊑ r`
        //    entails `(r, E)` (1 hop) but NOT `(r, C)` (2 hops).
        let non_trans_axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{t} :{s}) :{r})"
            )),
            ax(&format!("SubClassOf(:{d} ObjectSomeValuesFrom(:{s} :{e}))")),
            ax(&format!("SubClassOf(:{e} ObjectSomeValuesFrom(:{s} :{c}))")),
            ax(&format!(
                "SubClassOf(:{x} ObjectIntersectionOf(\
                 ObjectSomeValuesFrom(:{t} :{d}) \
                 ObjectSomeValuesFrom(:{r} :{e}) \
                 ObjectSomeValuesFrom(:{r} :{c})))"
            )),
        ];
        let non_trans_attrs = &necessary_normal_form(&non_trans_axioms).forms[&x].attributes;
        assert!(
            !non_trans_attrs
                .iter()
                .any(|a| a.type_id == r && a.destination_id == e),
            "1-hop (r, e) is entailed and redundant"
        );
        assert!(
            non_trans_attrs
                .iter()
                .any(|a| a.type_id == r && a.destination_id == c),
            "2-hop (r, c) is NOT entailed when s is not transitive"
        );

        // 3. When `s` IS declared transitive, 2-hop `(r, C)` IS entailed.
        let mut trans_axioms = non_trans_axioms;
        trans_axioms.push(ax(&format!("TransitiveObjectProperty(:{s})")));
        let trans_attrs = &necessary_normal_form(&trans_axioms).forms[&x].attributes;
        assert!(
            !trans_attrs
                .iter()
                .any(|a| a.type_id == r && a.destination_id == c),
            "2-hop (r, c) IS entailed when s is transitive"
        );

        // 4. Role-grouped `s`-edge does not feed NodeGraphs.
        let grouped_axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{t} :{s}) :{r})"
            )),
            ax(&format!(
                "SubClassOf(:{d} ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:{s} :{e})))"
            )),
            ax(&format!(
                "SubClassOf(:{x} ObjectIntersectionOf(\
                 ObjectSomeValuesFrom(:{t} :{d}) \
                 ObjectSomeValuesFrom(:{r} :{e})))"
            )),
        ];
        let grouped_attrs = &necessary_normal_form(&grouped_axioms).forms[&x].attributes;
        assert!(
            grouped_attrs
                .iter()
                .any(|a| a.type_id == r && a.destination_id == e),
            "grouped s-edge does not compose with outer chain"
        );

        // 5. A 3-role chain axiom is ignored by 2-role Rule 2 extraction, and
        // a non-transitive chain alongside an unrelated chain exercises the
        // negative transitivity branch.
        let three_chain_axioms = vec![
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{t} :{s} :{r}) :{r})"
            )),
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{t} :{s}) :{r})"
            )),
            ax(&format!(
                "SubObjectPropertyOf(ObjectPropertyChain(:{s} :{t}) :{t})"
            )),
            ax(&format!("SubClassOf(:{d} ObjectSomeValuesFrom(:{s} :{e}))")),
            ax(&format!("SubClassOf(:{e} ObjectSomeValuesFrom(:{s} :{c}))")),
            ax(&format!(
                "SubClassOf(:{x} ObjectIntersectionOf(\
                 ObjectSomeValuesFrom(:{t} :{d}) \
                 ObjectSomeValuesFrom(:{r} :{c})))"
            )),
        ];
        let three_attrs = &necessary_normal_form(&three_chain_axioms).forms[&x].attributes;
        assert!(three_attrs
            .iter()
            .any(|a| a.type_id == r && a.destination_id == c));
    }
    #[test]
    fn equivalent_fillers_give_the_same_form_in_any_axiom_order() {
        let [a, b, c, r] = [id(2900), id(2901), id(2902), id(2903)];
        for group in [false, true] {
            let restriction = |filler| {
                let plain = format!("ObjectSomeValuesFrom(:{r} :{filler})");
                if group {
                    format!("SubClassOf(:{a} ObjectSomeValuesFrom(:609096000 {plain}))")
                } else {
                    format!("SubClassOf(:{a} {plain})")
                }
            };
            let same = format!("EquivalentClasses(:{b} :{c})");
            let forward = axioms(&[same.clone(), restriction(b), restriction(c)]);
            let backward = axioms(&[same, restriction(c), restriction(b)]);

            let forward = necessary_normal_form(&forward).forms[&a].attributes.clone();
            let backward = necessary_normal_form(&backward).forms[&a]
                .attributes
                .clone();

            assert_eq!(forward, backward);
            assert_eq!(forward.len(), 1);
            assert_eq!(forward[0].destination_id, b);
        }
    }

    #[test]
    fn unmodeled_gci_existentials_are_reported_while_modeled_ones_are_emitted() {
        use snomed_core::constants::ROLE_GROUP;
        use snomed_owl::{ClassExpression, Literal};

        let [a, b, c, r, d, s, strength] = [
            id(2910),
            id(2911),
            id(2912),
            id(2913),
            id(2914),
            id(2915),
            id(2916),
        ];
        let premise = ClassExpression::ObjectIntersectionOf(vec![
            ClassExpression::Concept(b),
            ClassExpression::Concept(c),
        ]);
        let reported = |attribute| SkippedConstruct::GeneralInclusionAttribute { attribute };

        // Modeled GCI conclusions (ungrouped, role-grouped, and unnamed
        // EquivalentClasses) are emitted into normal forms with no GCI skip.
        let modeled_axioms = axioms(&[
            format!("SubClassOf(:{a} :{b})"),
            format!("SubClassOf(:{a} :{c})"),
            format!("SubClassOf(ObjectIntersectionOf(:{b} :{c}) ObjectSomeValuesFrom(:{r} :{d}))"),
        ]);
        let report = necessary_normal_form(&modeled_axioms);
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert!(report.incomplete.is_empty(), "{:?}", report.incomplete);
        assert_eq!(
            report.forms[&a].attributes,
            vec![Attribute {
                group: 0,
                type_id: r,
                destination_id: d,
            }]
        );
        assert!(report.forms[&b].attributes.is_empty());
        assert!(report.forms[&c].attributes.is_empty());

        // A group inside a group is not modeled: the attribute inside is the
        // one reported, and only the form it is missing from is incomplete.
        let nested = necessary_normal_form(&axioms(&[
            format!("SubClassOf(:{a} :{b})"),
            format!("SubClassOf(:{a} :{c})"),
            format!(
                "SubClassOf(ObjectIntersectionOf(:{b} :{c}) \
                 ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:609096000 \
                   ObjectSomeValuesFrom(:{r} :{d}))))"
            ),
        ]));
        assert_eq!(nested.skipped, vec![reported(r)]);
        assert_eq!(nested.incomplete, HashSet::from([a]));

        let grouped_axioms = axioms(&[
            format!("SubClassOf(:{a} :{b})"),
            format!("SubClassOf(:{a} :{c})"),
            format!(
                "SubClassOf(ObjectIntersectionOf(:{b} :{c}) \
                 ObjectSomeValuesFrom(:609096000 ObjectIntersectionOf(\
                   ObjectSomeValuesFrom(:{r} :{d}) \
                   ObjectSomeValuesFrom(:{s} :{d}))))"
            ),
        ]);
        let grouped = necessary_normal_form(&grouped_axioms);
        assert!(grouped.skipped.is_empty(), "{:?}", grouped.skipped);
        assert_eq!(
            grouped.forms[&a].attributes,
            vec![
                Attribute {
                    group: 1,
                    type_id: r,
                    destination_id: d,
                },
                Attribute {
                    group: 1,
                    type_id: s,
                    destination_id: d,
                },
            ]
        );

        let mixed_group_report = necessary_normal_form(&[
            ax(&format!("SubClassOf(:{a} :{b})")),
            ax(&format!("SubClassOf(:{a} :{c})")),
            Axiom::SubClassOf {
                sub: premise.clone(),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: ROLE_GROUP,
                    filler: Box::new(ClassExpression::ObjectIntersectionOf(vec![
                        ClassExpression::ObjectSomeValuesFrom {
                            attribute: r,
                            filler: Box::new(ClassExpression::Concept(d)),
                        },
                        ClassExpression::DataHasValue {
                            attribute: strength,
                            value: Literal {
                                value: "5".into(),
                                datatype: "xsd:integer".into(),
                            },
                        },
                    ])),
                },
            },
        ]);
        assert_eq!(
            mixed_group_report.forms[&a].attributes,
            vec![Attribute {
                group: 1,
                type_id: r,
                destination_id: d,
            }]
        );
        assert_eq!(
            mixed_group_report.skipped,
            vec![SkippedConstruct::ConcreteValue {
                attribute: strength
            }]
        );

        // Unmodeled existential filler shapes on a GCI are reported via
        // GeneralInclusionAttribute rather than silently dropped.
        let nested_some = |outer, inner| ClassExpression::ObjectSomeValuesFrom {
            attribute: outer,
            filler: Box::new(ClassExpression::ObjectSomeValuesFrom {
                attribute: inner,
                filler: Box::new(ClassExpression::Concept(d)),
            }),
        };
        let skipped = |axiom: Axiom| necessary_normal_form(&[axiom]).skipped;
        assert_eq!(
            skipped(Axiom::SubClassOf {
                sub: premise.clone(),
                sup: nested_some(r, s),
            }),
            [reported(r)]
        );
        assert_eq!(
            skipped(Axiom::SubClassOf {
                sub: premise.clone(),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: ROLE_GROUP,
                    filler: Box::new(ClassExpression::ObjectIntersectionOf(vec![nested_some(
                        r, s
                    )])),
                },
            }),
            [reported(r)]
        );
        assert_eq!(
            skipped(Axiom::SubClassOf {
                sub: premise.clone(),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: ROLE_GROUP,
                    filler: Box::new(ClassExpression::ObjectSomeValuesFrom {
                        attribute: ROLE_GROUP,
                        filler: Box::new(ClassExpression::ObjectIntersectionOf(vec![
                            ClassExpression::Concept(d),
                        ])),
                    }),
                },
            }),
            [reported(ROLE_GROUP)]
        );
        assert_eq!(
            skipped(Axiom::SubClassOf {
                sub: premise.clone(),
                sup: ClassExpression::ObjectSomeValuesFrom {
                    attribute: ROLE_GROUP,
                    filler: Box::new(ClassExpression::Concept(d)),
                },
            }),
            [reported(ROLE_GROUP)]
        );
        assert_eq!(
            skipped(Axiom::EquivalentClasses(vec![premise, nested_some(r, s)])),
            [reported(r)]
        );
    }

    #[test]
    fn gci_attributes_emit_across_unnamed_equivalences_chains_and_pass2_redundancy() {
        let [a, b, c, d, e, r, s] = [
            id(2940),
            id(2941),
            id(2942),
            id(2943),
            id(2944),
            id(2945),
            id(2946),
        ];

        // Two-way unnamed EquivalentClasses: both directions propagate.
        let eq2 = necessary_normal_form(&axioms(&[
            format!("SubClassOf(:{a} :{b})"),
            format!("SubClassOf(:{a} :{c})"),
            format!(
                "EquivalentClasses(ObjectIntersectionOf(:{b} :{c}) ObjectIntersectionOf(:{d} ObjectSomeValuesFrom(:{r} :{e})))"
            ),
        ]));
        assert!(eq2.skipped.is_empty(), "{:?}", eq2.skipped);
        assert!(eq2.forms[&a].is_a.contains(&d));
        assert_eq!(
            eq2.forms[&a].attributes,
            vec![Attribute {
                group: 0,
                type_id: r,
                destination_id: e,
            }]
        );

        // Three-way unnamed EquivalentClasses plus chained GCI (∃r.E ⊑ ∃s.C).
        let x = id(2947);
        let y = id(2948);
        let z = id(2949);
        let eq3 = necessary_normal_form(&axioms(&[
            format!("SubClassOf(:{a} :{x})"),
            format!("SubClassOf(:{a} :{y})"),
            format!(
                "EquivalentClasses(ObjectIntersectionOf(:{x} :{y}) ObjectIntersectionOf(:{z} ObjectSomeValuesFrom(:{r} :{e})) ObjectSomeValuesFrom(:{r} :{e}))"
            ),
            format!(
                "SubClassOf(ObjectSomeValuesFrom(:{r} :{e}) ObjectSomeValuesFrom(:{s} :{c}))"
            ),
        ]));
        assert!(eq3.skipped.is_empty(), "{:?}", eq3.skipped);
        assert_eq!(
            eq3.forms[&a].attributes,
            vec![
                Attribute {
                    group: 0,
                    type_id: r,
                    destination_id: e,
                },
                Attribute {
                    group: 0,
                    type_id: s,
                    destination_id: c,
                },
            ]
        );

        // Degenerate 1-operand unnamed EquivalentClasses and broken empty-premise
        // EquivalentClasses must neither panic nor leak attributes.
        let single_unnamed = necessary_normal_form(&[Axiom::EquivalentClasses(vec![
            snomed_owl::ClassExpression::ObjectIntersectionOf(vec![
                snomed_owl::ClassExpression::Concept(b),
                snomed_owl::ClassExpression::Concept(c),
            ]),
        ])]);
        assert!(single_unnamed.forms[&b].attributes.is_empty());

        let broken_eq = necessary_normal_form(&[
            ax(&format!("SubClassOf(:{a} :{b})")),
            Axiom::EquivalentClasses(vec![
                snomed_owl::ClassExpression::ObjectIntersectionOf(vec![]),
                snomed_owl::ClassExpression::ObjectSomeValuesFrom {
                    attribute: r,
                    filler: Box::new(snomed_owl::ClassExpression::Concept(e)),
                },
                snomed_owl::ClassExpression::ObjectIntersectionOf(vec![
                    snomed_owl::ClassExpression::Concept(b),
                    snomed_owl::ClassExpression::Concept(c),
                ]),
            ]),
        ]);
        assert!(broken_eq.forms[&a].attributes.is_empty());

        // Pass 2 property-chain redundancy must see ungrouped GCI attributes in
        // NodeGraphs: `finding_site o part_of ⊑ finding_site`, where Hand's
        // `part_of = UpperLimb` comes only from a GCI, eliminates
        // `finding_site = UpperLimb` beside `finding_site = Hand` on Injury.
        let [finding_site, part_of, hand, hand_tag, upper_limb, injury] =
            [id(2950), id(2951), id(2952), id(2953), id(2954), id(2955)];
        let chain_nnf = necessary_normal_form(&axioms(&[
            format!("SubObjectPropertyOf(ObjectPropertyChain(:{finding_site} :{part_of}) :{finding_site})"),
            format!("SubClassOf(:{hand} :{hand_tag})"),
            format!(
                "SubClassOf(ObjectIntersectionOf(:{hand} :{hand_tag}) ObjectSomeValuesFrom(:{part_of} :{upper_limb}))"
            ),
            format!("SubClassOf(:{injury} ObjectSomeValuesFrom(:{finding_site} :{hand}))"),
            format!("SubClassOf(:{injury} ObjectSomeValuesFrom(:{finding_site} :{upper_limb}))"),
        ]));
        assert_eq!(
            chain_nnf.forms[&hand].attributes,
            vec![Attribute {
                group: 0,
                type_id: part_of,
                destination_id: upper_limb,
            }]
        );
        assert_eq!(
            chain_nnf.forms[&injury].attributes,
            vec![Attribute {
                group: 0,
                type_id: finding_site,
                destination_id: hand,
            }]
        );

        // Regression guard against dumping CompletionState::successors (R(r)):
        // cyclic transitive partOf (`X ⊑ ∃partOf.Y`, `Y ⊑ ∃partOf.X`, X < Y)
        // must NOT manufacture a false (partOf, X) candidate on X that drops
        // X's stated (partOf, Y).
        let [cy_x, cy_y] = [id(2960), id(2961)];
        let cyclic = necessary_normal_form(&axioms(&[
            format!("TransitiveObjectProperty(:{part_of})"),
            format!("SubClassOf(:{cy_x} ObjectSomeValuesFrom(:{part_of} :{cy_y}))"),
            format!("SubClassOf(:{cy_y} ObjectSomeValuesFrom(:{part_of} :{cy_x}))"),
        ]));
        assert_eq!(
            cyclic.forms[&cy_x].attributes,
            vec![Attribute {
                group: 0,
                type_id: part_of,
                destination_id: cy_y,
            }]
        );
        assert_eq!(
            cyclic.forms[&cy_y].attributes,
            vec![Attribute {
                group: 0,
                type_id: part_of,
                destination_id: cy_x,
            }]
        );

        // Own-stated attribute wins tie against an equivalent GCI attribute
        // regardless of filler SCTID or axiom order.
        let [small_filler, large_filler] = [id(2970), id(2971)];
        let forward = axioms(&[
            format!("EquivalentClasses(:{small_filler} :{large_filler})"),
            format!("SubClassOf(:{a} :{b})"),
            format!("SubClassOf(:{a} :{c})"),
            format!("SubClassOf(:{a} ObjectSomeValuesFrom(:{r} :{large_filler}))"),
            format!(
                "SubClassOf(ObjectIntersectionOf(:{b} :{c}) ObjectSomeValuesFrom(:{r} :{small_filler}))"
            ),
        ]);
        let mut reversed = forward.clone();
        reversed.reverse();
        for ordered in [&forward, &reversed] {
            let nnf = necessary_normal_form(ordered);
            assert_eq!(
                nnf.forms[&a].attributes,
                vec![Attribute {
                    group: 0,
                    type_id: r,
                    destination_id: large_filler,
                }]
            );
        }
    }

    #[test]
    fn cyclic_property_chain_implications_retain_one_group_representative() {
        // spec/14 rule 6: a cycle of three property-chain implications inside
        // one role group must retain one deterministic representative (lowest
        // tuple) rather than eliminating the whole group.
        let [a, x, y, z, w] = [id(2920), id(2921), id(2922), id(2923), id(2924)];
        let [t, p, q, r] = [id(2930), id(2931), id(2932), id(2933)];
        let probe = id(2934);

        let group_members = format!(
            "ObjectSomeValuesFrom(:609096000 ObjectIntersectionOf(\
             ObjectSomeValuesFrom(:{t} :{x}) \
             ObjectSomeValuesFrom(:{t} :{y}) \
             ObjectSomeValuesFrom(:{t} :{z})))"
        );
        let base_axioms = [
            format!("SubClassOf(:{a} {group_members})"),
            format!("SubClassOf(:{x} ObjectSomeValuesFrom(:{p} :{y}))"),
            format!("SubClassOf(:{y} ObjectSomeValuesFrom(:{q} :{z}))"),
            format!("SubClassOf(:{z} ObjectSomeValuesFrom(:{r} :{x}))"),
            format!("SubObjectPropertyOf(ObjectPropertyChain(:{t} :{p}) :{t})"),
            format!("SubObjectPropertyOf(ObjectPropertyChain(:{t} :{q}) :{t})"),
            format!("SubObjectPropertyOf(ObjectPropertyChain(:{t} :{r}) :{t})"),
        ];

        let forward = axioms(&base_axioms);
        let mut reversed = forward.clone();
        reversed.reverse();
        let mut rotated = forward.clone();
        rotated.rotate_left(3);

        for ordered in [&forward, &reversed, &rotated] {
            let report = necessary_normal_form(ordered);
            assert!(report.skipped.is_empty(), "{:?}", report.skipped);
            assert_eq!(
                report.forms[&a].attributes,
                vec![Attribute {
                    group: 1,
                    type_id: t,
                    destination_id: x,
                }]
            );
        }

        // Confirm the single surviving attribute in group 1 still entails
        // all three original restrictions under EL classification.
        let surviving = &necessary_normal_form(&forward).forms[&a].attributes[0];
        let mut verify_axioms = forward[1..].to_vec();
        verify_axioms.push(ax(&format!(
            "SubClassOf(:{a} ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:{} :{})))",
            surviving.type_id, surviving.destination_id
        )));
        verify_axioms.push(ax(&format!("EquivalentClasses(:{probe} {group_members})")));
        assert!(classify(&verify_axioms)
            .classification
            .is_subsumed_by(a, probe));

        // When a strictly stronger witness W (higher SCTID than X) implies X
        // and Y (creating a diamond), only W survives and the cycle drops.
        let mut dominated = forward[1..].to_vec();
        dominated.push(ax(&format!(
            "SubClassOf(:{w} ObjectIntersectionOf(\
             ObjectSomeValuesFrom(:{p} :{x}) \
             ObjectSomeValuesFrom(:{p} :{y})))"
        )));
        dominated.push(ax(&format!(
            "SubClassOf(:{a} ObjectSomeValuesFrom(:609096000 ObjectIntersectionOf(\
             ObjectSomeValuesFrom(:{t} :{x}) \
             ObjectSomeValuesFrom(:{t} :{y}) \
             ObjectSomeValuesFrom(:{t} :{z}) \
             ObjectSomeValuesFrom(:{t} :{w}))))"
        )));
        assert_eq!(
            necessary_normal_form(&dominated).forms[&a].attributes,
            vec![Attribute {
                group: 1,
                type_id: t,
                destination_id: w,
            }]
        );

        // Across groups, an own-stated member of a cycle beats inherited ones
        // even when an inherited member has a smaller SCTID.
        let parent = id(2935);
        let child = id(2936);
        let mut inter_group = forward[1..].to_vec();
        inter_group.push(ax(&format!(
            "SubClassOf(:{parent} ObjectIntersectionOf(\
             ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:{t} :{x})) \
             ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:{t} :{y}))))"
        )));
        inter_group.push(ax(&format!("SubClassOf(:{child} :{parent})")));
        inter_group.push(ax(&format!(
            "SubClassOf(:{child} ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:{t} :{z})))"
        )));
        assert_eq!(
            necessary_normal_form(&inter_group).forms[&child].attributes,
            vec![Attribute {
                group: 1,
                type_id: t,
                destination_id: z,
            }]
        );
    }
}
