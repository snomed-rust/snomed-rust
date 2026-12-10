# Tasks archive 60 — completed work 2026-11-25 .. release 0.59.0

Archived verbatim from `tasks.md` on 2026-12-10 for the 40 KB budget.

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

