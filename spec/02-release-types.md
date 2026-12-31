# 02 — Release Types: Full, Snapshot, Delta

Every RF2 release ships the same logical content in up to three views. The
release type appears in the file name's ContentSubType element
([03-file-naming.md](03-file-naming.md)).

## Full

Contains **every version of every component and reference set member ever
released**. A component that changed five times has five rows. The Full view
is the audit trail and the only view from which any historical point-in-time
snapshot can be reconstructed.

## Snapshot

Contains **the most recent version of every component and reference set member
as at the release date** — exactly one row per component id. Inactive
components are present (their latest row has `active = 0`). This is the view
most runtime systems load.

## Delta

Contains **only the component/reference set member versions created since the
previous release date**. Applying a Delta on top of the prior Full yields the
new Full; the new Snapshot is derivable from that.

Note: SNOMED International stopped shipping precomputed Delta files with the
International Edition (consumers generate deltas between any two releases with
tooling); the format remains defined and national editions may still ship it.

## Derivation rules (normative for `snomed-store`)

Let `rows(id)` be all rows sharing a component id.

- `Snapshot(id)` = the row in `rows(id)` with the greatest `effectiveTime`.
- Applying rows in any order MUST converge: a store keeps a candidate row per
  id and replaces it only when an incoming row ranks higher: a greater
  `effectiveTime`, with ties broken as in spec/09 rule 5.
- Rows with equal `effectiveTime` and equal id are the same version; a
  well-formed release never contains two different rows with the same
  (id, effectiveTime). Parsers MAY treat a conflicting duplicate as an error.

## Loading a release directory

Normative for `snomed-store`'s two directory loaders:
`SnapshotStoreBuilder::load_release_dir` (takes a `ReleaseType`) and
`HistoryStoreBuilder::load_release_dir` (always Full — spec/09).

Real RF2 releases nest files under a directory tree, typically:

```
SnomedCT_InternationalRF2_PRODUCTION_<date>/
  Snapshot/
    Terminology/
      sct2_Concept_Snapshot_INT_<date>.txt
      sct2_Description_Snapshot-en_INT_<date>.txt
      sct2_Relationship_Snapshot_INT_<date>.txt
    Refset/
      Language/
        der2_cRefset_LanguageSnapshot-en_INT_<date>.txt
      Map/
        der2_sRefset_SimpleMapSnapshot_INT_<date>.txt
      ...
  Full/
    ...
  Delta/
    ...
```

1. A loader MUST accept a root directory and a requested `ReleaseType`, and
   MUST recurse into subdirectories to find `.txt` files (and the files rule 7
   reports) regardless of the
   folder names above — folder names are conventional, not normative.
   Follow directory symlinks and visit each canonical directory path once.
   Visit pending paths in ascending path order so reports consistently use
   the same alias when multiple paths reach a directory.
2. A loader MUST skip (not error on) any file whose name does not parse as a
   `ReleaseFileName`, and MUST skip any file whose `release_type` does not
   match the requested type. Only after that MUST it treat two names as one
   file: aliases of one resolved file with the same content type and summary
   are loaded once, under the first such path. A skipped name MUST NOT hide a
   loadable one. A link that cannot be resolved is not skipped: whatever its
   name, it is an I/O error.
3. A loader MUST skip-and-report any recognized file whose (content type,
   summary) combination it does not know how to load. It MUST error on a
   recognized, dispatched file that fails RF2 parsing (spec/01's format
   rules) — malformed data in a file the loader claims to understand is a
   hard error, not a skip.
4. `SnapshotStoreBuilder::load_release_dir` dispatches every component
   type (Concept, Description/TextDefinition,
   Relationship/StatedRelationship, RelationshipConcreteValues, Identifier)
   and every
   refset type this workspace parses — spec/08's full table, including
   all four MRCM types and the current Ordered/Annotation variants
   (spec/05..08). No refset pattern this workspace tracks is
   recognized-but-not-loaded; a genuinely unrecognized (content type,
   summary) combination still skip-and-reports per rule 3. Edition tags in a
   summary do not make it unrecognized (spec/08, "Recognizing a refset file
   by name").

5. Both loaders stream rows into the supplied builder. Successfully parsed
   rows remain applied if a later row or file fails. For a refresh, use a
   fresh builder, load every required directory, and publish the completed
   store only after every load succeeds and application validation passes.
   After an error, discard that builder and reload all required directories
   on retry. This also removes rows the corrected input omits.

6. Each successful directory load reports the greatest row `effectiveTime`
   for each `moduleId` in that call, sorted by module SCTID. Include inactive
   rows and all versions read, even if another version wins in the builder.
   Header-only files contribute no modules. These observations exclude
   filename dates, dependency source and target dates, and earlier loads.
   They do not declare a module version (spec/08 rule 5).

7. A file is named like a release file when its name begins with `sct2_` or
   `der2_`, in any letter case, optionally after one `x` or `z`. Such a name
   that does not end in lowercase `.txt` (`.TXT`, `.txt.gz`, `.txt.bak`) is
   content a loader does not read. Both loaders MUST report it in
   `LoadReport::skipped` with that reason, whatever view was asked for.
   Likewise, a release file name on something that is not a regular file (a
   FIFO, socket, or device) MUST be reported and MUST NOT be opened, because
   opening a FIFO can block forever. `list_all_release_files_with_skips`
   MUST report both through its callback, and no listing function returns
   them. Other files without a `.txt` extension are ignored.

A second public entry point, `list_release_files(dir, release_type)`,
implements rules 1-2's *file selection* half only (recurse, parse names,
filter by release type) and returns the matched `(path, ReleaseFileName)`
pairs without loading them. One deliberate
divergence from rule 3: it silently omits files it filters out and
reports nothing (there is no `LoadReport` in its return shape), unlike
`load_release_dir`, which records skipped files. Callers needing the
skip report can use `load_release_dir` or `list_all_release_files_with_skips`.
The latter reports malformed names to a callback while selecting every
view, so export can protect other views and report skips in one walk.

`list_all_release_files(dir)` selects all three views in one walk, applying
alias selection independently within each view. Generation checks the
requested views against this list and export protects all its inputs.

## Exporting

`snomed export` writes files, so it MUST NOT lose data that already
exists:

- A destination that is the same file as an input, whether by path, symbolic
  link, or hard link, MUST be refused. Directory mode protects every RF2 release
  file under the input directory across all release views (`Full`, `Snapshot`,
  and `Delta`), not only the view being exported, and checks every destination
  before writing any. (Without a Unix file identity a hard link is not detected;
  the next point still keeps the input's content.)
- Directory mode MUST also check each destination's resolved publication path
  (following existing or not-yet-created symbolic-link targets) before writing
  and refuse any collision where two inputs would publish to the same file.
- A destination MUST be published only when complete: written to a temporary
  file beside it, then renamed into place. After an error the previous file,
  or the absence of one, remains. An existing file keeps its permissions, one
  that is not writable is refused, and a symbolic link stays a link.
- A destination that is not a regular file, such as `/dev/null` or a pipe, is
  written directly.

The guarantee is per file. A failed directory export can leave some outputs
new and others old.
