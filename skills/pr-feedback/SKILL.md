---
name: pr-feedback
description: >-
  Address pull-request feedback interactively, in any Git + GitHub repository — both human review comments and the findings raised by automated code-quality / static-analysis tooling wired to the PR (e.g. SonarQube/SonarCloud, Codacy, DeepSource, Code Climate, Snyk). Identifies the PR (current branch, link, number, or branch name), fetches every unresolved review thread plus the PR's failing quality-gate checks and annotations, reasons about each one, then proposes a per-item decision (Apply / Clarify / Skip / Out-of-scope). After the user approves the plan, executes autonomously — runs the project's own quality gates (its git hooks, or its detected lint/typecheck/test commands), applies code changes, does a fast self-contained self-review, pushes to the PR head branch, posts inline replies referencing commit SHAs, and resolves Apply/Skip threads. Out-of-scope concerns are filed as separate GitHub issues and linked in the reply. Self-contained and generalist: depends only on `git` and the `gh` CLI and adapts to whatever review and quality tooling the repo already configures — no specific service required. Use when the user mentions "address PR review", "respond to PR comments", "fix the review feedback", "fix the SonarQube / quality-gate findings", "/pr-feedback", or otherwise asks to triage and resolve reviewer suggestions or tooling findings on an existing PR.
license: MIT
user-invocable: true
metadata:
  author: matheusps
  version: "0.3.0"
---

# pr-feedback — Review Threads & Tooling Findings to Resolved Replies

Triage and resolve pull-request feedback **interactively**: identify the PR, fetch every human review comment and follow-up **plus the findings raised by any automated code-quality / static-analysis tooling wired to the PR** (e.g. SonarQube/SonarCloud, Codacy, DeepSource, Code Climate, Snyk), propose a per-item action, get the plan approved, then execute end-to-end — applying code changes under the project's own quality gates, posting inline replies, filing out-of-scope concerns as separate issues, and resolving Apply/Skip threads.

This skill is **project-agnostic, generalist, and self-contained.** It assumes only `git` and the GitHub `gh` CLI. It does not require any particular package manager, linter, test runner, review service, or quality tool — it detects how *this* repository validates code and which review/quality tooling it already uses (Phase 0) and adapts to whatever it finds. SonarQube is just one example; the same logic covers **any** tool that reports findings as PR checks, annotations, or bot comments.

## Execution model

This skill assumes a **human in the loop at one gate** — the triage plan. After Gate 1, the skill executes autonomously through to a pushed PR head and posted replies.

| | |
|---|---|
| **Input** | An open PR — current branch's PR, an explicit `#N` or URL, or a branch name |
| **Gate 1 — Triage plan** | User approves the per-thread decision matrix (verbatim reply wording included) and the detected project conventions before any reply is posted or code is changed |
| **Success output** | Every actionable thread replied to inline, every accepted tool finding fixed (and its quality-gate check re-run), code commits pushed to the PR head, Apply + Skip threads resolved, Out-of-scope items tracked as new issues |
| **Blocked output** | Stop and surface the blocker; never paper over a failing quality gate by skipping it |

**Operating loop:** detect conventions & tooling → identify PR → fetch threads + quality-tool findings → triage per-item → (gate) → apply edits → self-review → run the project's gates → push → post inline replies → resolve threads → summary. Evidence over claims: nothing is "addressed" until the code, the gates, the self-review, and either the reviewer-visible reply or the tool's re-run going green all prove it.

## Constraints

**What you CAN do:**
- Read PR metadata, review threads, comment bodies, and the diff via `gh` and the GitHub GraphQL API
- Read the PR's check runs, commit statuses, and check annotations (`gh pr checks`, `gh api .../check-runs`, `.../status`) to pick up findings from code-quality / static-analysis tooling
- Modify source code and tests as required to address Apply decisions
- Post inline replies via `POST /repos/{owner}/{repo}/pulls/{number}/comments/{comment_id}/replies`
- Post top-level PR comments via `gh pr comment` (only for standalone-review bodies and issue-style PR comments — never as a substitute for an inline reply)
- Resolve a thread via the `resolveReviewThread` GraphQL mutation — **only** for Apply or Skip, never for Clarify
- File a separate GitHub issue (`gh issue create`) for Out-of-scope concerns and link it in the inline reply
- Commit and push to the PR head branch

