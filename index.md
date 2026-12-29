# Documentation index

This repository's documentation is layered by the question it answers.
Start here rather than guessing which file to open:

| Layer | Answers | Where |
|---|---|---|
| **Specs** | "What is this format/language/algorithm supposed to do, normatively?" | [`spec/*.md`](spec/README.md) |
| **Crate READMEs** | "How do I use this crate's API?" (with runnable examples) | `snomed*/README.md` |
| **Role playbooks** | "I'm about to change this crate — what conventions/gotchas apply?" | [`agents/*.md`](agents) |
| **Agent skills** | "I'm using an AI coding agent against this repo — what should it know?" | [`snomed-rust-skill`](skills/snomed-rust-skill/SKILL.md) (using the toolkit), [`snomed-rust-maintainer-skill`](skills/snomed-rust-maintainer-skill/SKILL.md) (changing this repo's own code; symlinked from `.claude/skills/`) |
| **Tutorial** | "I'm new — walk me through it step by step." | [`docs/tutorial.md`](docs/tutorial.md) |
| **Troubleshooting** | "I hit an error / something looks wrong — is this expected?" | [`docs/troubleshooting.md`](docs/troubleshooting.md) |
| **Project policies** | "What Rust version, how is this verified beyond unit tests, what breaks downstream?" | full table in [`spec/README.md`](spec/README.md); most worth knowing up front: [`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md), [`spec/rust-fuzz.md`](spec/rust-fuzz.md), [`spec/rust-bench.md`](spec/rust-bench.md), [`spec/rust-coverage.md`](spec/rust-coverage.md), [`spec/rust-checked-arithmetic/index.md`](spec/rust-checked-arithmetic/index.md), [`spec/rust-api-stability.md`](spec/rust-api-stability.md), [`spec/rust-no-unsafe/index.md`](spec/rust-no-unsafe/index.md), [`spec/professionalization/index.md`](spec/professionalization/index.md) |

Plus two process documents that aren't reference material:
[`plan.md`](plan.md) (the roadmap by phase, with the *why* behind
non-obvious decisions — the closed phases' full narrative lives in
[`docs/plan-archive.md`](docs/plan-archive.md)) and [`tasks.md`](tasks.md)
(the execution checklist, more granular than `plan.md`, with its own
[archive](docs/tasks-archive.md)).

And a set of root documents answering the questions an evaluator, adopter, or
journalist asks before reading any code:

| Question | Where |
|---|---|
| "How do I install and run this?" | [`INSTALL.md`](INSTALL.md) |
| "What are the terms, and what do they cover?" | [`LICENSE.md`](LICENSE.md), [`CITATION.cff`](CITATION.cff) |
| "How does this compare to Snowstorm, hermes, and the rest — and what does it *not* do?" | [`COMPARISONS.md`](COMPARISONS.md) |
| "How fast is it, measured how, on what?" | [`BENCHMARKS.md`](BENCHMARKS.md) |
| "Who maintains this, and what happens if they stop?" | [`MAINTAINERS.md`](MAINTAINERS.md), [`CODEOWNERS`](CODEOWNERS) |
| "What changed, and what should I write about it?" | [`CHANGELOG.md`](CHANGELOG.md), [`NEWS.md`](NEWS.md) |
| "How is AI used to build this, and who is accountable?" | [`AI_STATEMENT.md`](AI_STATEMENT.md) |
| "How can I help, and what would help most?" | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| "What is this project unsure about, and can I settle it?" | [`RFC.md`](RFC.md) |
| "Who decides, and what constrains them?" | [`GOVERNANCE.md`](GOVERNANCE.md) |
| "How do I report a vulnerability, and what counts as one?" | [`SECURITY.md`](SECURITY.md) |
| "What does this do with patient data, and where is cryptography used?" | [`PHI.md`](PHI.md), [`docs/cryptography.md`](docs/cryptography.md) |
| "Where is this work worth presenting?" | [`help/outreach/index.md`](help/outreach/index.md) |

`spec/*.md` is the **normative single source of truth**: when code and a
spec disagree, one of them is a bug — fix the spec first if the official
SNOMED CT specification actually says something different, otherwise fix
the code. Crate READMEs and agents/*.md exist to make that source of
truth *usable*; they should never state something spec/*.md doesn't
already establish.

That relationship is enforced, not merely asserted: code and docs cite
rules as `spec/NN rule M`, and
[`snomed/tests/spec_citations/mod.rs`](snomed/tests/spec_citations/mod.rs)
walks the repository on every `cargo test`, failing if any citation names
a rule that no longer exists. Renumbering a spec therefore cannot leave
stale pointers behind in silence.

## Spec → crate map

| Spec | Crate(s) |
|---|---|
| [01-overview.md](spec/01-overview.md) — RF2 goals, scope | all crates |
| [02-release-types.md](spec/02-release-types.md) — Full/Snapshot/Delta | `snomed-rf2`, `snomed-store` |
| [03-file-naming.md](spec/03-file-naming.md) — release file naming | `snomed-rf2::filename` |
| [04-sctid.md](spec/04-sctid.md) — SCTID structure, Verhoeff check digit | `snomed-core::sctid` |
| [05-concept-file.md](spec/05-concept-file.md) | `snomed-core`, `snomed-rf2` |
| [06-description-file.md](spec/06-description-file.md) | `snomed-core`, `snomed-rf2` |
| [07-relationship-file.md](spec/07-relationship-file.md) | `snomed-core`, `snomed-rf2` |
| [07-identifier-file.md](spec/07-identifier-file.md) — alternate identifiers | `snomed-core`, `snomed-rf2`, `snomed-store`, `snomed-cli` |
| [08-refset-files.md](spec/08-refset-files.md) — every refset pattern | `snomed-rf2::refset`, `snomed-store` |
| [09-versioning.md](spec/09-versioning.md) — snapshot/history semantics | `snomed-store` |
| [10-ecl.md](spec/10-ecl.md) — Expression Constraint Language: grammar, operators, **and every ECL rule number** | `snomed-ecl` |
| [10-ecl-refinements.md](spec/10-ecl-refinements.md) — ECL `:` attribute-value constraints | `snomed-ecl` |
| [10-ecl-set-operators.md](spec/10-ecl-set-operators.md) — ECL top/bottom set operators and history supplements | `snomed-ecl` |
| [10-ecl-filters.md](spec/10-ecl-filters.md) — ECL `{{ C }}`/`{{ D }}` filter constraints | `snomed-ecl` |
| [10-ecl-member-filters.md](spec/10-ecl-member-filters.md) — ECL `{{ M }}` member filter constraints | `snomed-ecl` |
| [10-ecl-unimplemented.md](spec/10-ecl-unimplemented.md) — ECL constructs still rejected, and why | `snomed-ecl` |
| [11-fhir.md](spec/11-fhir.md) — `$lookup`/`$subsumes`/`$expand` | `snomed-fhir` |
| [12-owl.md](spec/12-owl.md) — OWL Expression refset axiom syntax | `snomed-owl` |
| [13-classification.md](spec/13-classification.md) — EL subsumption | `snomed-classify` |
| [14-necessary-normal-form.md](spec/14-necessary-normal-form.md) — RF2 relationship generation | `snomed-classify` |
| [15-fake.md](spec/15-fake.md) — fake fictional releases | `snomed-fake`, `snomed-cli` |
| [16-cli.md](spec/16-cli.md) — command-line streams, errors, and exit status | `snomed-cli` |

Twenty-five further `spec/` files are project policy rather than a distillation
of an external specification, and bind the same way:

| Policy | Covers | Lives in |
|---|---|---|
| [rust-msrv-n-minus-2/](spec/rust-msrv-n-minus-2/index.md) | MSRV = current stable Rust minus two | `Cargo.toml`, CI `msrv` job |
| [rust-fuzz.md](spec/rust-fuzz.md) | fuzz targets, the no-panic invariant, seed corpora | `fuzz/` (outside the workspace) |
| [rust-bench.md](spec/rust-bench.md) | criterion benchmarks: what is measured, and how | `benches/` (outside the workspace) |
| [rust-coverage.md](spec/rust-coverage.md) | 100% exact production regions/functions/lines/branches coverage gate | `.github/workflows/ci.yml`, `bin/check-production-coverage` |
| [rust-checked-arithmetic/](spec/rust-checked-arithmetic/index.md) | checked arithmetic, overflow policy, and input validation rules | `Cargo.toml`, `clippy.toml`, `snomed/tests/checked_arithmetic/`, every crate |
| [rust-api-stability.md](spec/rust-api-stability.md) | which public enums are `#[non_exhaustive]` | every crate's public enums |
| [rust-no-unsafe/](spec/rust-no-unsafe/index.md) | no `unsafe`, enforced by `#![forbid(unsafe_code)]` | every crate root (`snomed/tests/crate_roots/`) |
| [licenses/](spec/licenses/index.md) | multi-license policy and verbatim texts | `Cargo.toml`, `LICENSE.md`, `LICENSES/` |
| [professionalization/](spec/professionalization/index.md) | verified plans, accurate special files, CI-backed claims, trademark notice presence | root documents, `help/`, crate rustdoc, CI |
| [agents-directory-name-is-lowercase/](spec/agents-directory-name-is-lowercase/index.md) | agent instruction directories are named `agents`, lowercase | `agents/` |
| [post-quantum-cryptography/](spec/post-quantum-cryptography/index.md) | cryptography inventory, unlisted-dependency guard, and measurements | `docs/cryptography.md`, `snomed/tests/crypto_inventory/` |
| [serial-comma/](spec/serial-comma/index.md) | English-language prose uses the serial comma | every prose document |
| [special-files-for-public-repos/](spec/special-files-for-public-repos/index.md) | the special files a public repository carries at its root | the root documents |
| [docs-budget-and-links/](spec/docs-budget-and-links/index.md) | 40 KB per-document budget; every relative link resolves | `bin/check-docs`, CI `docs` job |
| [free-open-source-funding/](spec/free-open-source-funding/index.md) | funding channels this project accepts, and how to tell a real one from a speculative one | `.github/FUNDING.yml`, `CONTRIBUTING.md`, `NEWS.md` |
| [trusted-publishing/](spec/trusted-publishing/index.md) | why `cargo publish` stays manual, and the criteria for switching to OIDC-based CI publishing | `MAINTAINERS.md`, `SECURITY.md`, `plan.md` |
| [ai-release-authority/](spec/ai-release-authority/index.md) | the objective, checkable criteria an agentic AI session uses to decide a release is ready and publish it, without asking per release | `AI_STATEMENT.md`, `GOVERNANCE.md`, `MAINTAINERS.md` |
| [dependabot/](spec/dependabot/index.md) | Dependabot security updates enabled at the repo level, plus scheduled update PRs | repo settings, `.github/dependabot.yml` |
| [llms-json-and-llms-txt/](spec/llms-json-and-llms-txt/index.md) | AI guidance helper files — `llms.json`/`llms.txt`, a curated map of the project's most important content | `llms.json`, `llms.txt`, `snomed-rust.github.io/static/` |
| [node-current-version/](spec/node-current-version/index.md) | the GitHub Pages site's Node.js version: current major (26), enforced at CI and install time | `snomed-rust.github.io/.github/workflows/deploy.yml`, `package.json`, `pnpm-workspace.yaml`, `.npmrc` |
| [monorepo-github-pages/](spec/monorepo-github-pages/index.md) | the GitHub Pages site publishes via `git subtree` to a read-only sibling repo, never edited directly | `Makefile`, `snomed-rust.github.io/README.md` |
| [tests/optimizations/](spec/tests/optimizations/index.md) | local CI and test optimizations: crate-closure scoping, smoke profile, clean-room runner sanitization, and multi-mirror push deduplication | `.config/nextest.toml`, `bin/ci-changes`, `bin/ci-local`, `.githooks/pre-push`, `Makefile` |
| [release-binaries/](spec/release-binaries/index.md) | prebuilt CLI release archives, checksums, attestations, Homebrew bottles, signed APT packages, and winget manifests | `.github/workflows/release.yml`, `packaging/`, `bin/release-archive` |
| [containerization-with-podman/](spec/containerization-with-podman/index.md) | rootless Podman, `Containerfile`, `FROM scratch` OCI image, supply-chain independence, SBOM/provenance/signing, and offline verification | `Containerfile`, `packaging/container/`, `bin/container-*`, `docs/containers.md` |
| [cargo-dist/](spec/cargo-dist/index.md) | `cargo-dist` `0.33.1` configuration, pinned installer, and `dist plan` check | `dist-workspace.toml`, `Cargo.toml`, `bin/install-cargo-dist`, `bin/check-dist`, `.github/workflows/ci.yml` |

`snomed` (the facade) sits on top of every crate above rather than implementing a spec of its own — see [`snomed/README.md`](snomed/README.md).

## A worked example spanning five crates

Every crate README shows that crate in isolation. This is the thing none
of them show individually: loading a release, querying it with ECL,
classifying its stated OWL content, and answering a FHIR `$expand` over
the result — one continuous pipeline. (Illustrative — assumes an unzipped
RF2 release directory at `./release/Snapshot`; not a compiled doctest, since it
needs real release data this repository can't ship, per the license
note in the root [`README.md`](README.md).)

```rust
use snomed::prelude::*;

// 1. snomed-store: load the release into a snapshot.
let mut builder = SnapshotStore::builder();
builder.load_release_dir(std::path::Path::new("./release/Snapshot"), ReleaseType::Snapshot)?;
let store = builder.build();

// 2. snomed-ecl: everything under Clinical finding, minus Disease.
let expr = parse_ecl("<< 404684003 MINUS << 64572001")?;
let matches = evaluate_ecl(&expr, &store);

// 3. snomed-owl + snomed-classify: parse the release's stated OWL axioms
//    and compute their necessary normal form (spec/14) — the minimal
//    RF2 Relationship rows they imply, not just what's stated directly.
let axioms: Vec<Axiom> = store
    .all_owl_expression_members()
    .filter(|m| m.core.refset_id != constants::OWL_ONTOLOGY_REFSET)
    .filter_map(|m| parse_owl(&m.owl_expression).ok())
    .collect();
let nnf_report = necessary_normal_form(&axioms);

// 4. snomed-fhir: the same ECL expression as a FHIR implicit ValueSet
//    $expand, over the same store.
let expansion = expand(
    &store,
    "http://snomed.info/sct?fhir_vs=ecl/<< 404684003 MINUS << 64572001",
    &ExpandOptions::default(),
)?;

assert_eq!(matches.len(), expansion.total);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The last assertion isn't incidental: `snomed-ecl`'s evaluator and
`snomed-fhir`'s `$expand` are two independent consumers of the exact same
`SnapshotStore` primitives (spec/09), so the same query through either
path returns the same set — this is what "single source of truth" means
in practice, not just for documentation but for the code itself.

This is the compressed version. For the same pipeline broken into six
runnable steps with real captured output and prose explaining *why*
at each one, see [`docs/tutorial.md`](docs/tutorial.md) — and its
companion, [`snomed/examples/tutorial.rs`](snomed/examples/tutorial.rs),
which you can actually run: `cargo run --example tutorial -p snomed`.

## Where to go next

- New to the project? Start with the root [`README.md`](README.md)'s
  quick start, then [`docs/tutorial.md`](docs/tutorial.md) for a
  guided, runnable walkthrough, then this file's spec → crate map for
  whichever piece you're touching.
- Hit an error, or something looks wrong? Check
  [`docs/troubleshooting.md`](docs/troubleshooting.md) before assuming
  it's a bug — many "errors" here are intentional (typed, never silent)
  rejections of unsupported input.
- About to change behavior? Read that crate's `spec/NN-*.md` first (it's
  normative), then its `agents/*-engineer.md` (conventions/gotchas
  specific to that crate), then its `snomed*/README.md` (so your change
  doesn't silently make the README's examples stop compiling).
- Changing a parser or an algorithm? There is probably a fuzz target for
  it in `fuzz/fuzz_targets/` asserting the spec properties your change
  has to keep, and a criterion benchmark in `benches/benches/` that says
  what it used to cost — see [`spec/rust-fuzz.md`](spec/rust-fuzz.md) and
  [`spec/rust-bench.md`](spec/rust-bench.md).
- Curious why something is the shape it is, or what's planned next?
  [`plan.md`](plan.md) has the phase-by-phase history and reasoning;
  [`tasks.md`](tasks.md) has the granular done/next checklist.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
