# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.66.1"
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
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.1/snomed-0.66.1-aarch64-apple-darwin.tar.gz"
      sha256 "b74e377e34fd45cb141b83e300136348d85fa802596f77c14b39138ba9e22e7a"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.1/snomed-0.66.1-x86_64-apple-darwin.tar.gz"
      sha256 "4ddedb8e30ef6493327fb1e702462c4c04b221243b265341d344405619df60c8"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.1/snomed-0.66.1-aarch64-unknown-linux-musl.tar.gz"
      sha256 "408528722ac069391c6a4ef47c23ea0044f9341730aef60a5086c61105182999"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.66.1/snomed-0.66.1-x86_64-unknown-linux-musl.tar.gz"
      sha256 "b928e1c682f94c9405e740c8ba86821faefe313bebb8ce0e2afaf2dc9eb2444b"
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
