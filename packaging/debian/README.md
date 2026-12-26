# Debian package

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

**Not published:** there is no APT repository, so a bare `apt install snomed`
does not work.
