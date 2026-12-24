# 13 — EL Subsumption Classification

Official/academic sources:
- Franz Baader, Sebastian Brandt, Carsten Lutz, ["Pushing the EL
  Envelope"](https://www.ijcai.org/Proceedings/05/Papers/0372.pdf),
  IJCAI 2005 — the completion algorithm this spec implements (rules
  CR1–CR3 below).
- Franz Baader, Carsten Lutz, Boontawee Suntisrivaraporn, ["Efficient
  Reasoning in EL+"](https://lat.inf.tu-dresden.de/research/papers/2006/BaLuSu-DL-06.pdf.gz)
  (the "EL+" extension) — role hierarchies and role composition (rules
  CR4–CR5 below), which SNOMED CT actually uses (property chains,
  transitive attributes).
- [snomed-owl-toolkit's Necessary Normal Form
  documentation](https://github.com/IHTSDO/snomed-owl-toolkit/blob/master/documentation/calculating-necessary-normal-form.md) —
  SNOMED International's own reasoner wrapper (OWL API + the ELK
  reasoner) confirms EL-family reasoning is exactly what SNOMED CT is
  designed for, and names the downstream step (deriving RF2's necessary
  normal form / inferred relationships from a classification) — that
  step is implemented too, as `necessary_normal_form` on top of
  `classify`, specified separately in spec/14.

`snomed-classify` computes, from a set of `snomed_owl::Axiom`s, the full
entailed subsumption hierarchy: for every named concept, every other
named concept it is a (possibly indirect, possibly non-obvious)
subclass of. This is **classification**, the core operation a SNOMED CT
terminology server's reasoner performs — distinct from `snomed-owl`,
which only parses axiom syntax and deliberately does no reasoning
(spec/12).

SNOMED CT's logic profile is (by design) OWL 2 EL, chosen specifically
because EL subsumption is decidable in **polynomial time** via a
completion (saturation) algorithm — unlike general OWL DL, which is
intractable in the worst case. This is not a simplification this crate
imposes; it reflects a real, load-bearing design property of SNOMED CT
itself (see the IJCAI-05 paper's motivation, and why ELK — an EL-only
reasoner — is the standard tool for classifying SNOMED CT releases).

## Normal forms

Before completion, every axiom is normalized (a structural transformation
introducing fresh concept/role names for nested sub-expressions) into
these forms, where `A`, `B`, `C` range over concept names (including
fresh ones) and `r`, `s`, `t` over role names (including fresh ones):

| Form | Shape | Meaning |
|---|---|---|
| NF1 | `A1 ⊓ ... ⊓ An ⊑ B` (n ≥ 1) | conjunction implies a name |
| NF2 | `A ⊑ ∃r.B` | a name implies an existential |
| NF3 | `∃r.A ⊑ B` | an existential implies a name |
| Role hierarchy | `r ⊑ s` | one role implies another |
| Role composition | `r ∘ s ⊑ t` | chaining two roles implies a third |

`snomed_owl::Axiom`/`ClassExpression` map onto these as follows:

- `SubClassOf { sub, sup }`: `sub` is normalized into a list of conjunct
  concept ids (flattening a top-level `ObjectIntersectionOf`, if any,
  directly into NF1's conjunct list — no fresh name is needed for a
  top-level GCI's left side *when `sup` normalizes to NF1 rules*, since
  NF1's left side is itself a conjunction, and that's the single most
  common axiom shape in real SNOMED content); `sup` is distributed
  across its top-level conjuncts (if `ObjectIntersectionOf`) into one
  NF1/NF2 rule per conjunct. **One exception**: when `sup` (or one of
  its conjuncts) is an existential, NF2's left side must be a *single*
  name — so a multi-conjunct `sub` does get a fresh name there
  (`conjuncts ⊑ F` as NF1, then `F ⊑ ∃r.B` as NF2), introduced in
  exactly that case and no other.
- `EquivalentClasses(ops)`: expanded into a cycle of pairwise
  `SubClassOf` axioms (`ops[0]⊑ops[1]`, `ops[1]⊑ops[2]`, …,
  `ops[n-1]⊑ops[0]`) — sufficient for full mutual subsumption to fall out
  of the completion algorithm's own transitivity (via chained NF1 rule
  firing), without needing the `O(n²)` full pairwise expansion.
- A nested `ObjectIntersectionOf`/`ObjectSomeValuesFrom` appearing where
  a single concept id is needed (e.g. as an existential's filler, or as
  one conjunct among several) gets a **fresh concept name** `F`,
  defined equivalent to it in both directions (`F ⊑` each conjunct **and**
  the conjunction `⊑ F`, for an intersection; `F ⊑ ∃r.D` **and**
  `∃r.D ⊑ F`, for an existential) — the standard structural
  transformation ("clausification") that keeps the completion rules
  simple by construction.
- `SubObjectPropertyOf { sub: Named(r), sup: s }` → role hierarchy `r⊑s`.
- `SubObjectPropertyOf { sub: Chain(ids), sup }` → role composition,
  folded pairwise with fresh role names for chains longer than two
  (`ids.len() == 2` is SNOMED's only real-world usage found so far —
  spec/12 — but the fold handles arbitrary length).
- `TransitiveObjectProperty(r)` → the role composition `r∘r⊑r`, the
  standard EL+ encoding of transitivity (no separate rule needed).

## Completion rules

Two derived sets are grown monotonically until a fixpoint: `S(X)` (the
named-or-fresh concepts `X` is subsumed by, seeded with `S(X) ∋ X`) and
`R(r)` (pairs `(X, Y)` such that `X ⊑ ∃r.Y` is entailed).

- **CR1**: if `{A1,...,An} ⊆ S(X)` and `A1⊓...⊓An ⊑ B` is an NF1 rule,
  add `B` to `S(X)`.
- **CR2**: if `A ∈ S(X)` and `A ⊑ ∃r.B` is an NF2 rule, add `(X,B)` to
  `R(r)`, unless rule 3 below says `X` needs no such link.
- **CR3**: if `(X,Y) ∈ R(r)` and `B ∈ S(Y)` and `∃r.B ⊑ C` is an NF3
  rule, add `C` to `S(X)`.
- **CR4**: if `(X,Y) ∈ R(r)` and `(Y,Z) ∈ R(s)` and `r∘s ⊑ t` is a role
  composition, add `(X,Z)` to `R(t)`.
- **CR5**: if `(X,Y) ∈ R(r)` and `r ⊑ s` is a role hierarchy axiom, add
  `(X,Y)` to `R(s)`.

`snomed-classify` runs this as a worklist algorithm (process a queue of
"`S(X)` gained `A`" / "`R(r)` gained `(X,Y)`" events, each event firing
whichever rules it can trigger, pushing new events for whatever changed)
rather than naive repeated full passes — the standard, tractable way to
implement it (and how ELK/CEL do it in practice), needed for SNOMED CT
scale (~370k concepts, low millions of axioms after normalization).

Final answer: for named concepts `A`, `B` (from the original, un-normalized
input), `A` is subsumed by `B` iff `B ∈ S(A)`. Fresh and premise-probe
names introduced during normalization are internal — never exposed in
[`Classification`]'s public API.

## Rules (normative for `snomed-classify`)

The completion rules CR1-CR5 above are steps of the algorithm, not
requirements on this crate; these are the requirements, numbered from 1
like every other spec file's rules list.

1. `classify`/`necessary_normal_form` MUST NOT panic on any value of
   `snomed_owl::Axiom`. `Axiom` is public, so callers can build shapes
   `snomed-owl`'s parser would reject: in particular an
   `ObjectPropertyChain` with fewer than two operands. One operand is
   exactly a role hierarchy axiom (`r ⊑ target`) and is handled as such;
   zero operands imply nothing and are reported as
   `SkippedConstruct::EmptyRoleChain`. This mirrors `spec/04-sctid.md`
   rule 5: a type whose invariants the constructor doesn't enforce must
   not be able to crash a consumer.
2. Normalization MUST give identical nested expressions one shared fresh
   name: one per `(attribute, filler)` existential, and one per set of
   intersection conjuncts, ignoring order and repeats. With one name per
   occurrence, each of `N` concepts stating the same attribute value is
   subsumed by all `N` equivalent copies, so `S(X)` holds `N²` facts.
   Sharing changes no entailment, because both names have the same
   definition.
3. Completion MUST NOT add a link that only repeats a fact. When CR3 adds
   `F`, the fresh name of `∃r.B`, to `S(X)`, some `(X,Y) ∈ R(r)` already
   has `B ∈ S(Y)`, so CR2 does not also add `(X,B)` for `F ⊑ ∃r.B`. For
   this to cover stated existentials too, normalization states `A ⊑ ∃r.B` as
   `A ⊑ F` whenever `∃r.B` has a fresh name `F`. Without this, `N`
   concepts defined through one attribute type gain `N²` links, each checked
   against up to `N` subsumers.

   No entailment is lost. Read the finished sets as an interpretation: its
   elements are the concepts, `X` is an instance of every `A ∈ S(X)`, and
   `r` relates the pairs in `R(r)`. Every normalized axiom holds in it: the
   other rules ran to a fixpoint, and `F ⊑ ∃r.B` holds at `X` through `Y`.
   `X` is an instance of itself, so `X ⊑ A` being entailed puts `A` in
   `S(X)`.
4. For a transitive role (`r∘r ⊑ r`), CR4 MUST combine a link only with a
   second link that `r∘r ⊑ r` did not itself add. Any link it adds stands for a
   path of links it did not add, and each prefix of that path is a link, so
   extending prefixes by one such link at a time finds every pair. Combining
   added links with each other finds the same pairs once per intermediate
   concept: cubic instead of quadratic for a chain of parts.

## Scope

**In scope**: `SubClassOf` (including general concept inclusion — a
compound left side needs no special-case handling, per the normal-form
table above), `EquivalentClasses`, `ObjectIntersectionOf`,
`ObjectSomeValuesFrom`, `SubObjectPropertyOf` (simple role hierarchy and
`ObjectPropertyChain` composition), `TransitiveObjectProperty`.

**Not yet implemented** — never silently treated as if it contributed no
axioms without saying so; `classify` reports every skipped construct via
`ClassificationReport::skipped`, one [`SkippedConstruct`] entry per
occurrence. (A `DataHasValue` in an `EquivalentClasses` is reported once per
direction. The `SkippedConstruct` enum is shared with spec/14:
`UnmodeledAttributeShape`, `UnnumberableGroups`, and
`GeneralInclusionAttribute` come only from `necessary_normal_form`. Besides
the cases below, `classify` emits `EmptyRoleChain`, `EmptyIntersection`, and
`ExcessiveNesting`, all only for hand-built axioms, per rule 1.)

- **An empty `ObjectIntersectionOf`** (owl:Thing): reported as
  `EmptyIntersection` when it is a premise, part of one, or a filler. A
  premise that is only that is dropped; elsewhere it is an opaque atom. On
  the right of `SubClassOf` it says nothing, so nothing is reported.

- **`ReflexiveObjectProperty`**: EL can express reflexivity (it would
  seed `R(r) ∋ (X,X)` for every `X`, plus an extra completion rule), but
  SNOMED CT uses it on at most a handful of attributes; not worth the
  extra rule and seeding cost until real content needs it.
- **`SubDataPropertyOf`** and **`DataHasValue`** (concrete values/concrete
  domains): comparing concrete values (numeric ranges, string patterns)
  is a fundamentally different kind of reasoning than EL's qualitative
  completion. A `DataHasValue` is therefore never *dropped* — dropping
  it from a premise (`B ⊓ DataHasValue(..) ⊑ A` read as `B ⊑ A`) would
  entail subsumptions the axioms do not, which is unsound. Wherever it
  occurs (a conjunct, a filler, a whole side) it normalizes to an atom
  with no defining axioms, one atom per identical
  `(attribute, value, datatype)` restriction, since an identical
  restriction is the identical class. Only that exact atom relates to it,
  so results stay sound and are incomplete only for concrete-value
  reasoning (ranges, other literals, `SubDataPropertyOf`).
- ~~**The "necessary normal form" relationship-generation pipeline**~~ —
  now implemented, see `spec/14-necessary-normal-form.md` and
  `necessary_normal_form`. `Classification` itself still only answers
  "is A subsumed by B"; the redundancy-reduced, role-grouped RF2
  `Relationship`-shaped output is a separate downstream step built on top
  of it, not part of `Classification`'s own API.
