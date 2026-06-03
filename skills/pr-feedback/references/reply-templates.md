<!--
  Reply tone guidelines for /pr-feedback Phase 5d.
  These are starting points, not mandatory text. The actual wording is reviewed
  at Gate 1 (Phase 4) with the user before any reply is posted. Keep replies
  concise, specific, and never adversarial. Address the *leaf* reviewer comment
  unless an earlier message in the thread changes the meaning — then quote the
  earlier line you're answering. Paths below are illustrative — use the real
  file:line from the repo you're working in.
-->

## Apply

Format: confirmation + commit reference. One line is plenty when the change is obvious; add a second only when a non-obvious constraint shaped the fix.

```text
Applied in `<abbrev-sha>`.
```

```text
Applied in `<abbrev-sha>` — kept the existing ordering so the override still wins in tests (`src/config/resolve.test.ts:32`).
```

```text
Applied in `<abbrev-sha>`. The test that pins the new behavior is `it("returns null when …", …)` in `src/<module>/<file>.test.ts`.
```

## Clarify

Format: one specific question. Never compound (no "and also could you…"). State what you've already considered so the reviewer doesn't have to re-explain context.

```text
Could you point me to the prior call site you were comparing against? I'm reading `src/auth/fingerprint.ts:42` and don't see the divergence you mentioned.
```

```text
Should this propagate the error or swallow it? The current code raises; if you wanted it logged-and-continued, I'd want confirmation before changing the signature on `parseManifest`.
```

```text
Two readings here — do you mean the wire shape (`src/wire/index.ts:18`) or the on-disk shape (`src/storage/snapshot.ts:55`)? They diverge intentionally and the fix is different in each.
```

## Skip

Format: courteous decline + `file:line` citation + (optional) pointer to a spec / decision record / conventions doc, if the repo has one. The reviewer's concern is heard; the rationale is grounded.

```text
Going to leave this as-is — the suggested early return would break the exhaustive switch on `kind` (`src/wire/decoder.ts:88`). The current style is the documented convention (see CONTRIBUTING).
```

```text
The duplicate looks intentional — `src/storage/snapshot.ts:55` and `:91` mirror a v1 vs v2 path, and the spec calls them out separately (`specs/snapshot-v2.md`).
```

```text
This is enforced by a recorded decision (`docs/adr/0007-...`) — moving to a singleton import would re-open it. Happy to revisit through the project's decision process if there's new context, but not in this PR.
```

## Out-of-scope

Format: acknowledge + link the filed issue + one-line reason the concern lives outside this PR. The reviewer should see the concern is tracked, not dismissed.

```text
Good catch — filed as #248 so it gets the attention it deserves outside this PR. This PR is scoped to the auth rewrite; the storage-layout reshuffle you're suggesting is a separate refactor.
```

```text
Filed as #312. This change-set is bounded by the release-workflow change and the dispatch surface; redesigning the local-fallback path belongs in its own proposal.
```

```text
Filed as #189 to track. The dependency upgrade you're suggesting needs its own compatibility audit across the runtime and CLI — out of scope here.
```

## Outdated threads (handled with a one-line reply + resolve)

```text
The code at this point was rewritten in `<sha>`; resolving as outdated.
```

```text
Removed in `<sha>` when this branch dropped the X path.
```

## General guidance

- Address the **leaf** reviewer comment unless an earlier message changes the meaning. If you're answering an earlier line, quote it once at the top of the reply.
- Use the reviewer's `@<login>` only when there are multiple reviewers in the same thread; otherwise it's noise.
- Never paste tool output, transcript dumps, or raw automated-review findings into a reply. Cite the `file:line` you reasoned from instead.
- Apply replies must reference the **post-push** commit SHA, not the local pre-push one. Phase 5c → 5d is in that order for a reason.
- Never start a reply with "Sure!", "Of course!", or other filler.
- If the reviewer's comment contains backticks, `$`, or Markdown that could trip shell escaping, post the reply via `gh api -f body=@<file>` (read from a temp file) instead of inline.
- Match the reviewer's register. A terse "good point" reviewer doesn't want a paragraph back; a careful "I have three concerns" reviewer expects the reply to address each one.
