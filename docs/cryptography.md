# Cryptography inventory

The project's own record under
[spec/post-quantum-cryptography](../spec/post-quantum-cryptography/index.md).
It says where cryptography is used, what was measured, and what is left. **No
cryptographer or security officer has reviewed it**, and it claims nothing about
resistance to a quantum computer. Review it yearly, and when a toolchain, a
forge, or a dependency changes. Next review: 2027-12.

## What the code does

The published crates do no cryptography and open no network connection. Default
library builds have no external dependency; `snomed-cli`'s `clap` (with
`anstyle` and `clap_lex`) and `snomed-ecl`'s opt-in `regex` feature (`regex`,
off by default) do no cryptography. They read local RF2 files, and they write to a path or a
buffer that the caller chooses. So there is no TLS setting, key, token, or
signature format here to migrate. No database is used.

An application that embeds these crates owns its own transport, storage, and
sign-in. SNOMED CT releases that it downloads, and any patient data it joins to
them, are outside this repository.

## Inventory of uses

"At risk" is risk from a quantum computer only.

| Use | Algorithm and software | At risk | Other end | Owner |
|---|---|---|---|---|
| `git push` and fetch over SSH | OpenSSH 10.6, key exchange | Key exchange, now | Three forges | Maintainer, forges |
| `cargo publish` and registry download | TLS from the system libcurl that `cargo` links | **Key exchange, now**: carries the crates.io token | crates.io | Maintainer |
| `gh` and the GitHub website | TLS | **Key exchange, now**: carries a GitHub token | GitHub | GitHub |
| The documentation site | TLS served by GitHub Pages | Key exchange, now (public pages) | Browsers | GitHub |
| Continuous integration | TLS and checkout inside GitHub Actions | Theirs | GitHub | GitHub |
| Commit, tag, and OCI release signing | Ed25519 SSH key (`git` and `ssh-keygen -Y`) | Later | Anyone who verifies history or OCI archives | Maintainer |
| Debian APT repository signing | OpenPGP Ed25519 key (`gpg`, `82BF111F447042D14B08AF68D2724C1A0E3153FD`) | Later | `apt`, `gpgv`, and `sqv` clients | Maintainer |
| SSH host and authentication keys | Elliptic curve or RSA | Later | Forges | Maintainer, forges |
| Registry and lockfile checksums | SHA-256 | No | crates.io, npm | Theirs |

Released crates are not signed by this project, and there is no firmware, no
long-lived signed record, and no data encrypted at rest by this project.

## Cryptographic dependencies

None found on 2026-12-04. The test
[`snomed/tests/crypto_inventory`](../snomed/tests/crypto_inventory/mod.rs)
fails when a published crate gains any external dependency, or when a known
cryptographic package enters the fuzzing, benchmark, or website dependencies
without a row here
(spec/post-quantum-cryptography rule 11). Its list of known names cannot be
complete, and the fuzzing and benchmark lockfiles are not committed, so on a
fresh checkout only their direct dependencies are read. A row starts with the package name in code format:

| Package | Why it is here | Algorithms |
|---|---|---|

## Measurements, 2026-12-04

One machine (macOS), one day, one network.

| Connection | Negotiated or offered | Hybrid |
|---|---|---|
| SSH to github.com, gitlab.com, codeberg.org | `mlkem768x25519-sha256` | Yes |
| SSH to codefloe.com | `sntrup761x25519-sha512@openssh.com` | Yes, a different one |
| HTTPS to crates.io, index.crates.io, static.crates.io, gitlab.com, codeberg.org, codefloe.com, snomed-rust.github.io, from OpenSSL 4.1 | `X25519MLKEM768` | Yes |
| HTTPS to github.com and api.github.com, from OpenSSL 4.1 | `X25519` | **No**: the server does not offer it |
| `cargo` 1.100.1 and `/usr/bin/curl`, ClientHello to a local server | `x25519`, `secp256r1`, `secp384r1`, `secp521r1` | **No**: the client does not offer it |

So although crates.io accepts the hybrid, `cargo` on this machine did not use it.
The SSH measurement ignored the user's SSH configuration (`-F /dev/null`);
`ssh -G` showed that the configuration in use also lists
`mlkem768x25519-sha256` first. `git` over HTTPS is not used by these remotes.

To repeat:

```sh
ssh -v git@github.com 2>&1 | grep 'kex: algorithm'
openssl s_client -connect crates.io:443 -tls1_3 </dev/null 2>&1 | grep -i group
```

For `cargo`, run `openssl s_server -trace` on a local port, point a sparse
registry at it, and read `supported_groups` in the ClientHello. The request
fails on the self-signed certificate, after the groups have been sent.

## What is left

Open items are in [tasks.md](../tasks.md). Signatures wait: they are not
retrospective, so key exchange comes first. Whether Git and the forges can verify
a post-quantum commit signature was not checked.
