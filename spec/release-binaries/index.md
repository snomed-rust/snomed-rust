# Release binaries

Each release publishes prebuilt `snomed` binaries on its GitHub release, so
that installing the command needs no Rust toolchain. Implemented by
`.github/workflows/release.yml`.

1. A pushed `v*` tag MUST build from that tag, never from a branch. The
   workflow can also be run by hand for an existing tag.
2. Targets: `aarch64-apple-darwin`, `x86_64-apple-darwin`,
   `aarch64-unknown-linux-musl`, and `x86_64-unknown-linux-musl`. Linux
   binaries are static, so they do not depend on the distribution's C library.
3. Each binary MUST be built on a runner of its own architecture, and MUST
   run `snomed fake` and `snomed validate` there
   before it is published.
4. Each target's archive is `snomed-<version>-<target>.tar.gz`, holding one
   directory with the binary, `README.md`, every license text in `LICENSES/`,
   and the license files of the external crates in the binary, which
   `bin/third-party-licenses` collects into `THIRD-PARTY/`. The release
   also carries `SHA256SUMS`. `Cargo.lock` is not committed, so the one external
   dependency, `clap`, resolves to its newest compatible version at build time.
5. A published archive MUST NOT be replaced: package formulae pin its checksum.
6. The workflow MUST refuse a tag whose commit has no successful CI run.
7. Each archive MUST have a signed build provenance attestation. To check one:
   `gh attestation verify <file> --repo snomed-rust/snomed-rust`. Releases
   up to 0.64.1 have none.
