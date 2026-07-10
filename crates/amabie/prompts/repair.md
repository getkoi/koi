Phase {{phase_id}}'s verification gate is GREEN and the phase is marked done, but its deliverable was left uncommitted in the working tree: {{paths}}.

Commit the genuine deliverable so the phase is complete:
- Stage and commit ONLY real deliverable files in a NEW conventional commit (never `git commit --amend`).
- Do NOT stage tool/editor noise (e.g. `.cursor/`, `.DS_Store`) or driver bookkeeping (`.mugen/*.jsonl`, `.mugen/RECOVERY.md`).
- Do NOT modify code, re-run the build, change WORKLOG.md, or touch any other phase — the gate already proved the work correct; this is a commit, not a fix.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you committed>", "why": "<why it was safe>", "pointer": "<the new commit SHA, or null>"}
