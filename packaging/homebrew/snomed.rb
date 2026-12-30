# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# Written by packaging/homebrew/write-formula in snomed-rust/snomed-rust.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.69.0"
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
    root_url "https://github.com/snomed-rust/homebrew-tap/releases/download/snomed-0.69.0"
    sha256 cellar: :any_skip_relocation, arm64_big_sur: "0352217c1c8aadeed9b2c55204ca0685cf67f2528e62229d065ef735e23d6c2b"
    sha256 cellar: :any_skip_relocation, big_sur:       "145366c5c59fcd81b0f30342ea827a80b39b366e5de7e9dcf0317cddf8fd433a"
    sha256 cellar: :any_skip_relocation, arm64_linux:   "ecef4466e576eeff1a9557ee7e94d841c15863ade934ceffbdbf334010dd9604"
    sha256 cellar: :any_skip_relocation, x86_64_linux:  "76409e1a392d80c0ddaa90d6e8b98ea7e4299f6d1e2fb01da9c5dca338b2e19a"
  end

  on_macos do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.69.0/snomed-0.69.0-aarch64-apple-darwin.tar.gz"
      sha256 "28bcbb99f09d39cb397eed536ac2b527e2c9d13465d9ff2aa00570590c3b705d"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.69.0/snomed-0.69.0-x86_64-apple-darwin.tar.gz"
      sha256 "c4502491bc655c7ce72a0dc67f1283f2f3de83890f277fd50273cf8c264d823f"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.69.0/snomed-0.69.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "f625624c084f7b1dd55ce3995c8b34b9c8bd5c55170bc00936ee443e417aa759"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.69.0/snomed-0.69.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "6bfe38b04741896f2ee500ae05a3e6df1ac59579c2cd4578b8ab9734272d3e48"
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
