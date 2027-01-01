# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# Written by packaging/homebrew/write-formula in snomed-rust/snomed-rust.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  version "0.71.0"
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
    root_url "https://github.com/snomed-rust/homebrew-tap/releases/download/snomed-0.71.0"
    sha256 cellar: :any_skip_relocation, arm64_big_sur: "7286cb47e1f64128c6ebec29237374b02cee1cf5e4bd4e7a52b5d84dca84cd03"
    sha256 cellar: :any_skip_relocation, big_sur:       "9c1f470f2f69cda635f5a31a5ec2285a9b7bf5439dfca2c3330e9e35977b6362"
    sha256 cellar: :any_skip_relocation, arm64_linux:   "94f566eba52f2d2c08bc711c25a4b2c98347014a508bba2888ef1513aa66265c"
    sha256 cellar: :any_skip_relocation, x86_64_linux:  "1c451c8f6ee8a4f4a11ecae513adf6faf0949f779a556a49ec630bd9c16f4a90"
  end

  on_macos do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.0/snomed-0.71.0-aarch64-apple-darwin.tar.gz"
      sha256 "0b2bbcde581f3288c8ec0df55b665916a21ae0a2a08221382acec84d18d189e0"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.0/snomed-0.71.0-x86_64-apple-darwin.tar.gz"
      sha256 "6ed45c3585e97d5657b8e0bc863eee373b4b230a1f3c75b7b1c0eca5146ce56f"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.0/snomed-0.71.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "e06ba43a92c89f743d4e94dd4a89a368039757dca45efd7cada5855113e89de0"
    end
    on_intel do
      url "https://github.com/snomed-rust/snomed-rust/releases/download/v0.71.0/snomed-0.71.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "cb260a859c6392a05e4a5efbf7ebea48d69a614a7eeab88498e3c3cd49d0408b"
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
