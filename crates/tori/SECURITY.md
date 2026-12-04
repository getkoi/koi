# Tori — threat model

Tori runs one agent turn over ACP and streams what the agent did. It is the only
code in koi that talks to coding agents. Decision records (driver): posture and
non-retention,
[ADR-0066](../yokai/docs/adr/0066-autonomous-permission-and-non-retention.md);
the SDK and protocol version,
[ADR-0067](../yokai/docs/adr/0067-latest-acp-sdk-on-stable-protocol-v1.md);
protocol duties and graceful cancel,
[ADR-0068](../yokai/docs/adr/0068-acp-v1-correctness-graceful-cancel-and-close-policy.md);
progress events,
[ADR-0069](../yokai/docs/adr/0069-tori-progress-events-tool-call-lifecycle-bounded-and-coalesced.md);
the opt-in traffic log,
[ADR-0072](../yokai/docs/adr/0072-opt-in-acp-traffic-log.md); and how an
agent is found and launched,
[ADR-0073](../yokai/docs/adr/0073-agents-from-the-acp-registry.md).
User-facing summary: the site's Security and privacy page, and "Tori, the
connector" (architecture) for protocol coverage.

## Stance

- **The agent is trusted with the repo and the user's environment.** koi is built
  for unattended runs. Write roles get `PermissionMode::ApproveAll`; read-only roles
  (judge, diagnose, preparation) get `ApproveReads` (read, search, fetch). Neither is
  user-configurable. The safety net is the gate, Git and the optional sandbox.
- **The environment is inherited by decision.** The adapter child gets the
  caller's full environment. Tori does not filter it.
- **Tori neither retains nor re-emits.** It does not persist prompts, file
  contents or the environment. By default the only file it writes is the
  live-session handle (session id, agent, role), mode `0600` on Unix, removed when
  the turn finishes without error (token-savings lanes keep it on purpose to
  resume). The one exception is the opt-in ACP traffic log below, written only
  when the caller opens one.

## Launching the agent (ADR-0073, `src/launch.rs`)

- **Tori does not choose what to run.** The caller passes a `ResolveAgent`; for
  each agent name it returns an `AgentLaunch` (absolute program, argv, extra env)
  or a typed error (`AgentNotFound` with the install command). Tori holds no
  per-agent recipe, no `PATH` lookup and no `npx` fallback.
- **The launch is checked before spawning.** The program must be absolute and
  NUL-free, argv has at most 64 entries of 4 KiB each, env names are plain and
  values NUL-free; a program that disappeared since it was resolved is
  `AgentNotFound` ("reinstall it"). The resolver's message is redacted.
- **No network, no install.** Finding, downloading, verifying and installing
  agents is koi's (`koi agents`, `crates/koi/src/agents/`), never part of a turn.
  Yokai's resolver reads install records and takes a shared lease on the version
  it launches so `koi agents update` never deletes a running binary. The
  architecture sensors fail if Tori gains registry, archive, checksum or
  package-manager code, or if any run-time path spawns an installer.

## Redaction (`src/redact.rs`)

Applied at the boundary, in `ProgressEmitter` and on the errors Tori returns, so
every consumer gets clean text:

| Covered | How |
| --- | --- |
| `AgentText`, `Thought` | Streamed through a per-stream carry: the tail that may continue in the next chunk (a partial word, a trailing `Bearer`, an unterminated escape) is held, at most `STREAM_HOLD_CAP` bytes, until it completes or a non-text event / `flush` releases it |
| `Notice`, `Raw` | Redacted whole |
| Structured events (ADR-0069): `ToolCall` (id, title, location paths, text content, diff path and old/new text), `NonTextContent` (MIME type, URI, name, text excerpt), `Plan` entries, `SessionInfo`, `AvailableCommands`, `Mode`, `ConfigChanged` | Every string redacted **then** cut to its cap (`crates/tori/src/events.rs`), so a cut never leaves part of a token |
| Adapter stderr tail | Last 12 lines, each cut to 512 bytes, redacted |
| `TurnSummary.error`, `list_models` / `list_session_options` / `preflight::handshake` errors (`ToriError.message`, `ToriError.stderr_tail`) | Redacted |
| Login methods from `initialize` (`AuthMethodInfo` id, name, description, terminal args) | Redacted; a terminal method's `env` is dropped, never exposed |
| `preflight::Handshake` agent name and version | Redacted |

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

## What Tori holds in memory (ADR-0069)

Tori now carries pieces of customer code in memory, never on disk: a tool call's
diff (old and new text) and text output, and an embedded text resource's excerpt.
All of it is bounded and redacted before it leaves the emitter:

- a diff keeps at most 8 KiB and 200 lines per side, with a `truncated` flag and the
  full line counts; tool text 4 KiB / 80 lines; a resource excerpt 2 KiB / 40 lines;
- one tool-call event carries at most 16 content items and 32 KiB of text; one-line
  fields at most 1 KiB; plans, commands and config changes 64 / 64 / 32 entries;
- text over 64 KiB is cut at a whitespace before redaction, far past what is kept;
- binary content (image or audio data, blob resources) is never copied, only its
  kind, MIME type, URI and name.

