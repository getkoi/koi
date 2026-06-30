# Skills — context

A personal collection of agent skills loaded by AI coding agents (Claude Code,
Cursor, Codex, and others via the `skills` CLI).

## Language

**Skill**: A single, focused capability an agent can load — one folder under
`skills/`.

**SKILL.md**: The file defining a skill — YAML frontmatter (`name`,
`description`) plus markdown instructions delivered to the agent.
_Avoid_: prompt, command (those are agent-side concepts, not the artifact here).

**Subagent**: A separate context a *harness* spawns to run a task in isolation —
in Claude Code, a `.claude/agents/<name>.md` definition invoked via the Agent
tool. **Host-specific**: there is no cross-harness subagent format (Cursor and
Codex have no equivalent spawnable definition), so the portable unit is always a
**Skill**, never a subagent. A subagent buys context isolation; a skill buys
portability. The `skills` CLI installs skills only — never subagents.
_Avoid_: agent (the harness itself — Claude Code, Cursor, Codex), tool, worker.

**Plugin manifest**: `.claude-plugin/plugin.json` — lists which skills this repo
ships. Must stay in sync with the `skills/` folder and the README index.
