Phase {{phase_id}} — Diagnose named a run-file miss: {{diagnosis}}

You are FIXING THE RUN, not product code. You may edit:

- `.koi/` (run folder, sensors, yokai.yml, Dockerfile.sandbox)
- repo-root `.gitignore`
- the execution board and linked phase plans (using the configured project home and working folder)

Do NOT edit product source, re-run the product build, or declare the phase done. The supervisor re-verifies the contract after you stop.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you changed>", "why": "<why it unsticks the run>", "pointer": "<path or null>"}

Use validated board operations for authorized progress edits; preserve stable identities, legacy annotations and unrelated fields. BACKLOG.md is generated and read-only. Do not change the verification bar, sensor scripts, gate_review metadata or reviewed phase assessments during unattended work. A required bar change must halt for human review, not be silently accepted. Human gates and Standing overrides remain binding.
