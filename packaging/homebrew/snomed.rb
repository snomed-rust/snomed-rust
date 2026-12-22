# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.64.0"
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
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.0/snomed-0.64.0-aarch64-apple-darwin.tar.gz"
      sha256 "7bae20028ea179e4830344764d70d0122874ecf0477e37a455d85caedc9fa14a"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.0/snomed-0.64.0-x86_64-apple-darwin.tar.gz"
      sha256 "f9d53632e3d67594ff20509bb10920415f469ac718b934d83b05c9757661ff80"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.0/snomed-0.64.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "06d3b3b3bba08bc1121339376b320548b74463cff0fce23452040641963fb185"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.64.0/snomed-0.64.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "f7d83cd22862cf539d40e71fdf0fa60ca9b37f1aaef5c06f2463ebff6aabb6a9"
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
