# Yokai settings and migration

Run `yokai` from a Junji-prepared repository. Interactive startup handles missing settings,
reviews sensors, proposes phase assessments, checks readiness and offers to start.
`yokai configure` edits reusable preferences; `yokai sensors` reviews the executable gate;
`yokai assess` reviews phase weights and modes. `yokai doctor` is read-only (`--probe` also contacts
configured agents to verify authentication). No installed skill is required on the execution machine.

The optional helper skill offers `/yokai sensors`, `/yokai assess` and `/yokai sandbox`.
The binary bundles the same policy references; `yokai guidance sensors|assess|sandbox` prints them
without project setup. Sensor and assessment proposals use these references directly.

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
    # reviewed_sha256 is added by Yokai after interactive review.
```

This example is a proposal until reviewed. It inherits durable guides, timeouts and sandbox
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

If sensors already exist, Yokai offers direct review without an agent turn. Decline the offer to
propose changes, inspect the existing scripts against the displayed bar, and confirm their command
sources, coverage and prerequisites before smoke execution. Final approval records fingerprints
without rewriting the scripts. Missing review metadata does not mean sensors are missing. Agent
proposals remain available when checks need changes; headless startup still requires saved review.

Review the exact commands before execution. Yokai validates shell syntax and smoke-runs temporary
copies of every proposed sensor, using the normal executor from the repository root, on the host or
configured sandbox. Scripts must rely on that cwd rather than derive the root from their file path.
No sensors or review metadata are saved until the results receive final approval. Declining either
review leaves existing sensors intact. Temporary script copies are removed after the review.

All smoke results are reported, including failures. Obvious shell errors, unavailable executables
and timeouts block saving; other failures require explicit classification during review. A legitimate
product-check failure stays intact. Approving a correctly executing but red gate records its review;
it does not make readiness green or allow a phase to complete. Missing dependencies belong in
preparation, not in sensor scripts.

Existing sensors cannot disappear by omission. Removing a wrong-scope, duplicate or obsolete check
requires a specific reason shown during review. Failure alone is never a removal reason.
Replaced and removed originals receive unique hidden `.before-review-*` backups in the sensor
folder, which are not executed. Approval of setup never authorizes a human-gated phase.

The durable `gate_review` mapping in `.koi/yokai.yml` contains `version: 1`, `bar_sha256` and a
`scripts` mapping of filename to SHA-256. It stores no duplicate script bodies. Changing the
verification section or adding, removing or editing a sensor invalidates review; unrelated CONTEXT
sections do not. The driver rechecks this binding during execution. Do not hand-author fingerprints.

## Phase assessment

`/yokai assess` and interactive `yokai assess` propose a model-capability tier and Build strategy for
each unfinished BACKLOG phase. Low fits mechanical edits; medium fits bounded implementation;
high fits substantial cross-module reasoning; ultra is for unusually difficult, tightly coupled work.
Use plain by default. Swarm needs independently mergeable work with clear ownership and integration
checks; a long task alone is not enough. `swarm.enabled: false` or token savings still forces plain.

Review the proposed `phases.<ID>.tier`, `strategy` and short `reason` in `.koi/run/yokai.yml`.
Existing choices are shown and preserved unless scope justifies a change. Yokai adds a
`reviewed_sha256` fingerprint after approval. Chat-assisted edits may propose values but must not
forge that fingerprint. These runtime choices never belong in PLAN or phase-plan Markdown.
Junji alone does not require the mapping. Reviewed YAML overrides optional legacy heading tags.

If every unfinished phase already has a tier, strategy and nonempty reason, decline the offer for
agent-proposed revisions to review that mapping directly against current scope. Final approval
records fingerprints without changing the choices. A helper-written mapping without fingerprints
is assessed but awaiting recorded review, not stale. A fingerprint mismatch is reported separately
as stale scope or choices. Neither case requires regeneration; incomplete mappings still need work.

Interactive setup proposes missing or stale assessments. New phases and changed phase scope require
review; removed or renumbered IDs require explicit mapping cleanup. Fingerprints bind the phase
title, gated flag, legacy annotations, backlog body, verification bar, any existing `Goal & scope`
plan section, and the reviewed choices. Status-only progress, plan outcomes and carry-forward notes
outside the phase block do not invalidate them. Creating or changing a plan's scope requires review
on a later launch if that phase is still unfinished.

Headless startup and sandbox re-entry stop on missing/stale assessments with instructions to run
interactive `yokai assess`; they never choose defaults or stamp metadata. The supervisor checks
scope again before starting the next phase. Assessment does not grant `[gated]` authorization;
`--allow-gated` remains an explicit launch choice subject to standing directives.

## Migrate an existing installation

The Koi binary has been removed without a compatibility wrapper. Replace `koi setup` / `koi init`
with interactive `yokai` or `yokai configure`, and `koi doctor` with `yokai doctor`.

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
`--prefer` cannot approve changed checks. Reconcile through `yokai sensors`. Ordinary headless
startup never migrates; interactive startup offers migration. Review and commit the resulting files.

Migration leaves active plans, customized METHOD/CONTEXT, progress and sensors unchanged. It does
not manufacture phase assessments; run interactive `yokai assess` for an existing effort.
To adopt new method templates, merge relevant prose deliberately, preserving custom sections and
standing directives. `begin` never overwrites an active backlog or customized method.

`consolidate` removes all of `.koi/run/`: assessments, effort differences, session handles, ledgers,
recovery and budget accounting. It preserves everything else under `.koi/`. The next effort inherits
reusable settings but needs its own phase assessment and starts new accounting. Junji's free workflow
and this convention do not depend on private Yokai implementation code; licensing changes are separate.
