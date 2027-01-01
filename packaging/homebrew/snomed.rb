# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# Written by packaging/homebrew/write-formula in snomed-rust/snomed-rust.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.71.1"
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
    root_url "https://github.com/snomed-rust/homebrew-tap/releases/download/snomed-0.71.1"
    sha256 cellar: :any_skip_relocation, arm64_big_sur: "24650dd5fa568dfeef49ccdd0660a3aaec24a8ec73caf690b73e0bf36745cdcf"
    sha256 cellar: :any_skip_relocation, big_sur:       "75505939a3cd3c8d85658dddf93c691cc41118651cc71b084d1be9f742eb7f12"
    sha256 cellar: :any_skip_relocation, arm64_linux:   "d6e9561fd1a636b349aa3b1279b6f60344da9312c961b86b0498cc36a4ad765c"
    sha256 cellar: :any_skip_relocation, x86_64_linux:  "b5307ddee94195ce345696c362985c6bd6504ee30c134c7a7286f0ca6c563b99"
  end

  on_macos do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.1/snomed-0.71.1-aarch64-apple-darwin.tar.gz"
      sha256 "d0ade99894964b8fc5045004b53f2daf452f75d1e269047dd970356101879c33"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.1/snomed-0.71.1-x86_64-apple-darwin.tar.gz"
      sha256 "f29237ab78fc93c7ebcb0aec5e3d6ced1d0fc455b3b9373674b998b97f29f1a4"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.1/snomed-0.71.1-aarch64-unknown-linux-musl.tar.gz"
      sha256 "6184b538603af5e4e45ff7e6ee66ac1ec3a652aea21c7e0081967d8e25c6c84a"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.1/snomed-0.71.1-x86_64-unknown-linux-musl.tar.gz"
      sha256 "7562d85cb2d579500126e6f06db8193ce3da347ab9379416fbf839b4611c2fec"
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
