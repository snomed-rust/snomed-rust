# News

Release news, project milestones, and everything a journalist, analyst, or
conference organiser needs to write about this project accurately.

For the per-change technical record — what was added, changed, fixed, and
broken in each version — see [CHANGELOG.md](CHANGELOG.md). This file is the
human-readable layer above it.

## Current release

| | |
|---|---|
| Version | **0.71.1**, released 2027-01-01 |
| Crates | ten, released together and sharing one version number |
| Rust MSRV | 1.99 (current stable minus two) |
| Packages with binaries | GitHub release, Homebrew, and APT; Chocolatey has 0.69.0 until a newer version is approved |
| License | `MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0` |
| Source | <https://github.com/snomed-rust/snomed-rust> |
| Packages | <https://crates.io/crates/snomed> |
| Documentation | <https://docs.rs/snomed> · <https://snomed-rust.github.io/> |

0.71.1 changes no behaviour: it specifies and tests what `snomed` prints when
run with no arguments.

0.71.0 fixes what a [code audit](docs/audits/2026-12-31.md) of 0.70.1 found.
The main one: 0.70.x can answer an ECL field selection wrongly without an
error. `snomed validate` also now reports refset members that point at
something not loaded, and two different rows for one version. Several changes
are breaking; [CHANGELOG.md](CHANGELOG.md) lists them.

0.70.0 and 0.70.1 are on crates.io only. Both were published before CI passed
on their commits, so neither has a GitHub release or binary packages.

0.70.1 adds Windows Chocolatey (`choco`) and Scoop (`scoop`) package manager
publishing pipelines (with x86-64 and ARM64 SHA-256 verification and live
Windows install/uninstall validation) and synchronizes the OCI container
version pin.

0.70.0 adds inline `ValueSet.compose` expansion in `snomed-fhir`, opt-in
`regex:` search terms (`regex` Cargo feature, off by default), ECL alternate
identifiers (`A#B`) via `parse_with_aliases` and `SchemeAliasMap`, and typed
member-of field selection (`^ [A, B]` / `^ [*]`) via `evaluate_fields`.

0.69.0 reports active concepts whose IS-A parents are all inactive.
It also restores overflow checks for standalone Cargo installs. A signed
APT repository provides Linux packages for AMD64 and ARM64.

0.68.0 fixes generated metadata references and reports malformed filenames
during export. It also speeds up classification with many distinct roles and
adds detached signatures to the portable OCI release bundles.

0.67.1 adds rootless Podman `FROM scratch` OCI container packaging and
portable `.oci.tar` release archives (with SPDX and CycloneDX SBOMs, SLSA
v1.0 provenance, and zero Docker or Google dependencies), plus single-toolchain
CI job setup. There are no Rust API changes.

0.67.0 fixes the [December 25 audit findings](docs/audits/2026-12-25.md).
Normal forms preserve attributes that appear both directly and inside a
role group. Snapshots resolve each member UUID across refset types, and
`snomed validate` reports conflicts. The CLI checks all requested views
before generating a release and explains skipped exports on standard error.

0.66.1 accepts ECL attribute names in parentheses, as in
`<< 404684003 : (363698007 OR 116676008) = *`, and classifies long part-of
chains much faster.

0.66.0 gives each `snomed fake` run a random seed, which it prints; the same
options with `--seed` and that number write the same release again.
Classification takes about half as long as before.

0.65.2 made classification fast for concepts defined through one attribute
type: 800 of them take 0.5 s instead of 14 s. 0.65.1 stopped the code from
indexing or slicing in a way that could panic. Neither changes results.

0.65.0 fixed the findings of an [audit](docs/audits/2026-12-22.md). Release
files that were skipped or refused now load, and normal forms are correct for
cyclic attributes and say when they are incomplete. `snomed` commands with
nothing to answer from now fail instead of printing an empty answer. Prebuilt
binaries now cover Windows. It has breaking API changes; see the
[changelog](CHANGELOG.md). Users of 0.64.0 or earlier should upgrade in any
case: 0.64.1 fixed three ways that input could exhaust the stack or memory.

**Pre-1.0 caveat, stated up front because it affects anyone writing about
adoption:** a minor version bump may include breaking API changes. The
project is young and says so.

## Milestones

