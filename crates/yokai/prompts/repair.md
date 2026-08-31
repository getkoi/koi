Phase {{phase_id}}'s verification gate is GREEN. Bookkeeping is unfinished: {{paths}}

Restore a **clean tree** and/or transcribe `[done]` — this is bookkeeping, not a code fix.

If the phase is unmarked `[done]` but a commit already exists and the gate is green: write `[done]` on the backlog heading (transcribe what the gate decided). Never `--amend`.

If the working tree is dirty, for each dirty path classify and act:

1. **Genuine deliverable** (phase product that should be in git): stage it and include it in a NEW conventional commit (never `git commit --amend`).
2. **Regenerable noise** (deps, build output, test/tool caches — e.g. `node_modules/`, `dist/`, `target/`, `coverage/`, `.vite/`, Vitest/Jest result caches): add appropriate entries to `.gitignore`, run `git rm -r --cached` on already-tracked noise, and commit that bookkeeping in a NEW conventional commit. Do **not** `git restore` / discard / delete working-tree contents as a cleanup shortcut.
3. **Ambiguous / product-looking source** you are not sure about: do **not** guess. Leave it dirty and explain in the JSON note — re-verify will fail and Diagnose will take over.

Rules that always apply:
- Do NOT stage tool/editor noise (e.g. `.cursor/`, `.DS_Store`) or driver bookkeeping (`.koi/*.jsonl`, `.koi/RECOVERY.md`, `.koi/saves/`, `.koi/run/*.jsonl`, `.koi/run/RECOVERY.md`, `.koi/run/saves/`).
- Do NOT modify product code or re-run the build — the gate already proved the work correct.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you committed, ignored/untracked, or transcribed>", "why": "<why it was safe>", "pointer": "<the new commit SHA, or null>"}
