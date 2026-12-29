# Containers (Podman and OCI)

The `snomed` command-line tool builds and runs as a minimal `FROM scratch`
Open Container Initiative (OCI) image using rootless **Podman**, a
[`Containerfile`](../Containerfile), and zero Docker or Google accounts,
images, software, registries, or hosted services
([`spec/containerization-with-podman/`](../spec/containerization-with-podman/index.md)).

The published image ships **code only** — no SNOMED CT content, no shell, no
compiler, no package manager, and no network listeners.

## Build and run

Contributors build and test locally without registry credentials:

```sh
bin/container-build                       # or: make container-build
bin/container-run sctid 22298006
bin/container-verify                      # or: make container-verify
bin/container-test-independence           # or: make container-test-independence
```

A plain Podman invocation works too:

```sh
podman build --format oci -f Containerfile -t localhost/snomed:dev .
podman run --rm --read-only --read-only-tmpfs=false \
  --cap-drop=ALL --security-opt=no-new-privileges --network=none \
  --user 65532:65532 --cpus=2 --memory=512m --pids-limit=64 \
  --tmpfs /tmp:rw,noexec,nosuid,nodev,size=64m \
  localhost/snomed:dev sctid 22298006
```

`bin/container-build` saves a portable OCI archive at
`dist/container/snomed-<version>-linux-<arch>.oci.tar`, verifies every blob
SHA-256 inside it, and writes `snomed-<version>-linux-<arch>.digest`.

### Runtime linkage and minimal filesystem

`Containerfile` compiles `snomed` for the host architecture's static musl
target (`x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`, matching
[`spec/release-binaries/`](../spec/release-binaries/index.md) rule 2) using
`cargo-auditable` (`0.7.8`). It runs `strip --strip-debug` so the embedded
`.dep-v0` dependency graph survives for vulnerability scanners and SBOM
generators, and verifies linkage inside the build stage with `readelf`:

- Zero `PT_INTERP` dynamic loader header.
- Zero `DT_NEEDED` shared library entries.
- `.dep-v0` section present.

The final `FROM scratch` stage contains only:

| Path | Purpose | Mode / Owner |
| --- | --- | --- |
| `/usr/bin/snomed` | Statically linked `snomed` binary | `0555`, `0:0` |
| `/etc/passwd`, `/etc/group` | Unprivileged `snomed` user and group (`65532:65532`) | `0444`, `0:0` |
| `/usr/share/licenses/snomed/` | `LICENSE.md`, `LICENSE-MIT`, `LICENSE-APACHE`, `LICENSES/`, and `THIRD-PARTY/` | read-only, `0:0` |
| `/tmp` | Mountpoint for `--tmpfs` scratch storage | `1777`, `0:0` |
| `/work` | Default working directory and volume mountpoint | `0755`, `65532:65532` |

**Why no CA bundle or time zone data?** The `snomed` binary opens zero network
connections, makes zero TLS calls, and performs zero time zone conversions
(`effectiveTime` is a `YYYYMMDD` integer date, per
[`spec/09-versioning.md`](../spec/09-versioning.md)). No shell, compiler,
package manager, debugger, or setuid/setgid binary is present.

## Privilege limits and required extra permissions

`bin/container-run` enforces these defaults:

- Rootless Podman on the host, and non-root `USER 65532:65532` inside the
  container (two separate controls).
- `--read-only` root filesystem with `--read-only-tmpfs=false` and scratch
  storage at `--tmpfs /tmp:rw,noexec,nosuid,nodev,size=64m`.
- `--cap-drop=ALL` and `--security-opt=no-new-privileges`.
- `--network=none` and zero exposed ports.
- `--cpus=2`, `--memory=512m`, and `--pids-limit=64` (configurable via
  `SNOMED_CONTAINER_CPUS`, `SNOMED_CONTAINER_MEMORY`,
  `SNOMED_CONTAINER_PIDS_LIMIT`, and `SNOMED_CONTAINER_TMPFS_SIZE`).
- Executable JSON-array `ENTRYPOINT ["/usr/bin/snomed"]`, zero secrets in the
  build context (`.containerignore`), layers, build arguments, or logs.

Commands needing access beyond the read-only defaults:

