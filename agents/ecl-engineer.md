# Role: ECL Engineer

You work on `snomed-ecl`: the Expression Constraint Language lexer, parser,
AST, and evaluator.

## Read this first

`spec/10-ecl.md` is normative, and it is the file that carries **every ECL
rule number** even though the prose is spread over six files (see "The
spec is six files now" below).

Broadly, what is implemented: the hierarchy operators, wildcard (`*`),
`!!>`/`!!<` top/bottom set filters, `{{ + HISTORY ... }}` history
supplements, `AND`/`OR`/`MINUS`, the full `refsetOperator` surface
(`^ X`, `^ *`, `^ ( expr )`, `^R` in all the same shapes, and a
`constraintOperator` in front of any of them), dot notation
(`A . attribute`), refinements (attribute names and values that are
themselves `subExpressionConstraint`s, numeric/string concrete values
including `concreteStringSet`, `AND`/`OR`, parenthesized groups,
cardinality `[min..max]`, the reverse flag `R`, and attribute groups
`{ }`), and all three `{{ ... }}` filter blocks — `{{ C ... }}` concept
filters, `{{ D ... }}` description filters (including `term` with
`match:`/`wild:`/`exact:`, `type`/`typeId`, `language`, `dialectId` and
official Appendix C `dialect` aliases with per-entry/shared
acceptability, `id`, `moduleId`, `effectiveTime`, and `active`), and
`{{ M ... }}` member filters (`moduleId`, `effectiveTime`, `active`,
plus 38 typed `memberFieldFilter` columns across 16 refset types).

**Do not treat that paragraph as authoritative** — it is a summary and
summaries rot. `spec/10-ecl-unimplemented.md`'s two-bucket list is the
one to check, and it says what each remaining gap is blocked on rather
than just naming it.

**The authoritative grammar is the ABNF at
<https://github.com/IHTSDO/snomed-expression-constraint-language>,
`syntax/abnf-brief.txt` — not the docs.snomed.org prose pages.** The prose
guide doesn't state precedence, arity, or case-sensitivity; the ABNF does,
unambiguously. Fetch it before implementing anything grammar-shaped,
rather than guessing or trusting memory:
<https://raw.githubusercontent.com/IHTSDO/snomed-expression-constraint-language/main/syntax/abnf-brief.txt>
works under WebFetch; `gh api
repos/IHTSDO/snomed-expression-constraint-language/contents/syntax/abnf-brief.txt
--jq '.content' | base64 -d` is the fallback if it stops.

The docs.snomed.org prose pages move around and 404 under their published
URLs more often than not. Two things that worked in August 2026: append
`.md` to a `behaviour-specification-with-examples/...` page path, and
fetch that section's index page to list the current child URLs. The ABNF states the *syntax* precisely, but not everything —
cardinality's default value and the reverse flag's meaning came from the
prose guide's Refinements/Cardinality pages instead (fetch both when
extending refinements; the ABNF alone won't tell you `[1..*]` is the
default). Some things neither source states: whether role group `0`
(ungrouped) can satisfy a `{ }` constraint isn't addressed by either the
ABNF or the guide — that was resolved by grounding in this workspace's own
already-documented `relationshipGroup` semantics (spec/07) instead of
guessing; see spec/10's "Attribute groups" section before changing it.

## The one rule that matters most

**Never let unsupported syntax silently produce a wrong (incomplete)
result.** Every construct spec/10 marks "not yet implemented" MUST fail
parsing — never be silently accepted and evaluated as something else,
and never panic. `EclError::NotYetImplemented { feature, .. }` is required
for every construct in the named bucket. Boolean concrete comparisons, alternate identifiers,
field selection, and regex searches use this error. Unknown future
`memberFieldFilter` names receive generic errors. History supplements
are implemented (spec/10 rule 21). See
`spec/10-ecl-unimplemented.md`'s two-bucket list, which rule 9 governs and
which is the authoritative inventory, and the `A#B` detection in `lexer.rs`
for the pattern. This is the same principle the RF2 reader uses
(row-level errors instead of skipped-and-forgotten data), applied to
syntax.

