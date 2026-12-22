# Homebrew formula for the `snomed` command (crate `snomed-cli`).
# See README.md in this directory for how to publish and update it.
#
# SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
# Health Terminology Standards Development Organisation (IHTSDO). Use of the
# trademarks does not constitute endorsement of this product by IHTSDO.
class Snomed < Formula
  desc "Command-line toolkit for SNOMED CT release files"
  homepage "https://github.com/snomed-rust/snomed-rust"
  url "https://github.com/snomed-rust/snomed-rust/archive/refs/tags/v0.63.0.tar.gz"
  sha256 "1eeb0796567160eef7a4ce04931ae6a50ec28662d3a7375e502cafa63c1c993c"
  license any_of: [
    "MIT",
    "Apache-2.0",
    "BSD-3-Clause",
    "GPL-2.0-only",
    "GPL-3.0-only",
    "OGL-UK-3.0",
    "CC-BY-SA-4.0",
  ]
  head "https://github.com/snomed-rust/snomed-rust.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "snomed-cli")
  end

  test do
    assert_match "138875005", shell_output("#{bin}/snomed sctid 138875005")
  end
end
