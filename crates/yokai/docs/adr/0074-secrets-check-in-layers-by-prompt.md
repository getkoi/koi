# 0074 — Secrets check in layers, by prompt

Status: accepted. Builds on [ADR-0066](0066-autonomous-permission-and-non-retention.md) (Tori
retains nothing and filters nothing) and on the recovery cycle of ADR-0044.

## Context

koi does not filter secrets: Tori relays what the developer's own agent and sensors produce, as is,
and masking was removed because it was best effort and promised more than it delivered (ADR-0066).
The agent still writes code and Seal still commits it, unattended. A credential pasted into a file
would land in the phase's commit unless someone looks. koi wants the agents to look, without
claiming a guarantee it cannot give and without growing its own detection code.

## Decision

The turn prompts remind the agents to keep credentials out of the commit at four layers of every
phase:

1. **Coder** (and the Fix and Repair turns, which also write): refer to a secret by its variable
   name, never write its value into a file, commit message or summary, and before ending the turn
   check its own changes — tracked changes against `HEAD` plus the new files it created.
2. **Judge**: a credential on a line the diff adds, or in a new file, is a `blocking` finding with
   file, line and kind, never the value. Blocking findings already veto convergence, so Build runs
   again. The judge is read-only and only reads; it runs no scanner.
3. **Seal**, before marking anything done, checks only the staged changes. A file that should not be
   versioned (`.env`, a key file, a credentials dump) is unstaged and added to `.gitignore`, and the
   commit goes ahead. A value pasted into deliverable code holds the commit: Seal commits nothing,
   leaves the phase not done, unstages, and appends a `## Seal: possible secret` section (rule or
   kind, file, line — never the value) to `FEEDBACK.md`. Seal never edits the implementation. Its
   prompt now receives the `FEEDBACK.md` path.
4. **Recovery lock**: Repair (which now also receives the `FEEDBACK.md` path) commits nothing over a
   recorded finding; Diagnose names `grant_build` with a guide to remove the value, never `repair`
   or `fix`. No secret value goes into a diagnosis, guide or save.

When `gitleaks` is on `PATH`, the turns that run commands use it in redact mode on exactly those
changes (`git --pre-commit`, `git --pre-commit --staged`, and `dir` on only the new untracked
files); otherwise they read the diff. Scope is always the current phase's changes: never the whole
tree, never the history. Only credentials count, not a code or vulnerability review.

A held Seal needs no new supervisor path: the card did not advance, so the contract's stall guard
retries Seal once, then recovery's Diagnose reads `FEEDBACK.md` and grants Build
(`supervisor::tests::seal_holding_a_possible_secret_goes_back_to_build`). The run stops only at
recovery's existing limits (cost or token ceiling, abort, `--guarded`, or recovery off).

## Considered options

- **A built-in scanner sensor in yokai** — rejected: yokai would own token patterns and a scanner
  dependency, with the false positives and misses that come with them, and the gate would imply a
  guarantee. A scanner the repository already configures can be proposed as an ordinary sensor by
  `/yokai sensors`.
- **A dedicated security agent turn** — rejected: one more turn, model and cost per phase for a job
  the coder, judge and Seal can do inside turns they already run.
- **Masking in Tori** — built and removed (ADR-0066): best effort, it hid some values from the
  terminal while the file and the commit kept them, and it promised more than it delivered.
- **Scanning the repository history** — rejected: out of the phase's scope, slow on large
  repositories, and its findings are not the phase's to fix. Scanning history before publishing a
  repository is the developer's responsibility.

## Consequences

- The check is influence on an agent, not a guarantee. The site's security page says so; the
  deterministic guarantee is a secret scanner in the developer's gate and CI and the Git host's
  secret scanning and push protection.
- `FEEDBACK.md` gains a second writer outside the Build loop: a Seal that holds its commit. Yokai
  still deletes the file when Build converges, so it is never committed.
- A held Seal costs one extra Seal turn (the stall guard's retry) before recovery grants Build.
- `/yokai sensors` suggests a repository's existing secret scanner, scoped to the phase's changes,
  and only recommends one otherwise. The junji METHOD's commit step carries the same staged check
  for manual runs.
- The prompt unit tests (`build/prompts.rs`, `recovery/prompts.rs`) pin each layer's rule. Do not
  add token patterns or a history scan to koi without a new ADR.
