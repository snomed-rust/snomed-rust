# Tasks archive 69

Completed release records for 0.69.0 and 0.68.0, moved from
[`tasks.md`](../tasks.md) on 2026-12-31 for the 40 KB budget.

### Release 0.69.0 (2026-12-29)

- [x] Prepare all ten crates at 0.69.0 for the new validation category,
      updated Rust floor, standalone CLI profile, and APT distribution.
- [x] Packaged all ten crates offline and verified the full workspace with
      registry access at `abeaaef`. Installed the unpacked CLI outside
      the workspace with local paths to its packaged siblings. Confirmed
      `-C overflow-checks=on` on the binary, version 0.69.0, and clean
      validation of a 229-concept fictional release. Verified the local
      website build links to the candidate version.
- [x] Reviewed the handoff at `70f9054`. Reran the cancelled macOS job
      in run `52370272311`. Attempt 2 passed on `88ca520` (all 18 jobs).
      The macOS retry on `70f9054` also passed (run `52374573026`).
- [x] Released all ten crates at 0.69.0 from `5997782` (CI run
      `52602014854`, signed tag `v0.69.0`, crates.io with maintainer-approved
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` after `snomed-core`),
      published signed GitHub Release `v0.69.0` (run `52605793925`), deployed
      Pages (`d2ff34a`, run `52606134635`), updated Homebrew tap (`3a10d37`,
      4 bottles), updated signed APT repo (`c832020`, verified in `debian.yml`
      run `52693276097`), and validated winget (`winget.yml` run `52693146186`).

### Release 0.68.0 (2026-12-27)

- [x] Prepare all ten crates for the store API addition, changed generator
      output, CLI fixes, and signed OCI bundles.
- [x] Exercise closed stdout on the binary directly. Podman can return
      attach status 126 on Linux. Require successful, complete ECL results
      in both container runs. Isolate helper tests from CI_KEEP_CACHE.
- [x] All 13 CI jobs passed on `03d05bd` (run `52038362874`). Verified
      signed tag `v0.68.0` on all three mirrors. Published all ten crates
      and verified registry checksums and source commits.
- [x] Verified 18 GitHub attestations from run `52040273826`, signed the
      OCI manifests and provenance on the maintainer machine, and published
      [23 assets](https://github.com/snomed-rust/snomed-rust/releases/tag/v0.68.0).
      Verified the 22 listed checksums and four signatures after download.
- [x] Verified four Homebrew bottles, tap commit `11dd157`, and a clean
      Linux ARM64 bottle install. Verified Pages `2810fa6` (run
      `52040802033`), live release links, JSON-LD, and both llms files.
- [x] Validated and installed on Windows x64 and ARM64 in run `52040701904`.
      Compared both sets of manifests with signed commit `9b4e03756` on
      `joelparkerhenderson/winget-pkgs`. The upstream comparison shows
      exactly the three expected files.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
