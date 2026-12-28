# Publishing the website.
#
# snomed-rust.github.io/ is a git subtree, not a submodule or a separate
# checkout. `git subtree split` replays that directory's history as a
# standalone commit whose root is the site itself, which is the shape the
# pages repo needs; pushing it there fires that repo's deploy workflow.
#
# Publishing this way uses the pusher's own credentials, so there is no
# deploy key, no GitHub App secret, and no org-wide setting behind it.

PAGES_REMOTE := pages
PAGES_PREFIX := snomed-rust.github.io

.PHONY: publish github-pages ci-minimum-supported-rust-version test-benchmarks test-coverage smoke test-changed ci-fast test-ci-local install-hooks container-build container-verify container-test-independence

publish:
	@set -eu; \
	dirty="$$(git status --porcelain --untracked-files=normal -- $(PAGES_PREFIX))"; \
	test -z "$$dirty" || { echo "Commit changes in $(PAGES_PREFIX) first" >&2; exit 1; }; \
	split="$$(git subtree split -q --prefix=$(PAGES_PREFIX))"; \
	test -n "$$split" || { echo "Empty Pages subtree split" >&2; exit 1; }; \
	git push $(PAGES_REMOTE) "$$split":refs/heads/main

# Plain subtree porcelain skips the clean-site check. Both targets
# preserve the history of the pages remote. See bin/make-github-pages.
github-pages:
	bin/make-github-pages

# Check and test on Rust N-2 (the MSRV) and N-1; see bin/make-ci-minimum-supported-rust-version.
ci-minimum-supported-rust-version:
	bin/make-ci-minimum-supported-rust-version

# Criterion benchmarks; see spec/rust-bench.md.
test-benchmarks:
	bin/test-benchmarks

# cargo-llvm-cov line coverage with a 95% floor; see spec/rust-coverage.md.
test-coverage:
	bin/test-coverage

# Fast local smoke checks (cheap-first, fail-fast); see spec/tests/optimizations/index.md.
smoke:
	bin/ci-local --smoke

# Scoped local checks for working-tree and untracked changes.
test-changed:
	bin/ci-local --changed

# Full workspace integration tests, doctests, and benchmark smoke checks.
ci-fast:
	bin/ci-local --fast

# Self-tests for local CI helpers and pre-push hook deduplication.
test-ci-local:
	bin/test-ci-local

# Install repository git hooks (.githooks/).
install-hooks:
	bin/install-hooks

# Build the static FROM scratch OCI image with rootless Podman.
container-build:
	bin/container-build

# Verify the OCI image under hardened runtime restrictions and scan with Trivy.
container-verify:
	bin/container-verify

# Run the 4-step Docker/Google independence test (spec/containerization-with-podman).
container-test-independence:
	bin/container-test-independence
