Phase {{phase_id}} — Diagnose named a run-file miss: {{diagnosis}}

You are FIXING THE RUN, not product code. You may edit:

- `.koi/` (run folder, sensors, yokai.yml, Dockerfile.sandbox)
- repo-root `.gitignore`
- The active board and its carry-forward notes (BOARD.json and NOTES.md for JSON runs)
- Legacy `.koi/run/BACKLOG.md` and `.koi/run/phases/` (or `.koi/BACKLOG.md` / `.koi/phases/` if that is this working folder)

Do NOT edit product source, re-run the product build, or declare the phase done. The supervisor re-verifies the contract after you stop.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you changed>", "why": "<why it unsticks the run>", "pointer": "<path or null>"}

Preserve ordinary BACKLOG headings: update progress without adding strategy or tier tags; keep legacy annotations and user content. Do not change the verification bar, sensor scripts, gate_review metadata or reviewed phase assessments during unattended work. A required bar change must halt for human review, not be silently accepted. Human gates and Standing overrides remain binding.
