# 15 — Fake synthetic releases

No external specification: like [rust-bench.md](rust-bench.md) and
[rust-fuzz.md](rust-fuzz.md), this is a project policy that binds the code
exactly as the distilled specifications do. It is implemented by
`snomed-fake` (`generate`, `FakeRelease::write_snapshot`) and exposed as
`snomed fake <output-dir>` (`snomed-cli`).

## Why

SNOMED CT release content is licensed, and this workspace never ships any
(CLAUDE.md rule 3). Without a release nobody can try the toolkit, and tests
and benchmarks have each grown their own hand-made fixtures. A generator that
writes a realistic, loadable, *fictional* release removes both problems: the
output is synthetic by construction, so it can be shared, committed to a
downstream project's test suite, or published, without any licence question.

## What a generated release contains

| File (Snapshot, `INT`, version date = `effective_time`) | Rows |
|---|---|
| `Terminology/sct2_Concept_Snapshot_INT_<date>.txt` | the root `138875005`, 14 metadata concepts, then the generated concepts |
| `Terminology/sct2_Description_Snapshot-en_INT_<date>.txt` | one FSN and one synonym per concept |
| `Terminology/sct2_Relationship_Snapshot_INT_<date>.txt` | inferred relationships: the necessary normal form of the OWL axioms |
| `Terminology/sct2_sRefset_OWLExpressionSnapshot_INT_<date>.txt` | one OWL axiom per concept but the root, in refset `733073007` |
| `Refset/Language/der2_cRefset_LanguageSnapshot-en_INT_<date>.txt` | every description preferred in US English `900000000000509007` |
| `Refset/Content/der2_Refset_SimpleSnapshot_INT_<date>.txt` | members of the generated simple refsets |

Generated concepts, in order: `top_level` top-level hierarchies under the
root (each with a semantic tag from a fixed list, in turn); `concepts`
concepts, each under a uniformly chosen earlier hierarchy concept, of which
`attribute_percent` percent carry one role group of one or two attributes
(a fictional attribute type, valued with an earlier hierarchy concept) and
`defined_percent` percent of those are fully defined (`EquivalentClasses`);
`attribute_types` fictional attribute types; and `refsets` fictional simple
refsets, each of which every hierarchy concept joins with probability 1/4.
With no attribute types both percentages have no effect.
Every row of the first release version is active, in the core module
`900000000000207008`, at `effective_time`. Rule 9 covers later versions.

## Rules

1. **Deterministic.** The same `FakeOptions` MUST produce byte-identical
   files, in every process and on every platform. The only source of
   randomness is `snomed_fake::Rng`, a seeded xorshift64\*; nothing reads
   the clock, the environment, or a `HashMap`'s iteration order (spec/09
   rule 6). Changing `Rng`'s sequence or the generation algorithm changes
   every release for a given seed, so it is a changelogged behavior change.
2. **Fictional.** Every term MUST be built from the generator's own word
   lists; none is copied from a release. The only real identifiers are the
   root and the 14 well-known metadata concepts the rows refer to (labelled
   with short descriptive names). Every generated SCTID uses an item
   identifier from `first_item` upward (default `10000000000`), per
   component type. A high range makes a clash with a real SCTID unlikely but
   cannot rule one out; a release meant to sit beside real content MUST
   choose its own range.
3. **Structurally valid.** A written release MUST load through
   `SnapshotStoreBuilder::load_release_dir` with no skipped file, and
   `SnapshotStore::validate` MUST report it clean: no dangling reference, no
   IS-A cycle, and every concept but the root attached to the hierarchy
   (spec/07 rules 2-3).
4. **Inferred = normal form of stated.** The relationship file MUST be
   exactly `necessary_normal_form` (spec/14) of the generated axioms, which
   MUST lie wholly inside the classifier's profile (spec/13: nothing
   skipped). Relationship ids are assigned in ascending (source, group, type,
   destination) order.
5. **The refset spells the axioms.** Each OWL refset row's `owlExpression`
   MUST parse (spec/12) to exactly the axiom used in rule 4.
6. **Typed errors, no panics.** Every `FakeOptions` value MUST either
   generate or return a `FakeError`: a count above its maximum
   (`concepts` ≤ 10,000,000; `top_level`, `attribute_types`, `refsets` ≤
   1,000), a percentage above 100, `top_level` 0 with `concepts` not 0, or
   an item range that does not compose into SCTIDs (`first_item` below 100, or past
   15 digits; spec/04), an `effective_time` that is not a date, `releases` 0 or above 100, a later
   version date past
   the year 9999, or a concept id range that reaches the root or one of the
   14 metadata concepts, including both case significance IDs. Before
   allocating rows, reject more than 25,000,000 membership trials
   ((top-level + lower concepts) times refsets) with a typed error.
7. **No overwriting.** `write_snapshot` MUST NOT replace an existing file:
   it fails with `FakeError::Io` naming the path. Files written before the
   failure stay in place. Nor may it write into a view that already holds an
   RF2 file, whatever its date: two fake releases side by side would load as
   one, with the same ids. Check all requested views together before writing
   any file. Use the same recursive file selection as the loader (spec/02
   rules 1 and 2), including resolution errors and nested directories.
   Name the first conflicting file in path order.
8. **Names.** Every concept MUST have exactly one active fully specified
   name, `<term> (<semantic tag>)`, and one active synonym, `<term>`, both
   preferred in the US English language refset. A generated concept takes
   its parent's semantic tag; FSNs are unique within a release.
9. **Versions.** With `releases` = *n*, the release has *n* versions: the
   first at `effective_time`, each later one a year after the one before (29
   February becomes the 28th). The first MUST be byte-for-byte the rows a
   one-version release holds, apart from the date in file names. Each later
   version, drawing from a second random stream, MAY inactivate concepts that
   no relationship or axiom of the first version refers to (with their relationships, OWL
   axiom, and refset memberships), inactivate other simple refset members, and
   change the case significance of synonyms of active concepts. It never
   inactivates a concept equivalent to another, whether either is fully
   defined or primitive (the other's form rests on it, rule 4), a top-level
   hierarchy, an attribute type, a simple refset, or a metadata concept. Rules 3 and 4 MUST hold for the active rows of the latest
   version. Views follow [02-release-types.md](02-release-types.md): Snapshot
   is the latest version of every row, Full every version, and Delta the rows
   dated as the latest version. `snomed fake` writes the Snapshot view
   alone for one version and all three views for more.
10. **A new release each run, and any run again.** `snomed fake` without
   `--seed` MUST pick a random seed, so each run writes a different release,
   and MUST print it. The same options with `--seed` and that number MUST
   write the same bytes (rule 1). The choice belongs to the command:
   `FakeOptions::default()` has a fixed seed, and the library never picks
   one.
