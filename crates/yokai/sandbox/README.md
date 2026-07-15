# Sandbox kits (retired)

Framework-owned Docker Sandbox kits were removed in ADR-0027. Repositories own their
OCI image via **`.mugen/Dockerfile.sandbox`** (ADR-0028 — scaffolded by `mugen init`).
See [`docs/examples/sandbox.Dockerfile`](../../../docs/examples/sandbox.Dockerfile)
and [`docs/USAGE.md`](../../../docs/USAGE.md).
