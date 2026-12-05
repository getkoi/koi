# 0079 — `yokai turn --list` and the `/yokai turn` skill operation

Status: accepted. Extends [ADR-0076](0076-one-off-agent-turn.md); the skill shape follows
[ADR-0054](0054-skill-backed-preparation.md).

## Context

`yokai turn` (ADR-0076) needs an agent name and, often, a model id. A coding agent asked to "do X
in codex" had to guess both, and each agent names its models differently. The caller also has to
know the habits no flag confesses: write a prompt for an agent that starts cold, pass `--wait-for`
for an image, check the work afterwards.

## Decision

- **`yokai turn --list`** prints the agents `yokai turn` accepts and whether each is installed. It
  starts no agent.
- **`yokai turn --list <agent>`** prints that agent's models, one per line, the default marked `*`.
  It starts the agent's adapter to ask for its model menu and sends no prompt. `--list` takes no
  prompt and no `--wait-for`.
- **`/yokai turn`** is a fourth operation of the yokai helper skill. Its policy is
  `skills/yokai/references/turn.md`, bundled in the binary and printed by `yokai guidance turn`.
  It tells the calling agent to: pick a recipe (image, code task, review, free prompt); settle the
  agent and model from the request, the conversation or `--list`, and ask the user only for what
  is still open; write a cold prompt; run the turn; then verify with the recipe's check.

## Why

- A listing command keeps the facts in the environment. The skill holds no table of agents or
  models, so it cannot go stale when an agent ships a new model.
- An operation in the existing skill, not a new skill: one more always-loaded description would
  cost every session, and `yokai turn` is already a yokai command.
- The skill carries only what the CLI cannot say: the cold start, the verification duty and the
  gotchas (a refusal that exits `0`, work that dies with the turn).

## Consequences

- The yokai skill is no longer only about preparing runs. Its description says both.
- `--list <agent>` costs an adapter start and needs the agent installed and logged in.
- The skill names no agent as the one with an image tool: that depends on the account, and the
  agent's own answer says it.
