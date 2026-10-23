# Shared sensor approval binds the execution environment

Status: accepted. Amends framework ADR-0008. Phase assessments remain governed by ADR-0009,
as amended by [0012](0012-assessment-tier-and-reason-only.md) (tier and reason only).

A human may finish sensor preparation through either the Yokai helper skill or the executable's
preparation wizard. Both must review exact commands and removals, smoke temporary copies in the
selected execution environment, distinguish script defects from genuine check failures, and obtain
approval to save the complete gate. That approval may be conditional: Approve and test authorizes
saving only if every smoke check passes. Any failure requires a separate human decision; it never
gets automatic approval. Neither path asks the other to repeat approval of
unchanged inputs. Required coverage gaps and script defects cannot become approved gates.

`gate_review` stays in durable `.koi/yokai.yml`. Version 2 contains `bar_sha256`, the filename-to-hash
`scripts` mapping, and `environment_sha256`. Content hashes use UTF-8 SHA-256. The environment is
`host`, or newline-joined `sandbox:<Docker|Apple>:<image>`, `Dockerfile.sandbox:<hash|missing>` and
`sandbox-setup.sh:<hash|missing>`. The Dockerfile and hook hashes cover exact bytes, decoded as UTF-8.
The helper's `scripts/gate_metadata.py` computes the same value without changing files or claiming
approval. Only the reviewed, smoke-tested state may be merged into durable settings.

Changing environment selection, image selection, Dockerfile or setup hook invalidates environment
approval. Re-smoke existing scripts and approve the new environment; regeneration is unnecessary.
An explicit image rebuild invalidates smoke approval before the build begins, including rebuilds
using the same mutable tag. Rebuilds outside Yokai must clear environment approval as part of the
helper workflow. Version 1 and exact legacy receipts retain evidence of content review, but cannot
prove an execution environment: migration never stamps environment approval.

The wizard saves approved checkpoints. Pending proposals and smoke staging directories are
transient and discarded on exit or cancellation. Assessment tier, strategy and reason remain
ordinary authoritative effort YAML; this decision introduces no assessment receipt or scope hash.
