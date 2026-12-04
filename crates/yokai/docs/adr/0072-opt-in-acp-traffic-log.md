# 0072 — An opt-in ACP traffic log for debugging adapters

Status: accepted. Makes the one explicit exception to "Tori retains nothing" in
[ADR-0066](0066-autonomous-permission-and-non-retention.md). Uses the SDK chosen in
[ADR-0067](0067-latest-acp-sdk-on-stable-protocol-v1.md).

## Context

When an agent adapter misbehaves (hangs in `initialize`, answers something Tori cannot map, stops
for no visible reason), the redacted progress stream and the stderr tail are often not enough. A
developer needs the actual JSON-RPC traffic, as Zed's ACP logs view shows it. But Tori's governing
rule is that it keeps nothing: the traffic carries prompts, file contents, diffs and possibly
credentials.

## Decision

`yokai --acp-log <file>` (also `yokai doctor --acp-log <file>`) records one launch's traffic to a
JSON Lines file. Everything about it is built to stay small and loud.

- **Off by default.** Without the flag, no line is captured, copied or queued, not even in memory:
  `TurnRequest::acp_log` is `None`, and the SDK callback only keeps the stderr tail as before.
- **Launch-only.** A flag, no `yokai.yml` key, no environment variable: a committed file or a shell
  profile must never switch it on and leave it forgotten. Yokai prints a one-line warning at start;
  the cockpit shows an `acp log on` chip; headless prints only the warning.
- **Tori records, the caller decides.** Tori exposes `tori::AcpLog` (created by the caller with a
  path and the folders it must refuse) and an optional `acp_log` on `TurnRequest`. Tori never
  chooses a path or reads a flag. Yokai hands the log to every turn with a `LoggedConnector` wrapper
  (the pattern of ADR-0071), so parallel and continued turns are covered; the doctor passes it to
  the handshake and the probe.
- **The tap.** The SDK's `AcpAgent::with_debug` callback, which Tori already used for stderr, sees
  every line written to the adapter's stdin and read from its stdout and stderr. No `tracing`
  subscriber (the SDK's trace output is unredacted and stays forbidden) and no fork of the SDK.
- **Redacted before it is queued.** A JSON-RPC line is parsed and every string, keys included,
  goes through `tori::redact`, so a token written with JSON escapes is masked once decoded. A line
  that is not JSON, or too long to parse, is redacted as text before it is cut.
- **Bounded.** 32 KiB per message (cut with `"truncated": true` and the original size), 64 MiB per
  file (then a `cap_reached` line, later lines only counted), and a writer queue of 4096 lines /
  8 MiB.
- **Never slows the agent.** Recording runs inside the transport and never waits: a full queue
  drops the line and counts it; the writer writes a `dropped` line before the next one and totals
  in the `end` line.
- **Whole lines.** One writer thread owns the file and writes each record with one `write_all`, so
  parallel turns never interleave partial lines.
- **A new private file outside anything committable.** Yokai refuses a path inside the repository,
  the project home (`.koi/`) or the working folder. The file is opened with `create_new`
  (`O_CREAT | O_EXCL`): an existing file or a symlink at the path is refused, never followed,
  appended to or replaced. Mode `0600` on Unix. The folder is never created.
- **Not in sandbox mode.** The run would happen in the VM, where the host path does not exist; the
  flag is refused with a message pointing at `--host`, never silently ignored.

Format: one JSON object per line with `ts` (UTC, ms), `dir` (`sent`, `received`, `stderr`, `meta`),
`turn` (one number per adapter connection), `agent`, `role`, `session`, and `msg` (the redacted
message) or `line` (redacted text). `meta` lines: `start` (format, caps and a content warning),
`turn_start` (`kind`: turn, handshake, listing), `turn_end`, `dropped`, `cap_reached`, `end`.

## Why

- A debugging aid nobody can turn on by accident keeps the default promise intact: unless the
  developer types the flag, nothing changes.
- Redacting at the boundary and capping everything keeps the log from being worse than the
  terminal output the developer already sees.
- Refusing committable folders and existing files means the log can never ride into a Seal commit
  or overwrite something by surprise.

## Considered options

- **A `tracing` subscriber on the SDK's trace output** — rejected: unredacted, and the sensor
  forbids subscribers for exactly that reason.
- **Typed capture inside Tori's handlers** — rejected: it misses what the SDK sends on its own
  (error responses, `$/cancel_request`) and shows Tori's view instead of the wire.
- **A `yokai.yml` setting or `YOKAI_ACP_LOG`** — rejected (see Launch-only).
- **Append to an existing file, or rotate** — rejected: append needs a symlink check that races,
  and rotation multiplies files full of prompts. A fixed cap and a fresh file are simpler to reason
  about.
- **Forward the flag into the sandbox** — rejected for now: the path would have to be mapped into
  the VM and back; refusing is honest.

## Consequences

- The first feature that writes agent traffic to disk. The architecture sensor allows file writes
  in `live_session.rs` and, narrowly, `acp_log.rs` (only `OpenOptions` with `create_new` and
  `0600`); a sensor checks Tori never opens a log itself; the `tori-security` skill and checklist
  gained the invariants with the tests that prove them.
- The log holds prompts, file contents and diffs by nature. Redaction masks secrets and control
  sequences only; the docs tell developers to review it before attaching it to a bug report.
- Each launch needs a new file name.
- Model listings in `yokai setup` are not logged (setup is not a run).
