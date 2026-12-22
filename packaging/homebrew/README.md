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

## Update for a release

Pushing the tag runs the release binaries workflow. When it has finished, set
`version`, each `url`, and each `sha256` from the release's checksums:

```sh
gh release download vX.Y.Z --pattern SHA256SUMS --output -
```

Then copy the formula to the tap, commit, and push.
