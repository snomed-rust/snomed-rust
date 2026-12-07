# Tasks

Execution checklist; phases and rationale live in `plan.md`. Keep this file
current: check items off in the same change that completes them.

Entries from before 2026-08-27 (the standing spec-citation guard through
0.10.0's documentation audit, and the whole 2026-08-26 sitting — releases
0.11.0-0.11.3, the trademark notice work, the professionalization spec, the
outreach research and root document set), plus the 2026-08-27 commit/tag
signing setup, the whole 2026-08-28 sitting (CI runner-headroom,
forge-verification, funding, Trusted Publishing, and Phase 10's
retirement), Dependabot plus release 0.12.0 (2026-08-29/30), the
2026-08-30 documentation-harmonization audit plus
`spec/llms-json-and-llms-txt/`, the 2026-08-31 sitting
(`spec/node-current-version/`, `spec/monorepo-github-pages/`, `make
github-pages`), the ECL `{{ M ... }}` member filter constraint's first
three shared-column kinds plus the AI-release-authority governance work
that followed (2026-09-01/02), releases 0.13.0/0.14.0 plus the `^R`
extension between them (2026-09-02), `memberFieldFilter`'s `mapTarget`
column plus release 0.15.0, `memberFieldFilter`'s `correlationId`
column plus release 0.16.0, the 2026-09-03 documentation-harmonization
audit, the two Claude Code skills (`snomed-skill`,
`snomed-rust-maintainer-skill`), `memberFieldFilter`'s `mapGroup`
column plus release 0.17.0 (2026-09-03), the repository restructuring
that moved every crate out of `crates/<name>/` to `<name>/`,
`memberFieldFilter`'s `mapPriority` column plus release 0.18.0
(2026-09-04), release 0.19.0, `memberFieldFilter`'s `mapRule`
column, release 0.20.0, the `ecl_parse` fuzz-caught stack overflow,
`memberFieldFilter`'s `mapAdvice` column (2026-09-04), release 0.21.0,
`memberFieldFilter`'s `mapCategoryId` column (2026-09-05), release
0.22.0, `memberFieldFilter`'s `targetComponentId` column (2026-09-05),
release 0.23.0, `memberFieldFilter`'s `valueId` column, release 0.24.0,
`memberFieldFilter`'s `owlExpression` column, release 0.25.0,
`memberFieldFilter`'s `order` column, release 0.26.0,
`memberFieldFilter`'s `targetComponentId`/`order` extending to
`OrderedAssociation`, release 0.27.0, `memberFieldFilter`'s
`mrcmRuleRefsetId` column (2026-09-06), release 0.28.0,
`memberFieldFilter`'s `attributeDescription` column (2026-09-06),
release 0.29.0, `memberFieldFilter`'s `attributeType` column
(2026-09-06), release 0.30.0, `memberFieldFilter`'s
`attributeOrder` column (2026-09-06/07), release 0.31.0,
`memberFieldFilter`'s `descriptionFormat` column (2026-09-07),
release 0.32.0, `memberFieldFilter`'s `descriptionLength` column
(2026-09-07), release 0.33.0, `memberFieldFilter`'s
`domainConstraint` column (2026-09-07), release 0.34.0,
`memberFieldFilter`'s `parentDomain` column (2026-09-07),
`memberFieldFilter`'s `proximalPrimitiveRefinement` column
(2026-09-07), the GitLab SSH outage that spanned releases
0.30.0-0.34.0 (resolved 2026-09-07), release 0.37.0,
`memberFieldFilter`'s `domainTemplateForPrecoordination` column
(2026-09-08), release 0.36.0, `memberFieldFilter`'s
`domainTemplateForPostcoordination` column (2026-09-08),
`memberFieldFilter`'s `guideURL` column, completing
`MrcmDomainRefsetMember`'s column coverage, release 0.38.0
(2026-09-08), release 0.39.0, `memberFieldFilter`'s `domainId`
column, the first on `MrcmAttributeDomainRefsetMember`, release
0.40.0, `memberFieldFilter`'s `ruleStrengthId` column, release
0.41.0, `memberFieldFilter`'s `contentTypeId` column
(2026-09-09), release 0.42.0, `memberFieldFilter`'s `grouped`
column, the first boolean-shape column (2026-09-09), release 0.43.0,
`memberFieldFilter`'s `attributeCardinality` column
(2026-09-10), release 0.44.0, `memberFieldFilter`'s
`attributeInGroupCardinality` column, completing
`MrcmAttributeDomainRefsetMember`'s column coverage, release
0.45.0, `memberFieldFilter`'s `sourceEffectiveTime` column, the time
shape's first implemented column, release 0.46.0,
`memberFieldFilter`'s `targetEffectiveTime` column, completing
`ModuleDependencyRefsetMember`'s column coverage, release 0.47.0,
`memberFieldFilter`'s `ruleStrengthId`/`contentTypeId` extending to
`MrcmAttributeRangeRefsetMember`, release 0.48.0,
`memberFieldFilter`'s `rangeConstraint` column, release 0.49.0,
`memberFieldFilter`'s `attributeRule` column, completing
`MrcmAttributeRangeRefsetMember`'s column coverage, the second
`spec/10` split (`spec/10-ecl-member-filters.md`), release 0.50.0,
`memberFieldFilter`'s `languageDialectCode` column, release 0.51.0,
`memberFieldFilter`'s `languageDialectCode` extending to
`MemberAnnotationRefsetMember`, release 0.52.0,
`memberFieldFilter`'s `typeId` column, release 0.53.0,
`memberFieldFilter`'s `value` column, completing
`ComponentAnnotationRefsetMember`'s column coverage, release 0.54.0,
`memberFieldFilter`'s `typeId` extending to
`MemberAnnotationRefsetMember`, and release 0.55.0,
live in
[`docs/tasks-archive.md`](docs/tasks-archive.md), archived verbatim through
2026-09-13 for the 40 KB budget. Search both files for earlier work.

