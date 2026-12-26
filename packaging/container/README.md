# Container packaging

OCI image recipes and policy files for running the `snomed` CLI with rootless
Podman, built from `FROM scratch` without Docker or Google services
([spec/containerization-with-podman](../../spec/containerization-with-podman/index.md)).

Full guide, dependency inventory, zot self-hosting, signing, and restore
instructions live in [`docs/containers.md`](../../docs/containers.md).

## Quick start

```sh
bin/container-build
bin/container-run sctid 22298006
bin/container-verify
bin/container-test-independence
```

## Files

- [`registries-independent.conf`](registries-independent.conf) — disables
  unqualified searches and blocks Docker and Google registries.
- [`registries-offline.conf`](registries-offline.conf) — blocks remote
  registries for offline archive verification and loading.
- [`vulnerability-exceptions.json`](vulnerability-exceptions.json) —
  structured exceptions for unfixed high/critical findings (empty by default).
- `cache/` — holds gitignored offline build inputs created by
  `bin/container-build --cache-inputs`.

## Trademarks

SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of International
Health Terminology Standards Development Organisation (IHTSDO). Use of the
trademarks does not constitute endorsement of this product by IHTSDO. This
project is an independent work: it is not affiliated with, endorsed by, or
certified by SNOMED International, and it ships no SNOMED CT content.
