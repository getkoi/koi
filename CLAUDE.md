# Repo conventions

This repository is a flat collection of agent skills, published via
`npx skills add matheusps/skills`. When working in this repo, follow these rules.

## Layout

- Every skill is a folder at `skills/<name>/SKILL.md`. Flat — no category
  sub-folders.
- `name` in the frontmatter must equal the folder name (lowercase kebab-case).
- Long supporting material goes in sibling files (`skills/<name>/REFERENCE.md`,
  etc.) referenced by relative path from `SKILL.md` — keep `SKILL.md` itself lean,
  since it loads into context whenever the skill fires.

## SKILL.md frontmatter

Required fields only:

```yaml
---
name: <kebab-case>            # matches the folder name
description: <what it does>. Use when <explicit triggers>.
---
```

The `description` is what the agent reads to decide whether to load the skill —
make the triggers concrete and specific.

## Cross-reference rule (keep these three in sync)

Whenever you add, rename, or remove a skill, update all three together:

1. The `skills/<name>/` folder.
2. The `skills` array in `.claude-plugin/plugin.json`.
3. The skill index table in `README.md`.

## After changing skills

Run `bash scripts/link-skills.sh` and verify the skill loads and fires in
Claude Code.

## Authoring help

Use the `write-a-skill` skill to scaffold new skills.
