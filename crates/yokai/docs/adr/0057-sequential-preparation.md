# Sequential preparation asks for decisions, not orchestration

Status: accepted. Amends driver ADR-0056 and the conditional-approval wording of framework ADR-0010.

The preparation wizard shows one active step. It chooses necessary work, skips already approved
inputs, generates missing proposals and advances after successful jobs. There is no step sidebar
or exposed command palette. Enter selects a focused button; Tab/left/right move focus, mouse clicks
activate buttons, and Details exposes diffs, editing and advanced settings. Escape closes details,
cancels active work without restarting it, or exits from an idle main screen.

Runtime setup starts with one agent/model/environment summary. Unedited layered choices remain
intact. Changing the simple agent/model fields replaces all four candidate lists; advanced band,
role, permission and execution settings remain available through the existing editor. Saves detect
concurrent edits and preserve unrelated YAML fields. No defaults are written before Continue.

Existing sensors needing review open directly. Missing sensors generate automatically. Assessment
proposals are automatic only when choices are incomplete. Proposals use a read-only agent turn with
one visible automatic retry on generation/parsing failure. Persistent errors stay open with relevant
recovery actions. Requests for revision produce a new proposal requiring review.

Approve and test authorizes execution of the exact temporary scripts and conditional saving of the
whole gate: all checks must pass. Failures never autosave or trigger an agent repair. Script defects
and missing coverage block saving; a human can explicitly acknowledge genuine product failures and
save the failing gate, which still blocks readiness. Approval does not authorize human-gated phases.
Environment changes re-smoke existing scripts, without regenerating them.

Environment readiness is inspected automatically. A sandbox failure can produce a Dockerfile
proposal, but saving/building/replacing the named sandbox requires Approve and build. Rebuilds
invalidate environment approval before any image mutation. Jobs remain cancellable; completed
backend changes are not rolled back.

Successful smoke evidence is in memory only. Readiness can reuse it when the product worktree,
verification bar, sensor contents and environment match. Product fingerprints exclude volatile run
files so assessment saves do not cause duplicate checks; code changes invalidate reuse. Missing
fingerprint evidence falls back to full checks. Other preflight checks always run. Start checks for
drift again; readiness never starts execution automatically. Save and exit remains a separate action.

Unapproved drafts disappear on cancellation/exit, approved checkpoints survive, and cockpit
preparation remains queued until a phase boundary. No public preparation subcommands return.
