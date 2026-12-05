Phase {{phase_id}} — Diagnose named a run-file miss: {{diagnosis}}

You are FIXING THE RUN. Your scope is these files:

- `.koi/` (run folder, sensors, yokai.yml, Dockerfile.sandbox)
- repo-root `.gitignore`
- The active board and its carry-forward notes (BOARD.json and NOTES.md for JSON runs)
- Legacy `.koi/run/BACKLOG.md` and `.koi/run/phases/` (or `.koi/BACKLOG.md` / `.koi/phases/` if that is this working folder)

Everything else stays as it is: product source, the product build and the phase's status. The supervisor re-verifies the contract after you stop.

Refer to a secret (token, key, password, credential) by its variable name; its value never goes into a run file, `.gitignore` or your note. Before you stop, check the run files you changed or created for credentials: with `gitleaks` on PATH, `gitleaks git --pre-commit --redact --no-banner -v` for tracked changes and `gitleaks dir --redact --no-banner -v <files>` on only your new files (skip it when there are none); never the whole tree or the history. If a command is unavailable, read the diff yourself. Fix every finding before you stop.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you changed>", "why": "<why it unsticks the run>", "pointer": "<path or null>"}

{{unattended}} {{legacy_progress}}
