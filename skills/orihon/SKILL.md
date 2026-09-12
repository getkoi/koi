---
name: orihon
description: >-
  Author and review local rich artifacts with the independent Orihon CLI. Use only
  when the user explicitly asks for an Orihon artifact or invokes /orihon. Creates
  constrained MDX, validates it, opens the local reader, and acts on submitted
  feedback. Not a junji verb or yokai feature.
license: MIT
user-invocable: true
metadata:
  author: matheusps
  version: "0.1.0"
---

# Orihon

Orihon is an explicit local artifact authoring and review helper. It is independent
from junji and yokai. Never create or open an artifact unless the user invoked Orihon
or directly asked for one.

## Invocation

Accept `/orihon <archetype>` where archetype is `proposal`,
`question-deep-dive`, `plan-review`, `pr-walkthrough`, `research-brief`, or
`freeform`. If omitted, ask which concrete reader decision or question the artifact
must serve, then choose the matching archetype.

## Workflow

1. Read [workflow](references/workflow.md), the selected section in
   [archetypes](references/archetypes.md), and [authoring](references/authoring.md).
2. Verify `orihon` is on `PATH`. If absent, report `./install.sh`; do not download it.
3. Run `orihon init`. Use `orihon ignore` only after showing its diff and receiving
   confirmation.
4. Create or reopen the requested draft. Never overwrite or discard an existing bundle.
5. Read the generated [catalog](references/catalog.md), write constrained MDX, and apply
   [writing](references/writing.md).
6. Run `orihon check <bundle> --format json` until it passes.
7. Open only because this skill was explicitly invoked: `orihon open <id>`.
8. Read feedback on demand with `orihon feedback <id> --format jsonl`. Use bounded
   `--wait` only when the user asks to wait; never wait without a bound. Reply in-thread
   with `orihon reply <id> --to <feedback_id> --body "..."` when the comment asks for an
   answer rather than an edit.
9. Reread `artifact.mdx` before every revision, address the submitted batch, validate,
   and let the reader live-reload.
10. Use `orihon promote <id>` only after the user selects a durable destination.

## Rules

- The filesystem is authoritative. Preserve `artifact.json`, `artifact.mdx`,
  `feedback.jsonl`, and `assets/` together.
- Never use imports, expressions, raw HTML, inline style, remote embeds, or components
  outside the generated catalog.
- Keep the current question, short answer, and reader action visible before detail.
- Stable IDs are semantic anchors. Do not casually rename them after feedback exists.
- Draft browser state is not feedback. Act only on submitted JSONL batches.
- A prose audit advises; `orihon check` alone is the structural gate.
