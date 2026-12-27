# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# Written by packaging/homebrew/write-formula in snomed-rust/snomed-rust.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.68.0"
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
    root_url "https://github.com/snomed-rust/homebrew-tap/releases/download/snomed-0.68.0"
    sha256 cellar: :any_skip_relocation, arm64_big_sur: "26fbc9ff1522e8bdac80b66e5629039d789f55ab07da4f3f0c86d26bc1075606"
    sha256 cellar: :any_skip_relocation, big_sur:       "a51a8d04db9ed34ac11b439c1fc73fc5773308367a0de4b0753caea955787e49"
    sha256 cellar: :any_skip_relocation, arm64_linux:   "0a3c9abc23769a64dd2fb7a74759c8d5c1356f53758fb9b8ede9710b840fbd4f"
    sha256 cellar: :any_skip_relocation, x86_64_linux:  "a91cbc2cca0922b4d0f5ba77443adaa275c191cdba736c6e784903c06c7224ae"
  end

  on_macos do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.68.0/snomed-0.68.0-aarch64-apple-darwin.tar.gz"
      sha256 "7d49742fdeeec667e35a438da946d5582cf03f4caf7f1128bf8c016d0557380e"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.68.0/snomed-0.68.0-x86_64-apple-darwin.tar.gz"
      sha256 "8df204a39313d52dad7ad0554293950cf13d2bf2a6b6e4b61a317f1edf3baf3d"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.68.0/snomed-0.68.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "13f886becb8e0cf0e220bdd4f094ee32d38b116b327bb677e3290040322f2f76"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.68.0/snomed-0.68.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "91f2152b411c7498db7cd4c59aa684a3d7358bae094b3753b22d09dbed549079"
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
