# Local CI and test optimizations

This policy defines the local verification pipeline for `snomed-rust` so routine edits, pre-push checks, and multi-mirror pushes stay fast without relaxing compiler lints, arithmetic overflow checks, test retries, or CI coverage gates.

## Goals and invariants

1. **Zero relaxation of normative gates.** Compiler warnings remain errors (`-D warnings`), `[profile.release]` retains `overflow-checks = true`, `.config/nextest.toml` keeps `retries = 0` across every profile (`default`, `ci`, and `smoke`), and `bin/check-docs`, `bin/check-trademarks`, and `bin/check-production-coverage` remain unmodified in strictness. If `bin/ci-changes` fails, `bin/ci-local --changed` MUST fail too, never report that nothing changed.
2. **Cheap-first, fail-fast execution.** Documentation, trademark, and helper self-tests run before any Cargo invocation, and `bin/ci-local` stops at the first failure unless `--keep-going` is passed.
3. **Zero Cargo invocations for docs-only and site-only edits.** When `bin/ci-changes` classifies every modified path as documentation or website content (`rust=false`), `bin/ci-local --changed` runs zero `cargo` commands (including `cargo metadata`).
4. **Clean-room runner isolation by default.** Unless `CI_KEEP_CACHE=1` is set, remove inherited `CARGO_TARGET_*_RUNNER` variables (such as `kache test-runner`) and disable compiler wrappers. Export empty `RUSTC_WRAPPER` and `RUSTC_WORKSPACE_WRAPPER` values so Cargo cannot fall back to configured wrappers that remap source paths. Preserve the caller’s environment when caching is requested.
5. **Single execution across three push mirrors.** `.githooks/pre-push` uses a timestamped key stamp at `$(git rev-parse --git-dir)/ci-local-pre-push.stamp` so pushing `origin` across GitHub, GitLab, and Codefloe reuses a pass for matching inputs. In changed mode the key includes the resolved comparison commit. Use the old remote commit, or remote main for a new branch. If bases differ or cannot be resolved, run smoke.
6. **Opt-in features are exercised.** When the Rust scope includes `snomed-ecl`, every mode runs Clippy and tests with `--features regex` as well, since no default build compiles that code.

For Git comparisons, classify both paths of a rename, including a move
between crates or from a crate to documentation. Read literal path names
with NUL separators so Git quoting and embedded newlines cannot hide
an affected crate. The public `--stdin` format stays newline-separated.
When a non-ignored untracked file changes, invalidate the pre-push
stamp even if its path and size stay the same. Preserve reuse across
mirrors when its contents are unchanged. Include the selected runner
(Cargo or nextest), `CI_KEEP_CACHE`, and `CI_LOCAL_SKIP_SELF_TEST` in
the key so changing which checks run requires a fresh pass.

The temporary repositories in `bin/test-ci-local` and
`bin/test-pages-publish` must use their own worktrees, indexes,
configuration, and hooks. Before creating them, clear Git's
repository-local environment variables and the caller's pre-push
overrides with [the shared test setup](../../../bin/git-test-env.sh).
Allow only local file transport for fixture pushes. The parent push
retains its selected mode and cache settings.

In `--changed` smoke and fast modes, direct edits under `fuzz/` run
nightly formatting and Clippy. A workspace dependency change alone
requires the nightly checks only in full mode. Direct site edits run
`pnpm run check` unless all site changes are Markdown. A required check
must fail if its toolchain or installed site dependencies are missing.
The scoped `--list` preview can show these checks before installation.
Full mode still checks prerequisites when listing. Cargo metadata uses
the same compiler wrapper settings as the rest of the run.

## Hosted CI timings

The manual CI workflow's `cold_cache` input skips the Cargo cache action
for `test`, `msrv`, `fuzz`, and `bench`. It leaves all checks enabled.
Only clean artifacts for a cache save after a successful cache step
without an exact hit. Compare job durations at the same revision and
record the run IDs and cache status. Other jobs use their usual caches.

Each of these jobs has its own restore prefix, including the runner OS
and job name. Include the hash of `rust-toolchain.toml` for `test` and
`bench` and the selected `RUSTUP_TOOLCHAIN` for `msrv`. The `fuzz` job
uses rolling nightly and keeps its own cache of `cargo-fuzz` and build
artifacts. Append the manifest hash to the prefix for the primary key.
This allows reuse across manifest edits within the same job and pin.

The 28 December 2026 runs below predate these prefixes. Durations in
seconds cover the four jobs in attempt 1, excluding queue time.

