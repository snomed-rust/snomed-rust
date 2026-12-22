# Homebrew formula

[`snomed.rb`](snomed.rb) installs the `snomed` command by building
`snomed-cli` from the tagged source on GitHub. This directory is the source of
truth; the tap holds a copy.

The tap is [`snomed-rust/homebrew-tap`](https://github.com/snomed-rust/homebrew-tap),
which holds the copy as `Formula/snomed.rb`. Users run:

```sh
brew install snomed-rust/tap/snomed
```

A bare `brew install snomed` needs the formula to be accepted into
homebrew-core, which has notability requirements for new formulae.

## Update for a release

After pushing the tag, set `url` to the new tag and `sha256` to the output of:

```sh
curl -sfL https://github.com/snomed-rust/snomed-rust/archive/refs/tags/vX.Y.Z.tar.gz | shasum -a 256
```

Then copy the formula to the tap, commit, and push.
