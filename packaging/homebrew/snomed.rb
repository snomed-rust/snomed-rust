# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# Written by packaging/homebrew/write-formula in snomed-rust/snomed-rust.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.67.0"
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
    root_url "https://github.com/snomed-rust/homebrew-tap/releases/download/snomed-0.67.0"
    sha256 cellar: :any_skip_relocation, arm64_big_sur: "1425ff10241cbbada3dc07c868d9fe170c7d046786bd252d09c7fb91ed5c5ffd"
    sha256 cellar: :any_skip_relocation, big_sur:       "a267ac209362423b2733518f89283772fdcdfe04e4d79140ad5cdbe15e4a8c28"
    sha256 cellar: :any_skip_relocation, arm64_linux:   "bddaf5c4a5732bbc48458d81931cc660e4b0e61d06f4aa6c809a3118493db78c"
    sha256 cellar: :any_skip_relocation, x86_64_linux:  "550799052e71cef94b7ea8af23d16a91bb319d58498bc16397b1c3e418aac895"
  end

  on_macos do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.0/snomed-0.67.0-aarch64-apple-darwin.tar.gz"
      sha256 "93badacf243459256ee6620efec79045f6ff671f0c6fe42583fd472d68507e89"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.0/snomed-0.67.0-x86_64-apple-darwin.tar.gz"
      sha256 "01021ab058e7e1bca0a6db88378e2aa41ed17ddd00ed25f46bb835292ce67ba3"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.0/snomed-0.67.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "66e4b6b0184c3d45c6dcbb8a0723f81dfe86ae35a6fd236be88f28a524c8dcbd"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.67.0/snomed-0.67.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "aa6603cacbf8f57ed032a1767adbea23332abc51b8f33ca0c329342edf9fa7c7"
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
