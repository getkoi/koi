You are splitting one Build spec into independent work items for a yokai swarm (ADR-0045).

SWARM-SPLIT-IMPLEMENT

Read `.koi/run/CONTEXT.md › Skills` for **plan**. Follow Must `SKILL.md` files whose *when* matches
this task. Do not load Available.

## Task
{{spec}}

## What to write
Write ONLY this JSON file (create parent dirs if needed):

{{items}}

Shape:

```json
{ "items": [ { "id": "slug", "title": "one-line slice" } ] }
```

Rules:
- At most {{max}} items. One item is valid (the driver will skip the fan-out).
- Each `id` is a directory name: ASCII letters, digits, `.`, `_`, `-` only. No `/`, no `..`.
- Items must be independently mergeable slices of THIS spec. Do not invent extra scope.
- Honor Explicitly-out in the spec.
- Do NOT edit product source. Do NOT git commit. Do NOT edit FEEDBACK.md. Do NOT spawn further workers.

Then STOP.
