Phase {{phase_id}} — Diagnose named a run-file miss: {{diagnosis}}

You are FIXING THE RUN, not product code. You may edit:

- `.koi/` (run folder, sensors, sandbox.yml, Dockerfile.sandbox)
- repo-root `.gitignore`
- `.koi/run/BACKLOG.md` and `.koi/run/phases/` (or `.koi/BACKLOG.md` / `.koi/phases/` if that is this working folder)

Do NOT edit product source, re-run the product build, or declare the phase done. The supervisor re-verifies the contract after you stop.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you changed>", "why": "<why it unsticks the run>", "pointer": "<path or null>"}
