# 0077 — Tori advertises `subagents` and waits for child sessions

Status: accepted. Amends the "no client capability" rule of
[ADR-0068](0068-acp-v1-correctness-graceful-cancel-and-close-policy.md) and the subagent exclusion
of [ADR-0069](0069-tori-progress-events-tool-call-lifecycle-bounded-and-coalesced.md).

## Context

An agent can hand work to a subagent. ACP v1 lets it expose that subagent as a child session, and
says the parent's `session/prompt` response does not mean its children stopped. The only report of
a child's work is the `state` in `subagent_update`, and an agent sends it only to a client that
advertised `subagents`.

Tori advertised nothing and shut the adapter down as soon as the prompt was answered. A child
still working at that point was killed with it, and Tori could not know.

## Decision

- **Advertise `clientCapabilities.subagents`.** It is the only client capability Tori advertises.
  `fs/*`, `terminal/*`, elicitation, `plan` and `session.notices` stay off.
- **Track child sessions.** Each `subagent_update` registers or patches a child (title and state,
  ACP patch semantics), at most 64 per turn. A change is reported as a `Notice`
  (`subagent <title>: running`, `idle (end_turn)`, …).
- **Wait after the prompt response.** While a child is `running` or `requires_action`, Tori keeps
  the connection open. Once none is, it waits for two seconds of silence, because the parent may
  still write up a child's result with no prompt pending and ACP has no signal for that. A turn
  with no child ends at once, as before.
- **The turn budget still rules.** A cancel or the budget during the wait sends `session/cancel`
  for the parent, gives the children five seconds to go idle, and fails the turn as cancelled or
  timed out.
- **Updates are routed by session.** A child's tool calls are relayed with the child's session id
  in front of the call id. A child's text, plan, mode, usage and title stay out: its text would
  garble the parent's stream, and its cost is already in the parent's totals.
- **Not waited for:** a child with no reported state, `unknown`, or a state this build does not
  know. These are not confirmed work.
- **Permission** requests for a child are answered with the turn's posture, like the parent's.

## Why

- Without the capability a correct agent must stay silent about its children, so Tori cannot be
  correct by listening harder. Advertising is the only way to learn their state.
- Waiting for confirmed work only keeps turns that have no child exactly as fast as before.
- A typed event for subagents would touch every consumer; a notice is enough until a consumer
  needs more.

## Consequences

- Claude and Codex now report their subagents through Tori (checked by hand with `yokai turn`).
- A turn can last longer than its prompt. The turn budget bounds it.
- Tori sends no request for a child session, and never `session/cancel` for a child alone.
- **Not covered:** background work an agent does not expose as a child session. OpenCode ends the
  turn while its image job or its subagent still runs and reports neither; the work dies when
  the adapter is shut down. [ADR-0078](0078-keep-the-agent-open-for-background-work.md) covers it.
- The two-second silence is a heuristic. A parent that pauses longer between a child's result and
  its own closing text loses that text.
