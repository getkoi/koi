Phase {{id}} is implemented — the code changes are already in the working tree — and its verification gate passes. Finish the phase per {{hww}}, the COMPLETION steps (6–7):
- Compact WORKLOG.md: mark phase {{id}} `[done]` with a 1–2 line summary and update "Carry-forward decisions"; add an Outcome section to that phase's plan in `phases/`.
- Make ONE conventional commit that includes EVERYTHING this phase produced — the implementation already in the working tree AND these worklog/plan edits. Stage it all (e.g. `git add -A`) so the deliverable is committed, never left untracked. Honor CONTEXT.md › Standing overrides (branch, push policy).
- Before staging: ensure regenerable noise (deps, build outs, test/tool caches — e.g. `node_modules/`, `dist/`, `target/`, coverage) is in `.gitignore` and not part of the commit. Do not treat those as the phase deliverable.
Do not modify the implementation, and do not start the next phase.
