# OCI Containerfile for the `snomed` command-line binary.
# Built and verified with rootless Podman (spec/containerization-with-podman).
# Zero Docker or Google accounts, images, software, or hosted services.

ARG TOOLCHAIN_IMAGE=toolchain

# ---------------------------------------------------------------------------
# Stage 1: pinned build toolchain on Fedora 45 (multi-arch OCI index).
# Human-readable version: registry.fedoraproject.org/fedora:45
# Supports linux/amd64 and linux/arm64 anonymously without credentials.
# ---------------------------------------------------------------------------
FROM registry.fedoraproject.org/fedora:45@sha256:d6fed9d867dfa666f09fb8b1a2447b8e80bc63fefd59c6b2e1860232f19605e3 AS toolchain

ARG RUST_VERSION=1.100.1
ARG CARGO_AUDITABLE_VERSION=0.7.8

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

RUN set -eu; \
    dnf install -y --setopt=install_weak_deps=False \
        binutils \
        ca-certificates \
        findutils \
        gcc \
        jq \
        musl-devel \
        musl-gcc \
        musl-libc-static \
        rustup \
    && dnf clean all \
    && rm -rf /var/cache/dnf /var/log/dnf* /var/log/hawkey.log; \
    arch="$(uname -m)"; \
    case "$arch" in \
        x86_64)  musl_target="x86_64-unknown-linux-musl" ;; \
        aarch64) musl_target="aarch64-unknown-linux-musl" ;; \
        *) echo "error: unsupported architecture: $arch" >&2; exit 1 ;; \
    esac; \
    printf '%s\n' "$musl_target" > /etc/snomed-musl-target; \
    rustup-init -y --no-modify-path --profile minimal \
        --default-toolchain "$RUST_VERSION" \
        --target "$musl_target"; \
    cargo install cargo-auditable --version "$CARGO_AUDITABLE_VERSION" --locked; \
    rm -rf "$CARGO_HOME/registry/cache" "$CARGO_HOME/registry/src"; \
    rustc -Vv; \
    cargo -V; \
    cargo auditable --version

# ---------------------------------------------------------------------------
# Stage 2: compile static musl binary with embedded .dep-v0 metadata and
# assemble the minimal root filesystem.
# ---------------------------------------------------------------------------
FROM ${TOOLCHAIN_IMAGE} AS builder

ARG CARGO_OFFLINE=0

WORKDIR /src

# Optional offline vendor cache populated by `bin/container-build --cache-inputs`.
COPY packaging/container/cache/ /tmp/cargo-vendor-cache/

# Copy workspace metadata, license texts, helper script, and all 10 crates.
COPY Cargo.toml rust-toolchain.toml clippy.toml LICENSE.md LICENSE-MIT LICENSE-APACHE ./
COPY LICENSES ./LICENSES
COPY bin/third-party-licenses ./bin/third-party-licenses
COPY snomed ./snomed
COPY snomed-core ./snomed-core
COPY snomed-rf2 ./snomed-rf2
COPY snomed-store ./snomed-store
COPY snomed-ecl ./snomed-ecl
COPY snomed-fhir ./snomed-fhir
COPY snomed-owl ./snomed-owl
COPY snomed-classify ./snomed-classify
COPY snomed-fake ./snomed-fake
COPY snomed-cli ./snomed-cli