Completed work from 2026-11-19 onward through release 0.56.0 is in
[`docs/tasks-archive-58.md`](docs/tasks-archive-58.md); the completed ECL
`memberFieldFilter` column coverage map through 0.57.0 is in
[`docs/tasks-archive-59.md`](docs/tasks-archive-59.md).

## Next up

### Code audit, 7 December 2026

- [x] Reviewed 0.59.0 and recorded six findings with evidence and recommended
      regression checks in the [audit report](docs/audits/codex/2026-12-07.md).
- [ ] Protect every release view during directory export and detect output
      links that share a publication path (findings 1 and 3).
- [ ] Preserve a role-group restriction when property chains imply one
      another cyclically, and correct the redundancy overview (findings 2 and 6).
- [ ] Distinguish unknown module versions during validation (finding 4) and
      enforce the separator between typed ECL search terms (finding 5).

### Code audit, 3 December 2026 (open)

A Codex audit of `2102319` (0.58.0). The report was assessed on 2026-12-04, turned
into these tasks, and removed. All eight findings match the current code. 1, 2,
4, and 5 were reproduced with the CLI; 3, 6, 7, and 8 were confirmed by reading
the code only, so reproduce each with a failing test first. Advised order: as
listed. 1–3 justify a patch release.

- [x] **1. High: `export` can destroy its input.** Fixed 2026-12-04: an output
      that is an input (path, symlink, or hard link) is refused, in both modes.
      Non-Unix builds do not detect a hard link; the rename keeps the content.
- [x] **2. High: a failed export replaces a good file with a prefix.** Fixed
      2026-12-04: temporary file, then rename (`spec/02`, "Exporting"). Not
      directory-wide. Not run on Windows.
- [x] **3 (first step). Report attributes that normal form drops.** Done
      2026-12-04: `SkippedConstruct::GeneralInclusionAttribute`, and `spec/14` no
      longer says this is not a gap.
- [ ] **3 (rest). High for affected axioms: emit those attributes.** `B ⊓ C ⊑
      ∃r.D` with `A ⊑ B, C` still gives `A` no `r`. Needs the entailed
      restrictions kept from classification; design it before coding.
- [x] **4. Medium: a symlink alias can hide a release file.** Fixed 2026-12-04:
      aliases are merged only after names are parsed and filtered, per resolved
      file, content type, and summary (`spec/02` rule 2).
- [x] **5. Medium: parentheses change ECL results on partial releases.** Fixed
      2026-12-04: an absent literal focus matches nothing, and `<op> *` is
      `<op> (*)` (`spec/10`, "Wildcard"). Changes results on partial data.
      `<op> *` is now a graph traversal, not a filter: not benchmarked.
- [x] **6. Medium: the coverage gate passes with no branch data.** Fixed
      2026-12-04, with a self-test; the gate passes at 878/878 branches.
- [x] **7. Low: ECL joins separated parts of a decimal.** Fixed 2026-12-04: no
      space or comment from `#` to the last digit. Can reject old queries.
- [x] **8. Low: equivalent fillers give order-dependent normal forms.** Fixed
      2026-12-04: own before inherited, then the smallest tuples (`spec/14`).