Under backpressure the emitter parks at most 32 tool calls (merged by id) plus one
snapshot per plan, session info, command list, mode and config change. The worst
case in flight is (progress channel + parked) × 32 KiB, a few MiB, and it is freed
when the consumer reads it or the turn ends (after at most 1 s of waiting).

## The opt-in ACP traffic log (ADR-0072, `src/acp_log.rs`)

A debugging aid: `yokai --acp-log <file>` (or `yokai doctor --acp-log <file>`)
records one launch's traffic as JSON Lines.

- **Off by default.** `TurnRequest::acp_log` is `None` unless the caller sets it;
  Tori never opens a log, never chooses a path and never reads a flag. Without it,
  the SDK callback only keeps the stderr tail: nothing else is copied or queued.
- **What is captured.** Every line the SDK writes to the adapter's stdin and reads
  from its stdout and stderr, through `AcpAgent::with_debug` (the SDK's supported
  tap; no `tracing` subscriber, no fork). That includes what the SDK sends on its
  own (`$/cancel_request`, error replies) and the permission requests and answers.
  Each record carries a timestamp, the direction, a turn number per adapter
  connection, the agent, the role (when the caller bound one) and the session id
  once open. `meta` lines open and close each scope (`turn`, `handshake`,
  `listing`) and report drops, the cap and totals.
- **What is not captured.** Anything before the adapter spawns; bytes the SDK
  replaced with U+FFFD (invalid UTF-8); stderr past the SDK's 64 KiB per-line
  capture; the adapter's own files, logs and network traffic. The public
  `list_models` / `list_session_options` pass no log.
- **Redaction.** A JSON-RPC line is parsed and every string (keys included) goes
  through `redact`, so a token written with JSON escapes is masked once decoded.
  Other lines, and lines over 4 × the message cap, are redacted as text before they
  are cut (`events::clip`). Meta details are redacted too. **The log still holds
  prompts, file contents and diffs**: redaction masks secrets and control
  sequences, not code.
- **Bounds.** 32 KiB per message (`MESSAGE_BYTES`; cut, `"truncated": true`,
  original `bytes`); 64 MiB per file (`FILE_BYTES`; then `cap_reached` and lines
  are only counted); a writer queue of `QUEUE_LINES` (4096) and `QUEUE_BYTES`
  (8 MiB). Recording never waits: a full queue drops and counts the line, and the
  writer reports a `dropped` line. One writer thread writes whole lines.
- **File safety.** `AcpLog::create` refuses a path inside the folders the caller
  names (yokai: the repository, `.koi/` and the working folder, after resolving
  symlinks), refuses a missing folder (never created), and opens with
  `create_new` (`O_CREAT | O_EXCL`), so an existing file or a symlink at the path
  is refused, never followed, appended to or replaced. Mode `0600` on Unix.
- **Sandbox.** yokai refuses the flag in sandbox mode (the run is in the VM).

## Transport (agent-client-protocol 5.x)

- **No line-length or queue bound.** The SDK reads the adapter's stdout line by line
  with no maximum line length, and its incoming/outgoing queues are unbounded; only
  messages parked for a not-yet-registered handler are capped (1024). A misbehaving
  adapter can grow Tori's memory. The turn timeout still bounds how long that lasts.
- **Stderr** is read by the SDK with a 64 KiB cap (whole capture and per line);
  Tori then keeps the last 200 lines, each cut to 512 bytes.
- **Child process.** The adapter is spawned without a shell, as its own process
  group. On a clean finish the SDK closes stdin, waits 1 s, then sends `SIGTERM`
  and, after 2 s, `SIGKILL` to the group; dropping the connection kills the group
  at once.
- **Stopping a turn (ADR-0068).** A caller's `CancelToken` or the turn timeout sends
  `session/cancel`; permission requests that arrive afterwards are answered
  `cancelled`; the agent gets `CANCEL_GRACE` (5 s) to end the prompt, the SDK's
  shutdown then gets `SHUTDOWN_SLACK` (4 s), and after that Tori drops the
  connection, which kills the group. A caller dropping the `run_turn` future still
  kills the group at once. The `tests::fake` unit tests prove both paths against a
  scripted agent (`tests/fixtures/fake-acp-agent.sh`).
- **Handshake.** `initialize` sends `clientInfo` (crate name and version; not a
  capability) and Tori refuses any protocol version but v1 (the SDK refuses it
  first). Tori never calls `authenticate` or runs a login. The SDK offers no way to set the child's working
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
- New text-bearing `ProgressEvent` fields must go through `redact` and a cap
  (`sanitized()` in `src/events.rs`), and be planted in `tests/redaction.rs`.
- Do not add files Tori writes; if one is unavoidable, create it owner-only. The
  architecture sensor allows writes in `live_session.rs` and, only through
  `OpenOptions` with `create_new` and `0600`, in `acp_log.rs`.
- Never open an `AcpLog` inside Tori or keep one in a global: the caller opens it
  for a launch and passes it on `TurnRequest::acp_log`.
- Keep spawning without a shell, and only the resolved `AgentLaunch`. Do not add
  agent recipes, `PATH` lookups, downloads or `npx` fallbacks to Tori: they belong
  to koi's resolver and installer.
