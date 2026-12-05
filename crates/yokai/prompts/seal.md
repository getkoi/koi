Phase {{id}} is implemented — the code changes are already in the working tree — and its verification gate passes. Seal it: the COMPLETION steps (6–7, compact and commit) of {{hww}}, in the order below. The implementation is finished and verified, so it stays exactly as it is, and the next phase belongs to a later turn.

1. **Stage, then run the credentials check, before you mark anything done.** Stage this phase's changes as **Commit contents** below describes. Then check ONLY the staged changes: `gitleaks git --pre-commit --staged --redact --no-banner -v` when `gitleaks` is on PATH, otherwise read `git diff --cached` yourself. Never scan the whole tree or the history. Neither outcome edits the implementation:
   - A file that should not be versioned (`.env`, a key file, a credentials dump): unstage it, add it to `.gitignore`, and seal as usual.
   - A secret value in deliverable code: commit nothing and leave the phase not done. Unstage everything (`git reset -q`), append a `## Seal: possible secret` section to {{feedback}} (create it if missing) listing kind or rule, file and line — never the value — and stop. Recovery sends the phase back to Build.
2. **Record the outcome.** Update the existing carry-forward text in NOTES.md and the Outcome in the phase plan. Then seal the selected card:
   - With `koi` on PATH, run `koi board move --outcome "<verified summary>"` exactly once, with --allow-gated only for a run that explicitly authorized it.{{gated}}
   - Without `koi` (for example inside a sandbox), make the same edit by hand, on the selected card only: put the verified summary in its description, mark it done, keep its other fields, and set nextAction to /junji next if phases remain or /junji consolidate if all are done.
   - Legacy Markdown run: compact BACKLOG.md instead. Mark phase {{id}} `[done]` with a 1–2 line summary, update "Carry-forward decisions", and add an Outcome section to that phase's plan in `phases/`.
3. **Commit once.** ONE conventional commit holds EVERYTHING this phase produced: the implementation already in the working tree AND these board/plan edits. Stage it all (e.g. `git add -A`) so the deliverable is committed. Honor CONTEXT.md › Standing overrides (branch, push policy).

Done when one new commit holds the phase, the card is done, and `git status` shows nothing left but driver bookkeeping.

**Commit contents.**
- In: the implementation and the board/plan edits. Tracked run configuration, including `.koi/yokai.yml` and `.koi/run/yokai.yml`, is a versioned input and belongs in the commit even if it was edited before this phase.
- Out, via `.gitignore`: regenerable noise (deps, build outs, test/tool caches — e.g. `node_modules/`, `dist/`, `target/`, coverage). It is not the phase deliverable.
- Out, left unstaged: driver bookkeeping — generated audit logs, `FEEDBACK.md`, `live-session.json`, `saves/`, and `session-reuse/`.

If CONTEXT.md › Skills lists **seal**, follow those Must `SKILL.md` files for commit/hygiene only; they are the only skills to load.

{{unattended}} {{legacy_progress}}