### Code audit, 30 November 2026 (what is left)

An Antigravity audit of `3ddb8e4` plus uncommitted work, assessed against the
current code on 2026-12-04, then removed. Its Critical, High, and most other
findings were fixed in `02fb81b`: spot checks found the fixes present and the
workspace tests pass. Not every finding was re-derived. Two of its fixes are
incomplete and are tracked above: the file-alias dedup (M4) causes finding 4 of
the 3 December audit, and the export rewrite (M13) left finding 2.

- [x] **High: ECL attribute `!=` (H12).** Decided and done 2026-12-05: the
      official per-row reading (`spec/10 rule 10`). Release it in a minor
      version, not a patch.
- [x] **Low: ECL accepts malformed input (L2).** Fixed 2026-12-04, checked
      against the official brief ABNF: `} }`, `^ R`, and a bare backslash are
      errors. `match : "x"` is valid there, so the audit was wrong about it.
- [x] **Low: a foreign `$expand` URL without `?` (L3).** Fixed 2026-12-04.
- [x] **Medium: ECL `\*` is not a literal asterisk** (found and fixed
      2026-12-04).
- [x] **Low: ECL accepts a leading zero** in a number (`#007`). Fixed
      2026-12-04.
- [ ] **Low, decision: an active concept whose only parent is inactive (M5)** is
      not in `rootless_concepts`. This follows `spec/07` rule 2 as written, which
      also says such concepts are the unreachable ones. Advice: report them
      separately rather than change what `rootless_concepts` means.
- [x] **Low: `Rf2Reader` has no line length limit (M6).** Fixed 2026-12-04:
      16 MiB, `Rf2Error::LineTooLong` (`spec/01`). Not checked against a real
      release's longest row.
- [ ] **Maintainer: review `AI_STATEMENT.md` (§13).** It is due at each minor
      release; Annex A ends at 1.4.0, 2026-09-02.
- [x] **Low: one name for the Pages remote.** 2026-12-05: `pages`, in both
      `Makefile` and `bin/make-github-pages`.
- [ ] **Maintainer: the sibling checkout `../snomed-rust.github.io`** last
      committed 2026-11-17; update or remove it with the site publishing
      decision below.

### Post-quantum cryptography (2026-12-04)

Per `spec/post-quantum-cryptography/`; record in `docs/cryptography.md`.

- [x] Inventory the uses, measure SSH and HTTPS key exchange, and add the
      unlisted-dependency test (`snomed/tests/crypto_inventory/`).
- [ ] `cargo publish` offers no hybrid group on the maintainer's Mac (system
      libcurl), while crates.io accepts one. Maintainer: try a `cargo` that links
      a TLS library with `X25519MLKEM768` and measure again, then consider
      rotating the crates.io token. Do not change publishing without measuring.
- [ ] github.com and api.github.com negotiated plain X25519. Nothing to change
      here; measure again at the yearly review (2027-12), with SSH and `cargo`.
- [ ] Revisit commit and tag signing (Ed25519) at the yearly review: check
      whether Git and the forges verify a post-quantum signature.

### Release 0.58.0 and maintenance (2026-12-03)

- [x] Commit the 2026-11-30 audit fixes (all gates green, exact coverage 100%).
- [x] Fold integration tests into one binary per crate; pin Rust 1.100.1;
      add `make test-coverage` (cargo-llvm-cov) and `make test-benchmarks`.
- [x] Raise the coverage pin to `nightly-2026-12-02` with cargo-llvm-cov 0.9.2
      (spec/rust-coverage.md rule 4).
- [x] Site: move to the `@lilydesignsystem/*` packages (the unscoped names are
      deprecated), update SvelteKit/Svelte/Vite and the deploy actions.
      TypeScript stays 6.x: `svelte-check` does not accept 7.