| Run | Commit | Test | MSRV | Bench | Fuzz | Restores |
|---|---|---:|---:|---:|---:|---|
| [52370272311](https://github.com/snomed-rust/snomed-rust/actions/runs/52370272311/attempts/1) | `88ca520` | 69 | 18 | 71 | 185 | Test and MSRV fallback, bench and fuzz exact |
| [52374573026](https://github.com/snomed-rust/snomed-rust/actions/runs/52374573026/attempts/1) | `70f9054` | 74 | 17 | 71 | 190 | All four exact |
| [52709292198](https://github.com/snomed-rust/snomed-rust/actions/runs/52709292198/attempts/1) | `13374f0` | 57 | 18 | 48 | 179 | All four exact (isolated prefixes) |
| [52709839171](https://github.com/snomed-rust/snomed-rust/actions/runs/52709839171/attempts/1) | `13374f0` | 57 | 14 | 91 | 157 | Disabled (`cold_cache=true`) |

The first run restored entries named exactly `Linux-cargo-` and
`Linux-cargo-msrv-`, created on 15 November and only 1,406 and 1,393
bytes respectively. The test prefix also covered MSRV keys because
both jobs cached the same paths. Record fallback restores separately
from exact hits and disabled caches. On 30 December 2026 (`13374f0`),
comparing exact hits (`52709292198`) against `cold_cache=true`
(`52709839171`) showed the largest cache benefit in `bench` (48 s vs
91 s, avoiding a cold Criterion compile), while `test` matched (57 s vs
57 s) and `msrv`/`fuzz` were slightly faster cold (14 s vs 18 s and
157 s vs 179 s) due to cache restore overhead and rolling-nightly variance.

## Components

- [`.config/nextest.toml`](../../../.config/nextest.toml): adds `[profile.smoke]` with `fail-fast = true`, `retries = 0`, `slow-timeout = { period = "60s", terminate-after = 10 }`, `status-level = "fail"`, and `final-status-level = "fail"`.
- [`bin/ci-changes`](../../../bin/ci-changes): POSIX `sh` classifier (`--stdin`, `--base REF`, or working tree plus untracked files; `--format=env|human`) using `cargo metadata --no-deps --format-version=1` when workspace crates are touched to compute the transitive reverse-dependent closure across the workspace crates, alongside `benches/` and `fuzz/` (also set when a crate they build on is in the closure), `docs`, `site`, `scripts`, and `ci`.
- [`bin/ci-local`](../../../bin/ci-local): POSIX `sh` runner supporting `--smoke` (default), `--changed [BASE]`, `--fast`, `--full`, `--list`, `--keep-going`, `CARGO_NEXTEST=0`, and `CI_KEEP_CACHE=1`.
- [`bin/with-toolchain`](../../../bin/with-toolchain): runs a command with one rustup toolchain even when another Rust is first on `PATH`, and fails if the version does not match. The MSRV, fuzz, and coverage steps go through it.
- [`bin/fuzz-smoke`](../../../bin/fuzz-smoke): runs every fuzz target briefly over its seeds, several at a time (spec/rust-fuzz.md, "CI"). GitHub Actions uses it; it also works locally.
- [`bin/free-runner-disk`](../../../bin/free-runner-disk): deletes unused toolchains from a GitHub runner, only when less free space is left than the job asks for.
- [`bin/test-ci-local`](../../../bin/test-ci-local): POSIX `sh` test suite covering `bin/ci-changes` fan-out (leaf crates, mid-tier crates, `snomed-core`, docs, and site), `bin/ci-local --list`, docs-only zero-Cargo skipping, clean-room runner sanitization, and isolated four-mirror `.githooks/pre-push` stamp deduplication.
- [`.githooks/pre-push`](../../../.githooks/pre-push) and [`bin/install-hooks`](../../../bin/install-hooks): hook installation (`core.hooksPath .githooks`) and stamp deduplication controlled by `CI_PRE_PUSH_MODE=smoke|changed|fast|full|off`, `CI_PRE_PUSH_NO_CACHE=1`, and `CI_PRE_PUSH_DRY_RUN=1`.
- [`Makefile`](../../../Makefile): `.PHONY` targets `smoke`, `test-changed`, `ci-fast`, `test-ci-local`, and `install-hooks`.

## Measured before and after timings

Measured on macOS (`aarch64-apple-darwin`), Rust `1.100.1`, `cargo-nextest 0.9.149`, using `/usr/bin/time -p`:

| Command / scenario | Environment | `real` (s) | `user` (s) | `sys` (s) | Notes |
| --- | --- | ---: | ---: | ---: | --- |
| `cargo clippy --all-targets -- -D warnings` | Inherited (`kache` wrapper) | 19.85 | 2.89 | 0.56 | Baseline before optimization |
| `cargo test --all` | Inherited (`kache` + `kache test-runner`) | 2.48 | 1.35 | 1.02 | Warm `target/` |
| `cargo nextest run --workspace` | Inherited (`kache test-runner`) | 908.59 | 14.87 | 13.02 | 719 tests wrapped per process |
| `cargo clippy --all-targets -- -D warnings` | Clean-room, cold `CARGO_TARGET_DIR` | 4.61 | 0.96 | 0.48 | Wrappers unset |
| `cargo test --all` | Clean-room, cold `CARGO_TARGET_DIR` | 8.27 | 27.12 | 4.53 | Wrappers unset |
| `cargo nextest run --workspace --profile ci` | Clean-room, warm `target/` | 1.14 | 4.72 | 3.21 | 719 passed, 1 skipped |
| `bin/ci-local --smoke` | Clean-room (default) | 3.20 | 3.68 | 2.84 | Docs, trademarks, 44 self-tests, fmt, clippy, 645 lib tests |
| `bin/ci-local --fast` | Clean-room | 9.23 | 9.14 | 4.04 | Smoke + 719 nextest ci + doctests + 7 benchmark smoke binaries |

Removing per-test `kache test-runner` wrapping reduced `cargo-nextest` wall time from `908.59s` to `1.14s` (`~797x` faster), and `bin/ci-local --smoke` completes the full fast-feedback loop in `3.20s` (or `0` Cargo invocations on docs-only and site-only changes under `--changed`).

## Deferred CI matrix

Local `--smoke` and `--changed` checks trade exhaustive cross-toolchain and heavy sanitizer work for fast iteration; the remaining checks are covered by `--fast`, `--full`, or GitHub Actions CI ([`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml)):

| Check | `--smoke` | `--changed` | `--fast` | `--full` | GitHub Actions CI |
| --- | --- | --- | --- | --- | --- |
| `bin/check-docs` and `bin/check-trademarks` | Yes | When docs/site/scripts/CI/Rust touched | Yes | Yes | `docs`, `trademarks` jobs |
| `bin/test-ci-local` | Yes | When scripts or CI touched | Yes | Yes | `test` job |
| `cargo fmt --all -- --check` | Yes | When `rust=true` | Yes | Yes | `test` job |
| `cargo clippy --all-targets -- -D warnings` | Workspace | Closure (`-p ...` or `--workspace`) | Closure / workspace | Closure / workspace | `test` job |
| Unit tests (`--lib`) | `nextest --profile smoke` | Closure (`nextest --profile smoke`) | Covered by `--profile ci` | Covered by `--profile ci` | `test` job (`cargo test --all`) |
| Integration tests and doctests | Deferred | Deferred | `nextest --profile ci` + `cargo test --doc` | `nextest --profile ci` + `cargo test --doc` | `test` job (`cargo test --all`) |
| ECL `regex` feature Clippy and tests | Lib tests, when `snomed-ecl` is in scope | Same as `--smoke` | All targets, when in scope | All targets, when in scope | `test`, `msrv`, and `coverage` jobs |
| Criterion benchmark smoke (`benches/`) | Deferred | When `benches=true` | Yes | Yes | `bench` job |
| Website check / build (`snomed-rust.github.io/`) | Deferred | Check non-Markdown site edits | When scoped to non-Markdown site edits | Check and build | Site deploy workflow |
| MSRV N-2 / N-1 (`bin/make-ci-minimum-supported-rust-version`) | Deferred | Deferred | Deferred | Yes | `msrv` job (`1.99`) |
| Nightly libFuzzer checks (`fuzz/`) | Deferred | Fmt and Clippy for direct edits | Same when scoped | Fmt, Clippy, build | `fuzz` job (with 20s runs) |
| Line / exact production coverage (`cargo-llvm-cov`) | Deferred | Deferred | Deferred | 95% line floor | `coverage` job (100% exact) |

Full mode checks prerequisites before starting, including for `--list`.
Missing nightly, cargo-fuzz, cargo-llvm-cov, pnpm, or installed site
dependencies for a selected gate must be reported and return nonzero.
