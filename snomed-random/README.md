# snomed-random

SNOMED® random synthetic releases.

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work.

Generates **seeded, deterministic, entirely fictional** SNOMED CT-shaped
releases, written as RF2 Snapshot directories that the rest of this workspace
loads, validates, classifies, and queries exactly like a real one. Use it for
demos, tutorials, tests, and benchmarks, or just to try the toolkit, with no
SNOMED CT licence and no licensed content. See
[`spec/15-random.md`](../spec/15-random.md) for the normative rules.

Depends on `snomed-core`, `snomed-rf2`, `snomed-owl`, and `snomed-classify`
only. It has no external dependencies.

## Quick example

```rust
use snomed_random::{generate, RandomOptions};

let options = RandomOptions {
    concepts: 5_000,
    seed: 42,
    ..RandomOptions::default()
};
let release = generate(&options)?;           // pure, in memory
release.write_snapshot("./random-release".as_ref())?;   // six RF2 files
```

Or from the terminal with the `snomed` binary (`cargo install snomed-cli`):

```sh
snomed random ./random-release --concepts 5000 --seed 42
snomed load ./random-release
snomed validate ./random-release          # no issues found
snomed ecl ./random-release "<< 138875005"
snomed classify ./random-release
```

## What you get

```
random-release/Snapshot/
  Terminology/sct2_Concept_Snapshot_INT_20250801.txt
  Terminology/sct2_Description_Snapshot-en_INT_20250801.txt
  Terminology/sct2_Relationship_Snapshot_INT_20250801.txt
  Terminology/sct2_sRefset_OWLExpressionSnapshot_INT_20250801.txt
  Refset/Language/der2_cRefset_LanguageSnapshot-en_INT_20250801.txt
  Refset/Content/der2_Refset_SimpleSnapshot_INT_20250801.txt
```

- **Concepts:** the root `138875005`, 13 well-known metadata concepts (IS-A,
  role group, core module, and so on), then the generated ones:
  - `top_level` hierarchies, each with its own semantic tag;
  - `concepts` concepts below them, in a random hierarchy;
  - `attribute_types` attribute types;
  - `refsets` simple refsets.
- **Descriptions:** an FSN such as `Acute cebobe (disorder)` and a synonym
  `Acute cebobe` per concept. The words are made up, and every FSN is unique.
- **OWL axioms:** one per concept. Some concepts carry a role group of one or
  two attributes, and some of those are fully defined (`EquivalentClasses`).
- **Inferred relationships:** the necessary normal form of those axioms,
  computed by `snomed-classify`. The stated and inferred views therefore
  agree by construction, inherited attributes included.
- **Refsets:** a US English language refset with every description
  preferred, plus the simple refset members.

## Options

| `RandomOptions` field | CLI flag | Default | Meaning |
|---|---|---|---|
| `seed` | `--seed` | 1 | same options, same bytes |
| `concepts` | `--concepts` | 1000 | concepts below the top-level hierarchies (max 10,000,000) |
| `top_level` | `--top-level` | 8 | hierarchies under the root (max 1,000) |
| `attribute_types` | `--attribute-types` | 4 | fictional attribute types (max 1,000) |
| `refsets` | `--refsets` | 2 | fictional simple refsets (max 1,000) |
| `attribute_percent` | `--attribute-percent` | 50 | concepts with a role group |
| `defined_percent` | `--defined-percent` | 10 | of those, fully defined |
| `first_item` | `--first-item` | 10000000000 | first item identifier of generated SCTIDs |
| `effective_time` | `--effective-time` | 20250801 | every row's `effectiveTime` and the file names' date |

An out-of-range value is a typed `RandomError`, never a panic.

## Guarantees

- **Deterministic:** byte-identical output for identical options, in every
  process. The only randomness is the seeded `Rng`.
- **Fictional:** no term comes from a release. A high default id range makes a
  clash with real SCTIDs unlikely. Set `first_item` yourself if the release
  will sit beside real content.
- **Valid:** a generated release loads with nothing skipped, `validate` finds
  no issues, `classify` skips nothing, and the OWL text parses back to exactly
  the axioms the relationships came from.
- **Safe to write:** `write_snapshot` never overwrites an existing file.

## Examples

```sh
cargo run --example random_release -p snomed-random -- ./out 2000 7   # write, load, validate, summarize
cargo run --example random_ecl -p snomed-random                       # in-memory store, ECL, classification
```

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