| Subcommand | Extra access | How `bin/container-run` grants it |
| --- | --- | --- |
| `load`, `lookup`, `ecl`, `validate`, `classify`, `nnf` | Read RF2 directory | `--data-dir DIR` mounts `DIR` read-only at `/data` (or `--ro-volume NAME` at `/work`) |
| `fake`, `export` | Write generated release or NDJSON files | `--output-dir DIR` mounts `DIR` read-write at `/out` (adding `--userns=keep-id:uid=65532,gid=65532` on native rootless Linux Podman) or `--volume NAME` at `/work` |

```sh
bin/container-run --output-dir ./out fake /out/release --concepts 2000 --seed 9
bin/container-run --data-dir ./out/release validate /data
bin/container-run --data-dir ./out/release ecl /data "<< 138875005"
```

If a future workload adds an HTTP server or port binding, bind local
development ports to loopback (`127.0.0.1:<port>`) by default.

## Supply-chain dependency inventory and replacements

| Category | Current source | Purpose | Replacement |
| --- | --- | --- | --- |
| Builder base image | `registry.fedoraproject.org/fedora:45` pinned by digest in [Containerfile](../Containerfile) | Multi-arch (`amd64`/`arm64`) Koji-built builder from signed RPMs | Mirror into self-hosted zot or substitute a minimal Debian base built with `mmdebstrap` (below) |
| Runtime base image | `scratch` | Empty OCI root filesystem | Built in |
| Builder OS packages | Fedora 45 RPM repositories (`binutils`, `ca-certificates`, `findutils`, `gcc`, `jq`, `musl-devel`, `musl-gcc`, `musl-libc-static`, `rustup`) | Compile and inspect static musl binary | Internal RPM mirror via Fedora repo config |
| Rust toolchain | `static.rust-lang.org` via `rustup-init` (`1.101.0`) | Matches `rust-toolchain.toml` | Internal mirror via `RUSTUP_DIST_SERVER` and `RUSTUP_UPDATE_ROOT` |
| Rust crate dependencies | `crates.io` (`clap`, `clap_builder`, `clap_lex`, `anstyle`, and build-time `cargo-auditable 0.7.8`) | CLI arg parsing and `.dep-v0` embedding | Offline vendor cache (`bin/container-build --cache-inputs`) or private Cargo registry |
| Scanner binary | `github.com/aquasecurity/trivy` (`v0.77.0`, SHA-256 verified by `bin/install-trivy`) | Containerfile misconfig, vulnerability scan, and SBOMs | Set `TRIVY_DOWNLOAD_BASE_URL`, install distro package, or run `cargo-audit` |
| Vulnerability DB and checks | `ghcr.io/aquasecurity/trivy-db:2` and `ghcr.io/aquasecurity/trivy-checks:2` (overriding Trivy's Google `mirror.gcr.io` default) | Offline-capable vulnerability and misconfig data | Set `TRIVY_DB_REPOSITORY` / `TRIVY_CHECKS_REPOSITORY` to a self-hosted zot mirror, or run `cargo-audit` against a local `rustsec/advisory-db` clone |
| Known Exploited Vulnerabilities (KEV) | [CISA JSON catalog](https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json) | Block listed CVEs at every severity | Set `KEV_URL` to a trusted HTTPS mirror or supply a local catalog with `--kev-file FILE` |
| Signing and identity | Local OpenSSH Ed25519 key (`ssh-keygen -Y sign` / `verify`) | Detached signatures over provenance and verification manifests | Any independently held Ed25519 key recorded in `allowed_signers` |
| CI provider | GitHub Actions (`.github/workflows/ci.yml`, `release.yml`, `audit.yml`) | Runs `bin/container-*` scripts on `amd64` and `arm64` | Any CI provider that can execute POSIX `sh`, Python 3, and Podman |
| Primary artifact / registry | Portable `.oci.tar` archives on GitHub Releases | Public distribution | Self-hosted **zot** OCI registry via `bin/container-publish` |

None of these runtime or build paths depend on Docker Hub, Docker Engine,
Google Container Registry (`gcr.io`), Artifact Registry (`*.pkg.dev`), Fulcio,
Rekor, or Google OIDC. The Debian packaging note previously cited `rust:1.98-bookworm`
on Docker Hub; [`packaging/debian/README.md`](../packaging/debian/README.md)
now flags that upstream dependency and documents rootless Podman with
`mmdebstrap` as the independent alternative.

### Replacing the Fedora builder with `mmdebstrap`

If a shared minimal distribution base is preferred over Fedora RPMs, build a
root filesystem from signed Debian packages with `mmdebstrap` and import it
into Podman:

```sh
mmdebstrap --variant=minbase --arch=arm64 \
  --include=binutils,ca-certificates,curl,gcc,jq,libc6-dev,musl-dev,musl-tools \
  bookworm debian-builder.tar https://deb.debian.org/debian
podman import debian-builder.tar localhost/snomed-debian-builder:bookworm
```

Keep the package list, versions, tests, and rebuild instructions under version
control. The project maintainer (`MAINTAINERS.md`) owns security updates and
digest reviews.

## Scanning, SBOMs, provenance, and exceptions

`bin/container-scan` runs Trivy against both `Containerfile` (misconfig) and
the saved `.oci.tar` archive (vulnerabilities + SPDX and CycloneDX SBOMs),
explicitly passing `TRIVY_DB_REPOSITORY` and `TRIVY_CHECKS_REPOSITORY` so
Trivy never contacts `mirror.gcr.io`.

Before accepting zero findings, `bin/container-scan` checks scanner coverage:

1. At least one `rustbinary` target is present (from `/usr/bin/snomed`'s
   `.dep-v0` section).
2. Both `snomed-cli` and `clap` appear in the enumerated package list.

Online scans, including release verification, fetch the CISA catalog over
HTTPS. The weekly rescan refreshes it once for all architectures. A failed
download stops the job even if a previous copy exists. Each scan checks the
release timestamp, requires a nonempty list of unique CVE IDs matching
`count`, and logs the timestamp and number of IDs checked.

`bin/container-build --cache-inputs` saves a validated copy in
`packaging/container/cache/kev.json`. Refresh just that file with
`bin/container-scan --cache-kev` before disconnecting. Offline scans require
the cached catalog. An explicit `bin/container-scan --kev-file FILE` takes
precedence in either mode and undergoes the same validation.

The policy applies to all reported vulnerabilities.

- **Block unconditionally**: any finding listed in CISA Known Exploited
  Vulnerabilities, and any **fixable** `HIGH` or `CRITICAL`
  finding (even if listed in exceptions).
- **Block unless excepted**: any remaining unfixed `HIGH` or `CRITICAL`
  finding. Exceptions live in
  [`packaging/container/vulnerability-exceptions.json`](../packaging/container/vulnerability-exceptions.json)
  and require non-empty `id`, `reason`, `owner`, `mitigation`, and a future
  ISO date `expiry` (`YYYY-MM-DD`).

`bin/container-scan --self-test` exercises the policy, catalog validation,
download failures, and offline reuse with synthetic inputs.

## Signing, verifying, publishing, and restoring

All release scripts keep the signing key independent of hosted OIDC services
and use the same OpenSSH Ed25519 signing format already documented in
[`MAINTAINERS.md`](../MAINTAINERS.md) and
[`docs/cryptography.md`](cryptography.md).

### Finish a tagged release

The release workflow creates a **draft**. Run a manual workflow from the
tag itself so the attestation names the same commit. On a trusted machine
with the tag fetched and a separately provisioned signer file, run

```sh
bin/container-finalize "$TAG" --signing-key ~/.ssh/id_ed25519 \
  --allowed-signers /path/to/trusted/allowed_signers
```

This command publishes the draft. It checks the full asset inventory,
GitHub attestations against the local tag commit and release workflow,
OCI labels, and both SBOMs. It signs the exact verification and provenance
files on the maintainer's machine, verifies both signatures, uploads the
four signatures and checksums, and confirms the remote digests before
publication. A failure leaves the draft unpublished. Inspect any incomplete
draft before retrying. No hosted job receives the signing key.

The image supplies the version, revision, platform, and builder inputs.
Provenance omits unmeasured start and finish times. The older 0.67.1
release has GitHub attestations but no detached signatures. Verify those
archives with `gh attestation verify FILE --repo snomed-rust/snomed-rust`.
The detached-signature procedure below requires a signed bundle.

### Sign a standalone bundle

Generate SLSA v1.0 / in-toto provenance, a verification manifest, and
detached signatures locally

```sh
bin/container-release \
  --oci-archive dist/container/snomed-0.69.0-linux-arm64.oci.tar \
  --output-dir dist/container \
  --sbom-spdx dist/container/snomed-0.69.0-linux-arm64.sbom.spdx.json \
  --sbom-cdx dist/container/snomed-0.69.0-linux-arm64.sbom.cdx.json \
  --signing-key ~/.ssh/id_ed25519 \
  --identity joel@joelparkerhenderson.com
```

Verify a transferred archive against a separately trusted `allowed_signers`
file **before** loading or deploying:

```sh
bin/container-verify-release \
  --oci-archive snomed-0.69.0-linux-arm64.oci.tar \
  --verify snomed-0.69.0-linux-arm64.verify.json \
  --allowed-signers /path/to/trusted/allowed_signers \
  --principal joel@joelparkerhenderson.com
podman load -i snomed-0.69.0-linux-arm64.oci.tar
```

### Publishing and restoring with self-hosted zot

[`zot`](https://zotregistry.dev/) is a replaceable, single-binary OCI
registry. Run a local or self-hosted instance with rootless Podman and push
verified archives through `bin/container-publish` (which refuses `docker.io`,
`gcr.io`, and `*.pkg.dev`):

```sh
bin/container-publish \
  --destination registry.example.org/snomed/snomed:0.69.0 \
  --oci-archive dist/container/snomed-0.69.0-linux-amd64.oci.tar \
  --verify dist/container/snomed-0.69.0-linux-amd64.verify.json \
  --oci-archive dist/container/snomed-0.69.0-linux-arm64.oci.tar \
  --verify dist/container/snomed-0.69.0-linux-arm64.verify.json \
  --allowed-signers /path/to/trusted/allowed_signers \
  --principal joel@joelparkerhenderson.com
```

To migrate or restore a release without relying on the original registry, keep
each release's `*.oci.tar`, `*.sbom.spdx.json`, `*.sbom.cdx.json`,
`*.provenance.json`, `*.provenance.json.sig`, `*.verify.json`,
and `*.verify.json.sig` together. Provision `allowed_signers` separately,
re-verify with `bin/container-verify-release`, and re-run `bin/container-publish` against the
new registry.

## Offline rebuilds and independence testing

`bin/container-test-independence` executes all four steps of
[`spec/containerization-with-podman/`](../spec/containerization-with-podman/index.md):

1. Blocks Docker and Google CLIs via `PATH` shims, clears registry credentials,
   applies `packaging/container/registries-independent.conf` (and `/etc/hosts`
   sinkholes when `--block-hosts` is passed on Linux CI). That flag requires
   root or noninteractive sudo. It checks loopback resolution and removes
   the marked entries on exit. The script builds with rootless
   Podman, and runs `bin/container-verify`.
2. Runs `bin/container-build --cache-inputs` (saving
   `localhost/snomed-toolchain:cached`, vendored crates in
   `packaging/container/cache/`, the KEV catalog, and the Trivy vulnerability DB), then repeats
   the build with `--no-cache --network=none --pull=never` and scans with
   `--offline-scan`.
3. Signs the archive with an ephemeral Ed25519 key, deletes the private key,
   copies the portable bundle to a clean directory, blocks remote registries
   with `packaging/container/registries-offline.conf`, verifies with
   `bin/container-verify-release` using a key delivered via CI job outputs
   separately from the payload, removes the local tag, loads with
   `podman load`, and runs `bin/container-verify --skip-scan`.
4. Writes `target/container/independence-report.json` recording passed checks,
   skipped checks (for example `podman-remote` daemon limits on macOS), and
   remaining provider dependencies.

## Maintenance and automation

- The weekly audit runs `bin/container-base-digest --update` against the
  Fedora registry and proposes an updated digest after confirming both
  Linux architectures. Review the diff in the run summary and download
  `fedora.patch` from the `fedora-digest` artifact. Apply it with
  `git apply fedora.patch` and run container CI on both architectures before
  merging. The audit only needs read access. Run `bin/container-base-digest` locally for a read-only check.
- **Regular rescans**: `.github/workflows/audit.yml` runs `container-rescan`
  weekly against a fresh vulnerability database, even when application code
  has not changed. Download errors or missing advertised archives fail the
  job. Only a release listing no images triggers a local fallback build.
- **Ownership**: The sole maintainer (`MAINTAINERS.md`) owns base-image digest
  updates, scanner coverage checks, and vulnerability exception reviews.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
