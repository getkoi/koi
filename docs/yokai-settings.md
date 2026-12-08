# Yokai settings and migration

Run `yokai setup` to configure a project at any time. Bare `yokai` opens preparation for missing
inputs or enters the cockpit directly when already prepared. **Setup** (`p`) is available when the run
is stopped. Active execution shows run controls instead.
`yokai doctor` is read-only (`--probe` also contacts configured agents to verify authentication).
No installed skill is required on the execution machine. Public `configure`, `sensors` and
`assess` subcommands have been removed; startup and explicit setup share one wizard.

The optional helper skill offers `/yokai sensors`, `/yokai assess` and `/yokai sandbox`, plus
`/yokai turn` for one agent turn outside a run (ADR-0079) and `/yokai steer` for an agent that
starts a headless run and acts at its Halts (ADR-0082).
The binary bundles the same policy references; `yokai guidance sensors|assess|sandbox|turn|steer`
prints them without project setup. Sensor and assessment proposals use these references directly.

## Preparation wizard

The wizard shows five steps in a clickable vertical timeline: Configuration, Environment, Checks,
Phases, and Review and start. Each step shows pending, working, needs approval, complete, or failed
status. Click a visited or completed step, or press its number (`1`–`5`), to reopen it. Viewing a step
preserves drafts and does not restart work. Back returns to the previous available step.

Up/down moves through configuration fields and actions. Left/right changes simple agent and
environment choices; Enter opens a picker or activates a button. Tab also moves focus. In review,
up/down selects a script or phase; Page Up/Page Down scrolls the inspector. Rows, fields, and buttons
are clickable. Wide screens place the inspector beside the list; compact screens stack them.
Details and Output scroll independently. Use the wheel over a pane, or F6 to switch the target
for Page Up/Page Down. Click or drag either scrollbar to change its position.
Review screens use the available height; wide tier configuration uses four selectable cards.
Escape closes Details first, returns from a tier editor or job preview, cancels active work, or exits
from an idle main screen. Approved checkpoints survive exit; unapproved drafts belong to the visit.

- **Configuration:** first choose **One model** or **Use tiers**, prefilled from saved settings.
  One model uses the same agent/model for all four bands. Tiers opens Low, Medium, High, and Ultra;
  select a band to edit its agent/model. Choose an agent (`a`), model (`m`), and environment (`e`). Uppercase keys
  also work; `i` edits a sandbox image. Fields show the current draft. The searchable ACP model menu
  includes the agent default, custom IDs, and retry. **Tiers** reopens band configuration; **Model style**
  returns to the first choice. **Details → More settings** holds limits and fallback
  candidate lists, carrying unsaved form edits with it. Unedited settings are preserved.
- **Environment:** readiness is inspected automatically. If a sandbox needs repair, Yokai proposes a
  repository-backed Dockerfile. Review it, then choose **Approve and build** to save it, build the
  image and replace the named sandbox. Builds never start without that approval.
- **Sensors:** existing scripts open for review; missing scripts are generated automatically. Review
  the exact scripts and sources, then choose **Approve and test**. Yokai smoke-runs temporary copies
  and saves the entire gate automatically only when every check passes. Request changes revises the
  proposal; Details includes diffs and external editing. Review notes holds the bar, gaps, and
  exclusions. Failed checks remain open with per-script output.
- **Phase assessment:** missing choices are proposed automatically. **Review phases** waits for
  **Approve and continue** before saving new or edited choices. Every unfinished
  phase needs a tier and a reason. Details lets you edit individual rows. Previously
  approved, complete mappings need no second approval.
- **Review and start:** readiness checks run automatically. Successful smoke results from this preparation session are
  reused only while the product tree, scripts, verification bar and environment remain unchanged.
  Other preflight checks still run. The final summary links back to configuration, environment,
  checks, and approved phase choices. Choose **Start run**, **Back**, or **Save and exit**. Every
  preparation visit waits here, including preparation opened by bare `yokai`. Later bare launches
  of an already prepared project still execute directly. `--detail` remains a compatibility flag.

