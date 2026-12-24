# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.66.0"
  license any_of: [
    "MIT",
    "Apache-2.0",
    "BSD-3-Clause",
    "GPL-2.0-only",
    "GPL-3.0-only",
    "OGL-UK-3.0",
    "CC-BY-SA-4.0",
  ]

  on_macos do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.0/snomed-0.66.0-aarch64-apple-darwin.tar.gz"
      sha256 "9f23aa76c1c169386d1594c1e4638c59a8baa9b16fea402f0f63642fa908dbc4"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.0/snomed-0.66.0-x86_64-apple-darwin.tar.gz"
      sha256 "11e4f65b305b9611c60b2f2dbf69ca245a6d91286c41b32737b225ae01939a61"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.0/snomed-0.66.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "659c871f3ffe3b05f576517f9cfafe2d217a19b8bfeb52c68333d2e5afa9b4c9"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.0/snomed-0.66.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "21368973d5cb5136a6cfe6ac37e18ecc789adf17c44abff1b833b3de92b4acb5"
    end
  end

  def install
    bin.install "snomed"
  end

  test do
    assert_match "138875005", shell_output("#{bin}/snomed sctid 138875005")
    system bin/"snomed", "fake", testpath/"release", "--concepts", "200"
    system bin/"snomed", "validate", testpath/"release"
  end
end
