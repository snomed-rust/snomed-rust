# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.65.0"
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
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.0/snomed-0.65.0-aarch64-apple-darwin.tar.gz"
      sha256 "837a96c304ea8fc1b4c29110119208b3b3e05c5b7d57d6239e25d358e8b4ec80"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.0/snomed-0.65.0-x86_64-apple-darwin.tar.gz"
      sha256 "ceb30737a395b6ba29bae29e354d42123c74878559124dcb8a145dfd6d5c6936"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.0/snomed-0.65.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "e4091745674ebf308cfe30758c92bdf6486a19d2c35e1693c8ed7803d8cfea45"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.0/snomed-0.65.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "e9d30cb45b2da434cccc08de8c6c9477b5631403356a08a203e1283e689469a0"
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