| Date | Milestone |
|---|---|
| 2026-08-02 | First commit |
| 2026-08-03 | First release published to crates.io |
| 2026-08-23 | 0.10.0 — the tenth minor release in three weeks |
| 2026-08-26 | 0.11.0 — `unsafe` forbidden at every crate root; the evaluator-facing document set |
| 2026-08-26 | 0.11.1 — the owner-specified trademark notice, on every page and every crates.io README |
| 2026-08-26 | 0.11.2, 0.11.3 — the notice into every crate description, then typo-fixed and enforced |
| 2026-08-29 | 0.12.0 — MSRV tightened from current-stable-minus-three to current-stable-minus-two (1.96) |
| 2026-09-02 | 0.13.0 — the ECL `{{ M ... }}` member filter constraint |
| 2026-09-02 | 0.14.0 — `{{ M ... }}` extended to `^R` |
| 2026-09-03 | 0.15.0 — `{{ M ... }}`'s `memberFieldFilter`: `mapTarget` |
| 2026-09-03 | 0.16.0 — `{{ M ... }}`'s `memberFieldFilter`: `correlationId` |
| 2026-09-03 | 0.17.0 — `{{ M ... }}`'s `memberFieldFilter`: `mapGroup` |
| 2026-09-04 | 0.18.0 — `{{ M ... }}`'s `memberFieldFilter`: `mapPriority` |
| 2026-09-04 | 0.19.0 — `{{ M ... }}`'s `memberFieldFilter`: `mapRule` |
| 2026-09-04 | 0.20.0 — `{{ M ... }}`'s `memberFieldFilter`: `mapAdvice`; fuzz-caught parser stack-overflow fix |
| 2026-09-05 | 0.21.0 — `{{ M ... }}`'s `memberFieldFilter`: `mapCategoryId`, completing `ExtendedMap`'s column coverage |
| 2026-09-05 | 0.22.0 — `{{ M ... }}`'s `memberFieldFilter`: `targetComponentId`, first column outside the two map types |
| 2026-09-06 | 0.23.0 — `{{ M ... }}`'s `memberFieldFilter`: `valueId`, second column outside the two map types |
| 2026-09-06 | 0.24.0 — `{{ M ... }}`'s `memberFieldFilter`: `owlExpression`, third column outside the two map types, first on string-search shape |
| 2026-09-06 | 0.25.0 — `{{ M ... }}`'s `memberFieldFilter`: `order`, fourth column outside the two map types, first back on numeric shape |
| 2026-09-06 | 0.26.0 — `{{ M ... }}`'s `targetComponentId`/`order` extend to `OrderedAssociationRefsetMember` |
| 2026-09-06 | 0.27.0 — `{{ M ... }}`'s `memberFieldFilter`: `mrcmRuleRefsetId`, sixth column outside the two map types |
| 2026-09-06 | 0.28.0 — `{{ M ... }}`'s `memberFieldFilter`: `attributeDescription`, seventh column outside the two map types |
| 2026-09-06 | 0.29.0 — `{{ M ... }}`'s `memberFieldFilter`: `attributeType`, `RefsetDescriptor`'s second column |
| 2026-09-06 | 0.30.0 — `{{ M ... }}`'s `memberFieldFilter`: `attributeOrder`, `RefsetDescriptor`'s third and last column |
| 2026-09-07 | 0.31.0 — `{{ M ... }}`'s `memberFieldFilter`: `descriptionFormat`, first column on `DescriptionType`, eighth refset type outside the two map types |
| 2026-09-07 | 0.32.0 — `{{ M ... }}`'s `memberFieldFilter`: `descriptionLength`, `DescriptionType`'s second and last column, second refset type outside the two map types with full column coverage |
| 2026-09-07 | 0.33.0 — `{{ M ... }}`'s `memberFieldFilter`: `domainConstraint`, first column on `MrcmDomain`, ninth refset type outside the two map types |
| 2026-09-07 | 0.34.0 — `{{ M ... }}`'s `memberFieldFilter`: `parentDomain`, `MrcmDomain`'s second column, no new row-set check |
| 2026-09-07 | 0.35.0 — `{{ M ... }}`'s `memberFieldFilter`: `proximalPrimitiveConstraint`, `MrcmDomain`'s third column, no new row-set check |
| 2026-09-07 | 0.36.0 — `{{ M ... }}`'s `memberFieldFilter`: `proximalPrimitiveRefinement`, `MrcmDomain`'s fourth column, no new row-set check |
| 2026-09-08 | 0.37.0 — `{{ M ... }}`'s `memberFieldFilter`: `domainTemplateForPrecoordination`, `MrcmDomain`'s fifth column, no new row-set check |
| 2026-09-08 | 0.38.0 — `{{ M ... }}`'s `memberFieldFilter`: `domainTemplateForPostcoordination`, `MrcmDomain`'s sixth column, no new row-set check |
| 2026-09-08 | 0.39.0 — `{{ M ... }}`'s `memberFieldFilter`: `guideURL`, `MrcmDomain`'s seventh and last column, completing its column coverage |
| 2026-09-09 | 0.40.0 — `{{ M ... }}`'s `memberFieldFilter`: `domainId`, first column on `MrcmAttributeDomain`, a tenth refset type outside the two map types |
| 2026-09-09 | 0.41.0 — `{{ M ... }}`'s `memberFieldFilter`: `ruleStrengthId`, `MrcmAttributeDomain`'s second column, no new row-set check |
| 2026-09-09 | 0.42.0 — `{{ M ... }}`'s `memberFieldFilter`: `contentTypeId`, `MrcmAttributeDomain`'s third column, no new row-set check |
| 2026-09-09 | 0.43.0 — `{{ M ... }}`'s `memberFieldFilter`: `grouped`, first boolean-shape column, `MrcmAttributeDomain`'s fourth column |
| 2026-09-10 | 0.44.0 — `{{ M ... }}`'s `memberFieldFilter`: `attributeCardinality`, `MrcmAttributeDomain`'s fifth column, no new row-set check |
| 2026-09-10 | 0.45.0 — `{{ M ... }}`'s `memberFieldFilter`: `attributeInGroupCardinality`, `MrcmAttributeDomain`'s sixth and last column, completing its column coverage |
| 2026-09-10 | 0.46.0 — `{{ M ... }}`'s `memberFieldFilter`: `sourceEffectiveTime`, the time shape's first implemented column, `ModuleDependencyRefsetMember`'s first filterable column |
| 2026-09-10 | 0.47.0 — `{{ M ... }}`'s `memberFieldFilter`: `targetEffectiveTime`, `ModuleDependencyRefsetMember`'s second and last column, completing its column coverage |
| 2026-09-10 | 0.48.0 — `{{ M ... }}`'s `memberFieldFilter`: `ruleStrengthId`/`contentTypeId` extend to `MrcmAttributeRangeRefsetMember`, no new filter kind, new row-set check |
| 2026-09-10 | 0.49.0 — `{{ M ... }}`'s `memberFieldFilter`: `rangeConstraint`, `MrcmAttributeRangeRefsetMember`'s first column of its own |
| 2026-09-11 | 0.50.0 — `{{ M ... }}`'s `memberFieldFilter`: `attributeRule`, completing `MrcmAttributeRangeRefsetMember`'s column coverage; `spec/10` splits a second time |
| 2026-09-11 | 0.51.0 — `{{ M ... }}`'s `memberFieldFilter`: `languageDialectCode`, `ComponentAnnotationRefsetMember`'s first column |
| 2026-09-12 | 0.52.0 — `{{ M ... }}`'s `languageDialectCode` extends to `MemberAnnotationRefsetMember` |
| 2026-09-12 | 0.53.0 — `{{ M ... }}`'s `memberFieldFilter`: `typeId`, `ComponentAnnotationRefsetMember`'s second column |
| 2026-09-12 | 0.54.0 — `{{ M ... }}`'s `memberFieldFilter`: `value`, completing `ComponentAnnotationRefsetMember`'s column coverage |
| 2026-09-13 | 0.55.0 — `{{ M ... }}`'s `typeId` extends to `MemberAnnotationRefsetMember` |
| 2026-09-13 | 0.56.0 — `{{ M ... }}`'s `value` extends to `MemberAnnotationRefsetMember` |
| 2026-12-03 | 0.58.0 — audit fixes: classifier soundness, exact ECL numeric comparison, nesting-depth limits |
| 2026-12-05 | 0.59.0 — ECL `!=` follows the official per-value reading; deterministic store order; audit fixes |
| 2026-12-10 | 0.60.0 — export input protection, normal-form cycle fix, module-version validation |
| 2026-12-15 | 0.61.0 — description ID filters, numeric active values, unassigned dates, and FHIR discovery of empty refsets |
| 2026-12-15 | 0.62.0 — GCI-entailed normal-form attributes, stricter ECL dialect/acceptability sets, OWL nesting-error precedence, and checked-arithmetic/crate-root guards |
| 2026-12-20 | 0.62.1 — maintenance release: local CI optimization scripts, site Schema.org JSON-LD and FAQ section, dependency refreshes, and doc harmonization |
| 2026-12-21 | 0.63.0 — `snomed-random` fictional releases, `snomed random`, clap-based CLI installed as `snomed` |
| 2026-12-22 | 0.64.0 — `snomed-random` renamed `snomed-fake`, facade features, Homebrew formula |
| 2026-12-23 | 0.64.1 — security release: bounded ECL depth, classification memory, and deep hierarchies |
| 2026-12-23 | 0.65.0 — audit fixes: release loading, normal forms, command-line failures; Windows binaries |
| 2026-12-24 | 0.65.1 — maintenance release: checked indexing, and tests for results nothing had checked |
| 2026-12-24 | 0.65.2 — classification no longer slows down when most concepts share one attribute type |
| 2026-12-24 | 0.66.0 — `snomed fake` picks and prints a random seed; faster classification |
| 2026-12-24 | 0.66.1 — ECL attribute names in parentheses; faster classification of long part-of chains |
| 2026-12-25 | 0.67.0 — normal forms, snapshot UUIDs, fake releases, export and ECL fixes |
| 2026-12-26 | 0.67.1 — rootless Podman FROM scratch OCI container archives, SBOMs, and provenance |
| 2026-12-27 | 0.68.0 — generated metadata, export diagnostics, and signed OCI bundles |
| 2026-12-29 | 0.69.0 — inactive parent validation, CLI overflow checks, and APT packages |
| 2026-12-30 | 0.70.0 — FHIR inline ValueSet.compose, ECL opt-in regex:, A#B alternate identifiers, and ^ [A, B] field selection |
| 2026-12-30 | 0.70.1 — Windows Chocolatey and Scoop packaging pipelines and OCI version sync |
| 2027-01-01 | 0.71.0 — audit fixes for ECL, classification, FHIR, and the loader; stricter validate |
| 2027-01-01 | 0.71.1 — bare `snomed` help specified and tested |

