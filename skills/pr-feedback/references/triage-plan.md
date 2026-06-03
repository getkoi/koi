<!--
  Triage plan template for /pr-feedback Phase 4 (Gate 1).
  Filled by the agent and presented to the user *before* any reply is posted,
  any code is changed, or any issue is filed. Keep entries terse — one line
  per field where possible. This artifact is conversational; paste it into
  chat, don't commit it to the repo.
-->

## Detected conventions

<!--
  From Phase 0. Show these so the user can correct a wrong guess
  ("our test command is actually `make test`") before execution begins.
-->

- **Quality gate:** <hook-driven via .husky / lefthook / pre-commit  —OR—  `<lint-cmd>` + `<typecheck-cmd>` + `<test-cmd>`>
- **Commit convention:** <e.g. Conventional Commits (`fix(review): …`)  —OR—  prevailing style>
- **Protected paths:** <e.g. `specs/`, `docs/adr/`  —OR—  none detected>
- **Automated reviewer:** <configured but off by default  —OR—  none>
- **Code-quality tooling:** <e.g. SonarCloud (check "SonarCloud Code Analysis"), Codacy, …  —OR—  none detected>

## PR

- **Number:** `#<number>` — <title>
- **Branch:** `<head-branch>` → `<base-branch>`
- **Cross-fork:** <yes / no>
- **Current review decision:** <APPROVED / CHANGES_REQUESTED / COMMENTED / null>

## Counts

- Actionable items (review threads + tool findings): **<n>**
- Apply: **<n>**  |  Clarify: **<n>**  |  Skip: **<n>**  |  Out-of-scope: **<n>**
- Outdated threads noted (handled with a brief reply + resolve): **<n>**
- Standalone reviews / PR-level comments: **<n>**
- Code-quality tool findings (`<quality-tools>`): **<n>**

## Triage matrix

<!--
  One block per thread. Number them so the user can refer back ("flip #3 to Clarify").
  For Apply: include the file:line, the planned edit in one line, and the test.
  For Clarify / Skip / Out-of-scope: include the *verbatim* reply text the agent will post.
  The user is approving the wording, not just the decision.
-->

### Thread 1 — `<path>:<line>`

- **Author:** @<login>
- **Leaf comment:** <one-line paraphrase of the latest reviewer message>
- **Decision:** **Apply**
- **Planned change:** <one-line description; file + edit>
- **Test:** <test name + assertion, or "no test needed because …">
- **Reply (will post after the commit lands on origin):**

  > Applied in `<post-push-sha>`.

### Thread 2 — `<path>:<line>`

- **Author:** @<login>
- **Leaf comment:** <one-line paraphrase>
- **Decision:** **Clarify**
- **Reply (verbatim, no edits in execution):**

  > <question — one specific ask, no compound questions>

### Thread 3 — `<path>:<line>`

- **Author:** @<login>
- **Leaf comment:** <one-line paraphrase>
- **Decision:** **Skip**
- **Reply (verbatim):**

  > Going to leave this as-is — <reason in one sentence>. See `<file:line>` (and the relevant spec / decision record / conventions doc, if the repo has one).

### Thread 4 — `<path>:<line>`

- **Author:** @<login>
- **Leaf comment:** <one-line paraphrase>
- **Decision:** **Out-of-scope**
- **Issue to file:** title `"<filed title — imperative, scoped>"`, body excerpt: <one-line summary of the concern + link back to this PR>
- **Reply (will post after the issue is filed; `<ISSUE_URL>` is the placeholder):**

  > Good catch — filed as `<ISSUE_URL>` so this gets the attention it deserves outside this PR. <One-line reason it's out of scope here.>

<!--
  Continue adding numbered Thread N blocks until every actionable thread is listed.
  Group outdated threads under a separate section for brevity:
-->

### Outdated threads

- Thread 9 — `<path>:<line>` — reply: "The code at this point was rewritten in `<sha>`; resolving as outdated." → resolve
- Thread 10 — `<path>:<line>` — reply: "Removed in `<sha>` when this branch dropped X." → resolve

### Standalone reviews / PR-level comments

- Review by @<login> ("LGTM with one nit"): reply via `gh pr comment` — <verbatim reply>
- PR comment by @<login> (general): reply via `gh pr comment` — <verbatim reply>

### Code-quality tool findings

<!--
  One block per finding from <quality-tools> that is NOT already a numbered thread above.
  Findings that arrived as a bot review thread are listed as normal Threads instead.
  "Apply" findings resolve when the gate re-runs green; "Skip" needs a tool-native suppression + reason.
-->

- Finding T1 — `<tool>` `<rule-id>` (<severity>) at `<path>:<line>`: <one-line message> → **Apply** — <planned fix>
- Finding T2 — `<tool>` `<rule-id>` (<severity>) at `<path>:<line>`: <one-line message> → **Skip** — false positive; suppress via <tool's own ignore directive>, <one-line reason>

## Risk callouts

<!--
  Anything that should make the user pause before approving. Examples:
  - Cross-cutting edits (touches several modules/packages at once)
  - A reviewer comment that would require editing a protected path (specs / decision records) → re-triage as Out-of-scope
  - A thread where two reviewers gave conflicting advice — say how the plan reconciles them
  - Apply changes that touch release-sensitive files (e.g. CHANGELOG, version manifests)
  Write "none" if there are no callouts.
-->

- <callout 1>
- <callout 2>

## Ask

> Approve this triage plan, or tell me what to change.
> Use the thread numbers — e.g. "flip #3 from Apply to Clarify because we don't yet know the prod behavior", "change the reply on #5 to say X". You can also correct any detected convention above.
