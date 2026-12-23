# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.64.1"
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
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.1/snomed-0.64.1-aarch64-apple-darwin.tar.gz"
      sha256 "c13076b80ea869673e10b417615b34ccea328d7fc59c65b01053a8b97ddfc4d6"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.1/snomed-0.64.1-x86_64-apple-darwin.tar.gz"
      sha256 "f251fae1d5e3c8c3e6ad78b0bcb9ba597fce42a017f39778b0a2c00640d0db79"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.1/snomed-0.64.1-aarch64-unknown-linux-musl.tar.gz"
      sha256 "43fc13d80eb8762d2b6ae71cfb8bf324d00ed2b21c89e4c9ea624efeb2cf1d4b"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.1/snomed-0.64.1-x86_64-unknown-linux-musl.tar.gz"
      sha256 "f556b1dea7a05767b7bc2c7c7f9eb74328f6f0e2e2bc6dfe8578953b37d955ae"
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