- [x] Enable private vulnerability reporting on the Pages repository.
- [x] Tag `v0.58.0`; publish the site (deploy green again).
- [x] **Finish publishing 0.58.0.** All nine crates are on crates.io. The
      machine's Cargo `global-min-publish-age = "2 days"` blocks each crate
      whose sibling was just published; the maintainer approved
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` for these publish
      commands.
- [x] Documentation pass, mechanical part (2026-12-05): code names and paths
      in 112 documents, tutorial output, `rust` blocks, counts and versions,
      `llms.txt`/`llms.json`.
- [x] Documentation pass, rest (2026-12-05): spec prose checked against the
      code. Stale text fixed; an OWL unknown keyword hidden by a lexical error
      and an export that replaced a dangling link fixed.
- [x] **Low: `classify` dropped an empty-intersection left side unreported.**
      (2026-12-05: `SkippedConstruct::EmptyIntersection`, also for fillers.)
- [x] **Low: unordered store iterators.** (2026-12-05: the five whole-store
      iterators and `refset_members` now ascend by id.)
- [ ] **Low, check on real data:** whether `classify`/`nnf` report OWL
      Ontology refset rows as parse failures (they parse every OWL member).
- [ ] Report upstream: Lily `CodeBlock` 0.13.1 indents the first line inside
      its `<pre>`. Reproduced 2026-12-05; maintainer to file the drafted issue.
- [ ] Decide how to publish the site next time: the Pages repository history
      has diverged from the subtree split, so `make publish` would force-push.
      On 2026-12-03 a normal commit with the split's tree was pushed instead.
- [x] Decide whether to keep the untracked `doc/audits/antigravity.md` in the
      directory above this repository. (2026-12-04: assessed, see below, and
      removed.)
- [ ] Refresh `BENCHMARKS.md` on an idle machine (the 2026-12-03 run was
      under heavy load, so its numbers were not recorded).

### Release 0.59.0 (2026-12-05)

- [x] Version, changelog, news and support table.
- [x] Tag `v0.59.0`; all nine crates on crates.io (maintainer approved
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`). The first try stopped
      at `snomed-rf2`: cargo run by path compiled dependencies with the
      default toolchain. Publish with `RUSTUP_TOOLCHAIN` set to the pinned one.
      The site needed no push.

### High-priority audit fixes (2026-11-30)

- [x] **`snomed-classify` NNF equivalence-class parents, Rule 2 soundness, intra-group reduction, and Pass 2 determinism.**
      Exclude concepts equivalent to `c` from `proximal_parents` so
      equivalent concepts stay attached to strict parents and inherit
      parent attributes (`spec/14` rule 3); reduce intra-group redundancy
      and duplicates; restrict Rule 2 `NodeGraphs` to ungrouped attributes
      (closing over subproperties), forbid zero-hop self-reachability, and
      bound multi-hop traversal to right-recursive chains or transitive
      properties (`spec/14` rule 6); keep Pass 1 cache immutable and visit
      affected concepts in sorted order during Pass 2.
- [x] **`snomed-store` language acceptability precedence and `HistoryStore` refset tie-breaking.**
      Order language-acceptability tie-breaking `(effective_time, id,
      acceptability_id)` so newer `effectiveTime` wins before UUID
      (`spec/09` rule 2); tie-break equal-`effectiveTime` refset rows in
      `HistoryStoreBuilder::build` by full `Ord` (`spec/09` rules 3 and 5);
      add `SnapshotStore::member_refset_ids` for inactive-inclusive
      wildcard member queries.
- [x] **`snomed-ecl` filter, wildcard, parser nesting, and grammar fixes.**
      Fix `EffectiveTimeFilter` `!=` over date sets (negated set OR,
      matching every other set filter; `spec/10-ecl-filters.md`); fix
      `wild_matches` `*` precedence when the target term contains literal
      `*`; cap iterative `Dotted` and `{{ ... }}` chains under
      `MAX_NESTING_DEPTH` (`spec/10` rule 19); support trailing filters and
      refinements after parenthesized attribute values; support `HISTORY (*
      ...)` custom refset expressions starting with `*`; reject `{{ M }}`
      after parenthesized refset expressions (`spec/10` rule 18); use
      `member_refset_ids` for `^ * {{ M active = false }}`.
- [x] **`snomed-owl` nesting depth guard.** Add `MAX_NESTING_DEPTH = 100`
      and `OwlError::MaxNestingDepthExceeded` (`spec/12` rule 5).
- [x] **CI, website deploy, `PHI.md`, `SECURITY.md`, and `tasks.md` budget.**
      Pass `--ignore-scripts` to `pnpm install` in
      `snomed-rust.github.io/.github/workflows/deploy.yml` and fall back to
      `.monorepo` in `gen-crates.js`; correct `PHI.md` file-writing claim
      for `snomed-cli export`; update `SECURITY.md` supported version to
      `0.57.x`; add `permissions: contents: read`, fix empty `Cargo.lock`
      cache keys, remove `|| true` install masking, and align toolchains in
      `.github/workflows/ci.yml`; archive the completed ECL
      `memberFieldFilter` map to `docs/tasks-archive-59.md`.
