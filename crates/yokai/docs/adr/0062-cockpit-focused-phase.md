# 0062 — Focused phase in the Cockpit

Status: accepted — amends [0025](0025-bounded-tui-stream-memory.md) and
[0046](0046-swarm-cockpit-roster.md). Glossary: **Focused phase**.

The Cockpit phase list is navigable, lazygit style. `↑`/`↓` (`j`/`k`) or a click choose the
**focused phase**, and the right body follows it. The phase whose agent stream is in memory (the
last one started in this launch) keeps the live body: act map, swarm roster and stream, even once
stopped, halted or verified, so the halt reason stays visible. Any other phase gets a **detail
pane** built from disk only. That pane shows the BACKLOG entry and the phase's ledger rows first,
then the phase plan as written, with Seal's Outcome at its end. Without a plan file it shows the
BACKLOG entry under a "not planned yet" note. Its content depends on which files exist, not on
the status tag. The detail pane wraps; the agent stream still pans with `←`/`→`.

Focus follows the live phase until the operator moves off it. After that, phase starts never take
it away, the same rule as the focused worker. `Esc` or `End` returns to the live phase.
`PgUp`/`PgDn`, `Ctrl-u`/`Ctrl-d` and the wheel scroll whichever body is showing. `Esc` no longer
asks to quit; `q` does. Before any phase starts, follow mode keeps the live body with no row
focused, because pre-phase halts (gated, missing gate, assessment, cost ceiling) and completion
land in the stream. These are reframes, not pacing (ADR-0004).

## Considered options

- Keep a frozen stream per finished phase in RAM — rejected: memory would grow with run length,
  which ADR-0025 exists to prevent.
- Persist each phase's stream to `.koi/run/` — rejected for now: a new durable artifact that
  needs a consolidate story, when the plan, Outcome and ledger already record what happened.
- Choose the pane by status tag — rejected: a stopped in-flight phase would lose its Halt context.
- Link the focused phase to the Sessions and Deliverable views — deferred.
