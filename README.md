# Skills

Personal collection of agent skills, installable through the
[`skills`](https://github.com/vercel-labs/skills) ecosystem and structured after
[`mattpocock/skills`](https://github.com/mattpocock/skills).

A *skill* is a folder under [`skills/`](./skills) with a `SKILL.md` that teaches
an AI coding agent (Claude Code, Cursor, Codex, …) how to do one thing well.

## Install

Install every skill into your agent:

```bash
npx skills add matheusps/skills
```

Or install a single skill:

```bash
npx skills use matheusps/skills@write-a-skill
```

## Skills

| Skill | Description |
| --- | --- |
| [pr-feedback](./skills/pr-feedback/SKILL.md) | Triage and resolve PR review comments **and** automated quality-gate findings (SonarQube, Codacy, DeepSource, …) interactively — plan first (one approval gate), then apply fixes under the repo's own gates, reply inline, and resolve threads. |
| [junji](./skills/junji/SKILL.md) | Drive a long, multi-session project across disposable context windows using an on-disk working folder (`.junji/`) as durable memory. Seven verbs — `begin` (scaffold) · `plan` (PLAN.md + grill) · `grill` · `research` (cited tool comparison) · `refine` (decompose into phases) · `next` (run one phase end-to-end) · `consolidate` — runnable by a human or an autonomous driver. [📖 Illustrated guide](./skills/junji/GUIDE.md). |
| [write-a-skill](./skills/write-a-skill/SKILL.md) | Scaffold and author a new skill following this repo's conventions. |
| [example-skill](./skills/example-skill/SKILL.md) | Minimal example demonstrating the `SKILL.md` format (replace or delete). |

## Local development

Symlink every skill into `~/.claude/skills` so your local Claude Code loads them
as you edit:

```bash
bash scripts/link-skills.sh
```

List all skills in the repo:

```bash
bash scripts/list-skills.sh
```

## Adding a skill

Ask your agent to run the **write-a-skill** skill, or by hand:

1. Create `skills/<name>/SKILL.md` with `name` + `description` frontmatter.
2. Add `"./skills/<name>"` to [`.claude-plugin/plugin.json`](./.claude-plugin/plugin.json).
3. Add a row to the table above.
4. Run `bash scripts/link-skills.sh` and test it in Claude Code.

See [`CLAUDE.md`](./CLAUDE.md) for the full conventions.

## License

[MIT](./LICENSE)