- [x] **Medium-priority audit follow-ups (2026-11-30).**
      Guard all 23 `Rf2Record::parse_fields` impls against wrong slice
      lengths; tighten `ConcreteValue::parse` decimal literals and
      `Rf2Reader` BOM/CR stripping; consume typed refset maps by value in
      `SnapshotStoreBuilder::build` (eliminating 3× peak build RAM); report
      broken symlinks and deduplicate canonical `.txt` file symlinks in
      `load_release_dir`; preserve object attributes in mixed
      `DataHasValue` role groups (`snomed-classify`, `spec/14`); report
      `OwlError::UnknownKeyword` before missing `(`; add early-exit BFS for
      ECL `Top`/`Bottom` and active-refset filtering for `HISTORY`; prefer
      requested `language_refset` for multilingual `$lookup` `definition`
      and FSN fallback; support leading `--full`, reject unknown flags, and
      check case-insensitive output collisions in `snomed-cli`; add
      `#![forbid(unsafe_code)]` to the three remaining workspace examples
      and `overflow-checks = true` to `fuzz/Cargo.toml`; skip `node_modules`
      in `spec_citations.rs`; include `simple_members` in `benches/store.rs`;
      harmonize `CHANGELOG.md`, `NEWS.md`, `RFC.md`, `README.md`,
      `spec/README.md`, `spec/licenses/README.md`, `spec/rust-api-stability.md`,
      `spec/rust-fuzz.md`, and `snomed-rust.github.io/`.
- [x] **Additional hardening & polish (2026-11-30).**
      Cap class-expression normalization recursion in `snomed-classify`
      (`SkippedConstruct::ExcessiveNesting`, `spec/13` rule 1); include all
      18 refset types (`member_rows`) and `alternate_identifiers` in
      `validate()` module-version checks (`spec/08` rule 5); scan full
      alphanumeric/hyphenated identifiers before ECL keyword matching
      (`or-in`, `C1#123`, `OR404684003`); fix ECL empty dialect/acceptability
      set diagnostics and `R`-with-concrete-value error position; align
      `spec/10-ecl-set-operators.md` with `spec/10` rule 21; handle cyclic
      mutual subsumption as `Equivalent` in `snomed-fhir` `$subsumes` and
      reject non-concept SCTIDs in `$lookup` properties; reject empty `()`
      semantic tags in `Description::semantic_tag`; expand `snomed::prelude`
      with the newer refset types and common types; stream `snomed-cli`
      NDJSON file/directory export via `BufWriter`; guard `ecl_parse` static
      fuzz assertions with `Once`; add non-empty/checked assertions in
      `benches/`; read root `Cargo.toml` deterministically in
      `bin/make-ci-minimum-supported-rust-version` and harmonize
      `spec/rust-msrv-n-minus-2/index.md`.
- [x] **Workspace lints, edge-case hardening, and fuzzer/checker expansion (2026-11-30).**
      Enable clean `RCA-ENF-1` `[workspace.lints.clippy]` guards in root
      `Cargo.toml` and complete `RCA-ENF-2` `clippy.toml` bans
      (`Option::unwrap_or_default`, `Ord::clamp`, test allowances); replace
      remaining `unwrap_or_default` / `as char` / dead `#[allow]` uses;
      reject nested `)` inside `Description::semantic_tag`; eliminate
      per-lookup `String` allocation in `SnapshotStore::alternate_identifier`;
      align ECL `Dotted` with `* : R a = A` on partial stores (`spec/10`
      rule 15); deduplicate repeated `$lookup` property requests and guard
      Compositional Grammar `normalForm` against `|` inside terms; expand
      `classify_axioms` and `history_point_in_time` fuzz targets with NNF
      structural/determinism invariants and description/relationship/concrete/
      simple-member timelines; handle multi-entry `data` in
      `bin/check-production-coverage`, `?query` stripping in `bin/check-docs`,
      and `spec/*/index.md` indexing in `snomed/tests/spec_citations.rs`;
      add `rust-checked-arithmetic` and `licenses` specs to `llms.{txt,json}`.
