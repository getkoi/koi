# 0083 — First setup from chat is a helper skill operation

Status: accepted. Builds on [ADR-0054](0054-skill-backed-preparation.md) (the helper skill and
the wizard write the same records), [ADR-0059](0059-discoverable-project-setup.md)
(`yokai setup` is the one preparation entry point), [ADR-0079](0079-turn-list-and-skill-operation.md)
(`yokai turn --list`, operations in the helper skill) and
[ADR-0082](0082-steer-agent-and-halt-codes.md) (the steer agent).

## Context

A user can install koi by pasting one prompt into a coding agent, and an agent can steer a
headless run. Between the two sat a step only a person in a terminal could do: `yokai setup`,
the wizard that chooses the agent Yokai drives, the model or tiers and the environment. The
steer policy told the agent to stop there. A user who wants to do everything from one
conversation had to leave it.

Every part of the wizard already had a counterpart an agent can use: `koi agents list` and
`koi agents install` for the registry, `yokai turn --list` for the agents and models a run can
use, the sensor, assessment and sandbox operations for the reviews, and `.koi/yokai.yml`, which
is documented as editable by hand. Nothing put them in order.

## Decision

The helper skill gains a **setup** operation (`skills/yokai/references/setup.md`, also printed by
`yokai guidance setup`). It takes a repository from nothing to a prepared project in chat: check
the tools, find and install the agent, check its sign-in, ask how it runs, save
`.koi/yokai.yml`, wait for a Junji plan, run the sandbox, sensor and assessment operations, run
`yokai doctor`, and offer the run through the steer operation.

- **No new command and no new flag.** The operation writes the files the wizard writes.
  `configure`, `sensors` and `assess` stay removed as subcommands (ADR-0059), and headless
  startup still writes no defaults: the settings are the person's answers, saved by the agent.
- **The person decides.** The agent recommends and asks; it saves only a choice the person made
  or accepted. Installs, sign-ins, Approve and test, removals and gated phases need the person's
  reply in the conversation, as in the wizard and in ADR-0082.
- **Steer no longer stops at an unprepared project** when the user wants it prepared: it
  follows setup and returns.

## Consequences

- The wizard and the chat path must stay in agreement: a setting or step added to one is added
  to the other.
- The model list comes from `yokai turn --list <agent>`, which needs the agent installed and
  logged in (ADR-0079), so the same command is the sign-in check.
- A hand-written `.koi/yokai.yml` gets no validation until `yokai doctor` runs, so the
  operation ends its save step on doctor's `config` line.