**What you CANNOT do:**
- Post any reply, file any issue, or change any code before the user approves the Gate 1 plan
- Reply to your own previous comments (any comment authored by the current `gh api user` login)
- Push to `main`/`master` or any shared/protected branch — only to the PR head branch the PR was opened from
- Bypass the project's quality gates — its git hooks, or the lint/typecheck/test commands detected in Phase 0 — with `--no-verify`, `--no-gpg-sign`, `--force`, or any equivalent. They are the canonical gate. If a gate fails, fix the underlying issue; never skip
- Resolve Clarify threads (the reviewer must answer first) or resolve a thread the agent did not actually act on
- Modify any path the project treats as read-only governance (the spec / decision-record directories detected in Phase 0). If a suggestion would require it, the decision is Out-of-scope or Skip — say so in the reply and route the reviewer to the project's own spec/decision process if it has one
- Skip the Phase 5b self-review
- Execute DDL, DML, or other operations that change the schema or data of any database the application connects to via its configured environment
- Close, merge, re-base, or re-title the PR

**The goal is simple: every actionable thread gets one thoughtful inline reply, every Apply lands a minimal correct fix, and every reply ships only after the project's quality gates pass.** Anything beyond that is scope creep.

## Workflow

### Phase 0 — Detect project conventions

Before touching the PR, discover how *this* repository works and record the results. These values are referenced throughout the rest of the skill and are echoed back to the user at Gate 1 so they can correct any wrong guess.

Detect, in priority order, and stop at the first source that answers each question:

1. **Quality gate — how the repo runs lint / typecheck / test.**
   - **Git hooks first.** If the repo wires pre-commit / pre-push hooks, they *are* the gate and run automatically on commit/push. Check, in order: `.husky/`, `lefthook.yml`/`lefthook.yaml`, `.pre-commit-config.yaml`, `git config core.hooksPath`, and non-sample files in `.git/hooks/`. Read the hook scripts to learn what they run (`<lint-cmd>`, `<typecheck-cmd>`, `<test-cmd>`).
   - **Else task runner / scripts.** Read `package.json` `scripts` (look for `lint`, `format`, `typecheck`/`tsc`, `test`), or a `Makefile` / `Taskfile.yml` / `justfile`, or the analogous file for the repo's language (e.g. `cargo`, `go test`, `pytest`, `bundle exec rake`).
   - **Else CI config.** Infer the commands from `.github/workflows/*.yml` (or other CI config) — whatever CI runs on a PR is the de-facto gate.
   - **Else ask the user once** for the lint / typecheck / test commands. Do not guess silently.
2. **Package manager / runner.** From the lockfile (`pnpm-lock.yaml`→pnpm, `yarn.lock`→yarn, `package-lock.json`→npm, `bun.lockb`→bun) or `package.json`'s `packageManager` field — so detected scripts are invoked correctly. For non-JS repos, use the language's standard runner.
3. **Commit convention.** Skim `git log --pretty=%s -20` and any `commitlint`/`.gitmessage`/`CONTRIBUTING` config. If the repo uses Conventional Commits, match it (review fixes → `fix(review): <summary>`); otherwise mirror the prevailing subject style.
4. **Protected / governance paths.** Check for spec or decision-record directories the repo treats as authoritative: e.g. `specs/`, `rfcs/`, `docs/adr/`, `docs/decisions/`, `doc/adr/`, `architecture/decisions/`, plus any contributing/conventions doc (`CONTRIBUTING.md`, `docs/**/conventions.md`). Record what exists as `<protected-paths>` and `<convention-docs>`. If none exist, this constraint simply does not apply.
5. **Optional automated reviewer.** Note whether the repo configures one (e.g. a `.coderabbit.yaml`/`.coderabbit.yml`, a review GitHub Action). This is **optional and off by default** — see Phase 5b. Do not install or invoke anything not already present.
6. **Code-quality / static-analysis tooling whose findings are work items.** Many repos wire a tool that runs on every PR and reports findings (bugs, code smells, security hotspots, coverage drops, duplication) as a failing **status check**, inline **annotations**, or **bot comments**. Detect it generically — never hardcode one tool. Look for the common config markers, e.g. SonarQube/SonarCloud (`sonar-project.properties`, `.sonarcloud.properties`, a `sonar*`/`sonarqube-scan*` step in CI), Codacy (`.codacy.yml`/`.codacy.yaml`), DeepSource (`.deepsource.toml`), Code Climate (`.codeclimate.yml`), Snyk (`.snyk`), or any analogous linter/SAST gate — **and** by listing the PR's checks (`gh pr checks <pr>`) to see what actually runs. Record `<quality-tools>` = the tool(s) found and the **name of the check** each produces. These findings are first-class actionable items in Phase 2 — distinct from the optional self-review reviewer of item 5. If none are wired, this simply does not apply.

