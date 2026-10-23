# Reviewed sensors and phase assessments

Status: accepted. Amends framework ADR-0007 and ADR-0005.

Assessment fingerprints below are superseded by [0009](0009-authoritative-phase-assessment-yaml.md).
Strategy in the mapping below is removed by [0012](0012-assessment-tier-and-reason-only.md).
Sensor generation from verification prose can invent weak assertions, turn commit conventions into
whole-history checks, or produce scripts that parse but fail in the actual shell. Inline runtime
annotations also mix method scope with execution choices. A standalone receipt duplicates scripts
and adds another project-home artifact to maintain.

## Shared contract

One Yokai helper exposes sensors, assess and sandbox operations through progressive disclosure.
The executable bundles those same policy references and uses them for preparation. An execution
machine needs prepared repository files, not installed skills. Junji remains the only method skill
and does not require sensors, assessments or runtime settings for manual execution.

Sensors wrap inspected project commands and identify source, coverage and prerequisites. Missing
required checks are reported as separate work, never replaced by invented passing assertions.
Workflow policies and unrelated history checks stay outside the executable gate. Explicit removals
require a concrete reason and human review; product failure alone cannot justify removal.

Preparation is command review → smoke-run temporary scripts in the selected environment → final
approval and save. Script defects and legitimate product failures are reported separately. A red
but valid check may be approved without granting readiness or completion. Denied review does not
save sensors or metadata. Replaced/removed scripts retain recoverable copies.

`gate_review` in durable `.koi/yokai.yml` stores versioned SHA-256 fingerprints of the verification
section and each sensor, replacing `.koi/gate-review.yml`. Changed inputs require review; other
CONTEXT sections do not. Explicit migration converts only an exact matching legacy receipt, writes
compact metadata before removing the receipt, and leaves stale/conflicting receipts for review.
Hashes detect change; they are not proof of test coverage or cryptographic approval signatures.

`phases.<ID>` in `.koi/run/yokai.yml` stores `tier`, `strategy`, `reason` and driver-issued
`reviewed_sha256`. The tier is low/medium/high/ultra; strategy is plain/swarm. Plain is the default
proposal; swarm requires independently mergeable work. These choices stay out of method Markdown.
Setup and scope changes trigger proposals that retain existing choices for human review.

The assessment binds phase scope, verification requirements and choices. Status-only progress,
plan outcomes and carry-forward notes outside phase blocks do not invalidate it. New, removed or
changed phases require reconciliation. Missing or stale assessments stop unattended execution;
there is no silently assigned runtime default. Reviewing either mapping or gate never authorizes
human-gated work or overrides standing directives.

## Consequences

Durable settings retain reusable preferences and gate fingerprints; effort settings retain reviewed
assessments and effort differences. Consolidation removes assessments with the effort. Legacy tags
remain readable but do not replace assessment. Runtime and helper policy cannot drift independently.
Human review remains essential: provenance and coverage cannot be proven by syntax checks or hashes.
See [settings and migration](../yokai-settings.md) and driver ADR-0054 for execution details.

Gate environment binding and shared skill approval are amended by [ADR-0010](0010-shared-environment-bound-gate-review.md).
