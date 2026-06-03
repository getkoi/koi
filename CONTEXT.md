# Skills — context

A personal collection of agent skills loaded by AI coding agents (Claude Code,
Cursor, Codex, and others via the `skills` CLI).

## Language

**Skill**: A single, focused capability an agent can load — one folder under
`skills/`.

**SKILL.md**: The file defining a skill — YAML frontmatter (`name`,
`description`) plus markdown instructions delivered to the agent.
_Avoid_: prompt, command (those are agent-side concepts, not the artifact here).

**Plugin manifest**: `.claude-plugin/plugin.json` — lists which skills this repo
ships. Must stay in sync with the `skills/` folder and the README index.