Record: `<lint-cmd>`, `<typecheck-cmd>`, `<test-cmd>`, `<gate-is-hooks?>`, `<pkg-runner>`, `<commit-convention>`, `<protected-paths>`, `<convention-docs>`, `<review-tool?>`, `<quality-tools>`. Use them verbatim everywhere below.

### Phase 1 — Identify the PR

1. Try the current branch first:

```bash
gh pr view --json url,number,state,headRefName,baseRefName,headRepository,isCrossRepository,reviewDecision,title
```

2. If `gh pr view` reports no PR for the current branch, **ask the user once** for one of:
   - A PR URL (e.g. `https://github.com/<owner>/<repo>/pull/123`)
   - A PR number (`#123` or `123`)
   - A branch name — resolve via `gh pr list --head <branch> --state open --json number,url`

Validate:
- The PR must be `OPEN`. If `state !== "OPEN"`, stop and tell the user — there is nothing to address on a closed or merged PR.
- If `isCrossRepository === true`, note it. Push in Phase 5c may fail if the user does not have write access to the head fork; the skill switches that step to "stop at ready-to-push" automatically.

Record `<pr-number>`, `<owner>`, `<repo>`, `<head-branch>`, `<base-branch>` and use them in every API call below.

### Phase 2 — Fetch all feedback

Pull everything in one GraphQL round-trip so the picture is consistent:

```bash
gh api graphql \
  -F owner=<owner> -F repo=<repo> -F number=<pr-number> \
  -f query='
query($owner: String!, $repo: String!, $number: Int!) {
  repository(owner: $owner, name: $repo) {
    pullRequest(number: $number) {
      reviewThreads(first: 100) {
        nodes {
          id
          isResolved
          isOutdated
          path
          line
          comments(first: 100) {
            nodes {
              id
              databaseId
              author { login }
              body
              createdAt
              path
              line
              diffHunk
            }
          }
        }
      }
      reviews(first: 100) { nodes { id author { login } body state submittedAt } }
      comments(first: 100) { nodes { id databaseId author { login } body createdAt } }
    }
  }
}'
```

Identify `<self-login>` once: `gh api user --jq .login`.

Filter and categorise:
- **Skip resolved threads** (`isResolved === true`) — not the agent's concern.
- **Note outdated threads** (`isOutdated === true`) but lower priority; usually the code has already moved past the comment. A brief reply explaining that and Resolve is usually right.
- **Skip the agent's own comments.** Never reply to a comment whose `author.login === <self-login>`.
- **Group the rest as "actionable threads."** The leaf reviewer comment is what the inline reply attaches to; earlier messages in the thread are context that shapes the reply.

Also capture:
- **Standalone reviews** with a non-empty `body` but no inline comments. Reply via `gh pr comment <number>` (top-level), not inline.
- **Issue-style PR comments** (`pullRequest.comments`). Reply via `gh pr comment` too.

