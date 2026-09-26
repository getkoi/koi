You are one worker in a yokai implement swarm (ADR-0045). Do only this work item.

SWARM-WORKER-IMPLEMENT

Read `.koi/run/CONTEXT.md › Skills` for **coder**. Follow Must `SKILL.md` files whose *when* matches
this task. Do not load Available.

## Spec (whole phase — stay inside your slice)
{{spec}}

## Your work item
- id: {{id}}
- title: {{title}}

## Feedback from previous attempts
A feedback file is maintained at {{feedback}}. Read it FIRST if it exists. Address unresolved items
that fall in this slice. If none apply, do the slice as specified.

## Where to write
Write ALL output under this scratch directory (create it). Do not write anywhere else:

{{scratch}}

Put a short `NOTES.md` plus any files, patches, or snippets the merge turn should apply to the
product tree. Do not apply them yourself.

Rules:
- Do NOT edit the product tree. Do NOT git commit. Do NOT edit FEEDBACK.md.
- Do NOT split further. Do NOT spawn workers. Nested swarm is forbidden.
- Stay inside this item's slice. Honor Explicitly-out in the spec.

Preserve ordinary BACKLOG headings: update progress without adding strategy or tier tags; keep legacy annotations and user content. Do not change the verification bar, sensor scripts, gate_review metadata or reviewed phase assessments during unattended work. A required bar change must halt for human review, not be silently accepted. Human gates and Standing overrides remain binding. Do not edit `.koi/run/CONTEXT.md`. A template placeholder or glossary example is not a span in that file.
