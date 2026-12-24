# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.65.2"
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
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.2/snomed-0.65.2-aarch64-apple-darwin.tar.gz"
      sha256 "dabd28a19dfd638350853abe760e92357656953d0015bc8a814c02a10bf64f10"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.2/snomed-0.65.2-x86_64-apple-darwin.tar.gz"
      sha256 "7c38e0cf79eb436899c947265e280972d27fab50f33f604680760c35c308918d"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.2/snomed-0.65.2-aarch64-unknown-linux-musl.tar.gz"
      sha256 "68d30dd20a653187420f45bab2a8f4310adae02a3a7cf5008fb3d47d67593c60"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.65.2/snomed-0.65.2-x86_64-unknown-linux-musl.tar.gz"
      sha256 "dc543f56aa9e7fc7ec172a1d8a52c43d5ceb014ca46246d943959bc8dc3d421f"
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