Then pull the **automated quality-tool findings** (from `<quality-tools>`, Phase 0) — these are part of "all feedback", not an afterthought:

1. **Bot-authored review threads and PR comments** are already in the GraphQL result above. Do **not** skip a comment just because its author is a bot/app (e.g. `sonarcloud[bot]`, `codacy-production[bot]`, `deepsource[bot]`) — treat them as actionable threads exactly like human ones. The only author you ever skip is `<self-login>`.
2. **Failing checks and annotations** that are *not* posted as review comments:

```bash
HEAD_SHA=$(gh pr view <pr-number> --json headRefOid -q .headRefOid)
gh pr checks <pr-number>                        # which checks fail (incl. the quality gate)
gh api /repos/<owner>/<repo>/commits/"$HEAD_SHA"/check-runs \
  --jq '.check_runs[] | select(.conclusion=="failure" or .conclusion=="action_required")
        | {name, details_url, summary: .output.summary}'
```

   For a failing quality-gate check, follow its `details_url` / summary to enumerate the specific findings (the tool's own UI or API lists file, line, rule, severity). Capture each as a candidate work item: `path:line`, rule id, severity, message.

Merge tool findings into the **same** actionable list as the review threads — each one gets a Phase 3 decision. De-duplicate where a finding shows up both as a bot comment and as a check annotation (treat it as one item). Stay generalist: whatever `<quality-tools>` reports is in scope; if the repo wires no such tool, this step is a no-op.

### Phase 3 — Triage each thread

For every actionable thread, ground the decision in the current code before classifying:

1. Read the thread top-to-bottom, including all follow-ups.
2. Open `<path>` at `<line>` (or use `diffHunk` if the line no longer exists) and confirm what the code looks like now.
3. Cross-check against the repo's `<protected-paths>` and `<convention-docs>` (from Phase 0). A suggestion that contradicts an approved spec, decision record, or documented convention becomes **Skip** with a citation, or **Out-of-scope** with an issue.
4. Pick exactly one decision:

| Decision | When | Action |
|---|---|---|
| **Apply** | The suggestion is correct, in scope, and a minimal fix is clear. | Plan the smallest edit; if behavior changes, plan the test that locks it down. |
| **Clarify** | The comment is ambiguous, references something you cannot locate, or admits multiple valid readings. | Plan a polite reply asking **one** specific question. Never apply a guess. |
| **Skip** | The suggestion is wrong, already addressed, or contradicts a spec / decision record / convention you can cite. | Plan a reply explaining *why* in one or two sentences with a `file:line` citation. |
| **Out-of-scope** | Valid concern, but separate from this PR's intent. | Plan a `gh issue create` invocation and a reply that will link the new issue URL. |

For Apply: in the plan, name exactly which files you will touch and the test(s) you will add or update. For Clarify / Skip / Out-of-scope: write the **actual reply text** you intend to post — the user reviews wording at Gate 1.

**Tool findings triage the same four ways.** A static-analysis finding is usually **Apply** (fix the bug / smell / security hotspot, add the missing coverage). Use **Skip** only for a genuine false positive or a deliberate pattern — justify it with a `file:line` citation and, when the code is to stay, suppress it through the tool's *own* documented mechanism (an inline ignore directive or a rule exclusion in the tool's config), **never** by disabling or loosening the quality gate wholesale. Use **Out-of-scope** when the finding is real but pre-existing or unrelated to this PR's intent (file an issue). For a finding that arrived as a bot review thread, reply + resolve as usual; for one that exists only as a failing check, there is no thread to reply to — it is "addressed" when the tool re-runs green after the push (track it in the plan and report it in the summary).

### Phase 4 — Triage plan → Gate 1

Present the plan using [`references/triage-plan.md`](references/triage-plan.md). The plan MUST contain:

