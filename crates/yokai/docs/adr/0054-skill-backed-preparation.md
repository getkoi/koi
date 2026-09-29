# Skill-backed sensor preparation and phase assessment

Status: accepted. Amends ADR-0053 and ADR-0030. Implements framework ADR-0008.

Assessment fingerprints below are superseded by [0055](0055-authoritative-assessment-mapping.md).
The previous inline onboarding prompt only requested atomic scripts and validated Bash syntax.
It did not reuse the sensor helper's knowledge, expose coverage gaps, or establish that a script
executed the intended project check. The driver also accepted implicit phase execution defaults.

The binary includes the helper's sensor, assessment and sandbox policy references verbatim.
`yokai guidance <operation>` exposes them without setup. Read-only connector turns produce structured
sensor/assessment proposals; the driver owns review, execution, comparison and persistence.

Existing scripts can enter command review directly without a connector turn. The human confirms
command provenance, verification coverage and prerequisites from the displayed bar and scripts;
smoke execution and final approval remain required. Missing metadata is not a request to regenerate
sensors. Choosing agent-assisted changes still follows the structured proposal path.

Sensor proposals carry source commands, coverage, prerequisites, exclusions and gaps. Required gaps
stop preparation. Every existing sensor must be retained or explicitly removed with a reason.
After command review, temporary scripts run through the normal sensor executor from the repo root,
collecting every result. Sandbox smoke re-entry runs only the staged scripts and returns results;
it never onboards, launches phases or records approval. Scripts cannot rely on their file location.
Recognizable execution defects block saving; other failures are classified by the reviewer.
Final approval rechecks the bar, original sensors and temporary contents before saving. Originals
receive unique hidden backups. Failures remain failures after review.

Durable `gate_review` contains versioned SHA-256 fingerprints instead of duplicate contents.
Readiness and runtime checks compare the current inputs. Explicit legacy migration requires an
exact match and no conflicting compact metadata; stale receipts survive for reconciliation.

Assessment proposals cover all unfinished phase IDs with tier, strategy and reason. Review shows
existing choices and orphan cleanup. Complete existing mappings can be reviewed directly without
an agent proposal, including helper-written choices awaiting their first recorded review. Diagnostics
distinguish absent review fingerprints from mismatched ones. Approval always binds the displayed
current scope; declining never stamps metadata or supplies missing choices. Saving checks that scope and effort settings did not change
while the proposal was reviewed, preserves unrelated YAML and records fingerprints. Each fingerprint
binds the backlog phase block (excluding status), existing plan Goal & scope, verification bar and
choices. Outcomes and carry-forward outside the phase block are excluded. Legacy tags and gated
flags are scope inputs; new phases and changed scopes need review. Completed phases need no current
assessment. Headless startup stops on absent/stale mappings, and the supervisor rechecks the next
phase before an agent turn. An existing live phase's normal Plan/Build/Seal lifecycle is unchanged;
relaunching an unfinished phase after its plan scope was created requires assessment review.

The driver does not infer test correctness from exit zero, automatically remove failing checks,
refresh fingerprints during unattended execution, or put execution choices in Markdown. Standalone
Junji and explicit gated-phase authorization retain the ownership described in ADR-0053.

Interactive preparation now uses the single TUI surface in [ADR-0056](0056-tui-preparation-wizard.md).
