# Maintainers and access continuity

This file is the roster, and the honest answer to the question a procurement
review asks about any software near clinical data: *what happens if the person
who can ship a fix is unavailable?*

It is deliberately not aspirational. Everything below describes the project as
it is on the day you read it in git history, not a structure the project hopes
to grow into.

## Roster

| Person | Contact | Role | Since |
|---|---|---|---|
| Joel Parker Henderson | joel@joelparkerhenderson.com · [ORCID 0009-0000-4681-282X](https://orcid.org/0009-0000-4681-282X) | Maintainer (sole) | 2026-08-02 |

**The bus factor of this project is one.** One person has write access to the
repository, one person can publish a release to crates.io, and one person can
accept a pull request. No second maintainer exists, no organisation stands
behind the project, and no legal entity is a party to it.

Everything else in this file follows from that sentence, and nothing elsewhere
in the repository should be read as softening it.

## Publishing identities and where they live

These are the identities that can put bytes in front of a user. Naming them is
the point: an inventory nobody has written down is an inventory nobody can
hand over.

| Identity | What it publishes | Held by | Recovery if the holder is unavailable |
|---|---|---|---|
| The GitHub organisation and repository [`snomed-rust/snomed-rust`](https://github.com/snomed-rust/snomed-rust) | everything: source, issues, releases, settings | the maintainer | GitHub's own account- and organisation-recovery process, between GitHub and the account holder; no second owner is configured |
| OCI container archives and signatures ([`docs/containers.md`](docs/containers.md)) | portable `.oci.tar` releases, SBOMs, SLSA provenance, and detached OpenSSH Ed25519 signatures (`snomed-oci-release@snomed-rust`) | the maintainer (key unescrowed; registry replaceable, e.g. self-hosted zot) | rebuild from git tag via `bin/container-build`, or restore/migrate saved `.oci.tar` + verification bundles via `bin/container-publish` |
| The Debian APT repository [`snomed-rust/apt`](https://github.com/snomed-rust/apt) (<https://snomed-rust.github.io/apt>) | signed `.deb` packages (`amd64` and `arm64`) and APT metadata, signed locally with OpenPGP Ed25519 key `82BF111F447042D14B08AF68D2724C1A0E3153FD` | the maintainer (key unescrowed on the maintainer's machine, kept off hosted runners) | GitHub account recovery; if the key is lost, rebuild from the published release archives with a new key via `packaging/debian/write-apt-repo` |
| crates.io ownership of the ten published crates (`snomed`, `snomed-core`, `snomed-rf2`, `snomed-store`, `snomed-ecl`, `snomed-fhir`, `snomed-owl`, `snomed-classify`, `snomed-fake`, `snomed-cli`; `snomed-fake` first published with 0.63.0) | every published version | the maintainer's crates.io account, first published 2026-08-03 | the crates.io owner list is the recovery surface, and it holds one account |
| The crates.io publish credential | the `cargo publish` runs themselves | the maintainer's machine — **publishing is manual, deliberately: crates.io's Trusted Publishing reaches GitHub Actions and GitLab.com only, not Codefloe/Forgejo, and this project's stated policy ([`spec/trusted-publishing/`](spec/trusted-publishing/index.md)) is to wait for full coverage rather than adopt it per-host.** "Manual" means no CI automation, not necessarily the maintainer's own hands: since 2026-09-02 release-readiness assessment against the objective criteria of [`spec/ai-release-authority/`](spec/ai-release-authority/index.md) and the `cargo publish` run itself may execute inside an agentic AI session on the maintainer's machine under standing direction, using the maintainer's own credential, while non-standard releases stay the maintainer's own decision ([AI_STATEMENT.md](AI_STATEMENT.md) §5, §6) | none; a successor would need crates.io ownership transferred before they could publish anything |
| The GitHub Pages repository behind <https://snomed-rust.github.io/> | the documentation site, pushed by `make publish` | the maintainer, using their own push credentials — see the [`Makefile`](Makefile), which notes there is deliberately no deploy key, GitHub App secret, or org-wide setting behind it | tied to GitHub account recovery |

Two gaps remain: signature verification on one of the three mirrors, and an
archival DOI. Both are worth stating rather than leaving for a reader to
discover:

- **Commit and tag signing is configured, and verified on GitHub and
  GitLab.** The third mirror, Codefloe, does not verify them yet: on
  2026-12-23 its API answered `gpg.error.no_gpg_keys_found` for commits it
  holds. This repository's local git config (`gpg.format = ssh`,
  `user.signingkey`, `commit.gpgsign`, `tag.gpgsign`) signs new commits and
  tags with an ed25519 SSH key, and `gpg.ssh.allowedSignersFile` points at
  the maintainer's `~/.ssh/allowed_signers`, so `git log --show-signature`
  verifies them locally. The private key is **passphrase-protected and not
  escrowed anywhere** — it exists only on the maintainer's machine, so
  unavailability still means no further signed commits, the same as every
  other row in the table above. History before this configuration landed
  is unsigned and stays that way; git does not retroactively sign.

  The public key is registered as a *signing* key (as distinct from the
  *authentication* key already on file) on GitHub and GitLab,
  and both rendered "Verified" in August 2026 — confirmed against each host's own API:
  GitHub (`commit.verification.verified: true, reason: "valid"`) and GitLab
  (`verification_status: "verified"`).
  Codefloe replaced Codeberg as the third mirror on 2026-12-23. Both run
  Forgejo, and Codeberg needed two steps, so expect the same on Codefloe:
  register the signing key, then add and verify the commit author's email —
  `joel@joelparkerhenderson.com` — on the account, something the
  `no_gpg_keys_found` error does not say. Codeberg computed verification at
  read time against the account's current state, not at push time, so fixing
  the account verified commits already pushed, with no re-push needed.
- **No archival DOI.** [`CITATION.cff`](CITATION.cff) makes the work
  citable by name and version; a Zenodo deposit, which would make a
  release citable after this repository stops existing, has not been
  created. **Deferred, 2026-09-02** — a maintainer decision, not an
  oversight; revisit if DOI-citability becomes something outreach or a
  specific citation actually needs.

## If the maintainer is unavailable

There is no succession plan a document can create. What exists instead:

- **Nothing already published disappears.** Published crate versions cannot be
  unpublished, only yanked, and yanking needs the owner anyway. A build that
  already depends on a published version keeps working. Anything you have
  vendored is unaffected by maintainer availability.
- **Nothing new ships.** No release, no fix, no security patch, no
  documentation update.
- **The work is not lost.** The license is `MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0`, the history is
  public, and — unusually — the *reasoning* is in the tree too: `spec/`
  carries the normative rules this code implements, `plan.md` carries the
  roadmap, and every behavior cites the spec rule it comes from. A fork is a
  complete and legitimate continuation, and this project's position is that it
  should be taken rather than waited on.
- **The security route survives, up to a point.**
  [SECURITY.md](SECURITY.md) gives a private reporting address and target
  response times, and it grants permission in advance to publish if no
  acknowledgement arrives within fourteen days — precisely so that a report
  does not die in an unread inbox when the maintainer is unavailable. What it
  cannot survive is the fix: with nobody able to publish a release, an
  acknowledged vulnerability stays unpatched.

If you depend on this software in a clinical setting and that position is not
acceptable to you — it reasonably may not be — the mitigation is on your side
of the boundary: pin a version, keep a fork you can build, and budget for
maintaining it. That is a truthful answer, and more useful than a continuity
plan with nobody behind it.

## What the maintainer commits to

Deliberately modest, so it stays true:

- Issues and pull requests are read, and answered when an answer is possible.
- Correctness reports against `spec/` are the highest-priority class of issue
  in this project, because a terminology tool that is quietly wrong is worse
  than one that is missing a feature.
- Behavior changes land in `spec/` first, then in code and tests, in the same
  change — this is a rule the repository enforces on itself, and it applies to
  contributions as well as to the maintainer.
- No response-time guarantee is offered, because none could be honored.

## Adding a maintainer

[GOVERNANCE.md](GOVERNANCE.md) holds the route, and the constraints that bind
the maintainer as well as a contributor. In short: the ordinary open-source
one — sustained, reviewed contributions, followed by an invitation, where
"sustained" means judgement about the domain more than volume of code.

When someone takes it, three edits are the whole mechanism: this file gains a
row, [`CODEOWNERS`](CODEOWNERS) gains their address, and the publishing table
above gains a second holder wherever the identity permits one.
