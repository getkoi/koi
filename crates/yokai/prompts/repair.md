Phase {{phase_id}}'s verification gate is GREEN. Bookkeeping is unfinished: {{paths}}

Restore a **clean tree** and/or transcribe `[done]` — this is bookkeeping, not a code fix.

Diagnosis guidance: {{diagnosis}}

If the phase is unmarked `[done]` but a commit already exists and the gate is green: update the selected JSON card to done and its nextAction pointer (or write `[done]` on a legacy backlog heading) (transcribe what the gate decided). Never `--amend`.

If the working tree is dirty, for each dirty path classify and act:

1. **Genuine deliverable or versioned run input**: stage it and include it in a NEW conventional commit (never `git commit --amend`). Tracked run configuration such as `.koi/yokai.yml` and `.koi/run/yokai.yml` is a versioned input, even if edited before this phase; it is eligible for a bookkeeping commit. Honor CONTEXT.md › Standing overrides. Do not confuse configuration with generated driver logs.
2. **Regenerable noise** (deps, build output, test/tool caches — e.g. `node_modules/`, `dist/`, `target/`, `coverage/`, `.vite/`, Vitest/Jest result caches): add appropriate entries to `.gitignore`, run `git rm -r --cached` on already-tracked noise, and commit that bookkeeping in a NEW conventional commit. Do **not** `git restore` / discard / delete working-tree contents as a cleanup shortcut.
3. **Ambiguous / product-looking source** you are not sure about: do **not** guess. Leave it dirty and explain in the JSON note — re-verify will fail and Diagnose will take over.

Credentials — this turn commits, so check what you commit:
- First read {{feedback}} if it exists. If it records a possible secret (a credential found in this phase's changes), commit nothing: leave the tree as it is and say so in the note. Diagnose sends the phase back to Build to remove it.
- After staging and before each commit, check ONLY the staged changes: `gitleaks git --pre-commit --staged --redact --no-banner -v` when `gitleaks` is on PATH, otherwise read `git diff --cached` yourself. A file that should not be versioned (`.env`, a key file, a credentials dump) → unstage it and add it to `.gitignore`. A secret value in deliverable code → unstage everything (`git reset -q`), commit nothing, and name the finding (kind or rule, file, line) in the note.
- A secret's value never goes into a commit message or the note; name it by file, line and kind.

Rules that always apply:
- Do NOT stage tool/editor noise (e.g. `.cursor/`, `.DS_Store`) or generated driver bookkeeping (`.koi/*.jsonl`, `.koi/RECOVERY.md`, `.koi/saves/`, `.koi/run/*.jsonl`, `.koi/run/RECOVERY.md`, `.koi/run/saves/`, `live-session.json`, `session-reuse/`).
- Do NOT modify product code or re-run the build — the gate already proved the work correct.

Then emit a single-line JSON object describing what you did, and nothing after it:
{"decision": "<what you committed, ignored/untracked, or transcribed>", "why": "<why it was safe>", "pointer": "<the new commit SHA, or null>"}

Preserve ordinary BACKLOG headings: update progress without adding strategy or tier tags; keep legacy annotations and user content. Do not change the verification bar, sensor scripts, gate_review metadata or reviewed phase assessments during unattended work. A required bar change must halt for human review, not be silently accepted. Human gates and Standing overrides remain binding.
