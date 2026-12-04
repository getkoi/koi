---
name: tori-security
description: >-
  Tori's security invariants and the checks that prove them. Use before changing
  crates/tori (code or dependencies); how yokai builds a TurnRequest or consumes
  ProgressEvent / TurnSummary; what yokai writes under .koi/run/; what headless
  mode prints; the opt-in ACP traffic log (--acp-log); or how agents are resolved
  and installed from the ACP registry (koi agents, ResolveAgent, AgentLaunch).
---

# Tori security

Tori is koi's only bridge to a coding agent, and customer code, prompts and
credentials flow through it. The posture: **Tori retains nothing and re-emits
nothing secret**. Policy lives in
[crates/tori/SECURITY.md](../../../crates/tori/SECURITY.md),
[ADR-0066](../../../crates/yokai/docs/adr/0066-autonomous-permission-and-non-retention.md),
[ADR-0067](../../../crates/yokai/docs/adr/0067-latest-acp-sdk-on-stable-protocol-v1.md),
[ADR-0068](../../../crates/yokai/docs/adr/0068-acp-v1-correctness-graceful-cancel-and-close-policy.md),
[ADR-0069](../../../crates/yokai/docs/adr/0069-tori-progress-events-tool-call-lifecycle-bounded-and-coalesced.md),
[ADR-0070](../../../crates/yokai/docs/adr/0070-stop-reason-policy.md),
[ADR-0071](../../../crates/yokai/docs/adr/0071-graceful-abort.md),
[ADR-0072](../../../crates/yokai/docs/adr/0072-opt-in-acp-traffic-log.md)
and [ADR-0073](../../../crates/yokai/docs/adr/0073-agents-from-the-acp-registry.md);
this skill turns it into invariants with sensors.

## Threat model

- **Dev-local run.** The agent is trusted with the repo and the developer's
  environment, by decision. The risk is Tori itself keeping or repeating what
  passes through it: a session transcript on disk, a token echoed into the terminal.
- **Hosted or sandboxed run.** Headless stdout, CI logs and committed `.koi/run/`
  files outlive the run and are read by people who never saw the environment.
  Everything that reaches them is redacted once, at the Tori boundary, and again
  where yokai prints or commits.
- **Agent binaries.** The ACP registry points at archives and packages koi does
  not control. A tampered download, a hostile archive or a silent upgrade would
  run attacker code with the developer's credentials. Installs are explicit,
  checksummed and fail closed, and Tori only runs what its caller resolved.
- **Logs and telemetry.** Tori has none. The ACP SDK logs every JSON-RPC message
  at `trace`; a subscriber anywhere in the workspace would turn that into a full
  transcript.

## Invariants

1. **Retains nothing.** By default the only file Tori writes is the live-session
   handle (`live_session.rs`: session id, agent, role; `0600`). No prompt, file
   content, env or transcript on disk. The handle is gitignored by yokai's managed
   block. The one exception is invariant 12.
2. **Redacts everything it emits.** Progress events, the stderr tail and error
   strings pass through `tori::redact`; structured payloads (tool calls, diffs,
   plans, session info, commands, mode, config, non-text blocks) are redacted
   *then* capped by their `sanitized()`. Yokai redacts what it writes to
   `.koi/run/` and everything headless prints.
3. **No network.** No HTTP/WebSocket client, telemetry or analytics; the agent is
   reached over the child's stdio only.
4. **No trace subscriber.** No crate in the workspace installs a `tracing`
   subscriber.
5. **No user-facing permission.** Write roles `ApproveAll`; read-only roles
   (judge, diagnose, preparation) `ApproveReads`. The autonomy notice stays where
   ADR-0066 put it.
6. **Env inherited untouched.** The agent gets the developer's env by decision;
   Tori neither filters nor logs it. Only `redact.rs` reads it, to mask values.
7. **No shell.** Tori spawns the `AgentLaunch` its caller resolved
   (`ResolveAgent`): an absolute program plus argv and env, never through a shell.
   Only known aliases and registry ids resolve; any other name is rejected and
   never interpolated into a command.
8. **Bounded buffers and bounded stops.** Stderr capture and tail, progress
   channel, pending text, stream hold, every field read from the agent (diffs,
   tool text, lists) and the events parked under backpressure all have caps; the
   notification handler never waits on a consumer, and the end-of-turn wait for
   parked events is bounded. A cancelled or timed-out
   turn ends within `CANCEL_GRACE` + `SHUTDOWN_SLACK`; dropping the turn kills the
   adapter at once. yokai's own stops (cockpit, quit, headless closed pipe,
   supervisor, preparation jobs) wait at most `abort::STOP_BOUND`, and a second
   abort kills at once. The cockpit's tool-call, plan and title state is capped.
9. **Stable ACP v1.** No `unstable_*` SDK feature; `fs/*`, `terminal/*` and
   elicitation are not advertised; another protocol version is refused; Tori
   never authenticates or runs a login for the agent.
10. **Dependencies are deliberate.** A new crate in `crates/tori` carries a written
    justification and passes `cargo deny check`.
11. **Reattach keyed on agent + role.** One role never resumes another's session,
    and a session that may be reattached is never closed.
12. **The ACP log is opt-in, redacted, bounded and never committable.** Only a
    caller opens one (`tori::AcpLog`, from yokai's launch-only `--acp-log`: no
    YAML key, no env var, refused in sandbox mode); `TurnRequest::acp_log` is
    `None` by default and then nothing is captured. Every line is redacted before
    it is queued, each message and the file are capped, recording never blocks the
    agent (drops are counted), lines stay whole across parallel turns, and the
    file is new (`create_new`, no symlink follow, no clobber), `0600`, and never
    inside the repository, `.koi/` or the working folder. Yokai warns at start.
13. **Agents come from explicit, verified installs (ADR-0073).** Resolution is
    the developer's binary on `PATH`, then a `koi agents install` record, then a
    typed "not installed" naming the install command. A run never downloads,
    installs or upgrades an agent. Tori has no registry, download, archive or
    checksum code. Every downloaded archive is checked against a sha256 from the
    registry or the GitHub release digest, and an agent with neither is refused
    (npm agents: exact version, `--ignore-scripts`, lockfile integrity recorded;
    `uvx` refused). Only HTTPS. No installer format or script runs. Archive
    entries never escape the version folder (no `..`, absolute paths, links or
    devices). A version is committed by rename and its record written last. A
    version in use (lease held) is never deleted. No `npx -y` runs an unpinned
    package anywhere in the workspace.

## Before you finish

Walk every item of [references/checklist.md](references/checklist.md) that your
change touches, and run the commands it names. An item is done when its sensor is
green, not when the code looks right. Report which items you ran.

## When a change adds something new

A new file Tori writes, a new output, a new dependency, a new client capability
or a new consumer of `ProgressEvent` extends this skill **in the same change**:
add the invariant or checklist item, and add or widen the sensor that fails when
it is broken (allow-lists live in `crates/tori/tests/architecture.rs` and the
`DELIBERATE` list in `native_acp::tests::initialize_advertises_no_client_capability`).
A new install source or archive format, a new agent alias, or a change to how
a launch is resolved goes through invariant 13 and its checklist section. Widening what the ACP log captures (a new
direction, a new field, the listings in setup) goes through invariant 12 and its
checklist section.
