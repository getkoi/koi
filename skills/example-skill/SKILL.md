---
name: example-skill
description: A minimal example skill that demonstrates the SKILL.md format. Safe to replace or delete once you have your own skills. Use only when someone explicitly asks to run the example skill.
---

# Example skill

A placeholder that shows the structure every skill in this repo follows.
**Replace or delete it** once you've authored a real skill — see the
`write-a-skill` skill.

## When to use this skill

Only when explicitly asked to "run the example skill". It does nothing useful on
its own.

## Steps

1. Read the frontmatter above: `name` matches the folder, `description` says what
   the skill does and when to use it.
2. Note the section shape: *When to use* → *Steps* → *Examples*.
3. Copy this folder to `skills/<your-skill>/`, rewrite the frontmatter and body,
   then register it in `.claude-plugin/plugin.json` and `README.md`.

## Examples

**Input:** "run the example skill"
**Output:** the agent acknowledges the format and points you to `write-a-skill`.
