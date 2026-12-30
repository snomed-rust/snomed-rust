# Chocolatey package

[`write-package`](write-package) writes the Chocolatey package sources
(`snomed.nuspec`, `tools/chocolateyinstall.ps1`,
`tools/chocolateyuninstall.ps1`, and `tools/VERIFICATION.txt`) that let
Windows users install the `snomed` command with
[Chocolatey](https://chocolatey.org/). The package downloads the prebuilt
Windows `.zip` archive from the GitHub release
([spec/release-binaries](../../spec/release-binaries/index.md)) for the
machine's architecture (`x86_64` or `aarch64`) and verifies its SHA-256
checksum.

## Validate and publish a release

Pushing a `v*` tag runs the release binaries workflow. When the GitHub
release is published, validate the Chocolatey package on Windows (`x86_64`
and `arm64`) — the workflow packs `.nupkg`, installs it locally, runs
`snomed`, and uninstalls it:

```sh
gh workflow run chocolatey.yml -f tag=vX.Y.Z
```

To push the validated `.nupkg` to the Chocolatey Community Repository
(`https://push.chocolatey.org/`), configure the `CHOCOLATEY_API_KEY`
repository secret on GitHub and run:

```sh
gh workflow run chocolatey.yml -f tag=vX.Y.Z -f publish=true
```

To generate and pack the package locally:

```sh
gh release download vX.Y.Z --pattern SHA256SUMS --dir target/choco
packaging/chocolatey/write-package X.Y.Z target/choco/SHA256SUMS target/choco
choco pack target/choco/snomed/snomed.nuspec --outputdirectory target/choco
```

Once accepted on the Chocolatey Community Repository, users install with:

```powershell
choco install snomed
```

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
