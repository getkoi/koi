# 0050 — Token savings through phase-scoped session reuse

Amended by [ADR-0051](0051-two-session-savings-and-context-display.md): Seal and
Repair now share coder, and the TUI projects latest session occupancy.

An opt-in `token_savings: true` (`yokai --token-savings`, or the `koi init` picker)
reuses three conversations per phase: Plan/coder/Fix use the coder profile,
judge/Diagnose use judge, and Seal/Repair use seal. This amends ADR-0009's fresh
completed-session rule and ADR-0049's per-turn candidate selection to reduce
repeated context loading while keeping review separate from implementation.
Default behavior remains fresh sessions. Review is required, swarms are disabled
regardless of config or backlog tags, and all prompts prohibit agent delegation.
ACP currently has no dedicated delegation control, so that restriction is
prompt-enforced. Recovery's enablement, permissions, and scope remain unchanged.

## Lifecycle

Each conversation retains its selected candidate and session handle across
successful turns and restarts. A lane is one phase's implementation, review,
or seal conversation; it is not a new role or an extra process. A new phase
starts new lanes. An existing phase plan still skips Plan. The selected candidate
stays preferred until unavailable; an explicit launch pin can replace it.
Separate plan/triage/fix/repair profiles are ignored in this mode.

The native connector retains the handle immediately at session open. State lives
under `.koi/run/session-reuse/<encoded-phase>/<coder|judge|seal>/`: candidate,
live handle, and accounting checkpoint. This driver-owned state is excluded
from clean-tree attribution like the session log, and removed with the working
folder by consolidate. Successful turns retain the handle; interrupted turns
reattach it. Existing `live-session.json` behavior remains for the default mode.

Continuation prompts retain the current role, guides, permissions, and output
contract, referencing the current phase spec and feedback rather than repeating
the inline spec. New or replacement sessions always receive full context; the
connector chooses the prompt only after knowing whether reattachment succeeded.

Three is the normal session count, not a cap: failed reattachment opens a new
session, and explicit context exhaustion permits one replacement attempt per
requested turn. Record the failed attempt and discard its partial structured
output before parsing the replacement. A generic `MaxTokens` stop is not proof
of context exhaustion. Adapter-managed compaction remains available; no proactive
occupancy threshold is imposed.

## Accounting

The session log remains per turn with cumulative session usage and historical
context occupancy. Phase headers count distinct session identities and sum the
latest reported cost for each. Aggregate Build/recovery/phase accounting uses
per-session deltas, including a failed attempt before replacement, so reusing
context does not multiply recorded cost. Occupancy deltas are only a fallback
token estimate; compaction can reduce occupancy and never creates negative spend.
