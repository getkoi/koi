Phase {{phase_id}}'s verification gate is GREEN and the phase is marked done, but the working tree is still dirty: {{paths}}.

Restore a **clean tree** — this is bookkeeping, not a code fix. For each dirty path, classify and act:

1. **Genuine deliverable** (phase product that should be in git): stage it and include it in a NEW conventional commit (never `git commit --amend`).
2. **Regenerable noise** (deps, build output, test/tool caches — e.g. `node_modules/`, `dist/`, `target/`, `coverage/`, `.vite/`, Vitest/Jest result caches): add appropriate entries to `.gitignore`, run `git rm -r --cached` on already-tracked noise, and commit that bookkeeping in a NEW conventional commit. Do **not** `git restore` / discard / delete working-tree contents as a cleanup shortcut.
3. **Ambiguous / product-looking source** you are not sure about: do **not** guess. Leave it dirty and explain in the JSON note — re-verify will fail and a human will decide.

Rules that always apply:
- Do NOT stage tool/editor noise (e.g. `.cursor/`, `.DS_Store`) or driver bookkeeping (`.mugen/*.jsonl`, `.mugen/RECOVERY.md`).
- Do NOT modify product code, re-run the build, change WORKLOG.md, or touch any other phase — the gate already proved the work correct.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you committed or ignored/untracked>", "why": "<why it was safe>", "pointer": "<the new commit SHA, or null>"}
