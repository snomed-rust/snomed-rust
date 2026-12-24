# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# Written by packaging/homebrew/write-formula in snomed-rust/snomed-rust.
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

  bottle do
    root_url "https://github.com/snomed-rust/homebrew-tap/releases/download/snomed-0.66.1"
    sha256 cellar: :any_skip_relocation, arm64_big_sur: "6051a332e0bc06625eda86e74966cd307d94a1989abb886786d7afd43dce3de7"
    sha256 cellar: :any_skip_relocation, big_sur:       "5e495d8b9d808519dd6d13970ec0ada90cf524b676199a806df6e60212ae7f2a"
    sha256 cellar: :any_skip_relocation, arm64_linux:   "81e3c445e3b59687b56cc4e6137b10959501d932a885c6ffd7cdccdf42b59413"
    sha256 cellar: :any_skip_relocation, x86_64_linux:  "bc3301d1447813841b4231d8c8b6de09f85081b97993d41df900dd39719c763b"
  end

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
