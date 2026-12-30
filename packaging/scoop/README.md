# Scoop package

[`write-manifest`](write-manifest) writes the
[Scoop](https://scoop.sh/) manifest (`bucket/snomed.json`) that lets Windows
users install the `snomed` command from a Scoop bucket. It points at the
prebuilt Windows `.zip` archives on the GitHub release
([spec/release-binaries](../../spec/release-binaries/index.md)), for `64bit`
(`x86_64`) and `arm64`, with SHA-256 checksums, `checkver`, and `autoupdate`.

## Validate and publish a release

Pushing a `v*` tag runs the release binaries workflow. When the GitHub release
is published, validate the Scoop manifest on Windows (`x86_64` and `arm64`) —
the workflow installs from the generated manifest, runs `snomed`, and
uninstalls it:

```sh
gh workflow run scoop.yml -f tag=vX.Y.Z
```

To push the validated `bucket/snomed.json` to `snomed-rust/scoop-bucket`,
configure the `SCOOP_BUCKET_TOKEN` repository secret on GitHub (with push
access to `snomed-rust/scoop-bucket`) and run:

```sh
gh workflow run scoop.yml -f tag=vX.Y.Z -f publish=true
```

To write the manifest locally:

```sh
gh release download vX.Y.Z --pattern SHA256SUMS --dir target/scoop
packaging/scoop/write-manifest X.Y.Z target/scoop/SHA256SUMS target/scoop
```

Users install from the bucket with:

```powershell
scoop bucket add snomed-rust https://github.com/snomed-rust/scoop-bucket
scoop install snomed-rust/snomed
```

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
