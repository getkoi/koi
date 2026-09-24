# Yokai settings and migration

Run `yokai` from a Junji-prepared repository. Interactive startup handles missing setup and offers
to run after readiness checks. Use `yokai configure` to edit reusable preferences or `yokai doctor`
for read-only diagnostics (`--probe` also contacts configured agents to verify authentication).
Neither a setup command chain nor an installed Junji skill is required on the execution machine.

## Files and precedence

Settings resolve as built-in defaults → `.koi/yokai.yml` → optional `.koi/run/yokai.yml` → explicit
CLI flags. Each mapping merges recursively, including roles, session options, sandbox settings and
tier bands. Lists replace as a whole, preserving candidate order. `null` clears a value to its
built-in default; `[]` deliberately clears a list such as `build.guides`. A supplied empty tier list
is invalid. An omitted tier band inherits the lower layer, then the built-in candidate.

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

Most efforts need no override file. A particular effort can supply only these differences:

```yaml
# .koi/run/yokai.yml
build:
  max_iters: 3
phases:
  P2:
    strategy: plain
    tier: high
```

This inherits the durable guide, timeouts and sandbox preferences. `yokai --max-iters 2` overrides
the effort's iteration limit for that launch. `--token-savings` and `--no-token-savings` explicitly
override saved token savings in either direction. `--agent`, `--model` and `--effort` pin the runtime
candidate for the launch. Budgets (`--max-cost`, `--max-tokens`), `--once`, `--headless`, `--host`,
`--allow-gated` and the theme flag remain launch choices.

Optional `tiers` defines `low`, `medium`, `high` and `ultra` ordered candidate lists, plus
`retry_after_secs`. Candidate fields are `agent`, `model`, `effort`, `speed`. `roles.<role>.tier`
can lift a role's tier; the roles are plan, coder, judge, seal, triage, repair and fix. Opaque ACP
settings live under `session_options`. Recovery accepts a boolean or the existing legacy mapping.
`build.judge_model` and other accepted legacy fields are preserved during migration and wizard edits.

Phase overrides belong only to the effort file, keyed by existing phase ID. They override optional
legacy heading annotations; absent values retain annotations or use plain/medium defaults. They
never alter the headings, dependency order, status or `[gated]` marker. If you renumber a phase,
review its override. Junji neither reads nor writes this configuration schema.

The nested `sandbox` mapping accepts `enabled`, `backend` (`docker` or `apple`), `image`, `name`,
`memory` and `cpus`. Enabled sandboxes require a repo-owned image. The Dockerfile and optional
`sandbox-setup.sh` hook remain separate files. `--host` bypasses the sandbox for one invocation.
Readiness runs in the selected execution environment. Sandbox re-entry does not repeat onboarding.

## Gate review

Yokai's configured agent reads CONTEXT and project checks in a read-only turn, then proposes JSON
containing a rationale and atomic shell scripts. Review the complete verification bar and exact
scripts before approving. Yokai validates shell syntax, keeps omitted existing sensors, and preserves
replaced script originals as `.sh.before-review` files. Preserve an existing backup elsewhere before
approving a second replacement of that script. No agent proposal can silently delete checks.

`.koi/gate-review.yml` stores the reviewed verification section and script contents. Other CONTEXT
sections can change without invalidating it. Changing the verification bar or a script requires human
reconciliation; headless execution reports the mismatch. Do not author or edit the receipt yourself.
Shell validity and a passing check are distinct: failing checks remain intact, with their output
reported. Setup does not weaken the bar or approve gated phases. A prepared failing gate may be used
by the normal Build loop to fix the underlying implementation, but no phase can complete while red.

## Migrate an existing installation

The Koi binary has been removed without a compatibility wrapper. Replace `koi setup` / `koi init`
with interactive `yokai` or `yokai configure`, and `koi doctor` with `yokai doctor`.

```bash
yokai migrate
```

This validates `.koi/run/config.yml` and `.koi/sandbox.yml`, moves reusable values to `.koi/yokai.yml`,
and retains byte-for-byte originals as `config.yml.legacy` and `sandbox.yml.legacy`. New-only projects
are already migrated. Unreadable files, malformed YAML and unknown settings are errors, not defaults.

If legacy values conflict with durable or effort settings, migration lists the field paths and makes
no changes. Reconcile the files manually or explicitly choose a side:

```bash
yokai migrate --prefer legacy
# or
yokai migrate --prefer new
```

The choice resolves collisions only; other fields survive. Choosing legacy also resolves colliding
effort values so the chosen value is effective. Writes are atomic per destination, originals stay
recoverable until success, and retrying after interruption accepts identical backups. An existing
different backup blocks migration rather than being overwritten. After success, review the settings
and commit them with the project. Retain or archive the originals until satisfied.

Migration leaves active plans, customized METHOD/CONTEXT, phase progress and sensors unchanged. Old
annotated headings still work. To adopt the simplified method in an active effort, compare current
skill templates with your copies and merge the relevant prose deliberately, preserving standing
directives and custom sections. `begin` never overwrites an active backlog or customized method.
Fresh efforts automatically use the new templates.

`consolidate` still removes all of `.koi/run/`: effort overrides, session handles, ledgers, recovery,
and budget accounting. It preserves everything else under `.koi/`. The next effort inherits reusable
settings but starts new accounting. Junji's free workflow and this convention do not depend on private
Yokai implementation code; distribution and licensing changes are follow-up work.
