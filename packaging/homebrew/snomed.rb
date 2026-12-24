# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.65.1"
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
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.1/snomed-0.65.1-aarch64-apple-darwin.tar.gz"
      sha256 "4c647ab8d585f32e51ef75d55f7065f37514bfcf8dbbf6afcef19dc1c3cb447e"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.1/snomed-0.65.1-x86_64-apple-darwin.tar.gz"
      sha256 "d56bdb53dfea885a68a9e35de61ee61446e49c1f098558957185e0640642465d"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.1/snomed-0.65.1-aarch64-unknown-linux-musl.tar.gz"
      sha256 "3853bad1c1a19ca65f7c3fbe7553bdb1b9db95c904ed5de912ac03726dece590"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.1/snomed-0.65.1-x86_64-unknown-linux-musl.tar.gz"
      sha256 "66b82e12e51d89d17ae9db24164c14143504ccb7ce447e1dd5d080f0ec9ad24f"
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
