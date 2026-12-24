# Role: Classify Engineer

You work on `snomed-classify`: the EL-profile subsumption classifier
(completion/saturation algorithm) over `snomed_owl::Axiom`s.

## Read this first

`spec/13-classification.md` is normative. It documents the exact normal
forms (NF1–NF3, role hierarchy, role composition) and completion rules
(CR1–CR5) this crate implements, cites the two academic sources
(Baader/Brandt/Lutz IJCAI-05 for CR1–CR3, the EL+ extension paper for
CR4–CR5), and lists what's explicitly out of scope. This is standard,
peer-reviewed DL literature, not something to improvise from memory if
you're unsure of a rule — re-derive it from the spec's rule table, which
was itself checked carefully against the papers, rather than guessing.

## The one rule that matters most

**`snomed-owl` parses; this crate classifies and (via
`necessary_normal_form`, spec/14) reduces to RF2-shaped output; neither
touches OWL syntax parsing.** `classify` itself only ever answers "is A
subsumed by B" — it never produces `Relationship` rows directly.
`necessary_normal_form` is a separate, later stage built on top of
`classify` (its own module, `normal_form.rs` + `stated_profile.rs`), not
part of `Classification`'s own API — keep that layering: `complete.rs`
knows nothing about role groups, stated profiles, or redundancy
elimination; `normalize_with_probes` and `classify_with_probes` only
attach internal `ConceptId::Probe` targets to GCI premises and report
which named concepts matched them, and `Classification` itself never
exposes fresh or probe ids. OWL syntax parsing stays `snomed-owl`'s job —
this crate only ever consumes `Axiom`s it receives, never raw text.

## Never let an unmodeled construct silently drop information

Same discipline as `snomed-owl`/`snomed-ecl`/`snomed-fhir`: every
`ReflexiveObjectProperty`, `SubDataPropertyOf`, and `DataHasValue`
conjunct `classify` encounters but doesn't model gets one
`SkippedConstruct` entry in `ClassificationReport::skipped` — never
silently ignored without a trace. If you add support for one of these
(see spec/13's "Not yet implemented" list for what each would need), move
it out of `normalize.rs`'s skip-and-report branches into real normal-form
rules, and update spec/13's grammar/scope tables in the same change.
`stated_profile.rs` follows the identical discipline for its own
unmodeled shapes (a role-group or ungrouped filler that isn't a plain
concept) via `SkippedConstruct::UnmodeledAttributeShape` — extend that
enum, not a bespoke error type, when `normal_form.rs` needs to report
something new. `SkippedConstruct` is `#[non_exhaustive]`
(`spec/rust-api-stability.md`), so adding a variant no longer breaks
downstream matches — which removes the last reason to hesitate.

## `Axiom` is public, so hand-built shapes must not crash you

`snomed-owl`'s parser enforces arity (an `ObjectIntersectionOf` or an
`ObjectPropertyChain` needs two or more operands), but `Axiom` and
`ClassExpression` are public types a caller can build directly, and
`classify` takes them as input. spec/13 rule 1 makes the consequence
normative: no value of `Axiom` may panic this crate. `add_role_chain`
is the worked example — a one-operand chain is exactly a role hierarchy
axiom and is handled as one; an empty chain implies nothing and is
reported as `SkippedConstruct::EmptyRoleChain`. When you add a construct,
ask what its degenerate arities mean *before* indexing into a slice.

## Proximal-parent reduction must not eliminate an equivalence class

An attribute concept's IS-A parents also come from the attribute hierarchy
(`attribute_parents`, spec/14 rule 9); attribute inheritance never does.
`normal_form.rs::proximal_parents` drops a parent that another parent
implies. Two *equivalent* supertypes imply each other, so the naive form
of that rule dropped both and left the concept with no IS-A at all — a
real defect, and one no RF2 relationship generation can express (spec/07
rule 2). Equivalent supertypes are an equivalence class from which
exactly one representative survives, chosen as the lowest SCTID so the
result is deterministic (spec/14 rule 5). Any future redundancy rule here
needs the same question asked of it: *what happens when two candidates
are mutually redundant?*

## Normal form generation runs twice, and the order is load-bearing

`necessary_normal_form` makes two whole-run passes (spec/14). The first
applies rules 1-2 (class/role inclusion) to every concept; the second
applies rule 3 (property chains) to the concepts that could be affected.
The split is forced, not stylistic: rule 3 asks whether one attribute's
filler *reaches* another's by following a property, and that graph — the
reference implementation's `NodeGraph` — is built out of the first pass's
own output. A re-normalized concept still inherits its ancestors'
*first-pass* fragments, matching the reference. If you add a rule that
needs global information, ask which pass can possibly have it.

## `normal_form.rs` reads axioms directly, plus internal GCI premise probes

`normalize.rs` flattens everything (including role groups) into
fresh-named NF1–NF3 rules for completion; by the time that's done, the
"this was specifically a `609096000` role-group wrapper" structure is
gone — recoverable in principle by walking the fresh-name graph back out,
but fragile (silently breaks if the fresh-naming strategy ever changes)
and duplicative of information the original `Axiom` tree already has
directly. `stated_profile.rs` is a second, independent walker over the
same `Axiom`/`ClassExpression` input, built specifically to preserve that
shape for both named definitions and GCI conclusions (`GciProfile`,
matched back via internal `ConceptId::Probe` targets in
`classify_with_probes` without exposing completion internals or `R(r)`).
If you touch `normalize.rs`'s structural-transformation strategy,
`stated_profile.rs` does not need to change — that's the point of
keeping them separate.