RUN set -eu; \
    musl_target="$(cat /etc/snomed-musl-target)"; \
    export RUSTUP_TOOLCHAIN="$(cd / && rustc --version | awk '{print $2}')"; \
    cargo_flags=""; \
    if [ "$CARGO_OFFLINE" = "1" ]; then \
        if [ ! -f /tmp/cargo-vendor-cache/config.toml ]; then \
            echo "error: CARGO_OFFLINE=1 requires packaging/container/cache/config.toml and vendor/" >&2; \
            exit 1; \
        fi; \
        mkdir -p .cargo; \
        cp /tmp/cargo-vendor-cache/config.toml .cargo/config.toml; \
        if [ -f /tmp/cargo-vendor-cache/Cargo.lock ]; then \
            cp /tmp/cargo-vendor-cache/Cargo.lock ./Cargo.lock; \
        fi; \
        export CARGO_NET_OFFLINE=true; \
        cargo_flags="--offline --locked"; \
    fi; \
    # Build static musl binary with cargo-auditable dependency metadata (.dep-v0).
    # shellcheck disable=SC2086
    cargo auditable build $cargo_flags --release -p snomed-cli --target "$musl_target"; \
    bin="target/${musl_target}/release/snomed"; \
    # Strip debug info only so the .dep-v0 section survives for Trivy/SBOM tools.
    strip --strip-debug "$bin"; \
    # Verify static linkage (no dynamic interpreter, no NEEDED shared libraries).
    if readelf -l "$bin" | grep -q 'INTERP'; then \
        echo "error: binary contains PT_INTERP (not statically linked)" >&2; \
        readelf -l "$bin" >&2; \
        exit 1; \
    fi; \
    if readelf -d "$bin" 2>/dev/null | grep -q '(NEEDED)'; then \
        echo "error: binary contains DT_NEEDED shared library entries" >&2; \
        readelf -d "$bin" >&2; \
        exit 1; \
    fi; \
    # Verify embedded dependency metadata survived stripping.
    if ! readelf -S "$bin" | grep -q '\.dep-v0'; then \
        echo "error: binary is missing .dep-v0 cargo-auditable metadata section" >&2; \
        readelf -S "$bin" >&2; \
        exit 1; \
    fi; \
    # Smoke-test the built binary inside the build stage.
    "$bin" sctid 22298006 >/dev/null; \
    # Assemble minimal rootfs for FROM scratch.
    mkdir -p /rootfs/usr/bin /rootfs/etc /rootfs/usr/share/licenses/snomed /rootfs/tmp /rootfs-work; \
    chmod 1777 /rootfs/tmp; \
    chmod 0755 /rootfs-work; \
    install -m 0555 -o 0 -g 0 "$bin" /rootfs/usr/bin/snomed; \
    printf 'snomed:x:65532:65532:snomed:/nonexistent:/sbin/nologin\n' > /rootfs/etc/passwd; \
    printf 'snomed:x:65532:\n' > /rootfs/etc/group; \
    chmod 0444 /rootfs/etc/passwd /rootfs/etc/group; \
    chown 0:0 /rootfs/etc/passwd /rootfs/etc/group; \
    cp LICENSE.md LICENSE-MIT LICENSE-APACHE /rootfs/usr/share/licenses/snomed/; \
    cp -R LICENSES /rootfs/usr/share/licenses/snomed/; \
    sh ./bin/third-party-licenses /rootfs/usr/share/licenses/snomed/THIRD-PARTY; \
    # Ensure no setuid/setgid bits and no shell entered the runtime rootfs.
    if [ -n "$(find /rootfs -perm /6000)" ]; then \
        echo "error: setuid/setgid file found in /rootfs" >&2; \
        exit 1; \
    fi; \
    for sh_path in /rootfs/bin/sh /rootfs/usr/bin/sh /rootfs/bin/bash /rootfs/usr/bin/bash; do \
        if [ -e "$sh_path" ]; then \
            echo "error: shell found in /rootfs: $sh_path" >&2; \
            exit 1; \
        fi; \
    done

# ---------------------------------------------------------------------------
# Stage 3: minimal FROM scratch runtime (static binary, non-root, no shell).
# ---------------------------------------------------------------------------
FROM scratch AS runtime

ARG OCI_VERSION=0.67.1
ARG OCI_REVISION=unknown
ARG OCI_CREATED=unknown

LABEL org.opencontainers.image.title="snomed" \
      org.opencontainers.image.description="SNOMED CT RF2 command-line toolkit (static musl binary; ships no SNOMED CT content)." \
      org.opencontainers.image.version="${OCI_VERSION}" \
      org.opencontainers.image.revision="${OCI_REVISION}" \
      org.opencontainers.image.created="${OCI_CREATED}" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0" \
      org.opencontainers.image.source="https://github.com/snomed-rust/snomed-rust" \
      org.opencontainers.image.url="https://snomed-rust.github.io/" \
      org.opencontainers.image.base.name="scratch"

COPY --from=builder /rootfs/ /
COPY --from=builder --chown=65532:65532 /rootfs-work/ /work/

WORKDIR /work
USER 65532:65532

ENTRYPOINT ["/usr/bin/snomed"]
