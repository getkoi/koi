# 0069 — Tori reports tool calls, plans and session updates as bounded, coalesced events

Status: accepted. Extends the progress model of [ADR-0005](0005-workspace-split-extract-acp-connector.md)
and the non-retention rules of [ADR-0066](0066-autonomous-permission-and-non-retention.md); keeps
the stable-v1 scope of [ADR-0067](0067-latest-acp-sdk-on-stable-protocol-v1.md) and
[ADR-0068](0068-acp-v1-correctness-graceful-cancel-and-close-policy.md). Amended by
[ADR-0077](0077-tori-waits-for-subagents.md): Tori now advertises `subagents`.

## Decision

**One event per tool-call step, tracked by id.** Tori maps the agent's `tool_call` and every
`tool_call_update` to `ProgressEvent::ToolCall(ToolCallEvent)`: the tool-call id, whether this is
the start (`started`), and the title, kind, status, locations and content. On a start every field
is the full state; on an update `None` means *unchanged* and a present list (`content`,
`locations`) replaces the whole list, as in ACP. The kinds and statuses are Tori's own enums. The
old `ToolCall { name, detail }` and `FileEdit { path }` variants are gone: an edit is a tool call of
kind `edit` whose locations or diff name the file.

**The rest of `session/update` gets its own variants.** `Plan(PlanSnapshot)` with the entries
(content, priority, status) replaces the "plan updated" notice. `SessionInfo` (title, updated-at;
each field set, cleared or unchanged), `AvailableCommands` (names, descriptions, input hints),
`Mode { id, name }` and `ConfigChanged` (non-model options whose value changed; a model change
stays `Model`, reported once per value). A non-text block in the agent's message or reasoning
(image, audio, resource, resource link) becomes `NonTextContent` with its kind, MIME type, URI and
name; an embedded text resource keeps a short excerpt. Binary data is never carried.

**Bounded and sanitized at the emitter.** The emitter runs `sanitized()` on every payload: terminal
control sequences are stripped first and then the text is cut, so a cut never leaves half a
sequence (originally this step also masked secrets; removed before release, see
[0066](0066-autonomous-permission-and-non-retention.md)). Diffs keep at most 8 KiB and 200
lines per side and say when they were cut, with line counts of the full texts; tool text 4 KiB /
80 lines; one event at most 16 content items and 32 KiB of text; one-line fields at most 1 KiB;
plans, command lists and config changes 64 / 64 / 32 entries. Nothing new is written to disk.

**Backpressure, per variant.** Nothing waits on the agent. When the channel is full:

- `ToolCall`: parked and merged by id, so in-between statuses collapse into the latest and a
  terminal status (`completed`, `failed`) is kept. At most 32 ids are parked; when full, the
  oldest id that is not terminal goes first.
- `Plan`, `AvailableCommands`, `Mode`: latest wins. `SessionInfo`: later fields merged in.
  `ConfigChanged`: merged by option id.
- `NonTextContent`: dropped, like notices.

Parked events go out on the next emit. At the end of a turn, when the agent is done, Tori waits
up to one second for the consumer to take what is still parked, then drops it.

**Capabilities unchanged.** Tori still advertises no client capability. `plan_update` /
`plan_removed` (gated by `plan`), `notice` (`session.notices`), compaction and subagent updates
are ignored if an agent sends them anyway; subagents, compaction and MCP forwarding stay out of
scope. `user_message_chunk` only arrives during a `session/load` replay, which Tori already
suppresses. `terminal` tool content cannot occur, since Tori offers no terminal.

## Why

- Tori threw away most of what agents report: every update but a failure, diffs, plan entries,
  session titles, commands. A consumer could not follow a tool call or show an edit.
- Diffs carry customer code and can be huge, so they are cut and sanitized where they enter, not
  by each consumer.
- Under a slow consumer the agent must never stall: the notification handler only `try_send`s. Intermediate tool statuses and
  plan snapshots lose nothing when only the latest survives; a lost terminal status would leave
  a tool call looking like it never ended.

## Considered options

- **Keep `ToolCall { name, detail }` and add an update event beside it** — rejected: a start
  without an id cannot be matched with its updates, and two variants for one thing invite drift.
- **Keep the tool-call state in Tori and emit full snapshots** — rejected: Tori would hold state
  per call for no gain; the merge under backpressure is enough and stays bounded.
- **Block on the channel for terminal statuses** — rejected: it would stall the agent's
  notification handler; the bounded wait happens only at the end of the turn.
- **Advertise `plan` or `session.notices` now** — rejected for this change: it widens what agents
  may send without a consumer for it.

## Consequences

- Consumers match on the new variants. Yokai shows each as one compact line in the cockpit and
  headless (`crates/yokai/src/progress_line.rs`) and prints nothing for in-between statuses; the
  richer cockpit views are later work. The JSON board (ADR-0063) does not carry them.
- Some agents send a generic title and no location on the start and fill them in an update
  (cursor does), so a consumer has to follow the id.
- Worst case in memory is bounded by (channel + parked events) × 32 KiB, a few MiB.