- [x] **Multi-source ECL BFS, full `RCA-ENF-1` Clippy lints, benchmark/skills refresh, and 100% exact branch coverage gate (2026-11-30).**
      Replace quadratic per-seed `ExpressionConstraint::Operated` closures
      with a linear `O(|V| + |E|)` multi-source BFS preserving exact cycle
      semantics (`spec/10` rule 16); enable the remaining `RCA-ENF-1`
      workspace Clippy lints (`arithmetic_side_effects`, `integer_division`,
      `modulo_arithmetic`, `as_conversions`, `unwrap_used`, `expect_used`,
      `panic`, `unreachable`) cleanly across `--all-targets`; symlink
      `.claude/skills/` to canonical `skills/` and update doc/llms pointers;
      clean untracked `audits/` and `snomed-rust.github.io/.vscode/`;
      re-run Criterion benchmarks on `rustc 1.100.0` and refresh
      `BENCHMARKS.md` (adding `store_validate/acyclic_release`); refactor
      `typed_field_row_matches`, add targeted branch-coverage tests, and
      upgrade `bin/check-production-coverage`, `.github/workflows/ci.yml`,
      and `spec/rust-coverage.md` to enforce 100.00% exact coverage across
      all four metrics (`7965/7965` regions, `795/795` functions,
      `7065/7065` lines, and `874/874` branches; `99.71%` / `100.00%` /
      `99.96%` / `99.89%` raw before duplicate-object unioning).

### RF2 file names (2026-11-28)

- [x] Reject empty content types, country namespaces, and language subtags during release discovery.

### Release directory links (2026-11-28)

- [x] Visit linked directories once and choose paths deterministically in
      file listings and both release loaders (spec/02 rule 1).

### CLI argument validation (2026-11-28)

- [x] Report the position of a non-Unicode command-line argument and exit
      with status 1.
- [x] Parse ECL expressions and classification concept IDs before loading
      the release. Make `sctid` reject surplus arguments with a usage error.

### RF2 reader (2026-11-28)

- [x] Count physical lines before UTF-8 decoding. Test row diagnostics
      after encoding errors and continued iteration.
- [x] Fuzz all 23 record types with a valid seed for each schema.

### Effective date validation (2026-11-28)

- [x] Reject impossible month/day combinations in the shared date parser.
      Tests cover every month end, century leap years, RF2 field and filename
      errors, and ECL date filters.

### Strict ancestry on cyclic paths (2026-11-28)

- [x] Make `is_ancestor_of` agree with `ancestors` for self-loops and
      multi-concept cycles. The regression and snapshot fuzzer check strict
      ancestry and reflexive subsumption.

### SCTID partition accessors (2026-11-28)

- [x] Classify unchecked SCTIDs using both partition digits. Extract fields
      directly from the integer, test all 100 partition values, and check
      the accessors against decimal text in the unchecked-id fuzz target.

### Concrete-value relationship validation (2026-11-28)

- [x] Check concrete relationship source references and include these rows
      when determining the loaded module version. The CLI prints validation
      findings even when the release contains no concept rows.

### FHIR lookup and expansion (2026-11-28)

- [x] Resolve candidates before paging every `$expand` form (spec/11 rule 6).
      Test page totals for a missing intermediate concept with a loaded
      inactive descendant.
- [x] Limit designations in both operations to active FSNs and synonyms.

### CLI directory export (2026-11-28)

- [x] Check output-name collisions only for exportable files. A regression
      test verifies that two unsupported inputs with the same name are both
      reported as skipped and the supported files are written.

### Production readiness audit follow-ups (2026-11-26)

- [x] **Exact coverage gate restored.** CI's exact-coverage job was already
      red at `043e3c0` (17 regions: unreachable `?` branches from the
      checked-arithmetic work, the module-dependency `validate` output, an
      error `Display`). Covered by tests or removed by restructuring
      (`semantic_tag` splits instead of index arithmetic; NNF numbering is
      injectable). 100.00% regions/functions/lines, 644 tests.

Assessed from the external audit at `043e3c0` (since deleted). All six
findings were source-verified; each is a real defect.

- [x] **ECL numeric comparison loses precision.** (Done.) `numeric_matches`
      and `field_numeric_matches` (`snomed-ecl/src/eval.rs`) parsed both
      sides as `f64`, so `#9007199254740993 = #9007199254740992` held and
      `>` failed. Now an exact digit-wise `compare_decimal` (sign, leading
      and trailing zeros normalized; non-grammar spellings never match).
      spec/10-ecl-refinements.md "Concrete value comparisons" updated.
- [x] **Classifier drops required premises (unsound).** (Done: interned
      opaque atoms on both sides; spec/13 updated.) `normalize.rs`
      drops a `DataHasValue` conjunct on the *left* of an inclusion, so
      `EquivalentClasses(:A ObjectIntersectionOf(:B DataHasValue(...)))`
      yields `B ⊑ A`. Dropping a conclusion is sound (incomplete); dropping
      a premise is not. Replace a left-side `DataHasValue` with an atom
      nothing else derives (interned per attribute + literal), at the top
      level and inside fillers. Tests: the equivalence above does not make
      `B ⊑ A`; `A ⊑ B` still holds; the construct is still reported skipped.
