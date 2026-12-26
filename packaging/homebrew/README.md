# Homebrew formula

[`snomed.rb`](snomed.rb) installs the `snomed` command from the prebuilt
binaries on the GitHub release ([spec/release-binaries](../../spec/release-binaries/index.md)),
for macOS and Linux on ARM and x86-64. This directory is the source of truth;
the tap holds a copy.

The tap is [`snomed-rust/homebrew-tap`](https://github.com/snomed-rust/homebrew-tap),
which holds the copy as `Formula/snomed.rb`. Users run:

```sh
brew install snomed-rust/tap/snomed
```

A bare `brew install snomed` needs the formula to be accepted into
homebrew-core, which has notability requirements for new formulae.

The formula has bottles, which are the same binaries packed the way Homebrew
installs them. Without them Homebrew runs its checks for building from source,
and stops on a Mac whose Command Line Tools are out of date.

## Update for a release

Pushing the tag runs the release binaries workflow. When it has finished:

```sh
gh release download vX.Y.Z --dir dist-X.Y.Z
packaging/homebrew/write-formula X.Y.Z dist-X.Y.Z homebrew-X.Y.Z
gh release create snomed-X.Y.Z homebrew-X.Y.Z/bottles/* --repo snomed-rust/homebrew-tap
```

Run `write-formula` once per release: a second run makes bottles with other
checksums. Then copy `homebrew-X.Y.Z/snomed.rb` here and to the tap's
`Formula/`, commit, and push. The bottles go first, because the formula names
files that must exist.

To check, run `brew install snomed-rust/tap/snomed`; it must say `Pouring`. The
`ghcr.io/homebrew/brew` container run with rootless Podman does this without
changing your own Homebrew.