Generation, builds, and checks show a small animated Kitsune, elapsed time, and a task-specific
message. Smoke progress names the current check and its position. Details exposes captured output.
`YOKAI_REDUCED_MOTION=1` keeps the Kitsune static while time and messages update. You can inspect
another timeline step while a job runs; **Edit (cancel work)** stops it before opening that step.
Cancellation preserves the pre-job draft. Environment changes require fresh smoke, preserving check
commands and phase choices.
A failed proposal gets one automatic read-only retry, then a specific error and recovery action.
Script defects and coverage gaps block saving; genuine product failures require explicit review to
save a failing gate and still block readiness. They are never automatically repaired or weakened.
Edits invalidate smoke results. Cancellation stops local process groups and removes temporary
scripts; sandbox jobs detect removed shared leases. Completed backend changes are not rolled back.
An external editor temporarily owns the terminal; other preparation stays in the TUI.

In a new Git repository, `yokai setup` can save runtime preferences before method files exist.
It then shows the Junji handoff and Save and exit. Environment jobs, sensors, assessments, and
execution wait for the method handoff. Use Junji to prepare scope and phases; run `/junji next`
for the bootstrap phase when real verification commands need to be established.
If the repository lacks a required check, Yokai reports the gap. Add that real project check as
separate work, then return to Sensors. It never invents a passing script to finish the wizard.

## Files and precedence

Settings resolve as built-in defaults → `.koi/yokai.yml` → `.koi/run/yokai.yml` → explicit CLI flags.
Each mapping merges recursively, including roles, session options, sandbox settings and tier bands.
Lists replace as a whole, preserving candidate order. A leftover `permission:` key is ignored with a
warning and dropped on the next save: the agent always acts without asking (driver ADR-0066). `null` clears a value to its built-in default;
`[]` deliberately clears a list such as `build.guides`. A supplied empty tier list is invalid.
An omitted tier band inherits the lower layer, then the built-in candidate.

For example, durable settings:

```yaml
agent: claude
agent_timeout_secs: 2400
sensor_timeout_secs: 1200
token_savings: false
build:
  judge: true
  max_iters: 8
  guides: [docs/style.md]
sandbox:
  enabled: false
```

The effort file holds effort-specific settings. The following example includes the phase mapping used by legacy Markdown runs. JSON runs store each reviewed choice on its board card under `yokai.model-tier` and `yokai.reason`.

```yaml
# .koi/run/yokai.yml
build:
  max_iters: 3
phases:
  P2:
    tier: high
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

`model_mode: single|tiers` remembers the setup choice. Candidate lists remain authoritative for
execution. Older settings infer the choice from their existing bands.

The nested `sandbox` mapping accepts `enabled`, `backend` (`docker` or `apple`), `image`, `name`,
`memory` and `cpus`. Enabled sandboxes require a repo-owned image. The Dockerfile and optional
`sandbox-setup.sh` hook remain separate files. `--host` bypasses the sandbox for one invocation.
The launcher copies a Linux `yokai` of the host's version into the VM: on first launch it downloads
the release's static musl build, checks its sha256 and caches it under `~/.local/share/koi/bin`.
Dev builds without a release set `YOKAI_LINUX_BINARY` or run `scripts/build-linux-artifacts.sh`.
`yokai doctor` shows which source the next launch uses (driver ADR-0064).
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

`/yokai assess` and the wizard’s Phase assessment screen propose a model-capability tier for
each unfinished BACKLOG phase. Low fits mechanical edits; medium fits bounded implementation;
high fits substantial cross-module reasoning; ultra is for unusually difficult, tightly coupled work.
Every Build phase is one coder and then one judge.

Review the tier and reason before saving them on the selected phase in `BOARD.json`. For a legacy Markdown run, save the mapping under `phases.<ID>` in the effort YAML.
Approval through the helper skill is sufficient: complete saved choices are authoritative. Startup
does not request a second approval, agent proposal or assessment fingerprint. Junji alone does not
require the mapping. A leftover `swarm` block or `phases.*.strategy` still loads and is ignored;
the next save drops it. A leftover `[plain]` or `[swarm]` heading tag is ignored and stripped
when that heading’s status is rewritten. YAML choices stay out of plan Markdown.

Interactive setup proposes missing or incomplete assessments. Existing complete choices remain in
use after status, plan or scope edits. Reconsider them with `/yokai assess` or Review phases in setup
when scope changes warrant different choices; Yokai does not infer staleness from hashes. Explicit
setup review can inspect existing values without an agent and preserves unrelated settings.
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
