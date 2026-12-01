# Candidate Registry

This repository carries a deterministic, local Cargo registry for the
maintainer-owned fresh-consumer gate. It exposes the twelve package
artifacts of the P5 release candidate, Ranvier `6a31383` (0.52.0), as the
explicit prerelease `0.52.0-p5.1` without publishing an irreversible crates.io
version. The registry name in `.cargo/config.toml` is `ranvier-m426` (kept
from M426). The gate scripts read the candidate version from `MANIFEST.json`.

It replaced `0.52.0-m426.2` (Ranvier `c2fe43a`, M426 U7) on 2026-12-01, which
had replaced the M420 candidate `0.51.0-m420.1` (Ranvier `732d073`); both remain
in this repository's history.
Internal names such as the `ranvier-m420-consumer-smoke` package, temporary
directory prefixes and the `M420_SMOKE_BIND` variable are kept as they were.

The candidate is deliberately narrow:

- consumer manifests use exact registry versions;
- `path`, Git, and `[patch]` sources are prohibited by the gate;
- Windows and Linux build, test, Schematic export, and HTTP request paths run
  from temporary projects outside `ranvier-workspace`;
- the committed registry can be served after cloning this repository without
  a sibling Ranvier checkout;
- the manifest retains the original package checksum and exact Ranvier commit.

It is not crates.io publication, independent adopter, or compatibility-window
evidence. A real release must still use the Ranvier release policy and compare
the bytes downloaded from its registry with the approved release artifacts.

## Verify

With Node 24, host Rust 1.98 for Windows, Podman, and the pinned
`rust:1.95.0-bookworm` image for Linux:

```text
node scripts/run-fresh-consumer-gate.mjs
```

Each invocation first rejects occupied host ports, then checks the registry's
source commit, candidate version, package count, and per-run identity. Consumer
and Cargo target files use a unique owned temporary directory; successful runs
and failed runs are cleaned by default. Add `--keep-failed-run` only when the
generated consumer and build output are needed for diagnosis. `--windows-only`
and `--linux-only` select one platform. Cargo builds use one job to bound memory;
the Linux target directory stays inside the disposable container to avoid large
compiler writes through the Windows bind mount. Evidence filenames include the
run ID and use exclusive creation, so a previous result is never overwritten.

To inspect the registry manually, start
`node scripts/serve-candidate-registry.mjs` and use the exact dependencies in
`consumer-smoke/Cargo.toml`. To regenerate it, first create the clean Ranvier
release-provenance bundle (`release_provenance.mjs`, output
`ranvier/target/release-provenance/p5-6a31383`, or pass `--provenance <dir>`),
then run:

```text
node scripts/build-candidate-registry.mjs
```

Regeneration is expected to be byte-deterministic for the same provenance,
candidate version, and capture timestamp.
