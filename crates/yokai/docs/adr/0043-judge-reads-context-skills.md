# 0043 — Judge (and thin coder/seal) read CONTEXT › Skills

Status: accepted — method [ADR-0006](https://github.com/getkoi/junji/blob/main/skills/junji/docs/adr/0006-skill-scout-and-context-skills.md)
puts the map on disk; this ADR is how yokai turns see it.

Amended by framework [ADR-0014](../../../../docs/adr/0014-one-repository.md): method ADR-0006 now lives at
[`docs/adr/junji/0006-skill-scout-and-context-skills.md`](../../../../docs/adr/junji/0006-skill-scout-and-context-skills.md); the getkoi/junji link above is archived.

## Decision

The judge turn prompt tells the agent to read `.koi/run/CONTEXT.md › Skills` for **`judge`** and use
those in-repo `SKILL.md` files as the review rubric. The turn stays read-only JSON. Missing section or
`none` for judge is a no-op.

Coder already receives `CONTEXT.md` as a File **Guide**. The coder prompt adds one line: follow Skills
Must rows for **`coder`** whose *when* matches the spec. Seal: follow Skills for **`seal`** if any
(usually none), still METHOD completion steps 6–7.

Do **not** inject each Must `SKILL.md` as extra tengu `build.guides`. Guide ≠ Skill. Available catalog
rows stay unloaded.

## Why

Without this, Skill scout is fiction for the judge: that prompt was spec-only. Coder could bury the
map inside a large CONTEXT file. Duplicating paths into `build.guides` would fork the map from CONTEXT.

## Consequences

[judge.md](../../prompts/judge.md), [coder.md](../../prompts/coder.md), [seal.md](../../prompts/seal.md).
Prompt unit tests. Glossary: Judge reads Skills; Turn prompt still `_Avoid_` calling itself a skill.