## Following updates

- **GitHub releases** — watch <https://github.com/snomed-rust/snomed-rust> and
  select *Releases only* for a notification per version.
- **crates.io** — <https://crates.io/crates/snomed> shows every published
  version.
- **The changelog** — [CHANGELOG.md](CHANGELOG.md) is written to be read, not
  generated from commit subjects.
- **The roadmap** — [plan.md](plan.md) carries direction by phase, and
  [tasks.md](tasks.md) carries what is scoped next. Both are in the repository
  and both are current; there is no separate published roadmap that could go
  stale.

## Press contact

| | |
|---|---|
| Contact | Joel Parker Henderson, maintainer |
| Email | joel@joelparkerhenderson.com |
| ORCID | [0009-0000-4681-282X](https://orcid.org/0009-0000-4681-282X) |
| Time zone | replies are best-effort; this is a one-person project with no press office |

**What is available on request:** an interview or background call, a technical
walkthrough, a review of a draft for factual accuracy, a quote, or a
high-resolution screen recording of the tool running. Fact-checking a draft is
genuinely welcome — a wrong claim about clinical terminology software is worse
for everyone than a late one.

**What is not available:** SNOMED CT release content, in any form, for any
purpose, including screenshots of real release data. See
[Reporting accurately](#reporting-accurately) below.

## Funding

[GitHub Sponsors](https://github.com/sponsors/joelparkerhenderson) is the
one real channel, as of 2026-08-28; there is no Open Collective. Sponsorship
isn't what would move this project furthest — see
[CONTRIBUTING.md's Money section](CONTRIBUTING.md#money) for what would —
but it's real and it's open.

## Boilerplate

Copy these rather than paraphrasing; they are written to be accurate at
whatever length you have room for.

**One line.** A dependency-free Rust library and command-line tool for working
with SNOMED CT release files locally.

**One sentence.** `snomed` is an open-source Rust workspace that parses SNOMED
CT RF2 release files, validates identifiers, builds an in-memory snapshot
store, answers hierarchy and subsumption queries, evaluates Expression
Constraint Language queries, provides FHIR terminology-service operations, and
performs EL-profile classification with necessary normal form generation — all
with no external dependencies.

**One paragraph.** SNOMED CT is the international clinical terminology used in
electronic health records, distributed as RF2 release files. Most tooling for
it is a terminology server: a long-running service backed by a search cluster,
which an application queries over the network. `snomed` takes the opposite
approach, providing the same core logic as a set of Rust libraries and a
command-line tool that run inside your own process, against a release
directory on your own disk. The libraries have zero external dependencies —
their software bill of materials is these crates and the Rust standard
library, and nothing else; the command-line tool adds only clap. It is developed specification-first: the normative rules live in a
`spec/` directory in the repository, the code cites the rule it implements,
and a test fails the build if a citation points at a rule that does not exist.
It is licensed `MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0` and contains no SNOMED CT content, which
remains licensed material obtained separately from SNOMED International.

## Facts a reporter is likely to need

- **What problem it addresses.** Terminology work that does not belong on a
  request path — batch validation, analytics pipelines, CI checks, migrations,
  research — currently requires either deploying a terminology server or
  issuing large numbers of network calls to one. This runs the same logic
  in-process instead.
- **Why "zero dependencies" is the notable claim.** In healthcare software,
  the dependency tree is itself subject to review: license audit, supply-chain
  risk, and clinical-safety assessment all scale with it. A library whose
  entire third-party surface is the language's standard library changes the
  cost of that review rather than the speed of the code.
- **What it is not.** Not a terminology server, not an authoring platform, not
  a browser, and not a replacement for Snowstorm. [COMPARISONS.md](COMPARISONS.md)
  states the limitations at length and names the tools that do those jobs.
- **Maturity.** Version 0.71.1, first published in August 2026, one
  maintainer, pre-1.0. [MAINTAINERS.md](MAINTAINERS.md) states the bus factor
  and the continuity position without softening, and is the right source for
  any risk framing.
- **Performance.** No head-to-head comparison against any other tool exists.
  [BENCHMARKS.md](BENCHMARKS.md) reports this project measured against itself,
  with method and machine stated. Please do not write a speed comparison from
  those numbers; there is nothing there to compare against.
- **AI disclosure.** This project is developed with agentic AI coding
  assistance under a named accountable human, disclosed in full in
  [AI_STATEMENT.md](AI_STATEMENT.md), including its limitations. The software
  itself contains no AI and performs no inference.

## Reporting accurately

Three things get written wrong about projects in this space, so they are
stated here plainly:

1. **No affiliation or endorsement.** SNOMED® and SNOMED CT® are registered
   trademarks of SNOMED International. This project is independent, and is not
   affiliated with, endorsed by, or certified by SNOMED International, HL7, or
   any national release centre. Please do not describe it as an official,
   approved, or certified implementation, because it is none of those.
2. **No SNOMED CT content is included.** The repository contains code only.
   Readers need their own Affiliate license to obtain release files
   (<https://www.snomed.org/get-snomed>). A story implying the terminology
   itself is being distributed freely here would be wrong, and would matter.
3. **"Zero dependencies" means external crates.** The software depends on the
   Rust standard library and on a Rust toolchain, and reads data it does not
   provide. The claim is about third-party packages, and is checkable with
   `cargo tree`.

If something published about this project is inaccurate, a correction request
goes to the email above and will be answered with the underlying evidence
rather than a restatement.

## Speaking and events

The maintainer is available for conference talks, meetups, working-group
sessions, and technical briefings on the topics this project touches:
implementing an EL description-logic classifier from the literature, the
engineering case for dependency-free healthcare libraries, specification-driven
development with machine-checked citations, and local-first terminology
tooling. Enquiries to the email above.

Related material lives in [help/outreach/index.md](help/outreach/index.md),
which is the project's own research on where this work is worth presenting.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
