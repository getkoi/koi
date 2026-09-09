# 0051 — Two-session savings and session-aware context display

Amends ADR-0050. Token savings now uses two conversations per phase: Plan,
Coder, Fix, Seal and Repair share the coder profile/session; Judge and Diagnose
share judge. Separate plan, seal and recovery profiles are ignored in this mode.
Review remains required; swarms and delegation remain prohibited. Default mode
is unchanged. Reattachment failures can still require replacement sessions.

Restarting at Seal resumes the coder lane when present, otherwise opens a coder
session. Legacy seal-lane state is left untouched but unused; historical records
remain readable and are never rewritten.

The sessions view shows collision-aware short provider session IDs, including
live and collapsed rows. Every row sharing an agent/session identity displays
its latest known context occupancy. This is not cumulative token spend: summing
snapshots double-counts context, and compaction may legitimately lower a bar.
The durable log retains each turn's original snapshot and cost accounting.

Session-open identity is reliably sent before live usage, even under stream
backpressure. Returning to a session restores its cached reading; a new session
starts unknown. Model equality is not evidence of session identity.

Recovery rows use Repair, Diagnose and Fix labels, including old role-bearing
records. A diagnosis-selected repair receives that diagnosis; if unsuccessful,
it returns to diagnosis rather than immediately repeating the same repair.
Tracked run configuration is a versioned input eligible for a bookkeeping
commit even when edited before the phase, subject to Standing overrides.
Generated logs, live handles and session-reuse state remain excluded.
