# Yokai settings and migration

Run `yokai` from a Junji-prepared repository. Missing preparation opens a TUI wizard;
a ready project enters the cockpit. Use its **Prepare** control (`p`) to reopen preparation.
If a phase is running, the request stays queued until that phase finishes.
`yokai doctor` is read-only (`--probe` also contacts configured agents to verify authentication).
No installed skill is required on the execution machine. Public `configure`, `sensors` and
`assess` subcommands have been removed; preparation lives under bare `yokai`.

The optional helper skill offers `/yokai sensors`, `/yokai assess` and `/yokai sandbox`.
The binary bundles the same policy references; `yokai guidance sensors|assess|sandbox` prints them
without project setup. Sensor and assessment proposals use these references directly.

## Preparation wizard

The wizard shows one active step. **Flow** is the default pace: the suggestion is the decision, and
Enter accepts it. **Detail** (`yokai --detail`, or `d` while idle) reviews every step.
Approved steps are skipped. Tab or left/right arrows move between buttons. Up/down and
Page Up/Page Down scroll review content; in Details, up/down selects a script or phase. Buttons are
also clickable. Escape closes Details first, cancels active work, or exits from an idle main screen.
Approved checkpoints survive exit; unapproved proposals are discarded. The header keeps the roles
apart: yokai is the driver, junji is the method.

- **Runtime:** confirm a short agent/model and host/sandbox summary. Use Change for these choices;
  Advanced holds model bands, permissions and limits. Existing settings are preserved. Changing the
  summary's agent/model replaces all four candidate lists; use Advanced for individual bands.
- **Environment:** readiness is inspected automatically. If a sandbox needs repair, Yokai proposes a
  repository-backed Dockerfile. Review it, then choose **Approve and build** to save it, build the
  image and replace the named sandbox. Builds never start without that approval.
- **Sensors:** existing scripts open for review; missing scripts are generated automatically. Review
  the exact scripts and sources, then choose **Approve and test**. Yokai smoke-runs temporary copies
  and saves the entire gate automatically only when every check passes. Request changes revises the
  proposal; Details includes diffs, exclusions and external editing. Failed checks remain open.
- **Phase assessment:** missing choices are proposed automatically. Flow records a complete
  suggestion (tier, strategy, and reason on every unfinished phase) and continues. Detail waits for
  **Approve and continue**. Details lets you edit individual rows.
- **Readiness:** checks run automatically. Successful smoke results from this preparation session are
  reused only while the product tree, scripts, verification bar and environment remain unchanged.
  Other preflight checks still run. Flow starts the run when the check passes, unless preparation
  was opened from the cockpit. Detail, and the cockpit Prepare control, wait for **Start run** or
  **Save and exit**.

The selected agent/model stays visible. Generation, builds and checks show live output and Cancel.
A failed proposal gets one automatic read-only retry, then a specific error and recovery action.
Script defects and coverage gaps block saving; genuine product failures require explicit review to
save a failing gate and still block readiness. They are never automatically repaired or weakened.
Edits invalidate smoke results. Cancellation stops local process groups and removes temporary
scripts; sandbox jobs detect removed shared leases. Completed backend changes are not rolled back.
An external editor temporarily owns the terminal; other preparation stays in the TUI.

For a greenfield project, first use Junji to prepare scope, phases and runnable verification commands.
If the repository lacks a required check, Yokai reports the gap. Add that real project check as
separate work, then return to Sensors. It never invents a passing script to finish the wizard.

## Files and precedence

Settings resolve as built-in defaults → `.koi/yokai.yml` → `.koi/run/yokai.yml` → explicit CLI flags.
Each mapping merges recursively, including roles, session options, sandbox settings and tier bands.
Lists replace as a whole, preserving candidate order. `null` clears a value to its built-in default;
`[]` deliberately clears a list such as `build.guides`. A supplied empty tier list is invalid.
An omitted tier band inherits the lower layer, then the built-in candidate.

For example, durable settings:

```yaml
agent: claude
agent_timeout_secs: 2400
sensor_timeout_secs: 1200
permission: approve-all
token_savings: false
build:
  judge: true
  max_iters: 8
  guides: [docs/style.md]
swarm:
  enabled: false
  max_workers: 8
sandbox:
  enabled: false
```

