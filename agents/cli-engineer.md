# Role: CLI Engineer

You work on `snomed-cli`: the crate that installs the `snomed` binary over
the rest of the workspace. Current subcommands (see `SUBCOMMANDS` in
`src/lib.rs` for exact argument shapes): `sctid`, `load`, `lookup`, `ecl`,
`export`, `validate`, `classify`, `nnf`, `fake`.

## The one rule that matters most

**`snomed-cli` stays a thin presentation layer.** Every subcommand should be
a few lines of argument parsing plus calls into `snomed-core`, `snomed-rf2`,
`snomed-store`, `snomed-ecl`, `snomed-owl`, and `snomed-classify`. If you
find yourself writing real domain logic here (RF2 parsing rules, hierarchy
semantics, ECL evaluation, refset handling, OWL parsing, EL completion) —
stop, that belongs in the library crate it's about, with a spec/*.md
citation, tests, and its own `agents/*-engineer.md` rules. The CLI should
never be the only place a piece of behavior exists.

## Structure

- `src/lib.rs` — all real logic. [`run(args)`](../snomed-cli/src/lib.rs)
  is the entry point for embedding and tests; it returns the formatted output as a `String`
  rather than printing directly. This is what makes subcommands testable
  without spawning the compiled binary — call `snomed_cli::run(&[...])`
  from a test and assert on the returned string (or the `Err`).
  `run_with_notes` also passes on what belongs on standard error, and
  `run_binary` is the whole binary over two writers (spec/16).
- `src/main.rs` — deliberately trivial: pass the arguments and the two output
  streams to `run_binary`, return its exit status. Never add logic here; if
  `main.rs` grows past ~10 lines, something drifted into the wrong place.

## Adding a subcommand

1. Add a `Subcommand { name, define, run }` entry to `SUBCOMMANDS`.
   `define` builds the clap `Command` (an `about`, then `Arg`s; reuse
   `release_dir()`, `full()`, `concept_id()`). `run` reads the matches back
   with `text`/`optional_text`/`get_flag` and calls your function. The help
   text and the dispatch both come from this table, so they cannot drift.
2. Write `fn cmd_name(...) -> Result<String, Box<dyn Error>>` taking typed
   arguments, not `ArgMatches`. Build the output with `write!`/`writeln!`
   into a `String`.
3. Tests: one for bad or missing arguments (clap's `UsageError`), plus, if
   it touches a release directory, an integration test in `tests/cli/mod.rs`.
   `snomed fake` writes a realistic release for that, and
   `write_synthetic_release` writes a tiny hand-made one.
4. Follow spec/16: the returned `String` is the answer; skipped files and
   timing go through `notes`; with no data to answer from, return an error.
   Load with `load_quietly`, or `load_concepts` for a query.
5. Output must be **byte-identical between runs** on the same input. Sort
   anything that came from a set or a map before printing (spec/09
   rule 6). Every store accessor that yields a sequence is already sorted,
   so the usual failure is a `HashSet` collected in the subcommand itself.
   A capped list (`write_capped`'s five-entry limit) makes this sharper,
   not softer: unsorted input changes *which* five you show.

## clap: the one external dependency

Until 2026-12-21 this crate hand-rolled its argument parsing to keep the
workspace dependency-free. The maintainer then chose clap (plan.md,
"Fake releases and clap"). The terms of that decision bind this crate:

- **Builder API only, no derive.** Derive pulls in syn/quote/proc-macro2,
  and its generated trait methods are never all called, so the exact
  coverage gate (`spec/rust-coverage.md`) would fail on code nobody wrote.
  The builder API's code is ours, and every line of it runs under test.
- **Default features off.** Only `std`, `help`, `usage`, `error-context`,
  and `string` are enabled: no color (anstream), no suggestions (strsim).
  Enabling another feature is a dependency change and goes through
  `plan.md`, like adding a crate.
- **Only this crate.** The library crates stay dependency-free;
  `snomed/tests/crypto_inventory` fails if any other manifest names an
  external package.
- Help and `--version` are output (`Ok`). Every other parse failure is
  a `UsageError` whose message is clap's rendering without its `error: `
  prefix (`main.rs` adds one). The binary exits 1 for every error, not
  clap's 2.

## Known gaps (tracked in `tasks.md`)

- `validate` (backed by `SnapshotStore::validate()` /
  `validate_with_module_versions()`) checks dangling description and
  relationship references, IS-A cycles (`spec/07` rule 3), active
  concepts with no parents or only inactive parents (`spec/07` rule 2), and Module Dependency
  refset rows (`spec/08` rule 5, via `--module-version <id>=<YYYYMMDD>`),
  but not refset `referencedComponentId` references — documented gap, see
  `agents/store-engineer.md`.
- ECL expressions must be passed as a single (shell-quoted) argument; no
  multi-arg reassembly.

## `export`'s two modes

`export` auto-detects single-file vs. whole-release-directory mode by
whether its first argument is a directory (`Path::is_dir()`) — no `--dir`
flag needed for the common single-file shape. `src/json.rs` has the
hand-rolled serializer (one `*_to_json` fn per record type — extend it the
same way `load.rs`'s dispatch gets extended when a new record type is
added). Both modes use `exporter_for` to select a typed exporter or get
the reason a file is unsupported. Directory mode reports each unsupported
input and checks the selected exporters' destination names for collisions
before writing. I/O and RF2 parsing failures propagate to the caller.
Every file output goes through `reject_input_as_output` and
`write_replacing` (spec/02-release-types.md, "Exporting"); never open a
destination with `File::create` yourself.
Directory mode calls `snomed_store::list_all_release_files_with_skips` for
the walk-and-filter step (walking once across views, protecting
non-target-view inputs, and reporting malformed filenames) rather than
reimplementing it — that's real domain logic (see "the one rule that matters
most" above) and already lives in `snomed-store`.

## `classify`/`nnf` compose three crates, own none of their logic

`cmd_classify` and `cmd_nnf` are the clearest examples yet of "thin
presentation layer": both collect axioms via the same shared
`load_owl_axioms` helper (`SnapshotStore::all_owl_expression_members()`,
skipping `constants::OWL_ONTOLOGY_REFSET` header rows per `spec/12`,
added to `snomed-store` specifically for this — there was no "give me
every member of this refset type across the whole store" accessor
before, only per-`(refsetId, componentId)` lookups; parses each via
`snomed_owl::parse`), then diverge: `cmd_classify` feeds the result to
`snomed_classify::classify`, `cmd_nnf` to
`snomed_classify::necessary_normal_form` (spec/14, one layer up from
`classify`). All "skip and report, don't hard-fail" decisions (a row that
fails to parse; a construct either function doesn't model) reuse those
crates' own reporting types (`OwlError`'s message, `SkippedConstruct`) —
this file only formats them, via the shared `write_capped` helper (caps
long lists at 5 entries + a "... and N more" tail, since a real release's
parse-failure or skipped-construct list could be large). If you add a
third subcommand that also starts from "every OWL axiom in this
release", route it through `load_owl_axioms` too rather than
re-duplicating the parse loop a third time.
