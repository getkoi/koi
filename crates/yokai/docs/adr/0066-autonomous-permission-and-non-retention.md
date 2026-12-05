# 0066 — The agent always acts without asking; Tori retains nothing and filters nothing

Status: accepted. Supersedes the three-modes part of [ADR-0003](0003-native-acp-connector-only.md)
and removes the `permission` setting introduced by [ADR-0007](0007-init-config-wizard-and-begin-reconnaissance.md).
Confirmed by [0072](0072-no-acp-traffic-log.md): Tori records no ACP traffic, so "Tori writes
nothing new to disk" holds without exception. The SDK version named under Consequences is now 5.x
([0067](0067-latest-acp-sdk-on-stable-protocol-v1.md)), which still cannot set the working directory.
Amended before release (2026-12-04): the secret masking this record first decided was removed;
see "Secret masking, built and removed" below.

## Decision

**Permission.** There is no user-facing permission option. The `--permission` flag, the
`permission:` key in `yokai.yml`, the setup wizard's Permission step and `PermissionMode::DenyAll`
are gone. Tori keeps two internal postures, fixed per role by the caller:

- `ApproveAll` for write roles: plan, coder, seal, repair, fix.
- `ApproveReads` for read-only roles: judge, diagnose (triage) and preparation jobs. It approves
  read, search and fetch tool calls and rejects the rest. Fetch stays approved.

An old `yokai.yml` that still has `permission:` loads. Yokai prints one warning that the key was
removed and is ignored (`yokai doctor` lists it as a warning), and the next settings save drops
the key. Setup, the wizard review, `doctor`, the README and the docs carry a short notice: the
agent acts without asking for confirmation; koi is built for unattended runs.

**Non-retention.** Tori retains nothing and does not filter what the agent says:

- The agent inherits the developer's environment by decision. Tori does not filter it, read it or
  log it.
- Tori writes nothing new to disk. The only file it writes is the live-session handle (session id,
  agent, role), created with mode `0600` on Unix.
- Every text-bearing progress event (agent text, thoughts, tool-call name and detail, file-edit
  path, notices, raw lines), the re-emitted stderr tail and `TurnSummary.error` pass through
  `tori::sanitize` at the Tori boundary. It strips terminal control sequences (CSI, OSC, DCS and
  the other string sequences, `ESC` escapes, C1 and stray C0 controls) and nothing else. Every
  field is sanitized first and then cut to its cap; the stderr tail is bounded by line count and
  by bytes per line.
- Yokai applies the same function where it writes agent- or sensor-derived text into committed
  `.koi/run/` files (`FEEDBACK.md`, `saves/*.md`, `RECOVERY.md`) and to everything headless prints.
- Live-session reattach is keyed on agent **and** role, so one role never picks up another role's
  conversation. A handle without a role (written by an older build) never matches.

**Out of Tori by decision.** Tori does not offer the ACP client capabilities `fs/*`
(read/write text file), `terminal/*` or elicitation:

- `fs/*` and `terminal/*` would have the agent ask Tori to read, write and run commands on its
  behalf. They exist for editors that show unsaved buffers and embedded terminals. Tori has
  neither; serving them would not confine the agent (it keeps its own tools) and would put Tori in
  the middle of the agent's work.
- Elicitation asks a human a question mid-turn. An autonomous run has no one to answer.

## Why

- The option was misleading. `Config.permission` was resolved but never read: every call site
  fixed `ApproveAll` or `ApproveReads`, so `deny-all` changed nothing. A dry-run mode also
  contradicts what koi is for. The safety net is the gate, Git and the optional sandbox, not
  per-action prompts.
- Headless output, CI logs and committed `.koi/run/` files outlive the run, and agent text can
  carry escape sequences that rewrite a terminal (window titles, hyperlinks, clears). Stripping
  them once, at the boundary, means every consumer (headless, TUI, files) gets text that cannot
  drive a terminal, without each one remembering to. Stripping is deterministic, so it can promise
  what it does.
- Everything Tori relays comes from the developer's own agent or the developer's own sensors, and
  lands in the developer's own terminal, logs and repository. koi creates no new leak path, so it
  has nothing to filter.

## Considered options

- **Make `permission` effective** — rejected: no one can answer a prompt in an unattended run, and
  `deny-all` produces a run that cannot do its job.
- **Reject old files with `permission:`** — rejected: a removed key should not stop a run.
- **Filter the agent's environment** — rejected: the agent needs the developer's credentials and
  tools; the goal is that Tori does not keep or repeat them.
- **Sanitize in each consumer** — rejected: easy to miss one; the boundary is the single place.
- **Mask secrets in what Tori relays** — built, then removed before release (below).

## Secret masking, built and removed

The first version of this record also had Tori mask secrets: the values of environment variables
whose name looked secret (`KEY`, `TOKEN`, `SECRET`, `PASSWORD`, …) and common token shapes
(`sk-…`, `ghp_…`, `Bearer …`, AWS key ids and others), with the stream emitter holding partial
words across chunks so a split token could not slip through. It was removed before release:

- It created no protection koi owed: the text comes from the developer's own agent and sensors,
  and the same secret is already in the developer's terminal, environment and files.
- It was best effort and promised more than it delivered: a secret with no recognizable name or
  shape, a short value, or one the agent writes to a file or commits passed untouched.
- Keeping secrets out of commits belongs to a secret scanner in the developer's gate or CI and to
  the forge's secret scanning, which are deterministic.

Do not re-add secret masking (or a traffic log, [0072](0072-no-acp-traffic-log.md)) without a new
ADR. The architecture sensor `tori_does_not_mask_secrets` fails if the old masking code returns.

## Consequences

- Scripts that pass `--permission` fail to parse and must drop the flag.
- koi does not filter or mask secrets in what the agent says or writes. `crates/tori/SECURITY.md`
  ("Output sanitizing") lists what is stripped and where.
- `agent-client-protocol` 1.3.0 offers no way to set the adapter's working directory, so the child
  inherits Yokai's. The repo still reaches the agent as the canonical `session/new` cwd, and a repo
  path that cannot be canonicalized fails the turn instead of falling back to a raw path.
