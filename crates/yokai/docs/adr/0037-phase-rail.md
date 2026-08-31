# Phase rail under the context gauge

Status: accepted — extends the attributed cockpit in
[0008](0008-attributed-tui-stream-and-effects.md); glossary term **Phase rail** in
[`CONTEXT.md`](../../CONTEXT.md). Amended by [0045](0045-swarm-inside-build.md): when swarm is on,
the first Build pass adds split / workers / merge (and judge-split / judge-workers / judge-merge);
later iterations still replay coder / sensors / judge in place. Amended by [0046](0046-swarm-cockpit-roster.md):
while workers are Current the station label is `workers {running}/{total}` (same for judge-workers).

## Decision

The Cockpit gains a **phase rail** between the context-window gauge and the phases/agent
windows: a thin strip of stations `plan → coder → sensors → judge → seal → gate`. It is
driven by structured lifecycle events (including `JudgeStarted` / `JudgeSkipped` /
`GateStarted`), not log parsing. Build iterations **replay** coder/sensors/judge in place
with `iter n/m`; a red authoritative gate marks **judge** skipped. Sessions and Deliverable
views omit the rail. Recovery / halt / between-phases **mute** the strip rather than
hiding it or adding repair/triage stations.

## Why

Acts alone (Plan/Build/Seal) hide the tengu loop the watcher cares about; a nested
sub-rail costs vertical space next to an already tall gauge. Flattening one glance path
answers “where are we in this phase?” without reading the agent pane title. Recovery is a
detour, not a station on the main line.

## Consequences

- Tengu emits judge start/skip; the supervisor emits gate start — both consumers (TUI and
  headless printer) render them.
- The rail is read-only chrome (ADR-0004); no new keys.
