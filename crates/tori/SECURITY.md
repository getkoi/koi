# Tori — threat model

Tori runs one agent turn over ACP and streams what the agent did. It is the only
code in koi that talks to coding agents. Decision record: driver
[ADR-0066](../yokai/docs/adr/0066-autonomous-permission-and-non-retention.md).
User-facing summary: the site's Security and privacy page.

## Stance

- **The agent is trusted with the repo and the user's environment.** koi is built
  for unattended runs. Write roles get `PermissionMode::ApproveAll`; read-only roles
  (judge, diagnose, preparation) get `ApproveReads` (read, search, fetch). Neither is
  user-configurable. The safety net is the gate, Git and the optional sandbox.
- **The environment is inherited by decision.** The adapter child gets the
  caller's full environment. Tori does not filter it.
- **Tori neither retains nor re-emits.** It does not persist prompts, file
  contents or the environment. The only file it writes is the live-session handle
  (session id, agent, role), mode `0600` on Unix, removed when the turn finishes
  without error (token-savings lanes keep it on purpose to resume).

## Redaction (`src/redact.rs`)

Applied at the boundary, in `ProgressEmitter` and on the errors Tori returns, so
every consumer gets clean text:

| Covered | How |
| --- | --- |
| `AgentText`, `Thought` | Streamed through a per-stream carry: the tail that may continue in the next chunk (a partial word, a trailing `Bearer`, an unterminated escape) is held, at most `STREAM_HOLD_CAP` bytes, until it completes or a non-text event / `flush` releases it |
| `ToolCall` name and detail, `FileEdit` path, `Notice`, `Raw` | Redacted whole |
| Adapter stderr tail | Last 12 lines, each cut to 512 bytes, redacted |
| `TurnSummary.error`, `list_models` / `list_session_options` errors | Redacted |

What it does:

- strips terminal control sequences (CSI, OSC, DCS/APC/PM/SOS, `ESC` escapes, C1
  and C0 controls), keeping `\n` and `\t`;
- masks values of environment variables whose name contains `KEY`, `TOKEN`,
  `SECRET`, `PASSWORD`, `PASS` or `CREDENTIALS` (environment read once per
  process; values under 8 characters ignored);
- masks token shapes: `sk-…`, `ghp_`/`gho_`/`ghu_`/`ghs_`/`ghr_…`, `github_pat_…`,
  `xox[baprs]-…`, `glpat-…`, `npm_…`, `AKIA…`/`ASIA…` and `Bearer <token>`.

What it does not cover:

- secrets with no secret-looking variable name and no known shape;
- environment values shorter than 8 characters, or set after the first redaction;
- a secret-named value that contains whitespace and is split across stream chunks;
- a whitespace-free run longer than `STREAM_HOLD_CAP` is released without waiting
  for the next chunk;
- `SessionOpened` ids, `Model` ids and other side-band fields (not free text);
- anything the agent itself writes to files, commits, or sends over the network.

Yokai reuses `tori::redact` for agent- and sensor-derived text it commits under
`.koi/run/` (`FEEDBACK.md`, `saves/*.md`, `RECOVERY.md`) and for every line headless
mode prints (logs and halts can carry a failing sensor's output). Yokai's managed
`.gitignore` block keeps the session handles out of commits.

## Transport (agent-client-protocol 5.x)

- **No line-length or queue bound.** The SDK reads the adapter's stdout line by line
  with no maximum line length, and its incoming/outgoing queues are unbounded; only
  messages parked for a not-yet-registered handler are capped (1024). A misbehaving
  adapter can grow Tori's memory. The turn timeout still bounds how long that lasts.
- **Stderr** is read by the SDK with a 64 KiB cap (whole capture and per line);
  Tori then keeps the last 200 lines, each cut to 512 bytes.
- **Child process.** The adapter is spawned without a shell, as its own process
  group. On a clean finish the SDK closes stdin, waits 1 s, then sends `SIGTERM`
  and, after 2 s, `SIGKILL` to the group; dropping the connection (abort, timeout)
  kills the group at once. The SDK offers no way to set the child's working
  directory, so it inherits the caller's; the repo is passed as the canonical
  `session/new` cwd.

## Out of scope by decision

Tori does not offer `fs/*`, `terminal/*` or elicitation. The first two would make
Tori read, write and run commands for the agent; they exist for editors and would
not confine an agent that keeps its own tools. Elicitation needs a human to answer
mid-turn, and an unattended run has none.

## Rules for contributors

The invariants below are enforced by tests; the `tori-security` skill
(`.agents/skills/tori-security/` at the repo root) lists each one with its sensor.

- **Never install a trace-level `tracing` subscriber** in a binary that links Tori.
  The ACP SDK (5.x) still logs every JSON-RPC message at `trace`. It masks only MCP
  `env` and header values; prompts, file contents and tool output would land in the
  log. Its `debug`/`warn` logs redact payload-bearing errors.
- New text-bearing `ProgressEvent` fields must go through `redact`.
- Do not add files Tori writes; if one is unavoidable, create it owner-only.
- Keep spawning without a shell.
