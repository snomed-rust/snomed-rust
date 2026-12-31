# snomed-cli

SNOMED® command line interface.

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work.

A command-line interface over the `snomed` workspace. Installing it gives you
one binary, **`snomed`**, which can:

- validate an SCTID;
- sanity-check an RF2 release directory;
- look up a concept's neighborhood;
- run an ECL query;
- export RF2 to NDJSON;
- classify a release's OWL axioms, or compute their necessary normal form;
- write a fake, fictional release to try all of the above on.

All of it works from the terminal, without writing Rust.

## Install / run

```sh
brew install snomed-rust/tap/snomed   # macOS, Linux: prebuilt binary
sudo apt install snomed               # Debian, Ubuntu: signed APT repo (see INSTALL.md)
winget install snomed                 # Windows: prebuilt binary
cargo install snomed-cli              # any system with Rust
snomed --help
```

If winget does not find it, Microsoft has not accepted the package yet:
download the Windows archive from the
[releases page](https://github.com/snomed-rust/snomed-rust/releases) instead.

From the workspace root, during development:

```sh
cargo run -p snomed-cli -- <subcommand> [args...]
cargo build -p snomed-cli --release && ./target/release/snomed <subcommand> [args...]
```

No SNOMED CT release? Generate a fictional one and use it like the real thing:

```sh
snomed fake ./release --concepts 2000
snomed validate ./release
snomed lookup ./release 138875005
snomed ecl ./release "<< 138875005"
```

## Subcommands

```
snomed sctid <ID>                                  validate an SCTID and show its structure
snomed load <RELEASE_DIR> [--full]                 load a release directory, print a summary
snomed lookup <RELEASE_DIR> <ID>                   look up a concept: FSN, synonyms, parents, children
snomed ecl <RELEASE_DIR> <EXPRESSION> [--alias <NAME>=<SCTID>]...
                                                   evaluate an ECL expression (quote it)
snomed export <RF2_FILE> [OUTPUT_FILE]             convert one RF2 file to NDJSON (stdout if no output file)
snomed export <RELEASE_DIR> <OUTPUT_DIR> [--full]  convert every exportable file in a release directory
snomed validate <RELEASE_DIR> [--full] [--module-version <ID>=<YYYYMMDD>]...
snomed classify <RELEASE_DIR> [CONCEPT_ID] [--full]
snomed nnf <RELEASE_DIR> [CONCEPT_ID] [--full]
snomed fake <OUTPUT_DIR> [--seed N] [--concepts N] [--top-level N] [--attribute-types N]
              [--refsets N] [--attribute-percent P] [--defined-percent P]
              [--first-item N] [--effective-time YYYYMMDD] [--releases N]
snomed help [SUBCOMMAND]
```

`<release-dir>` is an unzipped RF2 release directory (i.e. the folder
containing `Terminology/` and `Refset/`, or the top of a release with
`Snapshot/`/`Full`/`Delta` subfolders — the loader walks recursively, so
either works). `load`/`lookup`/`ecl` read the **Snapshot** view by default;
`load --full` reads the **Full** view instead.

### Output, errors, and exit status

Standard output carries only the answer, and the same command on the same
input always prints the same bytes. Elapsed time and, except for `load`, the
summary of loaded and skipped files go to standard error; add `2>/dev/null`
to hide them.

A command with nothing to answer from fails: no release files, no concepts, no
readable OWL axiom, or an unknown concept for `lookup`. A query that matches nothing
in a loaded release succeeds with `0 match(es)`. The exit status is 0 on
success and 1 on any error. The rules are in `spec/16-cli.md`.

### `sctid`

```sh
$ snomed sctid 22298006
22298006
  component type: Concept
  format:         short (International)
  partition:      00
  item id:        22298
  check digit:    6
```

No release directory needed — pure SCTID structural validation.

### `load`

```sh
$ snomed load ./SnomedCT_InternationalRF2_PRODUCTION_20250801T120000Z/Snapshot
loaded <N> file(s), skipped <M>
  skipped <path>: Readme.txt: not an RF2 release file name
  ...
concepts: <count> (<active count> active)
```

(The skipped files are part of `load`'s answer; elapsed time goes to standard
error.) (Illustrative shape — actual counts depend on the release loaded; see
`snomed-store/examples/benchmark_synthetic_release.rs` and `plan.md`
Phase 4 for real timing numbers at International-Edition scale.)

Loads the directory through the same path a real consumer would use, and
reports what got skipped and why — a quick way to sanity-check that a
release directory is laid out as expected before writing code against it.
This is "did it load cleanly", not deep semantic validation — for dangling
references and cyclic hierarchy, see `validate` below.

### `lookup`

```sh
$ snomed lookup ./Snapshot 22298006
22298006  active=true  module=900000000000207008
  FSN: Myocardial infarction (disorder)
  synonym: Heart attack
  parents:
    <sctid>  <FSN of each direct parent>
  children:
    <sctid>  <FSN of each direct subtype>
```

(`parents`/`children` sections are only printed when non-empty; exact
contents depend on the loaded release.)

### `ecl`

```sh
$ snomed ecl ./Snapshot "<< 404684003 MINUS << 64572001"
<N> match(es)
404684003  Clinical finding (finding)
...
```

Pass the expression as a single (shell-quoted) argument.

`^ *` evaluates to every referenced component of every refset in the
release — which for a full International Edition is dominated by the
Language refsets' *description* ids, not concepts (spec/10's "`^` returns
referenced components, whatever their type").

Dot notation returns attribute *values* rather than a subset of the focus
set, which is worth knowing before you read the output — the ids that come
back are not descendants of what you asked about:

```sh
$ snomed ecl ./Snapshot "< 19829001 . 116676008"
```

A field selection that is not a set of concepts, such as
`^ [mapTarget] 447562003`, prints `N row(s)` and then one line of
tab-separated `name=value` pairs per reference set member (spec/16 rule 8).

`--alias NAME=SCTID` names an identifier scheme, so that `NAME#code` finds
the component with that alternate identifier. Repeat it for more schemes.

`regex:` search terms need the opt-in `regex` feature:
`cargo install snomed-cli --features regex`.

### `export`

```sh
$ snomed export sct2_Concept_Snapshot_INT_20250801.txt
{"id":"138875005","effectiveTime":"20190731","active":true,"moduleId":"900000000000207008","definitionStatusId":"900000000000074008"}
{"id":"404684003","effectiveTime":"20190731","active":true,"moduleId":"900000000000207008","definitionStatusId":"900000000000074008"}
...

$ snomed export sct2_Concept_Snapshot_INT_20250801.txt concepts.ndjson
wrote 361763 line(s) to concepts.ndjson
```

(The two JSON lines above are real output, verified by running `export`
against a tiny hand-written two-row Concept file; the file name and the
`wrote N line(s)` count in these examples are illustrative.)

Single-file mode auto-detects the record type from the file name the same
way `load` does internally. Every RF2 record type this workspace can
parse is exportable — the three core component types,
`RelationshipConcreteValue`, `AlternateIdentifier`, and all 18 refset types (spec/08), including
MRCM and Ordered/Annotation. Single-file export rejects unsupported
content. Directory export names skipped files and explains why. The
binary streams NDJSON to stdout, so an error can leave a partial stream. SCTIDs, UUIDs, and `effectiveTime` are always
rendered as JSON **strings**, never numbers — SCTIDs can reach 18 digits,
well past where JSON numbers keep exact precision in common consumers
(JavaScript's `JSON.parse`, `jq` in some modes). Only genuinely small
bounded integers (`relationshipGroup`, `mapGroup`, `mapPriority`, `order`,
`attributeOrder`, `descriptionLength`) come through as JSON numbers.

An export never writes over its input, and it replaces an output file only
once all of it is written: after an error the old file remains. In directory
mode this holds for each file, not for the directory as a whole.

`export` also has a **whole-release-directory** mode, auto-detected when
the first argument is a directory rather than a file:

```sh
$ snomed export ./Snapshot ./ndjson-out
exported 2 file(s), skipped 0 to ./ndjson-out
$ ls ./ndjson-out
sct2_Concept_Snapshot_INT_20190731.ndjson
sct2_Relationship_Snapshot_INT_20190731.ndjson
```

(Real output, verified against a tiny hand-written two-file Snapshot
release.) Every exportable file under `<release-dir>` is converted and
written as `<file-stem>.ndjson` flattened into `<output-dir>`. If two
exportable files share a stem, the command names both inputs and exits
before writing any output files. `--full` switches to the Full view,
as in `load` and `validate`. Content types with no
exporter yet are skipped and reported by name, exactly like `load`'s
`LoadReport`; malformed data inside a recognized file is a hard error, also
like `load`. This mode is a thin wrapper around `snomed_store::
list_all_release_files_with_skips` plus the same per-file dispatch
single-file mode uses — it walks once across views, protects
non-target-view inputs, and reports malformed filenames while keeping the
directory-walking and release-view-filtering logic in `snomed-store` rather
than duplicating it here (see `agents/cli-engineer.md`).

### `validate`

```sh
$ snomed validate ./Snapshot
no issues found (<count> concepts checked)
```

Or, when it finds something:

```sh
$ snomed validate ./Snapshot
1 issue(s) found:
  dangling relationship source references (1):
    2002021
```

(Both blocks above are real output, verified against tiny hand-written
Concept/Relationship files — one clean, one with a relationship whose
`sourceId` doesn't resolve to a loaded concept; only the count in the first
block is illustrative.) Checks referential integrity
(every description's `conceptId`, every relationship's `sourceId`/
`destinationId`, resolve to a loaded concept), IS-A acyclicity (no
concept sits on a cycle in the active inferred `116680003 |is a|` graph —
spec/07 rule 3), active non-root concepts with no IS-A parent
(`rootless_concepts`) or with only inactive parents
(`concepts_with_only_inactive_parents`, spec/07 rule 2), and module dependencies (spec/08
rule 5, distinguishing unsatisfied dependencies from unverified ones when
no authoritative version is declared via `--module-version
<id>=<YYYYMMDD>`). Findings are grouped by category, each listing the ids
of the offending components. Two different rows for one version of one
component, member, or alternate identifier are a finding too (spec/09 rule
5). Concrete-value relationships contribute a
source reference. Skipped files that are named as release files are listed as
"not checked", which does not by itself make `validate` fail. A release with missing concept rows still reports the
offending relationship and description ids. Reference set members whose
`referencedComponentId`, or annotated member, is not loaded are listed by
member id (spec/08 rule 6), so an extension loaded without its base reports
its references into the base.

### `classify`

```sh
$ snomed classify ./Snapshot 22298006
OWL axioms: 2 parsed, 0 failed to parse
22298006 is entailed to be subsumed by 2 concept(s):
  64572001  Disease (disorder)
  404684003  Clinical finding (finding)
```

(Real output, verified against a tiny hand-written release with two OWL
axioms — `SubClassOf(:22298006 :64572001)` and
`SubClassOf(:64572001 :404684003)` — where `404684003` is *not* stated
directly on `22298006`; it only shows up because `snomed-classify`
actually ran the completion algorithm, not because it echoed a stated
axiom.)

A concept that the release neither loads nor names in an axiom is an error,
here and in `nnf`.

Without a `concept-id`, prints a summary instead:

```sh
$ snomed classify ./Snapshot
OWL axioms: 2 parsed, 0 failed to parse
3 concept(s) classified, 3 entailed subsumption pair(s) total
```

Parses every active `OWLExpression` refset member in the loaded release
— skipping `762103008 |OWL ontology reference set|` header rows (`spec/12`)
— via `snomed-owl`, and runs `snomed-classify`'s EL completion algorithm
over the result (`spec/13`). A row that fails to parse (an OWL construct
`snomed-owl` doesn't support yet) is skipped and reported by
`referencedComponentId`, not a hard error — same philosophy as `load`:
one bad row shouldn't block classifying everything else. Likewise, any
construct `snomed-classify` recognizes but doesn't model
(`ReflexiveObjectProperty`, `SubDataPropertyOf`, `DataHasValue`) is
counted and reported, never silently dropped. Both failure lists cap at
5 shown entries with a "... and N more" tail for large releases.

### `nnf`

```sh
$ snomed nnf ./Snapshot 22298006
OWL axioms: 2 parsed, 0 failed to parse
22298006 necessary normal form:
  is-a (1):
    64572001  Disease (disorder)
  attributes (0):
```

(Real output, verified against the same two-axiom release `classify`'s
example uses. Note the difference: `classify 22298006` shows **both**
`64572001` and `404684003` as entailed supertypes, since it answers "is A
subsumed by B" for every B; `nnf 22298006` shows only `64572001` as an
`is-a` line, since `404684003` is transitively redundant — implied by
`64572001` already, so keeping it as a direct parent would be redundant.
That's necessary normal form's whole point: the minimal set RF2 would
actually ship, not everything entailed.)

Without a `concept-id`, prints a summary instead:

```sh
$ snomed nnf ./Snapshot
OWL axioms: 2 parsed, 0 failed to parse
3 concept(s), 2 proximal parent(s), 0 attribute(s) total
```

Computes `snomed-classify`'s necessary normal form (spec/14) over the
same OWL axioms `classify` collects — proximal (non-redundant) entailed
parents, plus role-grouped, redundancy-reduced attributes. Attribute
lines show `group <N>: <type> (<name>) = <destination> (<name>)`, with
`group 0` for ungrouped attributes. Parse failures and unmodeled
constructs (now also including a stated attribute whose filler isn't a
plain concept) are reported the same way `classify` reports them. A form that
omits a concrete value or an unmodeled attribute is marked `incomplete`, and
the summary counts such forms.

### `fake`

```sh
$ snomed fake ./release --concepts 300 --seed 9
wrote 6 file(s) to ./release
  concepts:               329
  descriptions:           658
  inferred relationships: 1240 (330 IS-A)
  OWL axioms:             328
  language members:       658
  simple refset members:  130
  seed:                   9
```

(The counts above are real output for these options. The same options and seed
always write the same bytes, so you will see exactly these numbers.)

Without `--seed`, each run picks a random seed and writes a different release.
It prints the seed, so any run can be repeated: give the same options and that
`--seed`.

Writes a seeded, fictional RF2 Snapshot release (`snomed-fake`, spec/15).
It holds the root and 14 metadata concepts, top-level hierarchies, a random
hierarchy below them, attribute types, simple refsets, FSNs and synonyms, one
OWL axiom per non-root concept, and the inferred relationships. Those are the necessary
normal form of the axioms, which is why there are more of them than stated
attributes: inherited attributes are included. The release loads, validates,
and classifies cleanly. A second run into the same directory fails and names a
file already there. `--releases N` writes N yearly versions, as Full, Snapshot,
and Delta views. With zero attribute types, both percentages have no effect. `snomed help fake` lists each option's default.

## Design

`src/lib.rs::run(args) -> Result<String, Box<dyn Error>>` holds all the logic.
It returns formatted output as a `String` rather than printing, so every
subcommand is unit- and integration-testable by calling `run` with a slice
of strings and asserting on the text, without spawning the binary. Argument
errors come back as a `UsageError` carrying clap's message. `src/main.rs`
is a few lines: collect `std::env::args_os()`, call `run`, print the result
or the error, and set the exit code.

This crate is deliberately a thin presentation layer. Argument parsing uses
clap's **builder** API, the workspace's one external dependency (recorded in
`plan.md`). Default features are off and there are no derive macros, so no
proc-macro crates come with it. The command line is built from one table,
`SUBCOMMANDS`, which also dispatches it, so the help text and the handlers
cannot drift apart. See `agents/cli-engineer.md` in the repo root before
adding a subcommand or a dependency.

`examples/in_process.rs` drives the whole command line in process:

```sh
cargo run --example in_process -p snomed-cli
```

## Known gaps

`validate` checks no SCTID column of a reference set member other than
`referencedComponentId`, and ECL expressions must be passed as one
pre-quoted argument (no multi-argument reassembly).

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
