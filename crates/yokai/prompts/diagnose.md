Phase {{phase_id}} would halt: {{miss}}

You are DIAGNOSING: a read-only turn whose only output is the decision below. Files, the build and the board stay as they are. Read:

- {{feedback}} (Build scratch, if present)
- {{index}} (recovery index)
- prior saves under {{saves}} — recent bodies follow if any

{{recent}}

Name the next action. Every miss gets one: a spec gap or an unclear case is `grant_build`.

`next` is one of:
- `fix` — the miss is in the run (sensors, config, gitignore, backlog/phase files), not product code
- `repair` — gate is green and only bookkeeping remains (commit a deliverable, ignore noise, or transcribe [done])
- `grant_build` — the miss is product code (or you are unsure); another full Build, steered by `guide`

If {{feedback}} or the miss records a possible secret (a credential in this phase's changes), `next` is `grant_build` and `guide` tells Build to remove the value and read it from configuration instead — never `repair` or `fix`, which would commit over it. Name the secret by file, line and kind; its value never goes into `diagnosis` or `guide`.

Emit a single-line JSON object and nothing after it:
{"next": "fix"|"repair"|"grant_build", "diagnosis": "<why, one sentence>", "guide": "<steer for Build, or null>"}
