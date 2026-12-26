# Changelog

All notable changes to this workspace's published crates are documented in
this file. Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/);
versioning is [Semantic Versioning](https://semver.org/), with the usual
pre-1.0 caveat that a minor bump (`0.x` → `0.(x+1)`) may include breaking
API changes, not just additions.

All crates in this workspace share one version number — they're released
together, in dependency order (`snomed-core` → `snomed-rf2` → `snomed-owl`
→ `snomed-store` → `snomed-classify` → `snomed-ecl` → `snomed-fake` →
`snomed-fhir` → `snomed-cli` → `snomed`; `snomed-fake` follows `snomed-ecl`
because its dev-dependency on it must already be on crates.io), not independently.

## [Unreleased]

## [0.67.1] — 2026-12-26

Maintenance, container packaging, and CI tooling release; no Rust API changes.

### Added

- Rootless Podman `Containerfile` and `.containerignore` building a static musl
  `FROM scratch` OCI image for `snomed` with zero Docker or Google
  dependencies (`spec/containerization-with-podman/`, `docs/containers.md`).
- Container build, hardened run, Trivy coverage/policy scan, SPDX/CycloneDX
  SBOM, SLSA v1.0 provenance, OpenSSH Ed25519 signing/verification, replaceable
  OCI registry publishing (e.g. zot), Linux rootless Podman provisioning, and
  4-step independence test scripts in `bin/` plus `packaging/container/` policy
  files.
- CI `container` and `container-transfer` matrix jobs (`amd64`/`arm64`),
  release OCI artifact builds and attestations, weekly `container-rescan` in
  `audit.yml`, Dependabot `docker` updates for `Containerfile` digests, and
  workflow/pin synchronization checks in `snomed/tests/workflows/mod.rs`.

### Changed

- `snomed-cli`: raised the minimum `clap` constraint from `4.5` to `4.6`
  (already resolved to `4.6.10` in `0.67.0`).
- CI: `test` and `bench` install only the single toolchain pinned in
  `rust-toolchain.toml`; `msrv` pins `RUSTUP_TOOLCHAIN` at job level and
  verifies `rustc` matches `Cargo.toml` `rust-version`.

## [0.67.0] — 2026-12-25

### Added

- `snomed_store::list_all_release_files` lists all RF2 views in a single
  walk. `FakeRelease::write_views` checks and writes a selection of views.
- The Homebrew tap provides bottles for macOS and Linux on ARM and x86-64.

### Fixed

- Normal forms retain restrictions stated both directly and inside a
  role group. Redundancy checks remove duplicate groups before comparing
  them and visit each implication component once.
- Fake release generation checks every requested view recursively before
  writing files.
- Snapshots keep one row per member UUID across refset types. Validation
  reports each UUID reused by multiple types in `conflicting_member_ids`.
- Directory export walks all release views once. It reports skipped files
  on stderr even if none can be exported. File errors identify the
  affected paths.
- ECL requires whitespace or a comment after `AND`, `OR` and `MINUS`.
  Comma conjunctions still need no separator.

## [0.66.1] — 2026-12-24

### Fixed

- ECL accepts an attribute name in parentheses at the start of a constraint:
  `<< 404684003 : (363698007 OR 116676008) = *`. It was a parse error, unless a
  cardinality or `R` came first.

### Changed

- Classification is much faster for long chains of a transitive attribute, such
  as part-of (spec/13 rule 4), and normal forms are faster for concepts with
  many supertypes or attributes. The results are the same.

### Added

- A test that compares ECL answers with an independent, slow evaluator on random
  releases and queries (`snomed-ecl/tests/oracle`).

## [0.66.0] — 2026-12-24

### Changed

- `snomed fake` picks a random seed for each run and prints it, so two runs
  write different releases (spec/15 rule 10). The same options with
  `--seed` and that number write the same bytes again. For the release that
  `snomed fake` used to write by default, pass `--seed 1`. The library's
  `FakeOptions::default()` still has seed 1.
- `classify` is at least twice as fast on `snomed-fake` axioms, and more for
  deep hierarchies; `necessary_normal_form` gains with it. Results are
  unchanged.

## [0.65.2] — 2026-12-24

### Fixed

- `classify` and `necessary_normal_form` no longer take time cubic in the
  number of concepts when most are defined through one attribute type
  (spec/13 rule 3): 800 such concepts take 0.5 s instead of 14 s. Results are
  unchanged.

## [0.65.1] — 2026-12-24

### Changed

- The library crates and the command line no longer index or slice in a way
  that could panic, except where the bound is proven next to the code. Clippy
  now denies it, with every lint in `spec/rust-checked-arithmetic` (RCA-ENF-1).

## [0.65.0] — 2026-12-23

### Added

- `ReleaseFileName::refset_kind` and `RefsetKind` name the reference set type
  a file holds (spec/08). `Rf2Record::HEADER_VARIANTS` lists other headers a
  record type accepts.
- `NecessaryNormalFormReport::incomplete` names the concepts whose form omits a
  concrete value or an unmodeled attribute (spec/14 rule 8). `snomed nnf` marks
  them.
- Every crate carries its MIT and Apache license files. Release archives carry
  every license text, the licenses of the external crates in the binary, and a
  signed build provenance attestation (`spec/release-binaries`).
- Prebuilt `snomed` binaries for Windows, on x86-64 and ARM, and a script that
  writes their winget manifests (`packaging/winget/`). The install directions
  cover Homebrew, winget, and cargo.
- `snomed_cli::run_with_notes` and `run_binary`; the command line's promises are
  in `spec/16-cli.md`.

### Changed

- **Breaking:** `NecessaryNormalFormReport` has the new public field
  `incomplete`, so code that builds one must set it.
- **Breaking:** `$lookup` returns `FhirError::IncompleteNormalForm` for
  `normalForm` and `normalFormTerse` of such a concept. Two drugs that differ
  only in strength used to get the same expression.
- **Breaking:** `snomed` commands with nothing to answer from now exit 1: no
  release files, no concepts, no readable OWL axiom, or an unknown concept for
  `lookup`. They used to print an empty answer and exit 0.
- **Breaking:** `EclError::UnexpectedKeyword` has the new field `expected`, and
  its message says what fits at that position instead of always "AND, OR,
  MINUS, or R".
- **Breaking:** `snomed fake` and `FakeRelease::write_view` refuse a directory
  that already holds another release's files (spec/15 rule 7).
- `snomed` prints elapsed time, and (except for `load`) the loaded and skipped
  files, on standard error, so standard output is the same on every run.
  `lookup` and `ecl` used to say nothing about skipped files.
- **Speed:** three costs that grew with the square of the input are now linear:
  classifying many definitions under one parent (16,000: 4.3 s to 0.09 s),
  `!!>` and `!!<` over large sets (16,000: 27 s to 0.007 s), and removing repeated skipped constructs.
- **Store:** member rows are kept without spare capacity. Peak memory for 3
  million simple refset members fell from 1,350 to 914 MB in a snapshot, and
  from 994 to 558 MB in a history.

### Fixed

- **Reader:** after a read failure, such as a lost network drive, `Rf2Reader`
  returns one error and ends. A caller that skipped errors never finished.
- **Reader:** integer columns no longer accept a leading `+`.
- **ECL:** cardinality bounds with a leading zero (`[01..2]`) are rejected, and
  long-form operators such as `descendantOf` are reported as not implemented.
- **FHIR:** an empty `$expand` filter means no filter.
- **Fake releases:** with few concepts and many versions, some relationships
  differed from the normal form of the axioms (spec/15 rule 4).
- **Necessary normal form:** attribute concepts get IS-A parents from
  `SubObjectPropertyOf` and `SubDataPropertyOf`, as in the official
  specification (spec/14 rule 9). They were missing.
- **History:** a row given twice, for example by two packages that both carry
  the International rows, is one version (spec/09 history rule 6).
- **CLI:** `validate` lists release files it did not read, `export` errors name
  the file, and a closed pipe (`snomed ecl … | head`) no longer panics.
- **Loading and export:** reference set files whose summary carries an edition
  tag, such as `LanguageUKPC`, are recognized. They were skipped, so whole
  reference sets went missing.
- **Loading and export:** the Identifier column order of older releases, and
  `languageCode` for `languageDialectCode` in annotation files, are accepted.
  Either one aborted the load.
- **Necessary normal form:** attributes that form a cycle, such as two
  structures that are each part of the other, no longer remove each other
  through a property chain (spec/14 rule 6).

## [0.64.1] — 2026-12-23

### Security

- **ECL:** a query of a few KB could overflow the stack and abort the process,
  because parentheses reset the depth of dotted and `{{ }}` chains. Such a
  query is now `EclError::MaxNestingDepthExceeded`. The 100-level limit counts
  every chain link, across parentheses (spec/10 rule 19). Evaluation also uses
  much less stack per level.
- **Classification:** time and memory were quadratic in the number of concepts
  stating the same attribute value. Identical nested expressions now share one
  internal name (spec/13 rule 2). Results are unchanged.
- **Necessary normal form:** an IS-A chain thousands of levels deep could
  overflow the stack. Group inheritance no longer uses the call stack for depth
  (spec/14 rule 3).

### Packaging

- Release tags publish prebuilt `snomed` binaries on GitHub (macOS and static
  Linux, ARM and x86-64), and the Homebrew formula installs them instead of
  building from source.

## [0.64.0] — 2026-12-22

### Facade features

- `snomed` has one feature per
  wrapped crate. All library crates are on by
  default, so existing users see no change; the new `cli` feature (off by
  default) re-exports `snomed-cli` as `snomed::cli`, and `full` enables
  everything.

### Packaging

- A Homebrew formula (`brew install snomed-rust/tap/snomed`) and a Debian
  package build script (`packaging/`).

### Changed

- **Breaking:** the `snomed-random` crate is renamed `snomed-fake`, and
  `snomed random` is renamed `snomed fake`. `RandomOptions`, `RandomRelease`,
  and `RandomError` are now `FakeOptions`, `FakeRelease`, and `FakeError`;
  `snomed::random` is now `snomed::fake`; and `spec/15-random.md` is now
  `spec/15-fake.md`. No alias is kept. `snomed-random` 0.63.0 stays on
  crates.io and receives no further releases.
- `snomed` accepts a repeated flag again (the last one wins), as it did before
  0.63.0. Unlike before 0.63.0, a path that starts with `-` needs `--` first.

### Added

- `snomed fake --releases N` and `FakeOptions::releases`: later release
  versions that inactivate and change rows, written as Full, Snapshot, and
  Delta views (`FakeRelease::files_of`, `write_view`, `superseded`; spec/15
  rule 9). One release, the default, generates the same rows as before.
- `fake_generate` fuzz target.

### Fixed

- A low `first_item` duplicated the root or a metadata concept in a generated
  release; it is now `FakeError::ReservedId`.
- A date built with `EffectiveTime::new_unchecked` produced a release that
  could not be loaded; it is now `FakeError::InvalidDate`.

## [0.63.0] — 2026-12-21

New crate `snomed-random` and a `snomed random` subcommand; the CLI moves
to clap and its binary is renamed `snomed`.

**Breaking (CLI).** The installed binary is now named `snomed` (was
`snomed-cli`), and argument errors are clap's messages
(`unexpected argument 'x' found`, `Usage: snomed load <RELEASE_DIR>`)
instead of the hand-rolled `usage: …` / `unknown option` texts.
`snomed-cli` now has one external dependency, `clap`.

### Added
- `snomed-random` (new crate): seeded, deterministic, fictional releases
  (`generate`, `RandomOptions`, `RandomRelease`, `RandomRelease::files`,
  `RandomRelease::write_snapshot`, `ReleaseFile`, `Rng`, `RandomError`).
  A release holds the root, 13 metadata concepts, top-level hierarchies, a
  random hierarchy, attribute types, simple refsets, an FSN and a synonym per
  concept, one OWL axiom per concept, and inferred relationships computed as
  the necessary normal form of those axioms. It loads, validates, and
  classifies cleanly (`spec/15-random.md`, rules 1-8). Examples
  `random_release` and `random_ecl`.
- `snomed random <OUTPUT_DIR>` subcommand (`--seed`, `--concepts`,
  `--top-level`, `--attribute-types`, `--refsets`, `--attribute-percent`,
  `--defined-percent`, `--first-item`, `--effective-time`).
- `snomed --version`, `snomed help <SUBCOMMAND>`, and per-subcommand
  `--help` with defaults.
- `snomed_cli::UsageError` (`#[non_exhaustive]`), the error `run` returns
  for a rejected command line.
- `snomed` facade: `snomed::random` re-exports `snomed_random`.
- `snomed-cli` example `in_process`.
- `spec/15-random.md`; `agents/random-engineer.md`.

### Changed
- `snomed-cli`: argument parsing moved from hand-rolled code to clap's
  builder API (default features off; `std`, `help`, `usage`,
  `error-context`, `string`). The binary target is `snomed`. Exit status
  stays 1 for every error.
- `snomed/tests/crypto_inventory`: now requires every library crate's
  manifest to name no external package, allows exactly `clap` in
  `snomed-cli`'s, and checks every external package in `Cargo.lock`
  against `docs/cryptography.md`.
- `spec/rust-api-stability.md`: added `RandomError`, `UsageError`,
  `RandomRelease`, and `ReleaseFile` to the membership tables.

## [0.62.1] — 2026-12-20

Maintenance and tooling release; no Rust API changes.

### Added
- `.config/nextest.toml`: added `[profile.smoke]` (`fail-fast = true`, `retries = 0`, `slow-timeout = { period = "60s", terminate-after = 10 }`, `status-level = "fail"`, `final-status-level = "fail"`), keeping `retries = 0` in `[profile.default]` and `[profile.ci]`.
- `bin/ci-changes`: classifies changed files (`--stdin`, `--base REF`, or working tree and untracked files; `--format=env|human`) and computes the reverse-dependent workspace crate closure via `cargo metadata --no-deps --format-version=1`, skipping Cargo completely when only docs or website files change.
- `bin/ci-local`: cheap-first, fail-fast local CI runner (`--smoke`, `--changed [BASE]`, `--fast`, `--full`, `--list`, `--keep-going`, `CARGO_NEXTEST=0`, and clean-room `kache`/runner sanitization unless `CI_KEEP_CACHE=1`).
- `bin/test-ci-local`: test suite for `bin/ci-changes`, `bin/ci-local --list`, docs-only zero-Cargo skipping, clean-room runner sanitization, and isolated four-mirror `.githooks/pre-push` stamp deduplication.
- `.githooks/pre-push` and `bin/install-hooks`: installs repository git hooks and deduplicates four-mirror pushes via `$(git rev-parse --git-dir)/ci-local-pre-push.stamp` (`CI_PRE_PUSH_MODE`, `CI_PRE_PUSH_NO_CACHE=1`, and `CI_PRE_PUSH_DRY_RUN=1`).
- `Makefile`: added `.PHONY` targets `smoke`, `test-changed`, `ci-fast`, `test-ci-local`, and `install-hooks`.
- `spec/tests/optimizations/index.md` (and `README.md` symlink): specification, measured timings, and deferred CI matrix, linked from `spec/README.md`, `llms.txt`, `llms.json`, `snomed-rust.github.io/static/llms.txt`, `snomed-rust.github.io/static/llms.json`, and `AGENTS.md`.
- `snomed-rust.github.io`: added `SoftwareSourceCode` and `FAQPage` Schema.org JSON-LD markup (`src/lib/schema.ts`), a matching visible FAQ section, a header FAQ navigation link, and generated workspace metadata (`src/lib/generated/workspace.json`).

### Changed
- `snomed-rust.github.io`: upgraded `packageManager` to `pnpm@12.30.1` and refreshed `@lilydesignsystem/*`, `@sveltejs/kit`, `svelte`, `svelte-check`, and `vite` (kept `typescript` at `^6.0.3` pending non-experimental TS 7 support in `svelte-check`).
- Documentation: harmonized project-policy counts and local CI commands across `README.md`, `index.md`, `CLAUDE.md`, `skills/snomed-rust-maintainer-skill/SKILL.md`, and `plan.md` (archived the 2026-09-03..2026-11-19 `memberFieldFilter` narrative verbatim to `docs/plan-archive-3.md` to stay under the 40 KB budget).

## [0.62.0] — 2026-12-15

**Behavior changes.** `necessary_normal_form` now emits modeled attributes entailed by general concept inclusions (`spec/14` rule 7), and ECL `dialect` / `dialectId` / `acceptabilitySet` filters reject adjacent entries with no separator as well as mixed token-and-concept acceptability sets.

### Changed
- `snomed-classify`: `necessary_normal_form` now emits modeled attributes (ungrouped and `609096000 |Role group|` groups) entailed by general concept inclusions (`SubClassOf` with a compound premise, and `EquivalentClasses` with no named concept operand) for every concept classified under the premise, including into Pass 1 property-chain reachability graphs (`spec/14` rule 7). `SkippedConstruct::GeneralInclusionAttribute` now reports only unmodeled existential filler shapes on compound premises.
- `snomed-ecl`: `dialect` / `dialectId` acceptability sets (`acceptabilitySet`) require either acceptability tokens (`preferred`, `acceptable`) or acceptability concept references, rejecting mixed sets (`spec/10`).
- `snomed-core`: `MemberId::fmt` writes masked hexadecimal fields directly without allocating an intermediate `String` or slicing (`spec/08` rule 1).

### Fixed
- `snomed-ecl`: required whitespace or a block comment (`mws`) between consecutive entries in `dialectIdSet`, `dialectAliasSet`, and concept-reference `acceptabilitySet` filters (`spec/10`).
- `snomed-owl`: `parse` preserves `OwlError::MaxNestingDepthExceeded` ahead of any lexical or SCTID error reached further in the input (`spec/12` rule 5).

## [0.61.0] — 2026-12-15

### Added
- ECL accepts numeric `active` values, description `id` filters, and empty time literals for unassigned dates. RF2 dates remain mandatory.
- `snomed_core::constants::REFSET_DESCRIPTOR` identifies the reference set descriptor.

### Changed
- **Breaking** for exhaustive matches on `DescriptionFilterKind`. Handle the new `Id` variant. `EffectiveTimeFilter::values` omits unassigned dates and can now be empty.
- FHIR `?fhir_vs=refset` includes refset concepts with an active order-zero descriptor even when they have no active members. Expanding one refset still returns only active memberships.

### Fixed
- ECL rejects adjacent quoted dates and concrete strings in sets. Separate them with whitespace or a block comment.

## [0.60.0] — 2026-12-10

**Behavior changes.** `snomed-cli export` now refuses some directory
exports it used to perform (shared publication paths, outputs linked to
any release view), ECL typed term sets reject adjacent strings with no
separator, and `validate` reports dependencies it cannot verify separately
from unsatisfied ones.

### Added
- Module-version verification for `SnapshotStore::validate_with_module_versions`, `SnapshotStoreBuilder::add_module_version` / `add_module_versions`, `SnapshotStore::module_version`, `ValidationReport::unverified_module_dependencies`, and `snomed-cli validate --module-version MODULE=DATE`.
- `constants::OWL_AXIOM_REFSET` (`733073007`) and `constants::OWL_ONTOLOGY_REFSET` (`762103008`) constants in `snomed-core`.

### Changed
- `snomed-cli export` directory export now protects input files across all release views (`Full`, `Snapshot`, and `Delta`) and rejects colliding resolved publication paths (including dangling symlink targets) before writing.
- `snomed-cli classify` and `snomed-cli nnf` skip OWL Ontology refset (`762103008`) header rows instead of attempting to parse them as OWL axiom expressions.
- Updated `spec/14-necessary-normal-form.md` redundancy overview and `agents/fhir-engineer.md` percent-decoding documentation to match implementation behavior.

### Fixed
- Retained a representative group when role groups mutually imply one another through cyclic property chains during necessary normal form reduction in `snomed-classify`.
- Required at least one whitespace character or comment between consecutive terms in typed ECL search-term sets (`snomed-ecl`).
- Excluded generated `fuzz/corpus/` and `fuzz/artifacts/` directories from the spec-citation walker and gated CI post-build cache cleans on cache misses with matching toolchains.

## [0.59.0] — 2026-12-05

**Behavior changes, some breaking.** ECL `!=` returns different results, some
queries that were accepted are now rejected, and several sequences now come
back in a fixed order.

### Changed

- **Breaking: ECL attribute `!=` now follows official ECL.** It tests each row,
  and cardinality counts the rows that pass. Before, it negated the whole check.
  `a != V` now means "some value of `a` is outside `V`"; it used to mean "no
  value of `a` is in `V`". **To keep the old result, write `[0..0] a = V`.**
  `[0..0] a != V` now means "every value of `a`, if any, is in `V`". This
  applies to concept, number, and string comparisons, with `R` and inside
  `{ }`. No error is raised, so review saved queries that use `!=`.
- ECL: the `text` of a `wild:` `SearchTerm` now keeps its escapes.
- Store: `concepts`, `active_concepts`, `refset_ids`, `refset_members`,
  `member_refset_ids`, and `all_member_concepts` now ascend by id. Their order
  used to change from run to run.
- Tooling: `make test-coverage` uses `cargo-llvm-cov` instead of
  `cargo-tarpaulin`.
- Tooling: the exact coverage gate fails when the report has no branch records.

### Added

- `SkippedConstruct::GeneralInclusionAttribute` and
  `SkippedConstruct::EmptyIntersection`.
- `Rf2Error::LineTooLong`.
- An inventory of cryptography use (`docs/cryptography.md`).

### Fixed

- OWL: an unsupported construct is named (`UnknownKeyword`) even when its
  operands would not tokenize, instead of `UnexpectedChar`.
- CLI: `export` to a link whose target does not exist creates the target and
  keeps the link, instead of replacing the link.
- Classification: a hand-built empty `ObjectIntersectionOf` is reported instead
  of being silently ignored.
- ECL: on a partial release, `< id` and `< (id)` now agree, as do `< *` and
  `< (*)`. **Results change** there: a hierarchy operator on a concept with
  no row matches nothing.
- Necessary normal form: an attribute concluded from a compound premise is
  now reported as skipped (new `SkippedConstruct::GeneralInclusionAttribute`).
  The attribute is still missing from the forms.
- Necessary normal form: equivalent fillers no longer give axiom-order-dependent
  relationship rows. **Some destination ids change**: the smallest wins a tie.
- `Rf2Reader` refuses a line over 16 MiB (new `Rf2Error::LineTooLong`)
  instead of reading it whole into memory.
- ECL: `} }`, `^ R`, and a backslash that escapes nothing are now errors, as
  in the official grammar. **Previously accepted queries can be rejected.**
- FHIR: a foreign `$expand` URL without a query reports `UnsupportedSystem`.
- ECL: `\*` in a string now means a literal asterisk. Before, the backslash
  was kept and, in `wild:`, the asterisk stayed a wildcard.
- ECL: a number with a leading zero (`#007`) is now an error.
- ECL: a space or comment inside a numeric value (`#1 . 25`, `# 1`) is now an
  error. **Previously accepted queries can be rejected.**
- Loading and directory export: a symbolic link that would be skipped can no
  longer hide the release file it points to.
- `snomed-cli export` refuses an output that is one of its inputs. Before,
  it replaced the RF2 source with NDJSON and reported success.
- `snomed-cli export` replaces an output file only once all of it is
  written. Before, a later error left a valid-looking partial file in place
  of the old one.

## [0.58.0] — 2026-12-03

**Behavior changes, some breaking.** Fixes from a source-verified audit:
several inputs that were accepted before are now rejected, and some query
and classification results change because the old ones were wrong.

**0.57.0 reached crates.io only for `snomed-core`.** The other eight
crates went from 0.56.1 straight to this release, so their users also pick
up 0.57.0's MSRV change below.

### Changed

- Tooling: integration tests are one binary per crate (`tests/main.rs`); `rust-toolchain.toml`
  pins Rust 1.100.1; `make test-coverage` and `make test-benchmarks` are new.
- License: `CC-BY-NC-SA-4.0` is replaced by `CC-BY-SA-4.0` in the license expression (`LICENSES/cc-by-sa-4.0/`);
  the other six licenses are unchanged.
- `snomed-ecl`: an attribute cardinality whose minimum exceeds its maximum (`[3..1]`) is rejected
  with the new `EclError::InvalidCardinality` (positioned at the `[`) instead of parsing to an
  unsatisfiable constraint (RCA-IN-2).
- `snomed-fhir`: `expand` rejects an `offset + count` that overflows `usize` with the new
  `FhirError::InvalidPaging` instead of cutting the page at the total, and rejects an `offset`
  greater than the total with `InvalidPaging` instead of clamping it (an `offset` equal to the
  total is an empty last page).
- The synthetic-release and synthetic-ontology benchmark examples fail on a malformed
  `SNOMED_BENCH_CONCEPTS`/`N` instead of using the default (and reject `0`).
- `snomed-core`: `EffectiveTime::parse` rejects impossible calendar dates (per-month day bounds and
  Gregorian leap years); `ConcreteValue::parse` requires digits on both sides of `.` in decimal
  literals, matching `snomed-ecl`'s exact decimal comparator.
- `snomed-rf2`: `ReleaseFileName::parse` rejects empty content types, country namespaces, and
  language subtags (`FileNameError::EmptyElement`). Direct calls to `Rf2Record::parse_fields` now
  return `FieldError` on wrong slice lengths instead of panicking or dropping trailing columns.
- `snomed-owl`: `parse` caps class-expression nesting at 100 levels (`OwlError::MaxNestingDepthExceeded`,
  spec/12 rule 5) and reports `UnknownKeyword` before missing `(`.
- `snomed-store`: added `SnapshotStore::member_refset_ids()` for inactive-inclusive wildcard member
  queries; `SnapshotStoreBuilder::build` consumes typed refset maps by value to cut peak build memory.

### Fixed

- `snomed-classify`: `classify` no longer drops a `DataHasValue` from a premise, which entailed
  subsumptions the axioms do not (`A ≡ B ⊓ DataHasValue(..)` made every `B` an `A`). Each
  distinct restriction is now an opaque atom on both sides (spec/13).
- `snomed-classify`: `necessary_normal_form` excludes equivalent concepts from `proximal_parents`
  so equivalent concepts stay attached to strict parents and inherit parent attributes (spec/14 rule
  3); reduces intra-group attribute redundancy and duplicates; fixes Rule 2 property-chain
  soundness (ungrouped `NodeGraphs` edges only, no zero-hop over-elimination, multi-hop restricted
  to right-recursive chains or transitive properties; spec/14 rule 6); keeps Pass 1 cache frozen
  and visits affected concepts deterministically in Pass 2; preserves object attributes in mixed
  `DataHasValue` role groups.
- `snomed-store`: language refset acceptability resolution now compares `effectiveTime` before
  member UUID (spec/09 rule 2); `HistoryStoreBuilder::build` tie-breaks equal-`effectiveTime`
  refset members by full `Ord` across all 18 refset types (spec/09 rules 3 and 5); release loaders
  and `list_release_files` report broken symlinks, deduplicate directory/file symlink aliases
  deterministically, check concrete-value sources in `validate()`, and align `is_ancestor_of` with
  `ancestors` on cycles.
- `snomed-ecl`: numeric concrete-value and numeric `memberFieldFilter` comparisons are exact
  decimal comparisons, not `f64` (`#9007199254740993` no longer equals `#9007199254740992`);
  `effectiveTime != (d1 d2)` excludes every listed date instead of evaluating as a tautology;
  `wild:` backtracks properly on terms containing literal `*`; iterative `.` and `{{ ... }}` chains
  enforce `MAX_NESTING_DEPTH` (spec/10 rule 19); parenthesized attribute values accept trailing
  filters and refinements; `HISTORY (* ...)` accepts compound expressions starting with `*`;
  `(^ R) {{ M ... }}` is rejected per spec/10 rule 18; `^ * {{ M active = false }}` reaches
  inactive-only refsets; `Top`/`Bottom` use early-exit BFS and `HISTORY` filters to active refsets.
- `snomed-fhir`: `$expand` resolves concept candidates before paging across every form and both
  `$lookup` and `$expand` limit designations to active FSNs/synonyms (spec/11 rule 6); `$lookup`
  `definition` and FSN display fallback prefer the requested `language_refset` in multilingual
  releases.
- `snomed-cli`: `validate` exits 1, still printing the report to stdout, when it finds issues or
  loads no concepts (new `ValidationFailed` error); pre-validates ECL/concept-ID/non-UTF-8
  arguments before loading; directory `export` supports leading `--full`, rejects unknown flags,
  checks case-insensitive output-name collisions on exportable files only.

## [0.57.0] — 2026-11-17

**Breaking: MSRV raised from 1.96 to 1.98** (current stable 1.100 minus two).
No API changes. Verified with `cargo +1.98 check` and `cargo +1.98 test`
across the workspace; CI's `msrv` job and the docs follow.

## [0.56.1] — 2026-10-16

Maintenance release; no API changes. Dependencies refreshed, and the
project site moved to SvelteKit 3.1 (clearing the `devalue` and
`source-map-js` Dependabot alerts).

## [0.56.0] — 2026-09-13

**New ECL capability, additive.** `{{ M ... }}`'s `value` column
extends to `MemberAnnotationRefsetMember`'s own column of that name —
a distinct row from `ComponentAnnotationRefsetMember`'s, sharing only
the RF2 field name, after both `^` and `^R`. No new `MemberFilterKind`
variant, and not even a new row-set check: `languageDialectCode`'s
own earlier extension (0.52.0) had already added the
`member_annotation_member_rows` block this column's `TypedFields`
entry simply joins. Completes `MemberAnnotationRefsetMember`'s
column coverage but for `referencedMemberId`. A minor bump: new
public API surface (a new row source dispatched to), no removals or
signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M value = "a free-text note" }}` now also matches
  `MemberAnnotation` member rows' own `value` column, not just
  `ComponentAnnotation`'s — a distinct row sharing only the RF2 field
  name. No new `MemberFilterKind` variant (the existing `Value`
  dispatches to both row sets now), and not even a new row-set check:
  `languageDialectCode`'s own earlier extension had already added the
  `member_annotation_member_rows` block this column's `TypedFields`
  entry simply joins. Completes `MemberAnnotationRefsetMember`'s
  column coverage but for `referencedMemberId`.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.55.0] — 2026-09-13

**New ECL capability, additive.** `{{ M ... }}`'s `typeId` column
extends to `MemberAnnotationRefsetMember`'s own column of that name —
a distinct row from `ComponentAnnotationRefsetMember`'s, sharing only
the RF2 field name, after both `^` and `^R`. No new `MemberFilterKind`
variant, and not even a new row-set check: `languageDialectCode`'s
own earlier extension (0.52.0) had already added the
`member_annotation_member_rows` block this column's `TypedFields`
entry simply joins. A minor bump: new public API surface (a new row
source dispatched to), no removals or signature changes to anything
existing.

### Added

- `snomed-ecl`: `{{ M typeId = 1295447006 }}` now also matches
  `MemberAnnotation` member rows' own `typeId` column, not just
  `ComponentAnnotation`'s — a distinct row sharing only the RF2 field
  name. No new `MemberFilterKind` variant (the existing `TypeId`
  dispatches to both row sets now), and this time not even a new
  row-set check: `languageDialectCode`'s own earlier extension to
  `MemberAnnotationRefsetMember` already added the
  `member_annotation_member_rows` block this column's `TypedFields`
  entry simply joins.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.54.0] — 2026-09-12

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-seventh and final `ComponentAnnotationRefsetMember`
column, `value` — the free-text annotation itself, string-search
shape, after both `^` and `^R`. No new row-set check, sharing a row
with `languageDialectCode`/`typeId`. Completes
`ComponentAnnotationRefsetMember`'s column coverage — the seventh
refset type outside the two map types to reach it. A minor bump: new
public API, no removals or signature changes to anything existing.

### Added

- `snomed-ecl`: `{{ M value = "a free-text note" }}` restricts to
  `ComponentAnnotation` member rows whose own `value` column matches —
  the same `match:`/`wild:`/`exact:` search-term grammar
  `mapTarget`/`languageDialectCode` use (reusing `TermFilter`'s exact
  shape and `term_matches`). Works after both `^` and `^R`, and
  conjoins with `languageDialectCode`/`typeId` and the other
  shared-column kinds on the same member row — all three of
  `ComponentAnnotationRefsetMember`'s columns now share one row, no
  new row-set check. `memberFieldFilter`'s thirty-seventh column, and
  `ComponentAnnotationRefsetMember`'s third and last — completing that
  type's column coverage, the seventh refset type outside the two map
  types to reach it.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.53.0] — 2026-09-12

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-sixth column, `typeId` —
`ComponentAnnotationRefsetMember`'s second column, the
concept-reference shape, after both `^` and `^R`. No new row-set
check, sharing a row with `languageDialectCode`. `typeId` already
lexes as a dedicated `TokenKind::TypeIdKeyword` (from `{{ D typeId =
... }}`), not a plain `Word`, so this is the first `memberFieldFilter`
parser arm matching a dedicated token kind directly. Also fixes a
dispatch bug this increment surfaced: a new `MemberFilterKind` variant
must be added to `member_row_matches`'s internal dispatch list or it
silently never matches — caught by this column's own tests before
release. A minor bump: new public API, no removals or signature
changes to anything existing.

### Added

- `snomed-ecl`: `{{ M typeId = 1295447006 }}` restricts to
  `ComponentAnnotation` member rows whose own `typeId` column matches
  — the concept-reference shape, reusing `ModuleFilter` as
  `correlationId`/`domainId` do. `typeId` already lexes as a
  dedicated `TokenKind::TypeIdKeyword` (from `{{ D typeId = ... }}`),
  not a plain `Word`, so this filter's parser arm matches that token
  kind directly. Works after both `^` and `^R`, and conjoins with
  `languageDialectCode` and the other shared-column kinds on the same
  member row — both columns live on the same
  `ComponentAnnotationRefsetMember` row, so a block naming both is
  satisfied by that one row. `memberFieldFilter`'s thirty-sixth
  column; no new row-set check. Adding this variant surfaced a real
  dispatch gap: `member_row_matches`'s `matches!` list, which decides
  whether a block routes to the typed row sets at all, must list
  every `MemberFilterKind` variant — this one was initially missing
  from it, so the filter silently never matched anything until this
  column's own eval tests caught it before release.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.52.0] — 2026-09-12

**New ECL capability, additive.** `{{ M ... }}`'s
`memberFieldFilter`'s `languageDialectCode` column extends to
`MemberAnnotationRefsetMember`'s own column of that name — a distinct
row from `ComponentAnnotationRefsetMember`'s, sharing only the RF2
field name, after both `^` and `^R`. No new `MemberFilterKind`
variant, just a new row-set check
(`SnapshotStore::member_annotation_member_rows`, already present in
the store), the same "reuse the variant, add the row-set check" shape
`ruleStrengthId`/`contentTypeId` had extending to
`MrcmAttributeRangeRefsetMember`. A minor bump: new public API
surface (a new row-set dispatched to), no removals or signature
changes to anything existing.

### Added

- `snomed-ecl`: `{{ M languageDialectCode = "en-GB" }}` now also
  matches `MemberAnnotation` member rows' own `languageDialectCode`
  column, not just `ComponentAnnotation`'s — a distinct row sharing
  only the RF2 field name. No new `MemberFilterKind` variant (the
  existing `LanguageDialectCode` dispatches to both row sets now),
  just a new row-set check
  (`SnapshotStore::member_annotation_member_rows`, already present in
  the store) — the same "reuse the variant, add the row-set check"
  shape `ruleStrengthId`/`contentTypeId` had extending to
  `MrcmAttributeRangeRefsetMember`. A fourteenth refset type outside
  the two map types.

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

## [0.51.0] — 2026-09-11

**New ECL capability, additive.** `{{ M ... }}`'s `memberFieldFilter`
gains its thirty-fifth column, `languageDialectCode` —
`ComponentAnnotationRefsetMember`'s first column, a thirteenth refset
type outside the two map types, after both `^` and `^R`. Still the
string-search shape, reusing `TermFilter`/`term_matches` verbatim;
needed a genuinely new `MemberFilterKind` variant (no implemented
column shares this RF2 field name) and a genuinely new row-set check
(`SnapshotStore::component_annotation_member_rows`, already present in
the store), since it's that type's first filterable column. A minor
bump: new public API, no removals or signature changes to anything
existing.

### Added

- `snomed-ecl`: `{{ M languageDialectCode = "en-GB" }}` restricts to
  `ComponentAnnotation` member rows whose own `languageDialectCode`
  column matches — the same `match:`/`wild:`/`exact:` search-term
  grammar `mapTarget`/`rangeConstraint`/`attributeRule` use (reusing
  `TermFilter`'s exact shape and `term_matches`). Works after both `^`
  and `^R`, and conjoins with `moduleId` and the other shared-column
  kinds on the same member row. `memberFieldFilter`'s thirty-fifth
  column, and `ComponentAnnotationRefsetMember`'s first — a thirteenth
  refset type outside `SimpleMap`/`ExtendedMap`, needing a genuinely
  new `MemberFilterKind` variant (no implemented column shares this
  RF2 field name) and a genuinely new fifteenth typed row-set check
  (`SnapshotStore::component_annotation_member_rows`, already present
  in the store from the sixteen-type retention decision). Not yet
  extended to `MemberAnnotationRefsetMember`'s own
  `languageDialectCode` column (a distinct row sharing only the RF2
  field name — the same open extension `ruleStrengthId`/`contentTypeId`
  had before reaching `MrcmAttributeRangeRefsetMember`).

### Notes for consumers

- No public API removed or changed signature; existing code compiles
  unmodified against this release.

Entries for 0.50.0 and earlier live in
[`docs/changelog-archive-5.md`](docs/changelog-archive-5.md) (0.47.0–0.50.0),
[`docs/changelog-archive-4.md`](docs/changelog-archive-4.md) (0.39.0–0.46.0),
[`docs/changelog-archive-3.md`](docs/changelog-archive-3.md) (0.36.0–0.38.0),
[`docs/changelog-archive.md`](docs/changelog-archive.md) (0.11.1–0.35.0) and
[`docs/changelog-archive-2.md`](docs/changelog-archive-2.md) (0.11.0 and
earlier) — moved there verbatim to keep this file inside the repository's 40 KB per-document
budget (rule 1 of `spec/docs-budget-and-links/index.md`).

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