## Performance: never clone a growing collection inside the event loop

`complete.rs`'s worklist loop follows a strict two-phase shape in every
branch: scan borrowed state to collect a small `Vec` of *new* facts this
event produces, drop the borrow, then apply them. This isn't a style
preference — an earlier version used `.cloned()` on `state.subsumers`/
`successors`/`predecessors` to sidestep borrow-checker conflicts, and
that made classification of a synthetic 20k-concept ontology take
*minutes* instead of milliseconds, because cloning a concept's entire
(potentially large) accumulated subsumer set on every single event that
merely *touches* it is a real, not theoretical, quadratic blowup. If you
add a new completion rule or restructure this loop, keep the
collect-then-apply shape; don't reach for `.cloned()` "to make the borrow
checker happy" without checking whether a two-phase restructure avoids it
instead.

## Name each distinct expression once

`normalize.rs` looks up `existentials` and `intersections` before it makes a
fresh name (spec/13 rule 2). Without that, `N` concepts stating the same
attribute value each become a subsumee of all `N` copies: 4,000 concepts took
1.9 GB. The random-tree benchmark hid this because it rarely repeats a value, so
`classify_shared_value` measures it separately. A new kind of nested expression
needs the same lookup.

## Completion works on numbered ids

`complete.rs` numbers concepts and roles from 0 before it starts, so facts are
rows of a `Vec` and the sets hold `u32`s. `IdHasher` is fast and has no
protection against chosen collisions. That is safe only because it hashes those
numbers, never an SCTID from the input: do not use it for anything else.

## Never add a link that repeats a fact

The number of links in `R(r)` decides what CR3 costs, because each link is
checked against every subsumer of its target. spec/13 rule 3 keeps them few:
CR2 skips a name that CR3 has just derived, and `normalize.rs` states
`A ⊑ ∃r.B` through the name of `∃r.B` when there is one. Both halves are
needed; `inherited_definitions_add_no_links` counts links and fails without
either. The rule depends on each NF3 rule having a fresh name of its own on the
right, so a new source of NF3 rules must keep that true.

The same holds for transitive roles. spec/13 rule 4 extends a link only by
links that transitivity did not add (`Completion::steps`), so a chain of parts
costs what its answer holds. `r ∘ r ⊑ r` is therefore not in the composition
tables; a new rule that reads those tables must handle `Indices::transitive` too.

## Benchmark with a random tree, never a straight-line chain

`examples/benchmark_synthetic_ontology.rs` generates a random-tree
ontology (same shape as `snomed-store`'s own synthetic benchmark) rather
than a `SubClassOf` chain. A chain of N concepts has O(N²) *inherent*
subsumption pairs — concept i really is subsumed by all i-1 ancestors —
so a chain-shaped benchmark can't distinguish "the algorithm is
accidentally quadratic" from "the input just has quadratically many true
facts to derive". A random tree (SNOMED CT's actual hierarchy is
shallow and wide, not a single deep chain) is what caught the real
`.cloned()` bug above; a chain-shaped one would have hidden it behind
"well, chains are just slow". Keep using a realistic hierarchy shape for
any future benchmarking here — including in `benches/benches/classify.rs`
(criterion, `spec/rust-bench.md`), which times `classify` and
`necessary_normal_form` at 500 / 2 000 / 8 000 concepts so the *scaling
shape*, not one number, is what a regression shows up in.

## Extending the algorithm

1. Confirm the rule against the cited papers (or spec/13's already-
   verified rule table) before implementing — don't wing a completion
   rule from memory of "roughly how EL works".
2. Add the new normal form / index to `normalize.rs` and `complete.rs`'s
   `Indices`, following the existing `nf1`/`nf2`/`nf3`-style pattern.
3. Add the corresponding completion rule to the worklist loop, keeping
   the two-phase collect-then-apply shape (see above).
4. Tests: at minimum, one hand-built ontology where the new rule is
   *necessary* to derive the expected result (i.e. a test that would fail
   if the new rule weren't implemented, not just one that happens to
   pass) — see `lib.rs`'s existing tests (`role_hierarchy_propagates_
   existentials`, `transitive_property_composes_across_two_hops`,
   `property_chain_composes_two_distinct_roles`) for the pattern: a GCI
   whose antecedent is only reachable via the new rule.
5. Teach `tests/oracle` the same construct: its slow reasoner applies the
   rules directly to the expressions, so it catches a rule that is wrong
   rather than merely unused. Raise its `SEEDS` while you work.
6. Move the construct out of spec/13's "Not yet implemented" list into
   the normal-form/rule tables, in the same change.
7. Extend `fuzz/fuzz_targets/classify_axioms.rs` with whatever invariant
   the new rule establishes. It already asserts that completion
   terminates, that subsumer sets are strict and transitively closed, and
   that normal-form parents are entailed, mutually non-redundant, and
   never empty when any subsumer exists — the last of which is exactly
   the equivalence-class defect above, now permanently guarded.
