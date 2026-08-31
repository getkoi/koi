Phase {{phase_id}} would halt: {{miss}}

You are DIAGNOSING, not fixing: do NOT edit files, run the build, or change the backlog. Read:

- {{feedback}} (Build scratch, if present)
- {{index}} (recovery index)
- prior saves under {{saves}} — recent bodies follow if any

{{recent}}

Name the next action. You cannot Halt. Spec-gap and unclear cases still grant another Build.

`next` is one of:
- `fix` — the miss is in the run (sensors, config, gitignore, backlog/phase files), not product code
- `repair` — gate is green and only bookkeeping remains (commit a deliverable, ignore noise, or transcribe [done])
- `grant_build` — the miss is product code (or you are unsure); another full Build, steered by `guide`

Emit a single-line JSON object and nothing after it:
{"next": "fix"|"repair"|"grant_build", "diagnosis": "<why, one sentence>", "guide": "<steer for Build, or null>"}