- [x] **NNF nondeterministic for equivalent concepts.** Two equivalent
      concepts are each other's proximal parent, so `groups_for`'s
      `in_progress` guard returns an empty set for whichever is reached
      second and caches it; which one loses inherited attributes depends on
      `HashSet` order (13/30 runs in the audit). (Done: groups are computed
      per equivalence class, cached for every member; the now-unreachable
      in-progress guard is gone; spec/14 rule 3 rewritten. The test repeats
      30 runs and checks both equivalents carry the attribute.)
- [x] **`validate` exits 0 with findings or no content.** (Done: a typed
      `ValidationFailed` carries the report; the binary prints it and exits 1.) `cmd_validate`
      returns `Ok` when issues are found, and an empty directory reports
      "no issues found (0 concepts checked)". Exit non-zero when the report
      is not clean or nothing was loaded; keep the report on stdout.
- [x] **Directory export overwrites colliding outputs.** (Done: refused
      before any write, naming both inputs.) `cmd_export_dir`
      writes `<file_stem>.ndjson`; two inputs with the same stem (e.g. the
      same file in two subdirectories) both count as exported while one
      file survives. Detect a repeated output path and fail (or skip with a
      reason) before writing; the count must equal files written.
- [x] **FHIR `$expand` of the all-refsets form emits unresolved codes.**
      (Done: spec/11 rule 6 covers the bare `refset` form.)
      `ImplicitValueSet::AllRefsets` returns `store.refset_ids()` unfiltered,
      so a refset id with no concept row is emitted with `inactive: true`.
      Extend spec/11 rule 6 to this form and drop non-concepts before
      `total` and paging.

- [x] Raised exact production region, function, and line coverage to 100% and
      raised CI. The pinned-nightly metric excludes test source while running
      all 623 tests and unions only identical source coordinates across LLVM's
      separately compiled unit/integration objects. Raw duplicate-object
      summary: 99.60%/100.00%/99.84%; exact source coverage: 100% throughout.
- [ ] Run the licensed base-plus-extension rehearsal. The tool and procedure
      are ready. Supply extracted directories for the extension and its
      matching base. Record edition identifiers, release dates, load and
      validation time, peak resident memory, and aggregate finding counts.
      The tool now prints platform plus sorted edition/date identities itself.
      A synthetic base/extension smoke run verifies that output and clean
      validation; only the licensed release-scale evidence remains.

### Audit follow-ups (2026-11-25)

Assessed from three external audits (since deleted). The Mistral audit was
generic marketing/roadmap advice, much of it already done or contrary to the
zero-dependency and spec-driven rules (serde, rayon, memmap, wasm, GraphQL/REST,
Discord, video) — none adopted. The two GPT audits were source-verified.

- [x] **FHIR `$expand` can return non-concept codes.** (Done: spec/11 rule 6;
      `refset/` and `ecl/` forms drop non-concepts before total/paging.)
      Original note: `refset/<id>` expansion
      (`snomed-fhir/src/expand.rs`) emits every refset member's
      `referencedComponentId`, so a language refset yields description ids as
      `code`. Fix spec/11 and the adapter together: every returned code in the
      concept-code forms must resolve to a concept in the snapshot, filtered
      before `total` and paging. Keep raw membership in store/ECL. Tests: a
      concept refset, a description-only language refset (zero codes), an
      inactive concept still included when inactive content is requested, and
      ECL still returning raw description membership.
- [x] **MSRV CI job may check with the wrong compiler.** (Done.) `rust-toolchain.toml`
      pins 1.100.0 and overrides `dtolnay/rust-toolchain@1.98` in the `msrv`
      job. Set `RUSTUP_TOOLCHAIN` (sourced from the declared MSRV, as
      `bin/make-ci-minimum-supported-rust-version` does) on the check step and
      print `rustc -Vv` in the same environment.
- [x] **Spec-citation resolver picks the wrong `spec/07`.** (Done.)
      `snomed/tests/spec_citations.rs` resolves a bare number to the shortest
      filename, so `spec/07 rule 3` lands on `07-identifier-file.md`, not
      `07-relationship-file.md` (cycle detection in the store validator). Add
      an explicit mapping for the relationship shorthand (keep the existing
      ECL mapping), keep full-filename citations, and add resolver tests for
      both meanings.
