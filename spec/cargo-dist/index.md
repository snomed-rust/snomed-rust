# `cargo-dist`

How `snomed-cli` (the `snomed` command) is configured for
[`cargo-dist`](https://axodotdev.github.io/cargo-dist/) prebuilt archive and
installer planning alongside the workspace's existing SHA-pinned release
workflow ([`spec/release-binaries/`](../release-binaries/index.md)).

## Rules

1. `dist-workspace.toml` and `[profile.dist]` (`inherits = "release"`,
   `lto = "thin"`, keeping `overflow-checks = true` from `[profile.release]`
   per [`spec/rust-checked-arithmetic/`](../rust-checked-arithmetic/index.md))
   configure `cargo-dist` `0.33.1` for `snomed-cli` (binary `snomed`, unified
   workspace release tag `v<version>`).
2. `dist-workspace.toml` targets the six triples of
   `spec/release-binaries/index.md` rule 2 (`aarch64-apple-darwin`, `x86_64-apple-darwin`,
   `aarch64-unknown-linux-musl`, `x86_64-unknown-linux-musl`,
   `aarch64-pc-windows-msvc`, and `x86_64-pc-windows-msvc`), with
   `hosting = "github"`, `installers = ["shell", "powershell"]`,
   `include = ["LICENSES"]`, `unix-archive = ".tar.gz"`,
   `windows-archive = ".zip"`, `install-path = "CARGO_HOME"`,
   `install-updater = false`, `msvc-crt-static = true`,
   `precise-builds = true`, and `source-tarball = false`.
3. `dist-workspace.toml` MUST omit `ci = "github"`, so `cargo-dist` never
   overwrites `.github/workflows/release.yml` with unpinned GitHub Action tags
   (`spec/dependabot` rule 3) or alters the `snomed-<version>-<target>.{tar.gz,zip}`
   archive names and offline `bin/container-finalize` draft-signing flow
   (`spec/release-binaries/index.md` rules 4–10).
4. `bin/install-cargo-dist` installs pinned `cargo-dist` `0.33.1` after
   verifying its SHA-256 checksum, and `bin/check-dist` (including
   `bin/check-dist --self-test`) verifies `[profile.dist]`, release overflow
   checks in both the workspace and standalone CLI manifests,
   `dist-workspace.toml`, `bin/install-cargo-dist`'s pinned SHA-256 digests,
   and `dist plan --tag=v<version> --output-format=json` locally and in
   `.github/workflows/ci.yml`.
5. Local `dist plan` and `dist build` work from a checkout without adding any
   external Cargo crate dependency to the workspace.

## Local verification

```sh
bin/check-dist --self-test
bin/check-dist --require-dist
dist plan --tag=v0.68.0
```
