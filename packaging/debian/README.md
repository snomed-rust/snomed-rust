# Debian and Ubuntu package (APT)

The `snomed` command is published as signed Debian packages (`amd64` and
`arm64`) in the [`snomed-rust/apt`](https://github.com/snomed-rust/apt) APT
repository at <https://snomed-rust.github.io/apt>. The packages hold the
static musl Linux binaries from each GitHub release
([spec/release-binaries](../../spec/release-binaries/index.md) rule 10), so
one `stable` suite works across supported Debian and Ubuntu releases.

## Install

```sh
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://snomed-rust.github.io/apt/snomed-rust-archive-keyring.gpg \
  | sudo tee /etc/apt/keyrings/snomed-rust-archive-keyring.gpg >/dev/null
sudo chmod 0644 /etc/apt/keyrings/snomed-rust-archive-keyring.gpg
gpg --show-keys --with-fingerprint /etc/apt/keyrings/snomed-rust-archive-keyring.gpg
```

Verify the fingerprint is `82BF111F447042D14B08AF68D2724C1A0E3153FD`, then add
the repository and install:

```sh
curl -fsSL https://snomed-rust.github.io/apt/snomed-rust.sources \
  | sudo tee /etc/apt/sources.list.d/snomed-rust.sources >/dev/null
sudo apt update
sudo apt install snomed
```

The committed ASCII-armored public key is
[`snomed-rust-archive-keyring.asc`](snomed-rust-archive-keyring.asc).

## Update for a release

After the release workflow finishes and the release is published, download the
static Linux archives and checksums, update a clone of `snomed-rust/apt`, sign
locally, and push:

```sh
gh release download vX.Y.Z --repo snomed-rust/snomed-rust \
  --pattern SHA256SUMS --pattern '*-unknown-linux-musl.tar.gz' \
  --dir target/apt-dist
packaging/debian/write-apt-repo X.Y.Z target/apt-dist /path/to/snomed-rust-apt \
  --gpg-key 82BF111F447042D14B08AF68D2724C1A0E3153FD
```

[`write-apt-repo`](write-apt-repo) verifies both archives against `SHA256SUMS`,
checks each binary is a static 64-bit ELF for its architecture, preserves older
versions in `pool/main/s/snomed/` and the preceding by-hash indexes,
signs `dists/stable/Release` (`InRelease`
and `Release.gpg`) with SHA-256 signatures, and verifies both
signatures with `gpgv`. The signing key stays off hosted runners. After
pushing `snomed-rust/apt`, run the `Debian APT package` workflow to verify
that APT downloads the exact rebuilt packages before installing them
on `amd64` and `arm64`:

```sh
gh workflow run debian.yml -f tag=vX.Y.Z
```

## Build locally from a checkout

[`build-deb`](build-deb) builds a `.deb` of the `snomed` command from the
current checkout, for the architecture of the machine it runs on.

```sh
packaging/debian/build-deb
sudo apt install ./target/debian/snomed_*.deb
```

From another system, build in a rootless **Podman** container using an
independent base image (add `--arch amd64` for x86-64 on an ARM machine).
Previously this note referenced `docker.io/library/rust:1.98-bookworm` with
`docker run`; that upstream image depends on Docker Hub, so prefer Podman with
a minimal Debian rootfs built from signed Debian packages via `mmdebstrap`
(see [`docs/containers.md`](../../docs/containers.md#replacing-the-fedora-builder-with-mmdebstrap)):

```sh
podman run --rm --cap-drop=ALL --security-opt=no-new-privileges \
  -v "$PWD":/src:ro -v "$PWD"/target/debian:/out \
  -e CARGO_TARGET_DIR=/tmp/target localhost/snomed-debian-builder:bookworm \
  /src/packaging/debian/build-deb /out
```

The version ends in `+dev` when the code differs from the release tag.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO.
