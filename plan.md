# Plan — `snomed` Rust workspace

Goal: a local-first, zero-dependency-core Rust toolkit for SNOMED CT — parse
RF2 release files, validate identifiers, build queryable snapshots, and grow
toward ECL querying and FHIR terminology-server building blocks. Positioned
alongside the ecosystem's "local toolchain" tier (like the `sct` toolchain),
not the enterprise-server tier (Snow Owl).

Method: **specification-driven development.** Each behavior is written down in
`spec/*.md` (distilled from the official SNOMED CT Release File Specification,
<https://docs.snomed.org/snomed-ct-specifications/snomed-ct-release-file-specification>)
before it is implemented; code cites the spec file it implements; tests encode
the spec's normative rules. Day-to-day execution items live in `tasks.md`.

## Review follow-up (2026-12-28)

Use `snomed-fake` in a separate release-loading benchmark to measure
Snapshot, Full and Delta updates against the same generated history.
Keep the seeded query and classifier fixtures stable. They exercise
specific matches and a property chain that the generator does not supply.

Preserve the Pages repository's history on every site export. The current
subtree already matches the deployed tree. Use a fast-forward push for
site changes and the existing manual deploy workflow for changes only
to the workspace manifests used to generate the site.

Keep the weekly Fedora proposal in a read-only audit job. Attach the
verified two-platform digest change as a patch for maintainer review.
Check the APT package bytes against the rebuilt archive before installation
and retain one prior generation of indexes for updates in progress.

Keep `rootless_concepts` limited to missing IS-A edges. Report children
whose direct parents are all known and inactive separately (spec/07 rule 2).
A missing destination still belongs to the relationship check. This uses
the existing parent index and leaves traversal unchanged.

## Website tooling (2026-12-27)

TypeScript 7 needs `@sveltejs/ts-content-mapper` in the website's development
dependencies and tsconfig so type checking includes Svelte components.
This tool runs during site checks only.

## Debian APT repository (2026-12-27)

Publish signed Debian and Ubuntu `.deb` packages (`amd64` and `arm64`) in
`snomed-rust/apt` at <https://snomed-rust.github.io/apt>
(`spec/release-binaries/index.md` rule 10). `packaging/debian/write-apt-repo` uses the
Python 3 standard library only (zero new Cargo or Python dependencies): it
verifies the static musl Linux release archives against `SHA256SUMS`, checks
their 64-bit static ELF headers (no `PT_INTERP`), builds deterministic `.deb`
packages and SHA-256 and SHA-512 by-hash indexes, signs `InRelease` and `Release.gpg`
locally with OpenPGP Ed25519 key `82BF111F447042D14B08AF68D2724C1A0E3153FD`
(kept off hosted runners, SHA-256), and verifies both signatures with
`gpgv` against `packaging/debian/snomed-rust-archive-keyring.asc`.
`packaging/debian/build-deb` stays available for local `+dev` builds.

## `cargo-dist` configuration (2026-12-27)

Configure `cargo-dist` `0.33.1` in `dist-workspace.toml` and `[profile.dist]`
(`inherits = "release"`, `lto = "thin"`, keeping `overflow-checks = true`) for
`snomed-cli` across the six targets of `spec/release-binaries/index.md` rule 2
(`spec/cargo-dist/index.md`). Omit `ci = "github"` so `cargo-dist` never
replaces `.github/workflows/release.yml` with unpinned actions or alters the
`snomed-<version>-<target>` archive names and offline `bin/container-finalize`
draft-signing flow. `bin/install-cargo-dist` verifies the pinned `0.33.1`
digests, and `bin/check-dist` validates configuration and `dist plan` locally
and in CI without adding any external Cargo dependency to the workspace.

## Containerization with Podman (2026-12-25)

The `snomed` CLI ships a rootless Podman `Containerfile` producing a minimal
`FROM scratch` OCI image (`USER 65532:65532`, exec-form
`ENTRYPOINT ["/usr/bin/snomed"]`, zero shell, zero network, zero Docker or
Google dependencies; `spec/containerization-with-podman/`, `docs/containers.md`).
The builder stage uses Fedora 45 pinned by multi-arch OCI digest on
`registry.fedoraproject.org`, compiles a static musl binary with
`cargo-auditable` `0.7.8` (no new Cargo dependency inside the workspace), and
verifies via `readelf` that `PT_INTERP` and `DT_NEEDED` are absent while
`.dep-v0` survives `strip --strip-debug`. Tooling in `bin/container-*` covers
offline cached rebuilds, hardened execution, Trivy scanning with overridden
non-Google DB endpoints and coverage/KEV/fixable/exception gates, SPDX and
CycloneDX SBOMs, SLSA v1.0 provenance, OpenSSH Ed25519 signing, replaceable
OCI registry publishing (such as self-hosted zot), and 4-step independence
testing.

## Audit repairs (2026-12-27)

Keep the maintainer's OCI signing key local. Stage attested assets as a
draft for local verification and signing before publication. Check Fedora
directly with the existing HTTPS client and propose a reviewed digest
update. Reconcile LLVM file counts and use Cargo metadata for dependency
checks. Index classifier links by role and retain insertion order within
each role. Keep in-process CLI answers as strings and stream binary exports.
Bound refset membership trials at 25 million to allow the maximum concept
count with default refsets while rejecting the ten-billion-trial combination.
This limits work, without guaranteeing a particular memory footprint.

## Container scan follow-up (2026-12-27)

Require the CISA Known Exploited Vulnerabilities catalog in the shared
scanner. Use HTTPS for fresh release and rescan inputs, and validate a
local copy for disconnected builds. Keep the catalog replaceable with
a trusted mirror. The existing curl and Python tools suffice.

## Audit follow-up (2026-12-25)

Keep direct and role-grouped attributes in separate redundancy pools so a
normal form preserves the two different OWL restrictions (spec/14 rule 2).
Use the same directory selection for export and generation as for loading.
This makes the existing workspace crate `snomed-store` a regular dependency
of `snomed-fake` in place of its development-only use. No external crate
is added.
Resolve member UUIDs across all snapshot indexes before grouping. Preserve
per-type history and report cross-type conflicts in validation (spec/09
rules 1 and 5).

## Phases 0-7 — building the workspace ✅ (2026-08-02 .. 2026-08-05)

Each phase's full design narrative — what was tried, what a source
settled, why a decision went the way it did — is in
[`docs/plan-archive.md`](docs/plan-archive.md), moved there verbatim when
this file outgrew its size budget. Summarized:

- **Phase 0 — Research & specification.** Distill the official RF2
  specification into `spec/01..09`; decide the workspace shape (facade
  `snomed` + `snomed-*` crates) and the two standing constraints:
  std-only, and never commit licensed release content.
- **Phase 1 — Core types** (`snomed-core`): SCTID parse/validate/compose
  with the Verhoeff check digit, `EffectiveTime`, the component records,
  and round-trip-validated metadata constants.
- **Phase 2 — RF2 parsing** (`snomed-rf2`): release file names, the
  `Rf2Record` trait, and a streaming reader that validates headers and
  tolerates BOM/CRLF, reporting errors by line and column name.
- **Phase 3 — Snapshot store** (`snomed-store`): order-independent
  latest-version resolution, derived indexes, and the hierarchy queries
  (`ancestors`/`descendants`/`subsumes`) everything else is built on,
  cycle-safe by construction.
- **Phase 4 — Loading real releases**: `load_release_dir` routes each
  file by name to its record type. Benchmarked on a synthetic 370k-concept
  release: ~800ms to load ~1.85M rows, ~2µs per hierarchy query. **No
  precomputed transitive closure** — on-demand BFS has ample headroom;
  revisit only if a profiled consumer shows otherwise.
- **Phase 5 — Query layer** (`snomed-ecl`): a hand-written lexer, parser,
  and evaluator for ECL, grown in increments — hierarchy operators, then
  refinements, cardinality, the reverse flag, attribute groups, concrete
  values, and the `{{ C }}` concept filters. The grammar came from the
  official ABNF after prose sources proved ambiguous, which caught three
  real bugs against first-pass assumptions.
- **Phase 6 — Interop & tooling**: `snomed-cli` (zero-dependency argument
  parsing and JSON), `SnapshotStore::validate`, `snomed-fhir`
  (`$subsumes`/`$lookup`/`$expand`, all five implicit value set forms),
  and `snomed-owl` — a parser, not a reasoner, for the OWL functional
  syntax subset SNOMED CT actually emits.
- **Phase 7 — Reasoning** (`snomed-classify`): the EL completion
  algorithm (CR1-CR5) from the Baader/Brandt/Lutz papers, then necessary
  normal form on top of it. An honest benchmark — a random tree, not a
  chain — caught a real quadratic blowup from cloning growing collections
  inside the event loop; ~1.7s to classify 370k concepts after the fix.

## Phase 8 — Toolchain policy, fuzzing, benchmarking ✅ (2026-08-20)

- **MSRV policy** (as adopted this phase): the minimum supported Rust
  version was set to the current stable release minus three, a rolling
  ~18-week window. Recorded in `[workspace.package].rust-version` and
  verified by a dedicated CI job rather than merely declared. Tightened
  to minus two 2026-08-29 — see "Risks & watch items" below and
  `spec/rust-msrv-n-minus-2/index.md`, which is now the live policy.
- **Fuzzing** (`spec/rust-fuzz.md`, `fuzz/`): a libFuzzer target per text
  input the workspace accepts (10 at this phase, growing since — later
  ones generate RF2 rows rather than text), each asserting the `spec/`
  properties for its input rather than only checking for panics.
- **Benchmarking** (`spec/rust-bench.md`, `benches/`): criterion
  benchmarks over a seeded synthetic release, covering SCTID validation,
  RF2 parsing, store construction and queries, ECL, classification/NNF,
  and the FHIR operations.
- **The dependency decision this required.** `libfuzzer-sys` and
  `criterion` are external crates, which the zero-dependency rule
  forbids in the workspace. Rather than relax the rule, both tools live
  in their own packages *outside* the workspace (`fuzz/`, `benches/`),
  each with an empty `[workspace]` table: the published crates keep zero
  dependencies — dev-dependencies included — and `cargo build`,
  `cargo test`, `cargo clippy`, and the MSRV check never build either
  tool. Fuzzing additionally needs nightly, which the separation keeps
  off the workspace's stable toolchain.

## Phase 9 — Closing the documented gaps ✅ (2026-08-21..22)

Everything `spec/` described as missing, closed one gap at a time, each
against the rule it satisfies: RF2 per-file partition enforcement;
`validate()`'s rootless-concept check; `HistoryStore` over all four
component types *and* all eighteen refset member types (spec/09 rule 5
has no remaining gap); ECL `{{ D ... }}` description filters,
`definitionStatusId`, concrete-value role groups; FHIR url
percent-decoding and `$lookup` concept model attributes.

- **Necessary normal form's second pass** (spec/14 rule 3) closed the last
  algorithmic gap: property-chain and transitive-property redundancy,
  ported from the reference implementation's `RelationshipFragment`
  Rule 2 and `NodeGraph`. Generation runs twice — the first pass produces
  the forms the reachability graph is built from, the second
  re-normalizes only the concepts a chain could affect. Cost measured:
  ~20% on top of `classify` at 2,000 concepts, of which the second pass
  itself is ~21% of normal-form generation's own time.
- Four defects surfaced, three in code written days earlier: results
  depending on row arrival order; `{{ D term = "disorder" }}` matching no
  FSN, because semantic tags stayed glued to their word; a benchmark
  timing an error path; `classify` panicking on a hand-built one-operand
  chain. Two came from fuzz targets written for exactly that, one from a
  review pass, one from reading a benchmark's own assertion.

## Phase 10 — professionalization across the five-repo family (retired, 2026-08)

The 2026-08-26 pass built the evaluator-facing document set (`tasks.md`
records it: LICENSE.md, CITATION.cff, GOVERNANCE.md, SECURITY.md,
CONTRIBUTING.md, RFC.md, MAINTAINERS.md, AI_STATEMENT.md, the outreach
research, and the rest). This phase finishes the job to the standard the
audience requires — healthcare professionals, worldwide, production use —
and harmonizes it with the sibling repositories (`hl7-rust`, `er7-rust`,
`fhir-rust`, `openehr-rust`), which run the same six workstreams:

- **Governance**: complete — `CODE_OF_CONDUCT.md` landed 2026-08-26, and
  GOVERNANCE.md routes behavior disputes to it.
- **Compliance — licensing and trademarks**: the SNOMED CT crate-naming
  question stays open in RFC.md §5 and gates outreach; the per-page notice
  rule, the notices themselves, and the checker landed 2026-08-26 — rule 5
  of `spec/professionalization/index.md`, enforced by
  `bin/check-trademarks` and the CI `trademarks` job.
  `LICENSES/` landed 2026-08-26 with `Apache-2.0.txt` and `MIT.txt`; widened
  to the seven-license choice (`MIT OR Apache-2.0 OR BSD-3-Clause OR
  GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0`), with one
  text per identifier in `LICENSES/`.
- **Security and supply chain**: SECURITY.md's "Known posture" items
  (unsigned commits/tags, manual publishing, no DOI) were written down as
  gaps precisely so they get closed or consciously accepted. Private
  vulnerability reporting was closed 2026-08-26 — enabled via the API along
  with vulnerability alerts, automated security fixes, and secret scanning,
  each verified with a GET, and SECURITY.md now names the Security-tab form
  first. Commit/tag signing was configured 2026-08-27 (`gpg.format = ssh`,
  a passphrase-protected ed25519 key, local `gpg.ssh.allowedSignersFile`
  verification); the maintainer registered the public key as a signing key
  on GitHub, GitLab, and Codeberg 2026-08-28, all three now confirmed
  "Verified" against each host's own API. Codeberg needed the commit
  author's email verified on the account too, past a misleading error
  message — closed 2026-08-28. Codefloe replaced Codeberg as the third
  mirror 2026-12-23 and does not verify signatures yet (`tasks.md`). "Manual
  publishing" was the one item in this list that was never a gap to
  close, just unstated as policy until `spec/trusted-publishing/`
  recorded it 2026-08-28: crates.io's Trusted Publishing reaches GitHub
  Actions and GitLab.com only, not Codefloe/Forgejo, so this project
  waits for coverage across all three remotes it publishes from rather
  than adopt it per-host. `MAINTAINERS.md` and `SECURITY.md` updated to
  say so in the same change.
- **Privacy and patient data**: complete — `PHI.md` landed 2026-08-26, the
  root page a hospital reviewer can read, with each claim verified against
  the tree rather than implied by the zero-dependency rule.
- **Outreach**: researched and sequenced (`help/outreach/index.md`); blocked
  on the naming question and the items above, by its own cautions.
- **Audit and harmonization**: complete as of 2026-08-26 — the root
  documents are committed (2bd203a, 7298d4a);
  `spec/special-files-for-public-repos/` is re-synced with the `fhir-rust`
  canonical version, its stray duplicate `AI_STATEMENT.md` resolved into a
  pointer at the root file; and the doc conventions (40 KB budget, link
  integrity) are now `spec/docs-budget-and-links/`, enforced by
  `bin/check-docs` in the CI `docs` job.

## Fake releases and clap (2026-12-21)

Renamed the same day, at the maintainer's request: `snomed-random` is now
`snomed-fake`, `snomed random` is now `snomed fake`, `Random{Options,Release,Error}`
are now `Fake*`, and `spec/15-random.md` is now `spec/15-fake.md`. No
alias is kept. `snomed-random` 0.63.0 stays on crates.io.

The maintainer's call, 2026-12-21: two crates, `snomed-random` (now `snomed-fake`) holding the
logic and `snomed-cli` holding clap and installing a binary named `snomed`.

- **`snomed-fake`** (spec/15): seeded, deterministic, fictional releases,
  so anyone without a licence, and every test, demo, and benchmark, has a
  realistic release to run on. Inferred relationships are not hand-made;
  they are the necessary normal form of the generated OWL axioms, so the
  stated and inferred views agree by construction. It has no external
  dependencies: its PRNG is the hand-rolled xorshift64\* the benchmarks
  already used.
- **clap in `snomed-cli`**, the first external dependency inside the
  workspace. It was weighed against the precedent above (tools needing
  crates live outside the workspace). Moving the CLI out would have dropped
  it from `cargo test`, the exact-coverage gate, and the MSRV job, which is
  a worse trade for the primary user interface. The terms that keep the
  cost small: **builder API, no derive** (no syn/quote/proc-macro2, and
  derive's generated methods would fail the 100% coverage gate); **default
  features off** (`std`, `help`, `usage`, `error-context`, `string`),
  which gives four packages in `Cargo.lock`, all MIT OR Apache-2.0; **only
  `snomed-cli`**, enforced by `snomed/tests/crypto_inventory`. Another
  clap feature or crate is a new decision here.
- **Binary renamed** `snomed-cli` → `snomed`. The crate keeps its name, so
  `cargo install snomed-cli` still works. Breaking for scripts that called
  `snomed-cli`, and for anything matching the old `usage:` error texts.
- **Follow-ups** (`tasks.md`). The `fake_generate` fuzz target and the
  Full and Delta views are complete. The release benchmark uses
  `snomed-fake`. Keep the seeded query and classification fixtures in
  `benches/src/lib.rs` to preserve their workloads and baselines
  (spec/rust-bench.md rules 2–3). The two synthetic examples keep their
  own generators because `snomed-fake` depends on their crates.

### Facade features (2026-12-22)

`snomed` is a thin wrapper with one feature per crate (spec/01). Its opt-in
`cli` feature depends on `snomed-cli`, and so on clap; default builds still
have no external dependency. Publish `snomed-cli` before `snomed`.

## Lessons from FerroTERM (2026-12-08)

On 15 December the opt-in parser check reached 113 of 121 official ECL 2.3
examples, up from 109. Numeric active filters accept `1` and `0`.
Description IDs use the description partition, and empty time literals
test for an unassigned date in a published-only snapshot. Track expected
outcomes by example so stricter identifier validation and unsupported
syntax remain visible. The [FerroTERM assessment](spec/lessons/ferrohealth/index.md)
records the corpus pin, individual rejections, and comparison method.

For FHIR, an active order-zero descriptor or active membership establishes
a refset definition. This keeps empty refsets discoverable and preserves
partial loads without descriptors (spec/11 rule 8). Use the licensed-release
rehearsal for an optional comparison of the three shared operations.
The `snomed-fhir` example `compare_release` reads a private local TSV
capture from the operator. HTTP integration belongs in `fhir-loco`.
Check the edition against the last directory's row ownership before
comparing. Both store loaders collect each module's latest row date
during import (spec/02 rule 6). This keeps base and extension evidence
separate without rereading files or inferring published module versions.
Both examples accept authoritative module versions from the operator
through the same `--module-version` option as `snomed validate` (spec/08 rule 5).

Keep on-demand traversal until a consumer workload justifies the build and
memory costs of an index. The [hierarchy baseline](BENCHMARKS.md#repeated-descendant-queries)
measures repeated broad and small-subtree queries on synthetic data.

## Open decisions (priced, awaiting a call)

- **Should `^` (memberOf) filter its result to the Concept partition?**
  Surfaced by implementing `^ *` (2026-08-23). `refset_members` returns
  RF2 membership — the `referencedComponentId` of an active row of any
  refset type (spec/08) — so `^ 900000000000509007` returns *description*
  ids, and `^ *` unions them across every refset, where the Language
  refsets dominate by volume. The ECL guide says "concepts" throughout
  ("all concepts that are referenced by any reference set in the
  substrate"), because it assumes concept refsets.

  Arguments for filtering: every downstream consumer — subsumption, FHIR
  `$expand`, the CLI's term printing — treats `evaluate`'s output as
  concept ids, so a description id there is a silently wrong answer of
  exactly the kind this workspace exists to prevent. Arguments against:
  `^ [referencedComponentId]` field selection and `{{ M }}` member
  filters both presume non-concept components are in scope for `^`, and
  `snomed-ecl/src/eval.rs`'s `member_of_spans_every_refset_type`
  test asserts the current behavior deliberately.

  Cost is trivial either way (a `component_type() == Some(Concept)`
  filter, no store lookup). It is left unfiltered because filtering
  `^ *` alone would make it disagree with `^ X`, and changing both is a
  behavior change to a shipped operator — a call, not a cleanup.

- **`$expand` inline `valueSet`.** Shape already settled by precedent — a
  typed compose model the hosting server maps its JSON onto, not a JSON
  parser (spec/11). What is undecided is whether the surface is wanted at
  all, since nothing in this workspace consumes it. `context` expansion is
  permanently out of scope.
- ~~**An HTTP server for `snomed-fhir`.**~~ Decided 2026-11-26 by the
  owner: it lives in fhir-rust's `fhir-loco` (`SV1.11`, `SV2.20`), which
  depends on the published `snomed` crates. No crate here; the
  zero-dependency policy is untouched.
- **ECL `{{ M ... }}`'s `memberFieldFilter` kind** (a refset-type-specific
  column: `mapTarget`, `correlationId`, `order`, …) — surfaced 2026-09-01
  while closing the `{{ M ... }}` decision above for its three
  shared-column kinds. `SnapshotStore::member_rows`/`member_refsets` (the
  indexes that decision added) return `RefsetMemberCore` only — the six
  columns every refset type shares — never a type-specific one, and every
  *typed* per-type accessor this workspace already had
  (`extended_map_members`, `simple_map_members`, `mrcm_domain_members`,
  …) is active-only by construction, the same gap `{{ M active = false }}`
  had before `member_rows` existed. So a query combining `active = false`
  with a field filter (`{{ M active = false, mapTarget = "22.9" }}`)
  needs inactive rows retained for whichever types carry that field.

  **Priced 2026-09-03** (measured with `std::mem::size_of`, not guessed —
  no SNOMED CT release content exists in this repo to measure row
  *counts* against, per CLAUDE.md rule 3, so counts below are stated as
  estimates from general knowledge of International Edition release
  sizes, not verified figures):
  - `SimpleMapRefsetMember` is 80 bytes (`RefsetMemberCore`'s 48 plus one
    `map_target: String`'s 24-byte header); `ExtendedMapRefsetMember` is
    144 bytes (48 plus two `u32`s, three `String` headers, two `SctId`s).
    Both exclude each `String`'s own heap buffer — `mapAdvice` in
    particular routinely runs 40-100+ bytes of text in a real release
    (`"ALWAYS <concept> | <term> |"`-style advice), so per-row cost is
    meaningfully more than `size_of` alone suggests, unlike
    `RefsetMemberCore`'s all-`Copy` 48 bytes.
  - Three shapes, none free:
    1. *Full typed rows, inactive included, for just `SimpleMap`/
       `ExtendedMap`* (what a first field like `mapTarget` actually
       touches). The ICD-10 Extended Map alone is commonly cited at
       roughly 400-450K active rows for a recent International Edition
       (not independently verifiable here); at ~144 bytes plus heap
       strings, call it 60-100+ MB for that one refset's active rows,
       before the inactive minority `{{ M active = false }}` needs.
       Smallest blast radius, but reaches only the two types anyone has
       actually named a use case for.
    2. *Full typed rows, inactive included, for all sixteen non-
       Simple/Language types* — symmetric with the `member_rows` choice,
       but the per-row cost is no longer a uniform 48 bytes: MRCM/
       RefsetDescriptor rows carry several `String`s each
       (`domainTemplateForPrecoordination`, `domainTemplateForPostcoordination`, …), so the
       ~300 MB precedent figure does not transfer without re-measuring
       each type. Answers every field, at a cost nobody has priced type
       by type yet.
    3. *A field-by-field index* (e.g. `HashMap<(SctId, SctId),
       Vec<String>>` for `mapTarget` alone, active and inactive, sized
       for exactly what's asked): cheapest per field, but multiplies the
       "second index" pattern once per `memberFieldFilter` field a query
       actually names, rather than reusing one shared structure the way
       `member_rows`/`member_refsets` do.
  **Decided 2026-09-03: option 2** (full typed rows, inactive included,
  for all sixteen non-Simple/Language types) — the same `member_rows`
  precedent of paying once for the general case rather than
  reintroducing a "second index per field" pattern. Implemented as
  sixteen `*_member_rows` accessors alongside the existing active-only
  ones (`SnapshotStore`, spec/09 rule 4; mechanics in
  `agents/store-engineer.md`'s "sixteen `*_member_rows` indexes"
  section), storing the active subset twice rather than changing any
  existing accessor's signature. `mapTarget`, `correlationId`, `mapGroup`,
  `mapPriority`, `mapRule`, `mapAdvice`, `mapCategoryId`,
  `targetComponentId`, `valueId`, `owlExpression`, `order`,
  `mrcmRuleRefsetId`, `attributeDescription`, `attributeType`,
  `attributeOrder`, `descriptionFormat`, `descriptionLength`,
  `domainConstraint`, `parentDomain`,
  `proximalPrimitiveConstraint`,
  `proximalPrimitiveRefinement`,
  `domainTemplateForPrecoordination`,
  `domainTemplateForPostcoordination`,
  `guideURL`,
  `domainId`,
  `ruleStrengthId`,
  `contentTypeId`,
  `grouped`,
  `attributeCardinality`,
  `attributeInGroupCardinality`,
  `sourceEffectiveTime`,
  `targetEffectiveTime`,
  `rangeConstraint`,
  `attributeRule`,
  `languageDialectCode`, `referencedMemberId`, `typeId`, and
  `value` are the
  first thirty-eight
  concrete fields
  built on this retention (`snomed-ecl`, spec/10 rule 18): the
  `memberFieldFilter` grammar alternative, tested against
  `simple_map_member_rows`/`extended_map_member_rows`/
  `association_member_rows`/`attribute_value_member_rows`/
  `owl_expression_member_rows`/`ordered_component_member_rows`/
  `ordered_association_member_rows`/`mrcm_module_scope_member_rows`/
  `refset_descriptor_member_rows`/`description_type_member_rows`/
  `mrcm_domain_member_rows`/`mrcm_attribute_domain_member_rows`/
  `module_dependency_member_rows`/`mrcm_attribute_range_member_rows`/
  `component_annotation_member_rows`,
  after
  both
  `^` and `^R` in one increment each since both reuse the same
  `member_row_matches` helper.
  `memberFieldFilter` itself turned out not to be one grammar shape but
  five, chosen by the named column's own semantic type (confirmed
  against the official ABNF): `mapTarget`/`mapRule`/`mapAdvice`/
  `owlExpression`/`domainConstraint`/`parentDomain`/
  `proximalPrimitiveConstraint`/`proximalPrimitiveRefinement`/
  `domainTemplateForPrecoordination`/`domainTemplateForPostcoordination`/
  `guideURL`/`attributeCardinality`/`attributeInGroupCardinality`/`rangeConstraint`/`attributeRule`/`languageDialectCode`/`referencedMemberId`/`value`
  the string-search
  shape, `correlationId`/`mapCategoryId`/
  `targetComponentId`/`valueId`/`mrcmRuleRefsetId`/`attributeDescription`/
  `attributeType`/`descriptionFormat`/`domainId`/`ruleStrengthId`/`contentTypeId`/`typeId`
  the concept-reference
  shape
  (`expressionComparisonOperator ws subExpressionConstraint`, reusing
  `ModuleFilter` verbatim), `mapGroup`/`mapPriority`/`order`/
  `attributeOrder`/`descriptionLength` the numeric
  shape
  (`numericComparisonOperator ws "#" numericValue`, all five reusing
  `NumericFieldFilter`) —
  `grouped` the boolean
  shape (`booleanComparisonOperator ws booleanValue`, confirmed
  against the official ABNF, new `BooleanFieldFilter`, reusing the
  `TokenKind::True`/`TokenKind::False` tokens `ActiveValue`'s own
  parsing already lexes but without its wildcard alternative), and
  `sourceEffectiveTime`/`targetEffectiveTime` the time
  shape (`timeComparisonOperator ws (timeValue | timeValueSet)`,
  confirmed against the official ABNF, reusing `EffectiveTimeFilter`/
  `time_comparison_matches` verbatim — the same machinery
  `{{ M effectiveTime }}`'s shared-column filter already has, both
  columns sharing one `ModuleDependencyRefsetMember` row) — all
  five shapes now have at least one implemented column.
  `mapCategoryId` completes
  `ExtendedMapRefsetMember`'s column coverage; `targetComponentId`/
  `valueId`/`owlExpression`/`order`/`mrcmRuleRefsetId`/
  `attributeDescription`/`attributeType`/`attributeOrder`/
  `descriptionFormat`/`descriptionLength`/`domainConstraint`/
  `parentDomain`/`proximalPrimitiveConstraint`/
  `proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`/
  `domainTemplateForPostcoordination`/`guideURL`/`domainId`/`ruleStrengthId`/`contentTypeId`/`grouped`/`attributeCardinality`/`attributeInGroupCardinality`/`sourceEffectiveTime`/`targetEffectiveTime`/`rangeConstraint`/`attributeRule`/`languageDialectCode`/`referencedMemberId`/`typeId`,
  and `value`
  are the
  first thirty-one fields on refset
  types
  other than the two
  map types (`AssociationRefsetMember`/`AttributeValueRefsetMember`/
  `OwlExpressionRefsetMember`/`OrderedComponentRefsetMember`/
  `MrcmModuleScopeRefsetMember`/`RefsetDescriptorRefsetMember`/
  `DescriptionTypeRefsetMember`/`MrcmDomainRefsetMember`/
  `MrcmAttributeDomainRefsetMember`/`ModuleDependencyRefsetMember`/
  `MrcmAttributeRangeRefsetMember`/`ComponentAnnotationRefsetMember`, plus
  `OrderedAssociationRefsetMember` as an eleventh reusing two existing
  variants, and `MemberAnnotationRefsetMember` as a twelfth reusing
  three (`languageDialectCode`, extended 2026-09-12, and `typeId`/
  `value`, both extended 2026-09-13), plus its own
  `referencedMemberId` (2026-11-19, UUID string-search shape) —
  `RefsetDescriptorRefsetMember`,
  `DescriptionTypeRefsetMember`, `MrcmDomainRefsetMember`,
  `MrcmAttributeDomainRefsetMember`, `ModuleDependencyRefsetMember`,
  `MrcmAttributeRangeRefsetMember`, and
  `ComponentAnnotationRefsetMember`
  each
  carry every column they have, the first seven refset types outside
  the two map types with full column coverage,
  confirming the same store retention and dispatch pattern generalizes
  past `ExtendedMap`/`SimpleMap` across every grammar shape, not just
  the concept-reference one. Every unknown future
  `memberFieldFilter` column remains rejected generically —
  not by a fixed keyword list (`refsetFieldName` is `1*alpha`, confirmed
  against the official ABNF) — but each is now a free `snomed-ecl`
  parser/eval-only increment (plus, per column, confirming which grammar
  shape it uses), the store side already covering all sixteen types.

### Decisions (2026-12-30)

- **Keep the ten-crate workspace separate.** Do not merge the logic crates
  into `snomed-core`; consumers keep per-layer dependencies and the
  `snomed` facade's per-crate features.
- **Deprecate `snomed-random`.** Published `snomed-random 0.64.0` as a
  deprecated migration stub pointing to `snomed-fake` (yanking `0.63.0`
  remains optional with a yank-capable crates.io token).
- **Migrate `benches/src/lib.rs` to `snomed-fake`.** Accept the intentional
  baseline reset (`spec/rust-bench.md` rule 3) so Criterion shares the
  workspace's seeded fake release generator.
- **Implement `$expand` inline `valueSet` in `snomed-fhir`.** Use the
  already-scoped typed compose model (`spec/11-fhir.md`).
- **Opt-in `regex` feature for ECL `regex:` search terms.** Add `regex` as
  an optional dependency of `snomed-ecl` (forwarded by `snomed`, off by
  default) so default library builds remain zero-dependency while callers
  opting into `features = ["regex"]` get linear-time `regex:` matching
  (`spec/10-ecl-filters.md`).
- **Keep `{ R ... }` reverse flag inside attribute groups as a known
  limitation** awaiting official SNOMED International clarification.

## Non-goals (for now)

- Authoring/extension management workflows (Snow Owl territory).
- Shipping any SNOMED CT content: users must obtain releases under their own
  affiliate license (free in member countries via e.g. NLM/MLDS).

## Current status

All eight phases above are closed. On 29 December 2026 the workspace
has ten crates, 14 fuzz targets, and 83 Criterion cases across eight
benchmark files. Only `snomed-cli` takes an external dependency, clap.
Collect [benchmark reports](BENCHMARKS.md#running-them-yourself) in a
fresh directory. Check the complete case list and sample means before
reviewing machine load and deciding which figures to publish.

Remaining work is tracked in `tasks.md` under "Next up" (scoped work
and known gaps, each with its spec section) and the deliberately-rejected lists —
`spec/10-ecl-unimplemented.md` for ECL, and the "Not yet implemented"
sections of `spec/11`-`spec/14` — where every entry fails with a typed
error rather than being silently approximated.

The ECL error boundary distinguishes malformed input from unavailable
Boolean concrete comparisons. History supplements have since advanced from
that diagnostic boundary to full MIN/MOD/MAX/default/custom evaluation,
grounded in the official profile table and reverse association index.
Unknown future member-field names remain generic
because their semantic type and therefore grammar shape are unknowable;
documented lexer-keyword collisions also remain generic.

The description-filter surface treats dialect identifiers as a worldwide,
edition-defined set: `dialectId = (X Y)` accepts arbitrary language-refset
identifiers, while `dialect = en-us` resolves all aliases published in the
official ECL Appendix C table. Both forms support per-dialect/shared
acceptability constraints and extension-defined acceptability concepts;
unknown aliases fail explicitly rather than being guessed.

RF2 alternate identifiers now have a complete non-ECL substrate: exact
Identifier-file parsing, deterministic `(identifierSchemeId, code)` snapshot
semantics, active resolution, Full history, directory loading, facade access,
and CLI export. The remaining ECL `schemeAlias#code` gap is narrower and
explicit: RF2 supplies a scheme SCTID but ECL supplies an alias, so the
evaluator needs a caller-owned alias map rather than a hard-coded worldwide
assumption. Exact coverage uses nightly `coverage(off)` to omit inline test
bodies, ignores integration-test sources, and unions identical source regions
across unit/integration objects. CI enforces 100.00% production
regions/functions/lines/branches (725 tests as of 2026-12-15); LLVM's duplicate-object summary is
99.60%/100.00%/99.84%.

Since 0.9.0 the ECL surface has grown by five constructs and one grammar
correction rather than by new crates: dot notation (`A . attribute`), the
full `memberOf` operand (`^ *`, `^ ( expr )`, `< ^ X`, `< ( A OR B )`),
`^R` (`refsetContainingAny`) with the concept-keyed reverse membership
index behind it, and — closing the `{{ M ... }}` decision above —
the member filter constraint's `moduleId`/`effectiveTime`/`active`
kinds, first after `^` (2026-09-01, needing a `SnapshotStore` change
first: a type-erased `member_rows`/`member_components` index retaining
every refset member's shared columns, active *and* inactive, across all
eighteen refset types, spec/09 rule 4, so `{{ M active = false }}` has
something to match) and then after `^R` (2026-09-02, needing its own
index — `member_refsets`/`all_member_concepts`, the inactive-inclusive
reverse of `refsets_containing` — since `^R`'s row-per-candidate shape
can't reuse `^`'s). The September–November 2026 column-by-column
`memberFieldFilter` implementation narrative (all 38 typed columns across
the 16 non-Simple/Language refset types, built on the 2026-09-03 retention
decision) is archived verbatim in
[`docs/plan-archive-3.md`](docs/plan-archive-3.md) to keep this file inside
the 40 KB per-document budget. `spec/10`
also split a second time this cycle: `spec/10-ecl-filters.md` had
— six files now after the set-operator split, still one normative whole, rule numbers
unaffected since they all live in `10-ecl.md`. In
between, the
`ecl_parse` fuzz target's CI smoke run caught
a real stack overflow on pathologically deep `(`/refinement/
attribute-set nesting (2026-09-04) — fixed with a shared `Parser::depth`
counter and a 100-level cap (spec/10 rule 19,
`EclError::MaxNestingDepthExceeded`); see `agents/ecl-engineer.md` for
why three separate recursive entry points each needed the guard. Each
grammar construct above was confirmed against the official ABNF or a
verbatim guide quote before implementation, because every one of them
has a plausible wrong reading that returns a set rather than an error.

## Worldwide deployment evidence (2026-11-19)

Archived in [`docs/plan-archive-2.md`](docs/plan-archive-2.md); the open
licensed-rehearsal item lives in `tasks.md` "Next up".

## Risks & watch items

- Coverage pin raised 2026-12-03 to `nightly-2026-12-02`, cargo-llvm-cov 0.9.2.

- International Edition no longer ships Delta files; loader must be
  delta-optional (already true — the store accepts any row mix).
- Stated relationships live in the OWL refset since 2019; hierarchy work uses
  the inferred file only (spec/07), so this does not block Phases 4–5.
- Licensing: keep `.gitignore` guards; never vendor RF2 rows into tests
  beyond the handful of metadata SCTIDs that are quotable identifiers.
- The zero-dependency stance has one exception inside the workspace:
  `snomed-cli` → `clap` (2026-12-21, "Fake releases and clap" above).
  Watch its `Cargo.lock` footprint on every clap update (Dependabot); a
  release that adds a package needs a decision here.
- The zero-dependency stance also has a precedent for tools that genuinely
  need external crates: `fuzz/` and `benches/` are separate packages
  outside the workspace (Phase 8), not workspace members with
  dev-dependencies. Anything future that needs a dependency should first
  be asked whether it can live outside the workspace the same way — an
  HTTP server for `snomed-fhir` could not, and was settled the other way
  round: `fhir-loco` depends on `snomed-fhir`, not the reverse.
- MSRV moves on a schedule, not on demand: current stable minus two as of
  2026-08-29 (`spec/rust-msrv-n-minus-2/index.md`, tightened from minus
  three the same day the spec was written; ~12 weeks' lag at Rust's usual
  six-week cadence, not ~18). Raising it is routine; the thing to watch is
  that a bump can surface previously-suppressed clippy lints, since
  MSRV-gated lints activate with `rust-version` — and a tighter window
  means that happens more often.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