The effort file holds reviewed phase assessments and any effort-specific differences:

```yaml
# .koi/run/yokai.yml
build:
  max_iters: 3
phases:
  P2:
    tier: high
    strategy: plain
    reason: Cross-module state migration with recovery invariants.
```

Save these choices after human approval through the helper or wizard. It inherits durable guides, timeouts and sandbox
preferences. `yokai --max-iters 2` overrides the iteration limit for that launch.
`--token-savings` and `--no-token-savings` override saved token savings in either direction.
`--agent`, `--model` and `--effort` pin the runtime candidate for the launch.
Budgets (`--max-cost`, `--max-tokens`), `--once`, `--headless`, `--host`, `--allow-gated` and theme
remain launch choices.

Optional `tiers` defines `low`, `medium`, `high` and `ultra` ordered candidate lists, plus
`retry_after_secs`. Candidate fields are `agent`, `model`, `effort`, `speed`. `roles.<role>.tier`
can lift a role's tier; roles are plan, coder, judge, seal, triage, repair and fix.
Opaque ACP settings live under `session_options`. Recovery accepts a boolean or its legacy mapping.
Accepted legacy fields survive migration and wizard edits.

The nested `sandbox` mapping accepts `enabled`, `backend` (`docker` or `apple`), `image`, `name`,
`memory` and `cpus`. Enabled sandboxes require a repo-owned image. The Dockerfile and optional
`sandbox-setup.sh` hook remain separate files. `--host` bypasses the sandbox for one invocation.
Smoke checks and readiness run in the selected environment. Sandbox re-entry never onboards.

## Sensor preparation and review

Yokai reads the verification bar, repository instructions, CI and existing project checks in a
read-only agent turn. Each proposed sensor identifies its source command, coverage and prerequisites.
It wraps established commands; it does not invent assertions to satisfy prose. Missing required
checks are reported as gaps and proposed as separate work. They block saving a complete gate.
Commit conventions, historical commits, setup and manual approvals do not become unrelated sensors.

If sensors already exist, the Sensors screen opens them for direct review without an agent turn.
Inspect the existing scripts against the displayed bar, and confirm their command
sources, coverage and prerequisites before choosing Approve and test. Passing smoke checks record
fingerprints without rewriting unchanged scripts. Missing review metadata does not mean sensors are missing. Agent
proposals remain available when checks need changes; headless startup still requires saved review.

Review the exact commands before execution. Yokai validates shell syntax and smoke-runs temporary
copies of every proposed sensor, from the repository root with captured output and process-group cancellation, on the host or
configured sandbox. Scripts must rely on that cwd rather than derive the root from their file path.
Approve and test authorizes saving the complete reviewed gate if every check passes. Failures
require review; no failing gate is saved automatically. Declining review leaves existing sensors intact. Temporary script copies are removed after the review.

All smoke results are reported, including failures. Obvious shell errors, unavailable executables
and timeouts block saving; other failures require explicit classification during review. A legitimate
product-check failure stays intact. Approving a correctly executing but red gate records its review;
it does not make readiness green or allow a phase to complete. Missing dependencies belong in
preparation, not in sensor scripts.

Existing sensors cannot disappear by omission. Removing a wrong-scope, duplicate or obsolete check
requires a specific reason shown during review. Failure alone is never a removal reason.
Replaced and removed originals receive unique hidden `.before-review-*` backups in the sensor
folder, which are not executed. Approval of setup never authorizes a human-gated phase.

The durable `gate_review` mapping in `.koi/yokai.yml` contains `version: 2`, `bar_sha256`, a
`scripts` mapping of filename to SHA-256, and `environment_sha256`. It stores no duplicate script bodies. Changing the
verification section or adding, removing or editing a sensor invalidates review; unrelated CONTEXT
sections do not. The driver rechecks this binding during execution. The environment fingerprint
binds host/sandbox, backend, selected image, Dockerfile and setup-hook contents. An environment
change requires re-smoke and approval of the existing gate, without regeneration. Rebuilds invalidate
environment approval before changing the image, including mutable-tag rebuilds. The helper and
wizard share the exact metadata contract in framework ADR-0010. Use the helper's metadata calculator
after smoke and human approval; never fabricate approval or refresh fingerprints to bypass review.

