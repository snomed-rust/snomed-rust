# winget package

[`write-manifests`](write-manifests) writes the three manifests that let
Windows users install the `snomed` command with
[winget](https://learn.microsoft.com/windows/package-manager/). They point at the
prebuilt Windows archives on the GitHub release
([spec/release-binaries](../../spec/release-binaries/index.md)), for x86-64 and
ARM. The package identifier is `SnomedRust.Snomed`.

**Not published yet:** the first release with Windows archives is 0.65.0. Until
[`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs) accepts the
package, `winget install` does not find it.

## Submit a release

Pushing the tag runs the release binaries workflow. When it has finished:

```sh
gh release download vX.Y.Z --pattern SHA256SUMS --dir target/winget
packaging/winget/write-manifests X.Y.Z target/winget/SHA256SUMS target/winget
```

The script prints the directory it wrote. On Windows, check the manifests and
try the package (installing from a local manifest first needs
`winget settings --enable LocalManifestFiles` as administrator):

```powershell
winget validate --manifest <directory>
winget install --manifest <directory>
snomed sctid 138875005
```

Then copy `target/winget/manifests/` into a fork of `microsoft/winget-pkgs` and
open a pull request there, one version per pull request, titled
`New package: SnomedRust.Snomed version X.Y.Z` the first time and
`Update: SnomedRust.Snomed to X.Y.Z` after that. The first one needs Microsoft's
Contributor License Agreement, which the maintainer signs. Microsoft tests the
package and a moderator reviews it.

When the first version is accepted, remove the notes that say it is not
available: `git grep -n "winget install snomed"` finds the places, and both
`llms.json` files have `"available": false`. Users then run:

```powershell
winget install snomed
```

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO.
