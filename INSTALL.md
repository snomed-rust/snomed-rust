# Install

Two things are installable here, and they are independent: the **Rust
crates**, which you add to a project, and the **`snomed-cli` binary**, which
you run from a terminal. Neither one includes SNOMED CT content — you supply
that yourself, and the [SNOMED CT release files](#snomed-ct-release-files)
section explains how.

## Requirements

| | |
|---|---|
| Rust | **1.99 or newer** — the MSRV policy is current stable minus two, and it moves ([`spec/rust-msrv-n-minus-2/`](spec/rust-msrv-n-minus-2/index.md)) |
| Platform | Linux, macOS, and Windows, which CI tests. Other platforms Rust supports, such as the BSDs, should work but are untested |
| External libraries | none |
| Network access at runtime | none |
| Disk | the crates are small; an unzipped SNOMED CT International Edition Snapshot is several gigabytes |
| Memory | the store is in-memory — budget roughly 2–4 GB of RAM to load a full International Edition Snapshot, and much less for a national extension or a filtered subset |

Install Rust from <https://rustup.rs> if you do not have it. Check what you
have with `rustc --version`.

## Install the library

Add the facade crate, which re-exports everything:

```sh
cargo add snomed
```

Each layer is a feature, so you can keep the one dependency and leave out
what you do not use:

```sh
cargo add snomed --no-default-features --features ecl
```

The features are `rf2`, `store`, `ecl`, `owl`, `classify`, `fhir`, `fake`
(all on by default), `cli` (off by default, adds clap), `regex` (off by
default, adds the `regex` crate for ECL `regex:` search terms), and `full`
(everything, including `cli` and `regex`).

Or depend on the crates directly, picking only the layers you need, which keeps compile times and API surface
smaller:

```sh
cargo add snomed-core      # SCTIDs, effectiveTime, component structs
cargo add snomed-rf2       # RF2 file names and the streaming reader
cargo add snomed-store     # snapshot store, hierarchy, subsumption, history
cargo add snomed-ecl       # Expression Constraint Language
cargo add snomed-fhir      # $lookup, $subsumes, $expand
cargo add snomed-owl       # OWL Expression refset axiom parser
cargo add snomed-classify  # EL classification and necessary normal form
cargo add snomed-fake      # seeded, fictional releases
```

Each crate depends only on the ones below it and on the Rust standard library.
Only `snomed-ecl` has a feature flag among them, the opt-in `regex`, which
adds its one optional dependency. Without it, what you add is what you get.

Then:

```rust
use snomed::prelude::*;
```

API documentation for every crate is on [docs.rs](https://docs.rs/snomed).

## Install the command-line tool

| System | Command | Needs Rust |
|---|---|---|
| macOS, Linux | `brew install snomed-rust/tap/snomed` | no |
| Debian, Ubuntu | `sudo apt install snomed` (after adding the APT repository below) | no |
| Windows | `winget install snomed`, `choco install snomed`, or `scoop install snomed-rust/snomed` | no |
| any | `cargo install snomed-cli` | yes |

### macOS and Linux: Homebrew

```sh
brew install snomed-rust/tap/snomed
```

This installs a prebuilt binary, for ARM or x86-64, from the project's own
[tap](https://github.com/snomed-rust/homebrew-tap).

### Debian and Ubuntu: APT

Install the signing key, verify its fingerprint
(`82BF111F447042D14B08AF68D2724C1A0E3153FD`), add the
[`snomed-rust/apt`](https://github.com/snomed-rust/apt) repository, and
install `snomed`:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://snomed-rust.github.io/apt/snomed-rust-archive-keyring.gpg \
  | sudo tee /etc/apt/keyrings/snomed-rust-archive-keyring.gpg >/dev/null
sudo chmod 0644 /etc/apt/keyrings/snomed-rust-archive-keyring.gpg
gpg --show-keys --with-fingerprint /etc/apt/keyrings/snomed-rust-archive-keyring.gpg
curl -fsSL https://snomed-rust.github.io/apt/snomed-rust.sources \
  | sudo tee /etc/apt/sources.list.d/snomed-rust.sources >/dev/null
sudo apt update
sudo apt install snomed
```

This installs a prebuilt static binary for `amd64` or `arm64`. See
[`packaging/debian/`](packaging/debian/README.md) for the ASCII-armored key
and for building a `.deb` locally from a checkout.

### Windows: winget

```powershell
winget install snomed
```

This installs a prebuilt binary, for x86-64 or ARM. Open a new terminal
afterwards, so that it finds `snomed`. The package's full identifier is
`snomed-rust.snomed`, for scripts and for when winget finds more than one match:
`winget install --id snomed-rust.snomed --exact`.

**Not available yet:** the package is waiting for acceptance into
[Microsoft's repository](https://github.com/microsoft/winget-pkgs). Until then
winget does not find it; use the Windows archive below or `cargo`.

### Windows: Chocolatey

```powershell
choco install snomed
```

This installs a prebuilt binary, for x86-64 or ARM64, from the GitHub release
and verifies its SHA-256 checksum. See
[`packaging/chocolatey/`](packaging/chocolatey/README.md) for local packing,
validation, and publishing via `.github/workflows/chocolatey.yml`.

**Behind the latest release:** the
[Chocolatey Community Repository](https://community.chocolatey.org/packages/snomed)
approved 0.69.0 on 31 December 2026. Version 0.71.0 was submitted on 1 January
2027 and is waiting for moderator approval. Until it is approved,
`choco install snomed` installs 0.69.0; use the Windows archive below or
`cargo` for 0.71.0.

### Windows: Scoop

```powershell
scoop bucket add snomed-rust https://github.com/snomed-rust/scoop-bucket
scoop install snomed-rust/snomed
```

This installs a prebuilt binary, for x86-64 or ARM64, from the GitHub release
and verifies its SHA-256 checksum. See
[`packaging/scoop/`](packaging/scoop/README.md) for local manifest generation,
validation, and publishing via `.github/workflows/scoop.yml`.

**Not available yet:** the Scoop bucket repository (`snomed-rust/scoop-bucket`)
is waiting for initial setup and first publication. Until then use the Windows
archive below or `cargo`.

### Archives and containers

Or download an archive for macOS, Linux, or Windows from the
[releases page](https://github.com/snomed-rust/snomed-rust/releases), check it
against `SHA256SUMS`, and put `snomed` on your `PATH`.

To run `snomed` in a minimal `FROM scratch` OCI container with rootless Podman
(no Docker or Google services required), download an `.oci.tar` archive from
the [releases page](https://github.com/snomed-rust/snomed-rust/releases) and
load it with `podman load -i`, or build and run from a checkout:

```sh
bin/container-build
bin/container-run sctid 22298006
```

See [`docs/containers.md`](docs/containers.md) for hardened runtime limits,
SBOM/provenance verification, self-hosted zot publishing, and offline rebuilds.

To build a local `.deb` from a checkout instead of using the APT repository,
see [`packaging/debian/`](packaging/debian/README.md). To inspect or validate
the local `cargo-dist` configuration (`spec/cargo-dist/index.md`), run
`bin/check-dist` or `dist plan --tag=v0.69.0`.

### Any system: cargo

```sh
cargo install snomed-cli
```

This builds and places a `snomed` binary (from the `snomed-cli` crate) in `~/.cargo/bin`, which
`rustup` already puts on your `PATH`.

### Check the installation

```sh
snomed sctid 22298006
```

That command needs no data files — it validates an identifier's structure and
Verhoeff check digit — so it is the fastest way to confirm the install worked.

To install a specific version, or to reinstall over an existing copy:

```sh
cargo install snomed-cli --version 0.71.0 --force
```

## Build from source

```sh
git clone https://github.com/snomed-rust/snomed-rust
cd snomed-rust
cargo build --release
cargo test
```

The binary lands at `target/release/snomed`. During development you can
skip installing entirely and run it in place:

```sh
cargo run -p snomed-cli -- sctid 22298006
```

Two packages sit deliberately outside the Cargo workspace so that `cargo
build`, `cargo test`, and `cargo clippy` never build their external
dependencies. Build them explicitly if you need them:

```sh
cargo bench --manifest-path benches/Cargo.toml          # criterion benchmarks
cargo +nightly fuzz run ecl_parse                       # from fuzz/, needs cargo-fuzz
```

## SNOMED CT release files

**This project ships no SNOMED CT content, and cannot.** RF2 release files are
licensed material distributed by SNOMED International and its national release
centres. You obtain them yourself:

1. Check whether your country is a SNOMED International Member. If it is, the
   national release centre distributes the release at no additional cost to
   affiliates in that country — in the United States that is the NLM's UMLS
   Terminology Services, and other members have their own portals.
2. Register for an Affiliate license: <https://www.snomed.org/get-snomed>.
3. Download an International Edition, or your national edition, and unzip it.

You will get a directory tree like this. The `Snapshot` directory is the one
this software normally wants:

```
SnomedCT_InternationalRF2_PRODUCTION_20250801/
├── Full/          # every version of every component, ever
├── Snapshot/      # the current version of each component  ← use this
│   ├── Terminology/
│   │   ├── sct2_Concept_Snapshot_INT_20250801.txt
│   │   ├── sct2_Description_Snapshot-en_INT_20250801.txt
│   │   └── sct2_Relationship_Snapshot_INT_20250801.txt
│   └── Refset/
└── Delta/         # what changed since the previous release
```

Use `Full` instead if you need `HistoryStore` and point-in-time queries;
`Snapshot` is enough for everything else and loads far faster.

Keep the data outside this repository. `.gitignore` blocks `sct2_*`,
`der2_*`, and `data/` precisely so licensed content cannot be committed by
accident.

## First run without a licence

No release yet? Write a fictional one (spec/15) and try every command on it:

```sh
snomed fake ./fake-release --concepts 2000
snomed validate ./fake-release
snomed ecl ./fake-release "<< 138875005"
```

## First run against real data

Point the CLI at your unzipped `Snapshot` directory:

```sh
snomed load    ./SnomedCT_InternationalRF2_PRODUCTION_20250801/Snapshot
snomed lookup  ./SnomedCT_InternationalRF2_PRODUCTION_20250801/Snapshot 22298006
snomed ecl     ./SnomedCT_InternationalRF2_PRODUCTION_20250801/Snapshot "<< 404684003"
snomed validate ./SnomedCT_InternationalRF2_PRODUCTION_20250801/Snapshot
```

`load` reports what it read and is the right first command: if the file names
in your release do not match what the parser expects, it says so there rather
than three commands later.

The full subcommand list is `sctid`, `load`, `lookup`, `ecl`, `export`,
`validate`, `classify`, `nnf`, and `fake`. The [tutorial](docs/tutorial.md) walks
through them in six runnable steps:

```sh
cargo run --example tutorial -p snomed
```

## Upgrading

```sh
cargo add snomed@0.71        # for a project: name the new minor version
cargo install snomed-cli     # for the binary, if cargo installed it
brew upgrade snomed          # for the binary, if Homebrew installed it
sudo apt update && sudo apt install --only-upgrade snomed  # if APT installed it
winget upgrade snomed        # for the binary, if winget installed it
```

`cargo update` alone stays within the minor version in your `Cargo.toml`: it
can move 0.71.0 to 0.71.1, but not to 0.72.0.

All ten crates share one version number and are released together, so keep
them in step: mixing, say, `snomed-store 0.14.0` with `snomed-ecl 0.13.0` is
not a supported combination. Read [CHANGELOG.md](CHANGELOG.md) before a minor
bump — before 1.0, a minor bump may include breaking API changes.

## Uninstall

```sh
cargo uninstall snomed-cli   # the binary, if cargo installed it
brew uninstall snomed        # the binary, if Homebrew installed it
sudo apt remove snomed       # the binary, if APT installed it
winget uninstall snomed      # the binary, if winget installed it
cargo remove snomed          # the library, from a project
```

Nothing is written outside the installer's own directories; there is no configuration file, no
cache directory, and no daemon.

## If something goes wrong

[docs/troubleshooting.md](docs/troubleshooting.md) answers the common errors
and questions. If your problem is not there, an issue at
<https://github.com/snomed-rust/snomed-rust/issues> is welcome — include the
command you ran, the exact error, and `rustc --version`. Do not attach RF2
rows from a real release; a description of the row shape is enough, and
licensed content should not travel through an issue tracker.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
