Phase {{phase_id}} — Diagnose named a run-file miss: {{diagnosis}}

You are FIXING THE RUN, not product code. You may edit:

- `.koi/` (run folder, sensors, yokai.yml, Dockerfile.sandbox)
- repo-root `.gitignore`
- The active board and its carry-forward notes (BOARD.json and NOTES.md for JSON runs)
- Legacy `.koi/run/BACKLOG.md` and `.koi/run/phases/` (or `.koi/BACKLOG.md` / `.koi/phases/` if that is this working folder)

Do NOT edit product source, re-run the product build, or declare the phase done. The supervisor re-verifies the contract after you stop.

Refer to a secret (token, key, password, credential) by its variable name; its value never goes into a run file, `.gitignore` or your note. Before you stop, check the run files you changed or created for credentials: with `gitleaks` on PATH, `gitleaks git --pre-commit --redact --no-banner -v` for tracked changes and `gitleaks dir --redact --no-banner -v <files>` on only your new files (skip it when there are none); never the whole tree or the history. If a command is unavailable, read the diff yourself. Fix every finding before you stop.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you changed>", "why": "<why it unsticks the run>", "pointer": "<path or null>"}

Preserve ordinary BACKLOG headings: update progress without adding strategy or tier tags; keep legacy annotations and user content. Do not change the verification bar, sensor scripts, gate_review metadata or reviewed phase assessments during unattended work. A required bar change must halt for human review, not be silently accepted. Human gates and Standing overrides remain binding.
