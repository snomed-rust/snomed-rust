---
name: snomed-rust-skill
description: Help someone use snomed-rust, a Rust workspace (zero-dependency libraries) for SNOMED CT - parse RF2 release files, validate SCTIDs, build an in-memory snapshot store with hierarchy/subsumption queries, evaluate ECL, answer FHIR $lookup/$subsumes/$expand, parse OWL axioms and classify them, generate fictional fake releases, via the `snomed` crates or the `snomed` binary (crate `snomed-cli`). Use when a task involves SNOMED CT data or identifiers in Rust, RF2 files, ECL expressions, or the snomed CLI commands. Not for changing this repository itself - see snomed-rust-maintainer-skill.
---

# snomed-rust-skill - using the snomed crates and snomed-cli

A local-first Rust workspace (version 0.68.x, development MSRV 1.99, no external dependencies in the libraries, only clap in the CLI, no `unsafe`).
It ships **no SNOMED CT content**: RF2 release files are licensed material you obtain under your
own affiliate license (national release centre, e.g. NLM in the US). Never commit release files.
SNOMED(R) and SNOMED CT(R) are registered trademarks of IHTSDO / SNOMED International; this is an
independent work. Maintaining the repo itself is the sibling `snomed-rust-maintainer-skill`.

## Crates (all released together at one shared version)

| Crate | Use it for |
| --- | --- |
| `snomed` | Facade: re-exports everything plus `snomed::prelude::*`. Start here. |
| `snomed-core` | `SctId` (Verhoeff-validated), `MemberId` (member UUID), `EffectiveTime`, component structs (incl. `AlternateIdentifier`), constants |
| `snomed-rf2` | RF2 file-name parsing, release types, streaming typed `Rf2Reader` |
| `snomed-store` | `SnapshotStore` builder, IS-A hierarchy, subsumption, `HistoryStore` (point-in-time) |
| `snomed-ecl` | Expression Constraint Language lexer/parser/evaluator |
| `snomed-fhir` | `$lookup`, `$subsumes`, `$expand` building blocks (no HTTP server here) |
| `snomed-owl` | OWL 2 functional-syntax subset parser (OWL Expression refset) |
| `snomed-classify` | EL subsumption classifier + necessary normal form |
| `snomed-fake` | seeded, fictional fake releases (spec/15) |
| `snomed-cli` | the `snomed` binary |

```sh
cargo add snomed                 # or pick layers: snomed-core, snomed-rf2, snomed-store, ...
brew install snomed-rust/tap/snomed   # the binary on macOS, Linux
sudo apt install snomed               # the binary on Debian, Ubuntu (after adding the APT repo; see INSTALL.md)
winget install snomed                 # the binary on Windows, once Microsoft accepts the package
cargo install snomed-cli              # the binary on any system with Rust
bin/container-build && bin/container-run sctid 22298006  # rootless Podman FROM scratch OCI container (docs/containers.md)
```

## The CLI (verified `snomed --help`; `cargo install snomed-cli` installs `snomed`)

```sh
snomed sctid 22298006                       # validate an SCTID; needs no data (install smoke test)
snomed load <release-dir> [--full]          # summary; Snapshot view by default, --full = Full view
snomed lookup <release-dir> <id>            # FSN, synonyms, parents, children
snomed ecl <release-dir> '<< 404684003'     # evaluate an ECL expression (quote it)
snomed export <rf2-file> [out.ndjson]       # one RF2 file to NDJSON
snomed export <release-dir> <out-dir> [--full]
snomed validate <release-dir> [--full] [--module-version <id>=<YYYYMMDD>]...  # referential integrity, acyclicity, rootless concepts, module dependencies
snomed classify <release-dir> [concept-id] [--full]
snomed nnf <release-dir> [concept-id] [--full]   # necessary normal form
snomed fake <out-dir> [--concepts N] [--seed N]  # write a fictional RF2 release to practise on (no licence needed); prints its random seed, --seed N repeats it
```

`<release-dir>` is an unzipped RF2 release (the loader walks recursively). A full International
Snapshot needs roughly 2-4 GB of RAM because the store is in memory.

## Library quick start

```rust
use snomed::prelude::*;
let id = SctId::parse("22298006")?;                      // check digit validated
let mut b = SnapshotStore::builder();
for c in Rf2Reader::<_, Concept>::new(std::io::BufReader::new(std::fs::File::open(path)?))? {
    b.add_concept(c?);                                   // add descriptions, relationships, refsets the same way
}
let store = b.build();
let is_a = store.subsumes(SctId::parse("404684003")?, id);
```

For tests, make ids with `SctId::compose(...)` (item >= 1000) instead of hand-typing; invalid
hand-typed ids fail the check digit. Errors are typed enums (`SctIdError` etc.), never panics.

## Learn by running (no data needed)

```sh
cargo run --example tutorial -p snomed     # six-step walkthrough on a tiny hand-written release
```

## Docs

`README.md`, `INSTALL.md`, `docs/tutorial.md`, `docs/troubleshooting.md` (errors/FAQ), `index.md`
(docs map), per-crate READMEs, `spec/` (normative distillation of RF2/ECL/FHIR/OWL rules; `spec/10-ecl*.md`
for supported ECL, `spec/10-ecl-unimplemented.md` for what is not), `COMPARISONS.md`, `BENCHMARKS.md`,
`llms.txt`. API docs: <https://docs.rs/snomed>. Site: <https://snomed-rust.github.io>.

## Troubleshooting

- `SctId::parse` fails: `CheckDigit`, `InvalidLength` (SCTIDs are 6-18 digits), `NonDigit`, `LeadingZero`
  mean the id is genuinely malformed.
- Empty results: you loaded the Snapshot view but need history (`--full` / `HistoryStore`), or the
  language refset was not added so preferred terms are missing.
- Out of memory: load a filtered subset or a national extension; the store is fully in memory.
- ECL construct rejected: check `spec/10-ecl-unimplemented.md` before assuming a bug.
- Results are deterministic across processes (sorted), so diff outputs between runs safely.