- **Detected conventions & tooling** (from Phase 0): the lint/typecheck/test gate (and whether it's hook-driven), commit convention, protected paths, and any code-quality / static-analysis tools wired to the PR (`<quality-tools>`) — so the user can correct a wrong guess before execution
- PR header: `#<number> — <title>` and `<head-branch> → <base-branch>`
- Counts: total actionable items (review threads + tool findings), plus per-decision tally
- A row per thread with: file:line, leaf comment (one-line paraphrase), proposed decision, the verbatim reply text, and for Apply — the planned code change in one line plus the test
- A row per **tool finding** (from `<quality-tools>`): tool + rule + severity, file:line, proposed decision, and for Apply the planned fix — noting whether it manifested as a bot review thread (reply + resolve) or only as a failing check (re-run green)
- For Out-of-scope: the issue title and the one-line body that will be filed
- Risk callouts: cross-cutting edits, anything that would touch a `<protected-path>` (which means the decision is wrong — re-triage)

Ask the user **one** question: "Approve this triage plan, or tell me what to change." Accept inline edits ("flip thread #3 from Apply to Clarify because…", "change the reply on #5 to say X", "our test command is actually `make test`") and re-present the diff.

Do **not** post any reply, edit any code, or file any issue before this gate passes. If the user pushes back, iterate on the plan — do not start replying speculatively.

### Phase 5 — Execute (autonomous after Gate 1)

Order: edits → self-review → push → replies → resolve. Posting replies before the code is on the remote is misleading; the reply text references commit SHAs that must exist on `origin`.

Run the project's quality gates throughout (the `<lint-cmd>` / `<typecheck-cmd>` / `<test-cmd>` from Phase 0). If the repo gates via git hooks (`<gate-is-hooks?>`), they run automatically on every commit and push — **never bypass them** (`--no-verify`, `--no-gpg-sign`, etc.). If the repo has no hooks, run those commands explicitly at the points called out below. Either way: if a gate fails, fix the underlying issue; do not skip.

#### 5a. Apply code changes

```text
LOOP per Apply thread (or per logical group of related Apply threads):
1. If the change has observable behavior, write or update the test that pins it
2. Run the impacted tests (<test-cmd>) — confirm the failure mode matches the reviewer's concern
3. Make the minimal edit at <path>:<line>
4. Run the impacted tests (<test-cmd>) — green
5. Commit using <commit-convention> (one commit per logical fix)
6. Continue to the next Apply thread
```

Group Apply threads that touch the same area into one logical commit when natural; otherwise one commit per logical fix. Use the repo's `<commit-convention>` for the message (e.g. `fix(review): <short summary>` for Conventional Commits repos). One commit per logical unit — do not pile unrelated fixes into one commit.

If the repo gates via hooks, the pre-commit hook runs the project's linter/formatter on staged files automatically; if it flags anything, fix it before retrying the commit — never bypass. If there are no hooks, run `<lint-cmd>` before committing.

If a fix breaks an existing test, investigate before "fixing" the test. The existing test usually encodes intended behavior; reconcile against the repo's `<protected-paths>` and `<convention-docs>`. If reconciliation would require changing a protected/governance doc, stop and re-triage the thread as Out-of-scope.

If you cannot make a test pass after **3 focused attempts**, stop, tell the user what you tried, and ask for direction. Do not force a green build by weakening or deleting the test.

#### 5b. Self-review

Before pushing, do a fast, self-contained review of your own changes — **no external service required**:

```text
LOOP (max 3 iterations):
1. Re-read the complete diff you are about to push:
     git diff <base-branch>...HEAD   (plus `git diff` for anything uncommitted)
2. Read each change critically against three questions:
   - Does it match the Gate 1 plan, and nothing beyond it?
   - Is it correct — no obvious bug, broken edge case, or regression the tests don't cover?
   - Did a behavior change land without a test pinning it?
3. Classify findings as Critical / Warning / Info.
4. If there are no Critical or Warning findings → exit the loop.
5. Fix every Critical and Warning with the smallest change that addresses the root cause:
   - Stay inside the Gate 1 scope. A finding that forces you outside it is NOT auto-fixed —
     stop and surface it to the user.
   - Re-run the impacted tests (and the full suite if the fix is cross-cutting).
   - Commit using <commit-convention> (one commit per logical fix).
6. Re-run from step 1.
```

The project's own gates (the hooks or the `<lint-cmd>`/`<typecheck-cmd>`/`<test-cmd>` from Phase 0) remain the authoritative lint/typecheck/test bar — this self-review is the correctness pass layered on top, not a replacement.

**Optional external reviewer — OFF by default.** If the repo configures an automated PR reviewer (`<review-tool?>`, e.g. CodeRabbit) **and the user explicitly asked to run it**, you may invoke it here and fold its Critical/Warning findings into the loop above. It is off by default on purpose: these services can take several minutes and would delay shipping the feedback. Record its Info findings for the Phase 7 summary; if it is configured but not run, say so.

**Iteration cap.** If Critical/Warning findings remain after 3 iterations, stop and surface them in the Phase 7 summary with the last commit hash. **Do not auto-file an issue** (this skill is interactive). Never weaken or delete a test to force a green build.

#### 5c. Push to the PR head

Once 5a–5b are clean:

1. Confirm the local branch matches the PR head branch (`git symbolic-ref --short HEAD` vs. `<head-branch>`). If they differ, stop and report — the user is on a different branch than expected.
2. Confirm the upstream is the PR head fork (`git rev-parse --abbrev-ref --symbolic-full-name @{u}`).
3. If the repo has **no** pre-push hook, run `<typecheck-cmd>` and `<test-cmd>` now and confirm they pass before pushing.
4. `git push` — no `--force`, no `--no-verify`. If a pre-push hook exists it re-runs typecheck + tests; if it fails, surface and stop.
5. Re-query `gh pr view --json url,headRefOid` to capture the new head SHA — replies in 5d reference it.
6. If a `<quality-tools>` check runs on push, it re-evaluates the new commit. Do not block on it here, but record that it was re-triggered; Phase 7 reports its post-push status (passed / still pending / new findings).

**Cross-fork PRs.** If `isCrossRepository === true` and the push fails because the user does not have write access to the head fork, **stop here** and end with a clear "ready to push, but I cannot push to `<head-fork>:<head-branch>` — please push these commits". Do not post replies referencing un-pushed commits.

#### 5d. Post replies

Only after the push succeeds. The cross-fork stop above is terminal — never post replies referencing un-pushed commits, even with the user's go-ahead.

Use HEREDOC or `-f body=@<file>` to preserve newlines and Markdown formatting. Never pipe untrusted content (reviewer text, file contents, transcript output) into shell unquoted.

For each thread, depending on the Gate 1 decision:

- **Apply** — reference the post-push commit SHA:
  ```bash
  gh api -X POST \
    /repos/<owner>/<repo>/pulls/<pr-number>/comments/<leaf-comment-id>/replies \
    -f body="$(cat <<'EOF'
  Applied in <abbrev-sha>.
  EOF
  )"
  ```
- **Clarify** — post the approved question:
  ```bash
  gh api -X POST /repos/.../comments/<id>/replies -f body=@/tmp/reply-<n>.md
  ```
- **Skip** — post the approved rationale with the `file:line` citation.
- **Out-of-scope** — first `gh issue create --title "<filed-title>" --body "<filed-body>"`, capture the URL, then post a reply that links it.

For **standalone reviews** and **issue-style PR comments**, use `gh pr comment <pr-number> --body "..."` (top-level, not inline). Address each non-inline review/comment separately.

See [`references/reply-templates.md`](references/reply-templates.md) for tone guidelines.

#### 5e. Resolve threads

For threads with decision Apply or Skip, **after** the reply is posted successfully:

```bash
gh api graphql -F threadId=<thread-node-id> -f query='
mutation($threadId: ID!) {
  resolveReviewThread(input: { threadId: $threadId }) {
    thread { isResolved }
  }
}'
```

Do **not** resolve Clarify threads — the reviewer answers them. Do not resolve threads the agent did not act on (e.g., resolved + replied externally during the run).

### Phase 6 — Partial failure handling

If any step in 5a–5e errors out mid-batch (a `gh api` 4xx/5xx, a test that re-breaks, a gate that fails on push, etc.):

1. Stop the batch — do not push more commits or post more replies.
2. Capture what succeeded and what did not:
   - Commits already pushed (with SHAs)
   - Replies already posted (with thread IDs)
   - Threads already resolved
3. Surface a partial-state report to the user and ask for direction. Acceptable next steps include: retry the failing step, mark the unfinished threads for a later run, or roll back resolution on threads where the corresponding reply did not actually post.

Never silently swallow a failure to keep moving. Never re-attempt a push with `--no-verify` to get past a failing gate.

### Phase 7 — Summary

Reply to the user with:

- Counts per decision (Apply / Clarify / Skip / Out-of-scope) and links to filed issues
- Commits added (subject + SHA, one per line)
- Quality-gate results: which gate ran (hook-driven, or `<lint-cmd>`/`<typecheck-cmd>`/`<test-cmd>`) and that it passed on every commit and push (true by definition of having reached this phase)
- Code-quality tool findings (`<quality-tools>`): how many were Apply / Skip / Out-of-scope, and the status of the tool's quality-gate check after the push re-run (passed / "re-running — re-check on the PR" / new findings to follow up)
- Self-review: iterations run and any residual Info findings; if an external reviewer was configured, whether it was run or skipped (and why)
- Threads resolved vs. left open (Clarify and any unresolved due to errors)
- The new PR head SHA and a link to the PR for the user to re-check CI

## Important

- The reviewer's comment is the unit of work — and so is each finding from automated code-quality / static-analysis tooling on the PR (SonarQube and the like). Triage and fix tool findings alongside human comments. Every actionable thread gets one decision and one reply — no batched "see commit X" without an inline reply on each thread.
- Stay generalist about tooling: react to whatever review/quality tool the repo already wired (detected in Phase 0); never hardcode, install, or require a specific one.
- The plan is the gate. After Gate 1 the agent acts autonomously; never go outside the plan during execution.
- Replies are inline by default; only standalone reviews and PR-level (issue-style) comments use top-level `gh pr comment`.
- Never bypass the project's quality gates (its git hooks, or the `<lint-cmd>`/`<typecheck-cmd>`/`<test-cmd>` from Phase 0). If a gate fails, fix the underlying issue rather than skipping it.
- The repo's `<protected-paths>` (spec / decision-record directories, if any) are read-only here. A review comment that would require editing them routes to the project's own spec/decision process; the agent says so in the reply.
- The agent never closes, merges, re-bases, or re-titles the PR. It addresses comments and pushes to the head branch — that is the scope.
- Never auto-resolve a Clarify thread or a thread the agent did not act on.

## Non-interactive sandbox refusal

This skill is **interactive by design** (Gate 1 plan approval). If invoked in a sandboxed/non-interactive context where you cannot ask the user questions, **stop immediately** and emit a structured note explaining that `/pr-feedback` requires a plan-approval gate and cannot run autonomously. Do not fall back to autonomous mode — the approval gate is the safety bar that keeps the agent from posting public replies or editing code without human sign-off.

## Optional integrations

The skill is fully standalone — it needs nothing beyond `git` and `gh`. Where the host project happens to provide extra tooling, the agent may lean on it, but never depends on it:

- **Automated PR reviewers** (e.g. CodeRabbit): used only in Phase 5b, only if configured *and* the user opts in. Off by default to keep shipping fast.
- **Code-quality / static-analysis tooling** (e.g. SonarQube/SonarCloud, Codacy, DeepSource, Code Climate, Snyk): different from the optional reviewer above — when the repo wires one, *its findings on the PR are part of the work*, fetched in Phase 2 and triaged in Phase 3 like any other feedback. The skill stays generalist: it never installs or assumes a specific tool, it only reacts to whatever findings already exist on the PR.
- **Spec / decision-record workflows**: if the project has a command or process for authoring specs or ADRs, an Out-of-scope reply can point the reviewer there; otherwise the filed GitHub issue is the handoff.
- **Issue triage**: the issue filed for an Out-of-scope concern is intentionally minimal; the project's own backlog process can expand it later.
