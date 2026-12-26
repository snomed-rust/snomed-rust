# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# Written by packaging/homebrew/write-formula in snomed-rust/snomed-rust.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.67.1"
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
    root_url "https://github.com/snomed-rust/homebrew-tap/releases/download/snomed-0.67.1"
    sha256 cellar: :any_skip_relocation, arm64_big_sur: "3ac02cffc07db1f5275d51a6ef85c80b9a55f5d4a8e8d17a36a4b8836e059572"
    sha256 cellar: :any_skip_relocation, big_sur:       "03ae595b892a9f5a81fb797141e59a3bd01bbd94e45ac5d44bfeb73365b5c4b4"
    sha256 cellar: :any_skip_relocation, arm64_linux:   "8ebddf1814ec5eba84a1728795925adca7c595154257cd23b9644eb328d32014"
    sha256 cellar: :any_skip_relocation, x86_64_linux:  "de6a09eef1d9b0bb835335b3392b0825b8a60d40b18efbb3856d8338064e68d1"
  end

  on_macos do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.1/snomed-0.67.1-aarch64-apple-darwin.tar.gz"
      sha256 "fc3b5a8a506181503b43cd8ea02a54bf298e821824e835462f036712dfb62111"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.1/snomed-0.67.1-x86_64-apple-darwin.tar.gz"
      sha256 "3aabd5f0a1237383f5c66d5c8389ab599d8d4fc04d3b11cedf81fb13ab6af716"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.1/snomed-0.67.1-aarch64-unknown-linux-musl.tar.gz"
      sha256 "78c3d053b2db1ad9f642a037fec3563ea061d5e10be2a6d70c17756e47a41220"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.1/snomed-0.67.1-x86_64-unknown-linux-musl.tar.gz"
      sha256 "fe2b5b6f7be07497f0dfe7fc96f7f38ead33839e1af447312ef400877b1530e6"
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
