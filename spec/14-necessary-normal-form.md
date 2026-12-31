# 14 — Necessary normal form (RF2 relationship generation)

Sources:
- [snomed-owl-toolkit's own documentation, "Calculating the Necessary
  Normal Form"](https://github.com/IHTSDO/snomed-owl-toolkit/blob/master/documentation/calculating-necessary-normal-form.md)
  — the high-level two-pass process description.
- [`RelationshipNormalFormGenerator.java`](https://github.com/IHTSDO/snomed-owl-toolkit/blob/master/src/main/java/org/snomed/otf/owltoolkit/normalform/RelationshipNormalFormGenerator.java)
  and its supporting classes (`Group`, `UnionGroup`, `GroupSet`,
  `RelationshipFragment`, `SemanticComparable`, in
  `src/main/java/org/snomed/otf/owltoolkit/normalform/internal/`) — the
  precise redundancy-elimination algorithm this spec ports. Fetched and
  read directly (`gh api repos/IHTSDO/snomed-owl-toolkit/contents/...`),
  not re-derived from the prose doc alone, since the prose doc doesn't
  state the actual comparison rules.
- `spec/12-owl.md`'s own already-cited real axiom example — the OWL
  encoding of a SNOMED role group (`609096000 |Role group|` used as an
  `ObjectSomeValuesFrom` attribute with an `ObjectIntersectionOf` filler)
  is this spec's starting point for recognizing group structure.

## What this is

Classification (spec/13) answers "is A a subtype of B" — a yes/no
subsumption question. It does **not** by itself tell you what RF2
`Relationship` rows a release should ship for a classified concept: the
*stated* axioms plus everything *entailed* about a concept typically
contain far more IS-A edges and attribute restrictions than are actually
useful to keep, because most of them are logically implied by others
already present. **Necessary normal form** is the reduction that turns
"everything entailed" into "the minimal set that, together with subsumption
reasoning, implies everything else" — this is what real SNOMED CT
distributions' Relationship files actually contain, and what
`snomed-owl-toolkit`'s own class name (`RelationshipNormalFormGenerator`)
is for.

Three kinds of redundancy get eliminated:

1. **IS-A redundancy**: if a concept is entailed to be a subtype of both
   `B` and `C`, and `B` is itself a subtype of `C`, stating `C` as a direct
   parent is redundant — `B` already implies it transitively. Only the
   most specific (*proximal*) entailed parents survive.
2. **Attribute redundancy**: if a concept has (directly stated, or
   inherited from an ancestor) both `∃s.D` and `∃r.C` where
   `s ⊑ r` (role hierarchy, spec/12) and `D ⊑ C` (concept subsumption),
   the more specific restriction `∃s.D` implies the more general
   restriction `∃r.C` (monotonicity of existential restrictions), so `∃r.C`
   is redundant and gets dropped while `∃s.D` survives.
3. **Property-chain redundancy** (the reference implementation's Rule 2):
   given a chain `t ∘ s ⊑ r`, an attribute `∃r.C` is redundant when the
   concept also has `∃u.D` (in any group, on the whole-run pass) with `u ⊑ t`, and `D` reaches
   `C` by following `s`. Worked example: with
   `findingSite ∘ partOf ⊑ findingSite`, a concept stating both
   `findingSite = Hand` and `findingSite = Upper limb` needs only the
   first — Hand is part of Upper limb, so the chain already entails the
   second. A `TransitiveObjectProperty(r)` is the chain `r ∘ r ⊑ r` and
   needs no separate rule.

## Whole-run passes (property chains)

Rule 3 can't run while the forms are being computed, because it asks
whether one attribute's filler *reaches* another's by following a
property — and that graph is made of the very forms the first pass
produces. So generation runs twice, exactly as the reference
implementation does:

1. **First pass**: compute every concept's form using rules 1 and 2 only.
2. Build one directed graph per *traversable* property (any property that
   appears as some chain's destination `s`), with an edge
   `concept --s--> filler` for each ungrouped (`group == 0`) attribute
   whose type is `s` or a subproperty of `s` in the first pass's forms.
   This is the reference's `NodeGraph`. Role-grouped attributes sit inside
   `Role group` and do not compose with an outer chain.
3. **Second pass**: re-normalize the concepts Rule 3 could possibly
   affect — those holding an attribute whose type is, or is a subtype of,
   some chain's source type `t`. Every other concept would recompute to
   the identical form, so it is skipped. The pass starts from the concept's
   own frozen first-pass result, never from partially updated second-pass
   state, so it is order-independent (spec/09 rule 5). Nor does it start
   again from the stated groups: an attribute rule 2 already removed has no
   edge in the graphs, so it must not serve as a witness (rule 6 below).

Reachability requires at least one `s`-edge and closes upward over concept
subsumption: `D` reaches `C` via `s` when `C` is a concept reachable from
`D` by following `s` (one hop for a general chain `t ∘ s ⊑ r`, or one or
more hops when the chain is right-recursive `r ⊑ t` or `s` is transitive),
or a subsumer of any concept so reached. Zero-hop self-reachability is
excluded so a chain `t ∘ s ⊑ r` with `t ⋢ r` cannot falsely eliminate
`∃r.D` when `D` has no `s`-edges.

Chains longer than two operands are not collected. `snomed-classify`
normalizes them for *classification* by introducing fresh intermediate
roles (spec/13), but a fresh role names nothing a relationship can refer
to, so it cannot take part in relationship-level redundancy. SNOMED CT
uses only two-operand chains (spec/12).

## SNOMED's role groups, as OWL

RF2's `relationshipGroup` column (spec/07) has no direct OWL equivalent —
DL doesn't have a native "these existentials apply together" construct.
SNOMED CT encodes it instead using a real attribute concept,
`609096000 |Role group|`, as the outer existential's attribute, with the
group's actual attributes conjoined inside an `ObjectIntersectionOf`
filler:

```
ObjectSomeValuesFrom(:609096000
  ObjectIntersectionOf(
    ObjectSomeValuesFrom(:363698007 :39057004)   -- Finding site = X
    ObjectSomeValuesFrom(:116676008 :55641003))) -- Associated morphology = Y
```

A group with exactly one attribute omits the `ObjectIntersectionOf`
wrapper (a single-operand intersection isn't written): `ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:r :v))`.
Relationships **not** wrapped in a `609096000` existential are ungrouped
(`relationshipGroup 0`) — a small, MRCM-designated set of attribute types
that are never grouped (per `snomed-owl-toolkit`'s own high-level doc:
"attributes which should not be grouped").

This crate's completion engine (spec/13) treats `609096000` as an
ordinary role for subsumption purposes (structural transformation doesn't
need to know it's special — EL completion is correct either way). Group
*reconstruction* for RF2 output, however, has to recognize this exact
shape, since it's the only place the "which attributes belong to the same
group" information lives.

## Per-concept algorithm

What generation does for one concept `C`, within either whole-run pass
above (the word "pass" means the whole-run kind everywhere else in this
file; these are steps):

1. **Proximal parents**: from the **strict** entailed supertypes of `C`
   (`Classification::subsumers(C)` excluding concepts equivalent to `C`),
   keep only the parents `P` for which no other strict entailed supertype
   `Q` of `C` has `Q ⊑ P` — i.e. drop any parent implied by a more
   specific one already in the set (mutually equivalent parents keep one,
   per rule 5).
2. **Attribute groups**: first complete each stated role group with what
   the axioms conclude about the group itself (rule 10). Then recursively
   (memoized) combine `C`'s equivalence
   class's own stated attribute groups (extracted directly from the axioms
   that name any member of the class as their subject — see "Stated
   profile extraction" below), each strict proximal parent's
   *already-reduced* attribute groups, and the modeled attribute groups
   concluded by any general concept inclusion whose premise subsumes `C`
   under classification, reducing both intra-group and inter-group
   redundancy.

Redundancy elimination, precisely (porting `RelationshipFragment`/
`Group`/`GroupSet`'s `isSameOrStrongerThan`/`add` from the Java reference,
minus the parts out of scope below):

- A fragment `(s, D)` (attribute `s`, value `D`) makes fragment `(r, C)`
  redundant when `r` is `s` or an ancestor of `s` in the **role
  hierarchy** (spec/12's `SubObjectPropertyOf`, transitively closed) *and*
  `C` is `D` or an ancestor of `D` in **concept subsumption**
  (`Classification`).
- A group `B` (a conjunction of fragments) makes group `A` redundant when
  every fragment in `A` is made redundant by some fragment in `B` — `B`
  may have extra fragments `A` doesn't need to cover, and still count.
- Compare ungrouped attributes as singleton groups with each other.
  Compare numbered groups separately. The OWL role group existential
  changes the subject of its inner attributes, so a direct attribute
  and the same attribute inside a group do not imply one another.
  In each pool,
  redundancy elimination closes implication transitively across the
  compared groups (and within each group's fragments) and keeps one
  deterministic representative from each cycle of implications that has no
  strictly stronger surviving witness: own-stated groups beat inherited
  groups, inherited groups beat general-inclusion groups, and within
  each tier the smallest attribute tuples win. Axiom order MUST NOT
  matter.
- Group numbers: every surviving group that originated as `relationshipGroup 0`
  in its *own* concept's stated axioms (traced through inheritance, not
  recomputed) stays numbered `0`; every other surviving group gets a
  fresh number, `1..N`, assigned in a stable (sorted by its fragments'
  ids) order — this crate has no prior release to diff against, so there
  is no "preserve existing numbers to minimize churn" step (the
  reference implementation's `adjustOrder`) to replicate.

## Stated profile extraction

Independent of the classification completion pipeline (which flattens
everything into fresh-named NF1–NF3 rules and loses the original nesting
shape), a concept's own stated attribute profile is read directly off the
`Axiom`/`ClassExpression` tree: for every `SubClassOf { sub: Concept(C),
sup }` or `EquivalentClasses` operand pair where one operand is
`Concept(C)`, walk `sup`'s (or the other operand's) top-level conjuncts
(flattening one level of `ObjectIntersectionOf`, same as spec/13's own
normalization) and classify each:

- `Concept(P)` → a stated parent.
- `ObjectSomeValuesFrom(:609096000, filler)` → a role group; `filler` is
  either a single `ObjectSomeValuesFrom(r, v)` or a non-empty
  `ObjectIntersectionOf` containing one or more `ObjectSomeValuesFrom(r, v)`
  attributes (optionally alongside `DataHasValue` conjuncts, as in
  Clinical Drug strength groups). Each `(r, v)` becomes one attribute in
  the group (`v` MUST be a plain `Concept`), while any `DataHasValue`
  conjunct in a mixed group is reported via
  `SkippedConstruct::ConcreteValue` without dropping the group's object
  attributes; any other shape (nested existential, empty group, or a bare
  `DataHasValue` filler) is reported via
  `SkippedConstruct::UnmodeledAttributeShape`, never silently dropped,
  same philosophy as spec/13.
- `ObjectSomeValuesFrom(r, v)` (`r ≠ 609096000`) → an ungrouped attribute
  `(r, v)`. Same `v`-must-be-plain requirement; a non-plain `v` is also
  `SkippedConstruct::UnmodeledAttributeShape`.
- `DataHasValue` → already-known-unmodeled (spec/13's `ConcreteValue`).
- A `SubClassOf` whose `sub` is not a plain `Concept` (a GCI), or each
  directed step of an `EquivalentClasses` with two or more operands and no
  plain `Concept` operand, attaches a premise subsumption probe to its left
  hand side during classification and walks its conclusion across
  `ObjectIntersectionOf`: modeled `ObjectSomeValuesFrom(:609096000, filler)`
  role groups (including mixed groups with `DataHasValue`, reporting
  `ConcreteValue`) and plain-concept ungrouped `ObjectSomeValuesFrom(r,
  Concept(v))` restrictions become GCI attribute candidates for every
  named concept classified under that premise (entering both Pass 1 —
  including `NodeGraph` construction — and Pass 2). Named conclusions
  arrive via subsumption and proximal-parent reduction. Any existential
  conclusion shape that cannot be modeled as `(type, value)` attributes (an
  ungrouped existential with a non-plain filler, or a `609096000`
  existential whose filler is not a valid non-empty role group) MUST be
  reported via `SkippedConstruct::GeneralInclusionAttribute` (naming each
  inner object attribute, or `609096000` when none exists), never
  silently dropped.

## Explicitly out of scope for this version

- **Union groups** (`UnionGroup`, `SemanticComparable` over disjunctions).
  Not applicable: OWL 2 EL — SNOMED CT's logic profile, and the only
  profile `snomed-owl`/`snomed-classify` parse — has no union/disjunction
  operator at all (`ObjectUnionOf` isn't part of the grammar `snomed-owl`
  supports, spec/12). Every "union group" in this crate's model is
  therefore always a singleton, so the layer is omitted entirely rather
  than implemented-but-always-trivial.
- **Preserving group/relationship numbers across successive
  classification runs** (the reference's `adjustOrder`, for minimizing
  RF2 diffs release-over-release). This crate generates from a single
  axiom set with no prior release to diff against.
- **Concrete values** (`DataHasValue`) in any position — consistent with
  spec/13's own scope.
- Attribute concepts having their own attributes ("attributes have no
  attributes, only parents" per the reference implementation) is not
  specially guarded against — real SNOMED content never states this, and
  nothing in this algorithm behaves unsafely if it somehow occurred.

## Rules (normative)

1. Proximal-parent reduction MUST use `Classification`'s entailed
   subsumption (spec/13), never the stated `SubClassOf` hierarchy
   directly — a concept's proximal parents after classification can
   legitimately differ from what was stated (that's the point of
   classifying).
2. Both passes MUST keep group 0 candidates separate from numbered
   groups during redundancy elimination. This applies equally to stated,
   inherited, and general inclusion candidates. The same restriction
   inside and outside a role group MUST survive in both positions
   unless independently redundant within its own pool.
3. Recursive group computation MUST be cycle-safe and order-independent.
   Proximal parents are strictly more general than the concept — concepts
   equivalent to `C` are excluded from `is_a` so equivalent concepts stay
   attached to their strict parents instead of forming a disconnected
   IS-A cycle (spec/07 rule 2). Equivalent named concepts MUST still be
   computed together as one class: the union of every member's stated
   groups plus the groups of every member's strict proximal parents,
   giving every member the same groups deterministically (spec/09
   rules 5-6). Because every parent followed is strictly more general and
   strict subsumption is acyclic, the walk terminates cleanly. It MUST NOT
   use the call stack for hierarchy depth: a long IS-A chain is valid input
   and must not overflow it (spec/13 rule 1).
4. Every stated-axiom shape this module recognizes but can't turn into a
   `(type, value)` attribute pair MUST be reported via
   `SkippedConstruct`, never silently dropped — spec/13's "skip and
   report" philosophy, extended here.
5. Proximal-parent reduction MUST NOT eliminate an entire equivalence
   class. Two equivalent supertypes each imply the other, so "drop every
   parent some other parent implies" would drop both and leave the
   concept parentless — which no RF2 relationship generation can express
   (spec/07 rule 2: every active concept but the root has an IS-A row).
   Equivalent supertypes form an equivalence class from which exactly one
   representative survives, chosen as the lowest SCTID so the result is
   deterministic.

6. Property-chain redundancy (rule 3 above) MUST fire on **reachability**,
   never on a chain's mere existence: `∃r.C` is redundant only when some
   `∃u.D` among the attributes compared actually reaches `C` from `D` by following
   the chain's destination property. Over-elimination would drop an
   attribute the axioms do not entail, the one direction of error this
   document is arranged to avoid — the test suite pins it with a negative
   case (two sibling fillers, neither part of the other, both surviving).
   When property-chain or inclusion implications form a cycle among
   fragments or groups with no strictly stronger witness, redundancy
   elimination MUST retain one deterministic representative rather than
   eliminating the whole cycle or role group.
   The edges `D` follows to reach `C` belong to other concepts' first-pass
   forms, and the second pass may remove them too. So a chain MUST NOT remove
   an attribute of `X` when `D` leads back to `X` (or a concept equivalent to
   it) through attributes, grouped or not, whose type is, or is a subtype of,
   any chain's source or destination. Otherwise two removals could each rest
   on the other, as when two concepts are each part of the other, and both
   attributes would be lost. Without such cycles nothing changes; with them
   the form may keep a redundant attribute, never lose one.
7. Modeled existential conclusions (plain-concept ungrouped attributes
   and `609096000` role groups, including mixed `DataHasValue` groups) of
   general concept inclusions (`SubClassOf` with a compound premise, and
   `EquivalentClasses` with two or more operands and no named `Concept`
   operand) MUST be included in the candidate pool of every named concept
   entailed to satisfy the premise before Pass 1's `NodeGraph` construction,
   while unmodeled existential conclusions on compound premises MUST be
   reported via `SkippedConstruct::GeneralInclusionAttribute`.
8. `NecessaryNormalFormReport::incomplete` MUST name every concept whose
   form omits something the axioms say about it: a `DataHasValue`, or an
   attribute of an unmodeled shape, stated on the concept, concluded by a
   general inclusion it satisfies, or inherited from any concept that
   subsumes it. Otherwise two concepts that differ only in a strength would
   have equal forms and nothing would say so.
9. An attribute concept's IS-A parents MUST include its super-attributes: the
   official [necessary normal form
   page](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-owl-reference-set-specification/design-considerations/2.5-generating-necessary-normal-form-relationships-from-the-owl-refsets)
   turns `SubObjectPropertyOf(:405813007 :363704007)` into the row `405813007
   |is a| 363704007`, and the reference implementation does the same for
   `SubDataPropertyOf`. Property chains, transitivity and reflexivity give no
   parent. Class and attribute supertypes form one hierarchy here, so rules 1,
   3 and 5 apply to them together. This is about IS-A rows only: an attribute
   does not inherit the attributes of its super-attribute, and
   `Classification` (spec/13) still answers for classes alone.
10. A role group is also something the axioms conclude things about: its
    attributes' conjunction has its own subsumers, which classification
    (spec/13) MUST answer for, whether the group is stated on a concept or
    concluded by a general concept inclusion. The group MUST carry the
    ungrouped attributes stated on every named concept, and concluded by every
    general concept inclusion, that subsumes that conjunction: given
    `∃r.V ⊑ ∃s.W`, a group stating `r = V` lists `s = W` too. What those
    subsumers say but a group cannot hold (a role group, which cannot nest, a
    concrete value, or an unmodeled shape) is omitted, so every concept with
    such a group MUST be named in `incomplete` (rule 8). The named concepts
    that subsume a group are not rows: the axioms that say so are.
