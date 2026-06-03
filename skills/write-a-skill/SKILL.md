---
name: write-a-skill
description: Scaffold and author a new agent skill in this repo following the SKILL.md format and repo conventions. Use when the user wants to "write a skill", "create a skill", "add a new skill", or scaffold a SKILL.md.
---

# Write a skill

A *skill* is a folder under `skills/` containing a `SKILL.md` — a markdown file
with YAML frontmatter that teaches an agent how to do one thing well. This skill
walks you through creating one that fits this repo's conventions.

## When to use this skill

Use it when the user asks to create, write, scaffold, or add a new skill to this
repository.

## Steps

1. **Pick a name.** Lowercase `kebab-case`, matching the folder name. Make it
   something the agent would recognize from intent (`review-pr`, `triage`,
   `write-a-skill`).

2. **Create the folder and file:** `skills/<name>/SKILL.md`.

3. **Write the frontmatter.** Only two fields are required:
   ```yaml
   ---
   name: <kebab-case-name>            # must match the folder name
   description: <what it does>. Use when <explicit trigger phrases>.
   ---
   ```
   The `description` is the *only* thing an agent sees when deciding whether to
   load the skill. Lead with what it does, then list concrete trigger phrases the
   user might say ("use when the user says 'X', 'Y', or asks to Z"). This is the
   single most important field — be specific.

4. **Write the body.** Plain markdown, delivered verbatim to the agent. A good
   shape:
   - `## When to use this skill` — restate the triggers.
   - `## Steps` — numbered, imperative, deterministic instructions.
   - `## Examples` — input → output, or before → after.

   Write for an agent, not a human reader: concrete, ordered, no marketing copy.

5. **Keep it lean.** The body loads into context every time the skill fires.
   Move long material (templates, format specs, big examples) into sibling files
   (`skills/<name>/REFERENCE.md`) and point to them by relative path so they're
   only read when needed — progressive disclosure.

6. **Register it (required cross-references).** Update all three together:
   - Add `"./skills/<name>"` to the `skills` array in
     `.claude-plugin/plugin.json`.
   - Add a row for it to the skill index table in the root `README.md`.
   - The `skills/<name>/` folder itself.

7. **Test it locally.** Run `bash scripts/link-skills.sh` to symlink the skill
   into `~/.claude/skills`, then start Claude Code and confirm it loads and fires
   on the trigger phrases from your description.

## Conventions in this repo

- **Flat layout:** every skill lives directly at `skills/<name>/SKILL.md`.
- **Frontmatter:** `name` + `description` only (an optional `metadata` block is
  allowed but unused here).
- **One skill, one job.** If a skill grows two responsibilities, split it.

## Example

A complete, minimal skill:

```markdown
---
name: changelog-entry
description: Draft a changelog entry from the current git diff. Use when the user says "add a changelog entry", "update the changelog", or just shipped a change.
---

# Changelog entry

## Steps
1. Run `git diff --staged` to see what changed.
2. Summarize the user-facing effect in one line, past tense.
3. Prepend it under the "Unreleased" heading in `CHANGELOG.md`.
```
