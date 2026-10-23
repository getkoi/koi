# 0047 — Per-phase `[plain]` / `[swarm]` strategy

Amended by [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md): Fresh Junji headings need no strategy annotation. Yokai effort overrides select per-phase strategy; legacy annotations remain supported and are preserved during progress updates.

Status: superseded by [0062](0062-remove-swarms.md). Previously accepted — amends [0040](0040-worklog-act-status.md) and
[0045](0045-swarm-inside-build.md). Amended by [0048](0048-swarm-every-iteration.md).
Method pairing: junji refine/iterate **strategy** tag. Glossary: **Strategy**.

`refine` (and iterate / reshape) names exactly one **strategy** on every phase
heading: `[plain]` or `[swarm]`, after optional `[gated]` and before the **tier**
tag (ADR-0049) and status tag. The rubric defaults to `[plain]`; `[swarm]` only when the phase is one
verification bar whose work is the same kind of step across many independently
mergeable items, workers would not contend, and a split would produce more than
one work item.

`config.yml swarm.enabled` is the run kill-switch, not “fan out every phase”.
Yokai fans out each Build iteration (implement and judge, same as 0045 / 0048) only
when **both** the live phase is `[swarm]` and swarm is enabled. Missing tag on
an old backlog is `[plain]`. A `[swarm]` heading with swarm off stays the
single-coder path (no split turn); the cockpit notes that once. Yokai never
rewrites the strategy tag; a status rewrite preserves it and materializes
`[plain]` on a legacy heading. `/junji next` stays serial.
