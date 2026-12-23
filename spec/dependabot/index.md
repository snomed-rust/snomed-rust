# Dependabot and workflow dependencies

1. Dependabot security updates are enabled at the repository level.
2. `.github/dependabot.yml` schedules update pull requests.
3. Every action a workflow uses MUST be pinned to a full commit hash, with the
   version in a comment. A tag or a branch can be moved to other code; a hash
   cannot. Dependabot updates the hash and the comment together.
   `snomed/tests/workflows/mod.rs` checks this.
4. `dtolnay/rust-toolchain` has no version tags, so Dependabot ignores it. Update
   its hash by hand. The Rust version is always the `toolchain` input, never
   the action's ref.
5. `.github/workflows/audit.yml` checks the external crates against the RustSec
   advisory database every week. The published libraries have none
   (CLAUDE.md rule 2).