## Phase assessment

`/yokai assess` and the wizard’s Phase assessment screen propose a model-capability tier and Build strategy for
each unfinished BACKLOG phase. Low fits mechanical edits; medium fits bounded implementation;
high fits substantial cross-module reasoning; ultra is for unusually difficult, tightly coupled work.
Use plain by default. Swarm needs independently mergeable work with clear ownership and integration
checks; a long task alone is not enough. `swarm.enabled: false` or token savings still forces plain.

Review `phases.<ID>.tier`, `strategy` and a short `reason` before saving `.koi/run/yokai.yml`.
Approval through the helper skill is sufficient: complete saved choices are authoritative. Startup
does not request a second approval, agent proposal or assessment fingerprint. Junji alone does not
require the mapping. YAML choices override optional legacy heading tags and stay out of plan Markdown.

Interactive setup proposes missing or incomplete assessments. Existing complete choices remain in
use after status, plan or scope edits. Reconsider them with `/yokai assess` or the cockpit’s Prepare menu
when scope changes warrant different choices; Yokai does not infer staleness from hashes. Explicit
CLI assessment can review existing values without an agent and preserves unrelated settings.
New phases need complete entries; removed or renumbered IDs require mapping cleanup.

Headless startup and sandbox re-entry stop only for invalid, missing or incomplete mappings, never
for missing assessment approval metadata. Old `reviewed_sha256` fields are accepted but ignored and
omitted on explicit assessment saves; startup does not rewrite them. Assessment never authorizes
`[gated]` work: `--allow-gated` remains a separate launch choice subject to standing directives.

## Migrate an existing installation

The Koi binary has been removed without a compatibility wrapper. Replace `koi setup` / `koi init`
with interactive `yokai`, and `koi doctor` with `yokai doctor`.

```bash
yokai migrate
```

This validates `.koi/run/config.yml` and `.koi/sandbox.yml`, moves reusable values to `.koi/yokai.yml`,
and retains byte-for-byte originals as `config.yml.legacy` and `sandbox.yml.legacy`.
Unreadable files, malformed YAML and unknown settings are errors, not defaults.

If legacy settings conflict with durable or effort settings, migration lists the field paths and
makes no settings changes. Reconcile them manually or explicitly choose a side:

```bash
yokai migrate --prefer legacy
# or
yokai migrate --prefer new
```

The choice resolves settings collisions only; other fields survive. Choosing legacy also resolves
colliding effort values. Writes are atomic per destination; originals remain recoverable and retrying
after interruption accepts identical backups. A different backup is never overwritten.

Migration then converts `.koi/gate-review.yml` into compact durable metadata only if the receipt
exactly matches the current bar and scripts and does not conflict with existing metadata. It removes
the old receipt after a successful write. A stale or conflicting receipt is retained and reported;
`--prefer` cannot approve changed checks. Reconcile through `yokai`. Ordinary headless
startup never migrates; interactive startup offers migration. Review and commit the resulting files.

Migration leaves active plans, customized METHOD/CONTEXT, progress and sensors unchanged. It does
not manufacture phase assessments; open Phase assessment in `yokai` for an existing effort.
To adopt new method templates, merge relevant prose deliberately, preserving custom sections and
standing directives. `begin` never overwrites an active backlog or customized method.

`consolidate` removes all of `.koi/run/`: assessments, effort differences, session handles, ledgers,
recovery and budget accounting. It preserves everything else under `.koi/`. The next effort inherits
reusable settings but needs its own phase assessment and starts new accounting. Junji's free workflow
and this convention do not depend on private Yokai implementation code; licensing changes are separate.

Legacy gate migration retains exact content-review evidence but cannot prove the smoke environment.
Version-1 metadata therefore requires one environment smoke review in the wizard or helper.
It never silently approves changed checks or upgrades unproven environment metadata.
