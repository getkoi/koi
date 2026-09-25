# One TUI owns interactive preparation

Status: accepted. Interaction and successful-smoke approval flow amended by ADR-0057. Supersedes the interactive command entry points in ADR-0053/0054;
retains ADR-0055 and implements framework ADR-0010.

Bare `yokai` opens preparation at the first step needing attention, or enters the cockpit when
ready. Preparation covers runtime settings, environment readiness, sensor review, phase assessment
and a final readiness summary. The cockpit's Prepare control queues a request while a phase runs;
settings become editable only when that phase finishes or the supervisor has stopped. A sandbox
cockpit returns to the host preparation surface without onboarding inside the VM.

Remove public `configure`, `sensors` and `assess` subcommands. Retain `doctor`, `migrate`, `guidance`
and the existing launch flags. The `/yokai sensors|assess|sandbox` helper operations remain supported.
Headless execution and sandbox re-entry never open preparation or write defaults.

Generation is explicit and shows the selected agent/model. Read-only proposals use the same bundled
policies as the helper. The UI displays source/coverage information, script diffs, removal reasons,
gaps and per-phase choices. Users can request a textual revision, edit individual scripts in their
external editor, or edit phase tier, strategy and reason directly. Plain is the default suggestion;
swarm requires independently mergeable work and enabled runtime support.

ACP agents can stream narration before their final proposal. Preparation accepts a single JSON
object surrounded by narration or Markdown fences, while retaining typed schema validation.
Malformed, nested-wrapper and multiple-object responses fail with revision/retry guidance; the
driver never repairs JSON or chooses between competing proposals. Parsing does not approve or save.
Sensor prompts specify every field type and include a complete JSON example. Explanatory gaps and
exclusions also accept objects with `item`, `reason` and optional `category`; all fields remain
visible as review text. Unknown fields and invalid types are rejected, script bodies are unchanged,
and a structured gap blocks approval just like a plain-text gap.

Command review authorizes only temporary smoke execution. Final approval saves the entire reviewed
gate after results are inspected; valid product failures stay red. Edits invalidate pending smoke
results. Missing/unsuitable images offer Dockerfile review/edit and an explicit build/rebuild action,
including replacement of the named sandbox. Each approved checkpoint survives exit. Unapproved
proposals do not. Readiness offers separate Start run and Save and exit actions.

Preparation jobs capture output and remain cancellable inside the TUI. Local children have dedicated
process groups; cancellation terminates descendants. Shared-folder leases and temporary sensor
folders let sandbox jobs notice host cancellation. Remote setup performed by the sandbox backend
is not rolled back; environment readiness must be checked again after cancellation. External editors
are the only preparation action that temporarily leaves the TUI terminal.

Settings sub-screens and preparation use the cockpit's terminal/yoru/hiru palette. Keyboard actions
have visible labels and mouse targets. Errors retain actionable Retry, revision, editor, environment
and exit paths. No preparation stage is represented as a fake execution phase or ledger entry.

Validation covers review/approval ordering, environment invalidation, shared skill metadata,
headless no-write behavior, subprocess cancellation, phase-boundary control and terminal rendering.
