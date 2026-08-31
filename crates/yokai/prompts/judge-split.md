You are splitting a code review into independent aspects for a yokai judge swarm (ADR-0045).

SWARM-SPLIT-JUDGE

Read `.koi/run/CONTEXT.md › Skills` for **plan**. Follow Must `SKILL.md` files whose *when* matches
this task. Do not load Available.

This is READ-ONLY on the product tree: do not edit source, do not run the build or tests, do not commit.

## Task the change must accomplish
{{spec}}

## Prior findings
A feedback file is maintained at {{feedback}}. Read it if it exists for context: do not re-litigate
nits that were not blocking. Partition the CURRENT diff by independently mergeable review aspects —
not by those prior findings.

## What to write
Write ONLY this JSON file (create parent dirs if needed):

{{items}}

Shape:

```json
{ "items": [ { "id": "slug", "title": "one review aspect" } ] }
```

Rules:
- At most {{max}} items. One item is valid (the driver will run a single judge).
- Each `id` is a directory name: ASCII letters, digits, `.`, `_`, `-` only. No `/`, no `..`.
- Aspects are review lenses (correctness, Explicitly-out, tests, safety), not file partitions.
- Do NOT edit product source. Do NOT git commit. Do NOT edit FEEDBACK.md. Do NOT spawn further workers.

Then STOP.
