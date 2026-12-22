# Debian package

[`build-deb`](build-deb) builds a `.deb` of the `snomed` command from the
current checkout, for the architecture of the machine it runs on.

```sh
packaging/debian/build-deb
sudo apt install ./target/debian/snomed_*.deb
```

From another system, build in a container (add `--platform linux/amd64` for
x86-64 on an ARM machine):

```sh
docker run --rm -v "$PWD":/src:ro -v "$PWD"/target/debian:/out \
  -e CARGO_TARGET_DIR=/tmp/target rust:1.98-bookworm \
  /src/packaging/debian/build-deb /out
```

The version ends in `+dev` when the code differs from the release tag.

**Not published:** there is no APT repository, so a bare `apt install snomed`
does not work.
