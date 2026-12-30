# Release binaries

Each release publishes prebuilt `snomed` binaries on its GitHub release, so
that installing the command needs no Rust toolchain. Implemented by
`.github/workflows/release.yml` and `bin/release-archive`, which CI also runs on
macOS and Windows.

1. A pushed `v*` tag MUST build from that tag, never from a branch. The
   workflow can also be run by hand for an existing tag.
2. Targets: `aarch64-apple-darwin`, `x86_64-apple-darwin`,
   `aarch64-unknown-linux-musl`, `x86_64-unknown-linux-musl`,
   `aarch64-pc-windows-msvc`, and `x86_64-pc-windows-msvc`. Linux binaries are
   static, so they do not depend on the distribution's C library. Windows
   binaries link the C runtime statically (`crt-static`), so they do not need
   the Visual C++ Redistributable.
3. Each binary MUST be built on a runner of its own architecture, and MUST
   run `snomed fake` and `snomed validate` there
   before it is published.
4. Each target's archive is `snomed-<version>-<target>.tar.gz`, or `.zip` for
   Windows, which winget requires. It holds one directory of the same name,
   with the binary, `README.md`, every license text in `LICENSES/`, and the
   license files of the external crates in the binary, which
   `bin/third-party-licenses` collects into `THIRD-PARTY/`. The release also
   carries `SHA256SUMS`. `Cargo.lock` is not committed, so the one external
   dependency, `clap`, resolves to its newest compatible version at build time.
5. A published archive MUST NOT be replaced: the Debian APT repository, the
   Homebrew formula, the winget manifests, the Chocolatey package, and the
   Scoop manifest rely on its published contents and checksum.
6. The workflow MUST refuse a tag whose commit has no successful CI run.
7. Each archive MUST have a signed build provenance attestation. To check one:
   `gh attestation verify <file> --repo snomed-rust/snomed-rust`. Releases
   up to 0.64.1 have none. For new releases with OCI images, stage the
   attested files in an unpublished draft. The maintainer MUST verify and
   sign the exact staged OCI verification manifests and provenance locally
   before publication with `bin/container-finalize`. Keep the signing key
   off hosted runners (spec/containerization-with-podman).
8. The winget manifests MUST be written by `packaging/winget/write-manifests`
   from the release's `SHA256SUMS`, and it MUST fail when a Windows archive has
   no checksum there. Before they are submitted, `.github/workflows/winget.yml`
   MUST validate and install them on Windows, on x86-64 and ARM.
9. The Homebrew formula MUST be written by `packaging/homebrew/write-formula`
   from the release's archives, and it MUST fail when an archive does not match
   `SHA256SUMS`. It MUST have a bottle for each macOS and Linux target, holding
   that target's published binary: without a bottle, Homebrew treats the formula
   as a build from source and refuses it on a Mac whose Command Line Tools are
   out of date. The bottles are assets of the release `snomed-<version>` in the
   tap repository, and MUST be there before the formula that names them.
10. The Debian packages and APT repository metadata MUST be written by
    `packaging/debian/write-apt-repo` from the release's static Linux
    archives (`x86_64-unknown-linux-musl` as `amd64`, and
    `aarch64-unknown-linux-musl` as `arm64`), and it MUST fail when either
    archive is missing from or does not match `SHA256SUMS`. It MUST sign
    `dists/stable/Release` (`InRelease` and `Release.gpg`) locally with an
    OpenPGP signing key, keeping the private key off hosted runners, verify
    both signatures against the repository keyring, and publish the
    repository to `snomed-rust/apt` (`https://snomed-rust.github.io/apt`).
    Publish by-hash indexes for both advertised hashes and retain the
    preceding indexes for clients that fetched Release before an update.
    `.github/workflows/debian.yml` MUST verify the signed repository using
    the checked-in key and source settings, compare each downloaded package
    with a rebuild from the checked archives, and install the verified
    `snomed` package with `apt` on Linux `amd64` and `arm64`.
11. The Chocolatey package sources (`snomed.nuspec`,
    `tools/chocolateyinstall.ps1`, `tools/chocolateyuninstall.ps1`, and
    `tools/VERIFICATION.txt`) MUST be written by
    `packaging/chocolatey/write-package` from the release's `SHA256SUMS`, and
    it MUST fail when either Windows archive (`x86_64-pc-windows-msvc.zip` or
    `aarch64-pc-windows-msvc.zip`) has no checksum there. Before publishing to
    the Chocolatey Community Repository (`https://push.chocolatey.org/`),
    `.github/workflows/chocolatey.yml` MUST pack, install, verify `snomed`,
    and uninstall the package on Windows `x86_64` and `arm64`, pushing only
    when explicitly requested with `publish: true` and a configured
    `CHOCOLATEY_API_KEY` secret.
12. The Scoop manifest (`bucket/snomed.json`) MUST be written by
    `packaging/scoop/write-manifest` from the release's `SHA256SUMS`, and it
    MUST fail when either Windows archive (`x86_64-pc-windows-msvc.zip` or
    `aarch64-pc-windows-msvc.zip`) has no checksum there. It MUST configure
    `architecture.64bit`, `architecture.arm64`, `bin`, `checkver`, and
    `autoupdate`. Before publishing to `snomed-rust/scoop-bucket`,
    `.github/workflows/scoop.yml` MUST install, verify `snomed`, and
    uninstall the manifest on Windows `x86_64` and `arm64`, pushing only when
    explicitly requested with `publish: true` and a configured
    `SCOOP_BUCKET_TOKEN` secret.
