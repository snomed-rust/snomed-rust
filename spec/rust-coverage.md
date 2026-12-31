# Rust code coverage

Code coverage is a regression guard, not a substitute for specification-based
tests. The workspace measures coverage with `cargo-llvm-cov`; this development
tool is installed by CI and is not a Cargo dependency of any published crate.

## Rules

1. CI MUST run the complete workspace test suite under LLVM source and branch
   coverage and fail when any production region, function, line, or branch
   outcome is uncovered.
2. Exact coverage is keyed by production source coordinates. Identical regions
   and branches emitted into the `cfg(test)` library, integration-test library,
   or generic object copies MUST be unioned before the 100% threshold is
   applied. Counting an unexecuted duplicate object as different source code is
   forbidden; an uncovered source coordinate still fails regardless of how many
   copies exist.
3. New behavior MUST still receive focused assertions for its success,
   boundary, malformed-input, and deterministic-order paths where applicable.
   Passing the aggregate threshold does not excuse an untested feature.
4. CI MUST pin the nightly toolchain and `cargo-llvm-cov` release used for the
   exact gate. Raising either is an intentional maintenance change recorded in
   `plan.md` and `tasks.md`.
5. The exact 100% target MUST measure production source, not the implementation
   of its tests. The production report runs every unit and integration test,
   but uses nightly Rust's `coverage(off)` on inline `#[cfg(test)]` modules and
   ignores integration-test source paths. The nightly toolchain MUST be pinned
   when this report becomes a CI gate. These exclusions affect only test code;
   no production file, function, line, region, or branch may be excluded.
6. Code behind an opt-in cargo feature is production code. CI MUST hold the
   exact gate twice: for the default features, and again with
   `snomed-ecl/regex`, so that each side of every `cfg(feature = "regex")`
   is measured. A new feature that gates production code joins the gate in
   the change that adds it.

For a quicker local line-coverage report, `make test-coverage` runs
`bin/test-coverage` (`cargo-llvm-cov` on the pinned stable toolchain, failing
below 95% of lines). It disables compiler and test-runner wrappers unless
`CI_KEEP_CACHE=1`. It does not replace the exact gate.

For a local run, disable compiler wrappers that remap source paths so the
checker can match the reported files to the workspace. Empty overrides
also disable wrappers configured in Cargo's `config.toml`.

```sh
RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" \
  bin/with-toolchain nightly-2026-12-02 cargo llvm-cov --workspace --branch --json \
  --output-path coverage.json --ignore-filename-regex '(^|/)tests/'
bin/check-production-coverage coverage.json
```

For rule 6, run `cargo llvm-cov clean --workspace` under the same toolchain,
then repeat both commands with `--features snomed-ecl/regex` and another
report name.

The checker rejects malformed or empty reports, including one with no branch
records, considers only Rust files in
workspace crate `src/` trees, excludes test sources, and unions only regions
and branches whose complete file/start/end coordinates are identical. It
checks source membership against Cargo's workspace, requires modules
defining production functions, and reconciles raw LLVM function records
with file instantiation counts before accepting the result. It reports
the raw deduplicated denominators so a toolchain instrumentation change
is visible. Its deterministic smoke suite
(`bin/check-production-coverage --self-test`) MUST pass in CI before the
measured report is accepted.
