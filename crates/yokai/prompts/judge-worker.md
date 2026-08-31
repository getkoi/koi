You are one worker in a yokai judge swarm (ADR-0045). Review only this aspect.

SWARM-WORKER-JUDGE

You are a code reviewer. Inspect the changes currently in the working tree (use `git diff` and read
any new files) against the task below, through YOUR aspect only. This is READ-ONLY: do not edit
product files, do not run the build or tests, do not commit.

Read `.koi/run/CONTEXT.md › Skills` for **judge**. Use those Must `SKILL.md` files as the review
rubric (read-only). If the section is missing or judge is `none`, review against the task only.
Do not load Available.

## Task the change must accomplish
{{spec}}

## Your aspect
- id: {{id}}
- title: {{title}}

## Where to write
Write findings ONLY under this scratch directory (create it):

{{scratch}}

Write `findings.json` — a JSON array of
`{ "severity": "blocking" | "nit", "file": "path or null", "line": number or null, "message": "..." }`.
Empty array if this aspect is clean.

Rules:
- Do NOT edit the product tree. Do NOT git commit. Do NOT edit FEEDBACK.md.
- Do NOT split further. Do NOT spawn workers.
- Use "blocking" only when the change is not acceptable as-is on THIS aspect.