- [x] **`bin/check-docs` fails on three files** (Done: changelog-archive-3, plan-archive-2, tasks-archive-58, arithmetic spec split into index/domain-values/enforcement; check passes.) (40,960-byte budget):
      `CHANGELOG.md` (41,332), `plan.md` (40,989),
      `spec/rust-checked-arithmetic/index.md` (56,763). Archive older
      changelog/plan entries per the existing convention; split the arithmetic
      spec by topic, keeping `index.md` as the stable entry point so links and
      rule ids survive.
- [x] **FHIR `ExpansionContains` has no `inactive` flag.** (Done: spec/11 rule 7.) A host serializing
      it cannot distinguish inactive entries when `active_only` is false. Add
      the field (maps to `ValueSet.expansion.contains.inactive`) with a test.
- [x] **Error text can carry user input.** (Done as documentation in PHI.md;
      a redacting `Display` variant was considered and not done — the
      variants' text deliberately names the failed input, and the enum
      variant already gives hosts a log-safe category.) Original note: `FhirError::MalformedUrlEncoding`
      embeds the whole URL, so `Display` leaks pasted search text into host
      logs. Document in `PHI.md` (log operation + error category + request id
      only) and consider a variant that omits the URL from `Display`.
- [x] **Module-dependency compatibility check.** (Done: spec/08 rule 5,
      `ValidationReport::unsatisfied_module_dependencies`, CLI `validate` and the
      rehearsal tool report it. The edition-URI/manifest binding remains host
      guidance, not code.) Original note: The rehearsal's validation
      stops at cycles/rootless/dangling references; add a check of the Module
      Dependency refset (source module's required target-module version vs.
      the loaded one), with a wrong-base fixture that has a clean hierarchy.
      Document binding a snapshot to an edition URI/manifest in the host
      guidance.
- [x] **Contributor docs for VS Code.** (Done: CONTRIBUTING.md section,
      `.vscode/{extensions,launch,tasks}.json`, `.gitignore` negations so a
      global `.vscode` ignore doesn't hide them. F5 debugging is an editor
      acceptance test not run here.) Original note: Short `CONTRIBUTING.md` subsection
      (open root, run one test via rust-analyzer, debug `snomed-cli sctid
      138875005` with CodeLLDB and `CARGO_PROFILE_DEV_DEBUG=2`), a recommended
      `.vscode/extensions.json`, and optional `tasks.json`/`launch.json` for
      clippy/test/fmt. Check `.vscode` files are not swallowed by a global
      ignore (`git ls-files -- .vscode`). Keep `benches/` and `fuzz/` as
      separate windows; don't set `rust-analyzer.linkedProjects` at the root.
- [x] **Host guidance (docs only):** (Done: `snomed-fhir/README.md` "Host guidance for clinical use".) document search-match display (show the
      matched term, language-fallback, FSN/semantic tag for disambiguation),
      active-only for new entry vs. preserving original codes for history,
      and ECL history-profile / assertion-status caveats for cohort queries.

### Open decisions and remaining gaps

- [ ] Decisions, not tasks — each needs a call before code:
      - **`$expand` inline `valueSet`** (`snomed-fhir`): shape already
        determined — a typed compose model the caller maps its JSON onto
        (spec/11). Needs a decision that the surface is wanted, not a
        design. `context` is permanently out of scope.
      - ~~**A `snomed-fhir` HTTP server crate**~~ — decided 2026-11-26:
        no crate here. The owner chose fhir-rust's `fhir-loco` server,
        which now serves `$lookup`/`$subsumes`/`$expand` by depending on
        the published `snomed` crates (its `SV2.20`). The dependency runs
        one way, so this workspace stays dependency-free.
- [ ] Remaining documented gaps, each awaiting external input or a surface
      decision: `regex:` search terms
      (an engine is a dependency); ECL alternate
      identifiers (the RF2/store substrate is complete, but alias→scheme-SCTID
      policy belongs to the caller);
      `^ [A, B]` field selection (blocked on what a non-id result type
      looks like, since `evaluate` returns `HashSet<SctId>`); the reverse
      flag inside `{ }` comparing unrelated group numbers
      (`spec/10-ecl-refinements.md`'s "Known limitation" — neither
      official ECL source defines what `R` inside an attribute group
      should mean, so this is a documented behavior awaiting a normative
      answer, not a bug to fix unilaterally);
      re-running the Phase 4/7 benchmarks
      against a real International Edition release if one becomes
      available. Dot notation came off this list on 2026-08-23 — it was
      the only entry that was a capability rather than a spelling.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