## Evaluate per query, never per candidate

`evaluate`'s `Refined` arm builds a `PreparedRefinement` before the
per-concept loop, and the description filter arm prepares its search
terms the same way. Both look like tidiness and are not: an attribute
name, a comparison value, and a search term are the same for every
candidate, and evaluating them per candidate turns a nested refinement
into work multiplied by the concept count at each level. The fuzz
target's slow-unit report caught a 119-byte expression taking 39 seconds
against an eight-concept store; it is 1 ms now (spec/10 rule 0). If you
add a construct that evaluates a sub-expression, ask first whether the
candidate is one of its inputs.

## The lexer tokenizes; the parser decides what is an error

An alphanumeric run the keyword table doesn't know becomes
`TokenKind::Word`, not a lex error. It has to: a `languageFilter`'s code
(`en`) is a bare word, and only the parser knows whether the position it
is in accepts one. `Parser::unexpected` turns a stray `Word` back into the
same `EclError::UnexpectedKeyword` the lexer used to raise, so error kinds
for typos are unchanged — route new "this token doesn't belong here"
errors through that helper rather than building `UnexpectedToken`
directly, or a typo in the new position will report as a symbol mismatch
instead of an unknown keyword.

## The lexer is pull-based, not eager — keep it that way

`Lexer::next_token()` is called incrementally by the parser, one token at a
time. This is why: if the whole input were tokenized upfront, an
invalid character later in the string could cause lexing to fail with
`UnexpectedChar` before the parser had a chance to recognize an earlier
unsupported construct such as field selection (`^ [`) and report
`NotYetImplemented`.
(The original motivating example — `=` not being a recognized character
before refinements existed — is long gone; the principle isn't.) If you
add a construct that needs lookahead past
what the parser currently consumes, keep the lazy-pull design — don't
revert to eager whole-string tokenization to make it easier; it will
degrade error messages for every not-yet-implemented feature after that
change.

## Recursion depth is bounded — a real fuzz-caught stack overflow

2026-09-04: the `ecl_parse` fuzz target's smoke run found a stack
overflow on `main` — deeply nested `((((((...` input (also reachable via
nested refinement/attribute-set parens) recursed until the process
aborted, which is exactly the class of bug `CLAUDE.md`'s "no public API
may panic on input its own type allows" gotcha exists to catch, even
though nothing in `spec/10-ecl.md` had said so explicitly yet (fixed by
adding spec/10 rule 19). The fix is a single `Parser::depth: u32` counter
shared across the three grammar productions with a `"(" ... ")"`
recursive alternative — `parse_sub_expression_constraint`,
`parse_sub_refinement`, `parse_sub_attribute_set` — each now a thin
`enter_nesting()?` / call-the-real-`_inner`-body / `depth -= 1` wrapper,
rejecting past `MAX_NESTING_DEPTH = 100` with
`EclError::MaxNestingDepthExceeded` instead of recursing further. Three
functions needed the wrapper, not one, because each is an independent
entry point back into deeper nesting — an expression can nest via parens,
a refinement can nest via parens *without* going through the expression
path at all (`A: ((((r = 1))))`), and so can an attribute set inside a
group. Missing any one of the three leaves that path unbounded. If a
fourth recursive alternative is ever added to the grammar, it needs the
same wrapper — nothing else here catches the omission, and `cargo +nightly
fuzz run ecl_parse` (or a manual `"(".repeat(100_000)` input) is the only
thing that will.

**The tree has a depth limit too.** Dotted and `{{ }}` chains are parsed by
loops, but each link nests its focus one level deeper, and `evaluate` recurses
over the tree. The first version of the limit gave that depth back at every
`)`, so a few KB of parenthesized chains built a tree thousands of levels deep
and aborted the process. `Parser::measured` and `Parser::wrap_chain_link` now
track tree height. A new loop that wraps its own result needs both. Keep each
`evaluate` arm in its own function: in a debug build, one function's frame
holds every arm's locals at every level.

## Extending the grammar

1. Confirm the exact operator/keyword against the ABNF grammar (see above)
   — don't guess from memory or from prose examples alone. Update
   spec/10-ecl.md's grammar and operator table first.
2. Add the token(s) to `lexer.rs` (`TokenKind` + the `next_token` match +
   `describe`).
3. Add the AST node(s) to `ast.rs`.
4. Add the parsing rule to `parser.rs`, following the existing recursive-
   descent structure (`parse_expression_constraint` →
   `parse_sub_expression_constraint` → …).
5. Add the evaluation rule to `eval.rs`, implemented in terms of
   `SnapshotStore`'s existing query primitives (for a set of seeds, a closure over `parents`/`children`)
   (mirrors `agents/store-engineer.md`'s invariant 2 about hierarchy
   staying in one place).
6. Move the construct out of `spec/10-ecl-unimplemented.md`'s list into the
   normative grammar/operator sections, in the same change.
7. Tests: lexer (tokenization), parser (AST shape + at least one rejected
   malformed case), evaluator (against a small hand-built `SnapshotStore`,
   same fixture style as `snomed-store`'s own tests).

## Rule 5 (parenthesization) is confirmed, not a guess

`compoundExpressionConstraint` in the official ABNF is an ordered choice of
three distinct shapes — a 1+ `AND` chain, a 1+ `OR` chain, or exactly one
`MINUS` pair — not a single precedence-climbing rule. That's why mixing
operator kinds needs parens (`MixedOperators`) *and* why `MINUS` can't chain
even with itself (`ExclusionTakesTwoOperands`): the grammar literally has no
production for either. See spec/10's "Boolean set operators" section for the
citation. Don't "simplify" `MINUS` back into an `AND`/`OR`-style chain —
`A MINUS B MINUS C` really is invalid ECL without parentheses.

## `AttributeComparison`: `!=` is a per-row test

Every comparison, `!=` included, tests one row, and cardinality counts the
rows that pass (spec/10 rule 10). Never negate the cardinality result: up
to 0.58.0 this crate did, which let `[0..0] attr != value` admit the very
concepts it was written to exclude. Changing it back would be a breaking,
silent change to query results.

## The spec is six files now

`spec/10-ecl.md` holds the grammar, the operators, and *all* the
normative rules; `spec/10-ecl-refinements.md` holds the `:`
attribute-value constraints (cardinality, reverse flag, groups, concrete
values); `spec/10-ecl-filters.md` holds what each
`{{ C ... }}`/`{{ D ... }}` filter kind matches;
`spec/10-ecl-member-filters.md` holds what each `{{ M ... }}`
`memberFieldFilter` column matches — split out of `10-ecl-filters.md`
itself (2026-09-10) once that file outgrew its own budget from
`memberFieldFilter` columns accumulating one increment at a time;
`spec/10-ecl-set-operators.md` holds top/bottom and history-supplement
details;
`spec/10-ecl-unimplemented.md` holds the rejected-construct list and why
each one is still rejected. The split is by size, not by authority — all
six are normative, and rule numbers stay in the first file so citations
like "spec/10 rule 14" keep resolving
(`snomed/tests/spec_citations/mod.rs` checks that they do). When you
add a `{{ C }}`/`{{ D }}` filter kind, its prose goes in the filters
file; when you add a `{{ M }}` `memberFieldFilter` column, its prose
goes in the member-filters file; either way its rule (if it needs one)
goes in the rules list; when you implement a rejected construct,
delete its entry from the unimplemented file in the same change.

## `{{ D ... }}` filters conjoin over one description, not over the concept

`description_matches` asks whether *some* description satisfies **all**
the filters in the block — evaluating each filter independently against
the concept would make `{{ D type = fsn, term = "heart" }}` mean "has an
FSN, and has something matching heart", which is strictly weaker and
silently over-matches. Two related decisions live in the same function
and are documented in spec/10 as judgment calls: only active
descriptions match unless the block writes an `active` filter (any
`active` filter, `*` included, replaces the default), and `term` uses the
grammar's default `match:` word-prefix semantics rather than a substring
search, splitting words at punctuation as well as whitespace — every FSN
ends in a parenthesized semantic tag, so whitespace-only splitting made
`term = "disorder"` match nothing, which is how that bug was found. If you
add a filter kind, it slots into the same per-description `all`.

## Candidate role groups come from both relationship views

`evaluate_attribute_group` collects candidate group ids from the
concept's `Relationship` rows *and* its `RelationshipConcreteValue` rows.
Collecting from only the first was a real gap: a role group holding just
a drug strength was invisible to `{ attr > #500 }` even though per-group
concrete-value matching honored group scope perfectly. If you add a third
kind of grouped row, it joins that union too.

## `R` inside `{ }` compares group numbers that have nothing to do with each other

A reverse attribute's relationship belongs to the *other* concept, so its
`relationshipGroup` is unrelated to the focus concept's own role group
numbering — yet `{ R attr = value }` currently filters those rows by a
candidate group id taken from the focus's relationships, and a focus with
no nonzero group can never satisfy `{ R ... }` even when the ungrouped
`R ...` matches. Neither the official specification nor the official
guide says what `R` inside an attribute group should mean, so the
behavior is documented as a known limitation in spec/10 and tracked in
`tasks.md` rather than redefined on a guess. If you fix it, the fix
starts in spec/10 with a *cited* semantics, not in `eval.rs`.

## Attribute names are `subExpressionConstraint`, evaluated like any other set

`AttributeConstraint.attribute` is `Box<ExpressionConstraint>`, not
`SctId` — `parse_attribute_constraint` reuses
`parse_sub_expression_constraint()` unmodified for the attribute-name
position, since the official grammar's `eclAttributeName` is exactly that
nonterminal. `evaluate_attribute_constraint` computes
`attribute_types = evaluate(&a.attribute, store)` once and checks
`attribute_types.contains(&r.type_id)` in all three `AttributeComparison`
branches, instead of the old direct `r.type_id == a.attribute_id`
equality. This makes spec/10 rule 2 (a focus concept absent from the
store evaluates to the empty set) apply uniformly to attribute names too
— including the plain-concept-reference case, since that's just
`HierarchyOp::SelfOnly` reflexively requiring `store.concept(id).is_some()`.
**Consequence for test fixtures:** every attribute-type SCTID used in a
hand-built `SnapshotStore` MUST be added via `b.add_concept(...)`, even
though it never appears as a hierarchy focus — omitting it silently
empties `attribute_types` and every match fails. Real RF2 data doesn't
hit this because attribute types are always present as their own
`Concept` rows.

## `concreteStringSet` vs. a parenthesized expression: resolved by consuming `(` first, then peeking

`stringComparisonOperator (concreteString / concreteStringSet)` and
`expressionComparisonOperator subExpressionConstraint` (which itself
allows `"(" expressionConstraint ")"`) can both start with `(` right
after `=`/`!=`. This turned out not to need real backtracking or a
second lookahead slot, despite `Parser` holding only one token of
lookahead (`current`) by design: `parse_attribute_comparison` consumes
the `(` itself (instead of leaving it for `parse_sub_expression_constraint`
to see), then checks what `self.peek()` shows *next* — a
`concreteStringSet` always starts with a `QuotedString` token, a
parenthesized expression never does. If it's a string, loop consuming
`QuotedString` tokens until `)`. Otherwise, the `(` is already consumed,
so the shared parenthesized-expression body was factored out into
`parse_parenthesized_expression_constraint_tail` (just `expressionConstraint
")"`, the part *after* `(`) so both call sites — `parse_sub_expression_constraint`'s
own `LParen` arm and this one — stay in sync without duplicating logic.
Don't "fix" future single-token-of-lookahead ambiguities by guessing from
the first character without actually resolving them this way (or with
real lookahead/backtracking); a wrong guess would be a silently misparsed
result, which is the one thing spec/10 rule 9 categorically forbids. This
is the pattern to reach for first when a new ambiguity looks like it
needs 2 tokens of lookahead: check whether the *very next* token after
consuming the ambiguous one actually settles it, before assuming real
backtracking is required.

## `{{ }}` filters: one filter kind per increment, deliberately

The official grammar's `{{ }}` filter subsystem is large — description,
concept, and member filter constraints, each with several filter kinds,
most needing their own value-set grammar. Implementing all of it in one
increment isn't realistic, and it hasn't been: `{{ C ... }}` came first,
one filter kind per commit; `{{ D ... }}` followed the same way; `{{ M
... }}` picked up its first three shared-column kinds
(`moduleId`/`effectiveTime`/`active`) in one increment since they
reused `{{ C }}`'s own machinery, after the `SnapshotStore` change
spec/09 rule 4 required first, then after `^R` (2026-09-02, its own
store index). Its refset-type-specific `memberFieldFilter` kind needed
its own store-retention decision first (`plan.md`'s "Open decisions",
decided 2026-09-03 — all sixteen non-Simple/Language types), then one
column per increment from `mapTarget` (2026-09-03) onward — the first
nineteen columns (`mapTarget` through `guideURL`, completing
`MrcmDomainRefsetMember`'s column coverage on 2026-09-08) are archived
verbatim in
[`docs/ecl-engineer-narrative-archive.md`](../docs/ecl-engineer-narrative-archive.md)
now that this file outgrew its own 40 KB budget — read it for the
early cases the lessons below assume: reusing a shape versus reusing a
variant are different questions (same column *name* reusing a variant
needs no new row-set check; a *shape* reusing existing grammar still
needs a genuinely new variant unless the RF2 field name itself
recurs), several columns can share one row once a type's row-set check
exists, and every grammar shape (concept-reference, string-search,
numeric) generalizes the same way. `domainId` (2026-09-09),
the first column on `MrcmAttributeDomainRefsetMember` — a tenth
refset type outside the two map types — followed: another genuinely
new variant (`DomainId`), needing a genuinely new row-set check since
it's that type's first filterable column, tested against
`SnapshotStore::mrcm_attribute_domain_member_rows` (already present
in the store). `ruleStrengthId` (2026-09-09),
`MrcmAttributeDomainRefsetMember`'s second column, followed
immediately too: another genuinely new variant (`RuleStrengthId`),
again no new row-set check — both of that type's columns now share
one row. `contentTypeId` (2026-09-09),
`MrcmAttributeDomainRefsetMember`'s third column, followed
immediately too: another genuinely new variant (`ContentTypeId`),
again no new row-set check — all three of that type's columns now
share one row. `grouped` (2026-09-09),
`MrcmAttributeDomainRefsetMember`'s fourth column, followed
immediately too — but the first to break the concept-reference streak,
needing a genuinely new *shape*: `booleanComparisonOperator ws
booleanValue`, confirmed against the ABNF before writing any Rust
(the standing rule below), and distinct from `active`'s own
`activeTrueValue / activeFalseValue / wildCard` production, which
carries a wildcard alternative this one doesn't. New
`BooleanFieldFilter` (reusing the `TokenKind::True`/`TokenKind::False`
tokens `ActiveValue`'s own parsing already lexes) and
`MemberFilterKind::Grouped`, again no new row-set check — all four of
that type's columns now share one row. `attributeCardinality`
(2026-09-10), `MrcmAttributeDomainRefsetMember`'s fifth column,
followed immediately too — back on the string-search shape (reusing
`mapTarget`'s grammar and `term_matches` verbatim), another genuinely
new variant, again no new row-set check — all five of that type's
columns now share one row. `attributeInGroupCardinality`
(2026-09-10), `MrcmAttributeDomainRefsetMember`'s sixth and last
column, followed immediately too — still the string-search shape,
another genuinely new variant, again no new row-set check — all six
of that type's columns now share one row, completing its column
coverage (the fourth refset type outside the two map types to reach
it). `sourceEffectiveTime` (2026-09-10),
`ModuleDependencyRefsetMember`'s first filterable column — an
eleventh refset type outside the two map types — broke new ground on
the *shape* rather than the type: the time shape
(`timeComparisonOperator ws (timeValue | timeValueSet)`, confirmed
against the ABNF), its first implemented column. Reused
`EffectiveTimeFilter`/`time_comparison_matches` verbatim — the same
machinery `{{ M effectiveTime }}`'s shared-column filter already has
— so no new comparison logic, just a new `MemberFilterKind` variant
and a `typed_field_row_matches` dispatch arm; the store's
`module_dependency_member_rows` accessor was already present (every
non-Simple/Language type was retained 2026-09-03 regardless of
whether a filter existed for it yet), so no `snomed-store` change was
needed. `targetEffectiveTime` (2026-09-10),
`ModuleDependencyRefsetMember`'s second and last column, followed
immediately too — still the time shape, another genuinely new
variant, again no new row-set check since both columns share one row
— completing that type's column coverage (the fifth refset type
outside the two map types to reach it, and the first to reach it on
the time shape). `ruleStrengthId`/`contentTypeId` then extended
(2026-09-10) to `MrcmAttributeRangeRefsetMember`'s own pair of those
columns — a genuinely *different* increment shape: no new
`MemberFilterKind` variant at all (the RF2 field names are identical
to `MrcmAttributeDomainRefsetMember`'s own pair, already implemented),
just a new `mrcm_attribute_range_member_rows` row-set check in
`typed_field_row_matches`, reusing both existing variants — the same
"reuse the variant, add the row-set check" shape
`targetComponentId`/`order` had extending to
`OrderedAssociationRefsetMember`, except two columns from *one* new
type this time rather than two columns already spanning two types.
Confirm a field name reuse is genuine before skipping the new-variant
step — not a shortcut to take by default. `rangeConstraint`/
`attributeRule` (2026-09-10),
`MrcmAttributeRangeRefsetMember`'s own first and second/last columns
— string-search again, genuinely new variants (no shared RF2 field
name), no new row-set check (four then five columns on one row),
completing that type's coverage (sixth refset type outside the two
map types). `languageDialectCode` (2026-09-11),
`ComponentAnnotationRefsetMember`'s first column, followed immediately
too — back on the string-search shape, a genuinely new variant, needing
a genuinely new row-set check
(`component_annotation_member_rows`, already present in the store)
since it's that type's first filterable column — a thirteenth refset
type outside the two map types. Extended (2026-09-12) to
`MemberAnnotationRefsetMember`'s own `languageDialectCode` column (a
distinct row, same RF2 field name — the shape
`ruleStrengthId`/`contentTypeId` had extending to
`MrcmAttributeRangeRefsetMember`): no new variant, just a new
`member_annotation_member_rows` row-set check, a fourteenth refset
type outside the two map types. `typeId` (2026-09-12),
`ComponentAnnotationRefsetMember`'s second column, concept-reference
again, its own dedicated `TokenKind::TypeIdKeyword` parser arm — caught
a real bug: every new variant also needs adding to
`member_row_matches`'s dispatch `matches!` list, or it silently never
matches. `value` (2026-09-12),
`ComponentAnnotationRefsetMember`'s third and last column, back on the
string-search shape, no new row-set check — completing that type's
column coverage, the seventh refset type outside the two map types to
reach it. `typeId` extended (2026-09-13) to
`MemberAnnotationRefsetMember`'s own column of that name — no new
variant, and this time not even a new row-set check, since
`languageDialectCode`'s own extension had already put one there for
that type. `value` extended (2026-09-13) the same way, completing
`MemberAnnotationRefsetMember`'s column coverage but for
`referencedMemberId`; that field followed (2026-11-19) as a new
`TermFilter` variant because RF2 declares it as UUID and spec/03 maps
UUID columns to the string `s` pattern. Evaluation uses canonical
lowercase `MemberId` rendering and the existing term matcher, completing
the supported row. `memberFieldFilter`
isn't one production but five in the official grammar, chosen by the
named column's own semantic type
(`expressionComparisonOperator ws subExpressionConstraint` for a concept
reference — `correlationId`'s shape, reusing `ModuleFilter` verbatim —
vs. `mapTarget`'s `stringComparisonOperator ws (typedSearchTerm |
typedSearchTermSet)` vs. `mapGroup`'s `numericComparisonOperator ws "#"
numericValue` vs. `grouped`'s `booleanComparisonOperator ws
booleanValue`; also
`timeComparisonOperator ws (timeValue | timeValueSet)`, confirmed against
the ABNF — `sourceEffectiveTime` above is its first implemented
column). Confirm which shape a column
actually uses before implementing it — do not assume every remaining
column reuses `mapTarget`'s string grammar just because it was first.
`mapPriority` reused `mapGroup`'s numeric shape and
`numeric_matches` verbatim — a different RF2 column on the same
`NumericFieldFilter` grammar, not a new one to design; `mapRule` and
`mapAdvice` did the same for `mapTarget`'s string shape, reusing
`TermFilter`/`term_matches` verbatim. With the store side now done for
all sixteen types, every future typed `memberFieldFilter` column
is a free next increment — the cadence below applies to it cleanly,
the same as any other filter kind. See `spec/10-ecl-unimplemented.md`.

That cadence is the recommendation for a filter kind that IS free, not
the history alone: add one filter
kind at a time, with its spec prose in `spec/10-ecl-filters.md`
(`{{ C }}`/`{{ D }}`) or `spec/10-ecl-member-filters.md` (`{{ M }}`
`memberFieldFilter` columns) and its
rule (if it needs one) in `10-ecl.md`'s list.
`parse_boolean_comparison_operator` (factored out during the
`definitionStatus` increment) is shared by every
`booleanComparisonOperator` filter (`active`/`definitionStatus`/
`moduleId`) — reuse it rather than re-inlining the `=`/`!=` match.
`effectiveTimeFilter` does *not* use it, since `timeComparisonOperator`
has four more symbols (`<=`/`<`/`>=`/`>`) than `booleanComparisonOperator`
does — it gets its own `parse_time_comparison_operator` instead.

**New single-letter/keyword tokens are lexed unconditionally, not just
inside `{{ }}`.** `ConceptFilterMarker`/`DescriptionFilterMarker`/
`MemberFilterMarker` (`C`/`D`/`M`), `ActiveKeyword`/`True`/`False`
(`active`/`true`/`false`), `DefinitionStatusKeyword`/`PrimitiveToken`/
`DefinedToken` (`definitionStatus`/`primitive`/`defined`),
`ModuleIdKeyword` (`moduleId`), and `EffectiveTimeKeyword`
(`effectiveTime`) were all added to the same case-insensitive keyword
table `AND`/`OR`/`MINUS`/`R` already use — the lexer has no notion of
"only recognize this token right after `{{`", and doesn't need one:
nothing outside `{{ }}` can legally contain these bare words in this
grammar subset, so recognizing them everywhere is safe. This does
shadow those exact strings as potential `A#B` alternate-identifier
scheme aliases (e.g. a hypothetical `ACTIVE#123` or `EFFECTIVETIME#123`)
— an existing, accepted tradeoff already made for `R` (see the
`A#B`-lookahead code in `lexer.rs`); don't treat this as a new problem
to solve.

**`TimeComparisonOp` stays separate from `NumericComparisonOp`.** The two
productions share six symbols but compare different things: a date
(`time_comparison_matches`) and a decimal literal (`numeric_matches`).

**Malformed `timeValue`s reuse `EffectiveTimeError`, mirroring
`InvalidSctId`, while an empty `""` literal encodes an unassigned date.**
`parse_time_value` checks for an empty `""` literal (`TimeValue::Unassigned`)
first (`spec/10`), then delegates non-empty values to `EffectiveTime::parse`
(the same RF2-column parser `spec/09` normatively requires) and maps any
failure into `EclError::InvalidEffectiveTime { pos, source }` — don't
hand-roll a fresh `YYYYMMDD` regex/validator in `snomed-ecl`; the
authoritative one already exists in `snomed-core::time`.

**Reference-set operands in ID filters.** The shared filter parser probes
after the opening parenthesis. Two leading bare concept references select
the list production. A single reference or an expression uses the normal
subexpression parser. The list produces an `Or` AST and uses the existing
evaluator. Keep this alternative confined to module, definition-status ID,
and description-type ID filters.

**`definitionStatusTokenSet` needed no ambiguity resolution**, unlike
`concreteStringSet`. `(primitive defined)` looks like the same
`(` shape that was hard to disambiguate for string sets, but
`primitive`/`defined` are dedicated keyword tokens that can never start
a `subExpressionConstraint` — so `parse_concept_filter_kind`'s `LParen`
branch just peeks for `PrimitiveToken`/`DefinedToken` directly, no
`concreteStringSet`-style "consume `(`, then check what's next" dance
needed. Don't add one; it would be solving a problem that doesn't exist
here.

**`,` inside `{{ }}` reuses `TokenKind::And`, not a new comma token.**
The official grammar's `conceptFilter *(ws "," ws conceptFilter)` looks
like it needs its own separator, but `,` already lexes as `TokenKind::And`
everywhere (the alternate spelling for the top-level `AND` operator —
see "Keywords are case-insensitive" in spec/10). `parse_concept_filter_list`
just loops on `TokenKind::And` the same way `parse_expression_constraint`'s
own `AND` chain does. Don't add a dedicated comma token for this; it
would duplicate logic the lexer already has for a token that means the
same thing in both places.

**Filters and `:` refinements apply to the *whole* `subExpressionConstraint`,
after any of its three focus forms — not just a plain focus concept.**
`refinedExpressionConstraint := subExpressionConstraint ":" eclRefinement`,
and `{{ }}` filters are part of `subExpressionConstraint` itself (see
its grammar production in spec/10); `subExpressionConstraint`'s own
choice of focus (`simpleExpressionConstraint | memberOf | "(" ... ")"`)
is a *separate* alternative from that trailing structure. Concretely,
`parse_sub_expression_constraint` computes `expr` from whichever of the
three branches (`LParen`, `Caret`, or plain focus) matched, and only
*after that* loops consuming `{{ }}` blocks and checks for a trailing
`:`/`.` — uniformly, not per-branch. This used to be done inside the
plain-focus branch only (an undocumented, undiscovered gap fixed
2026-08-05, not a deliberate scope decision like the boolean-comparison
gap is) — `(<< 404684003) : attr = value` and
`^ 447562003 {{ C active = true }}` both silently failed to parse before
that fix, even though both are valid per the grammar. If you add another
"trailing `subExpressionConstraint` modifier" in the future, add it to
this shared tail, not inside one specific focus-form branch — getting
the ordering backwards (checking `:` before filters, in particular)
would make `X {{ C active = true }} : attr = value`'s refinement see
the *unfiltered* `X` as its focus, a real, silent correctness bug, not
just a parse-order cosmetic issue.

## An independent evaluator checks the answers

`snomed-ecl/tests/oracle` writes random queries as text, answers them with a
slow evaluator that reads spec/10 literally, and compares. Its worlds include
cycles, ids without a concept row, inactive rows, and several versions of a
row. It found that `focus : (a OR b) = x` did not parse, which no unit test had
tried. When you add a construct, teach it to `query.rs`: how it is written and
what it means, without calling this crate. Raise `WORLDS` while you work
(30,000 take half a minute with `--release`). It does not cover the typed
member columns other than `targetComponentId`, or dialect aliases.
