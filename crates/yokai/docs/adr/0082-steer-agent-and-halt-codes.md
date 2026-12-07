# 0082 — A steer agent may stand at a Halt; every Halt has a code

Status: accepted. Builds on [ADR-0081](0081-default-limits-for-build-and-recovery.md)
(recovery cycles end in a Halt), [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md) (gated
phases halt by default), [ADR-0065](0065-headless-closed-pipe-stops-the-run.md) (headless exit
statuses) and [ADR-0079](0079-turn-list-and-skill-operation.md) (operations in the helper skill).

## Context

A headless run stops when it needs a person: a gated phase, a spent budget, a login, a phase that
recovery could not resolve. Yokai sends no notification. The guides tell the user to wire exit
status `2` to an alert of their own.

Some users put a coding agent in that place. The agent starts `yokai --headless`, waits, and at a
Halt uses tools yokai will never have: it asks someone on Slack, updates a ticket, reads the
feedback and fixes the cause, then starts the run again. Nothing in koi describes this use, and
two things make it unsafe today:

- **A Halt is a sentence.** `Outcome::Halt(String)` carries English text, and every Halt exits `2`.
  A caller has to match words to tell a gated phase from a red gate. Yokai does it to itself:
  `is_ceiling_halt` looks for "cost ceiling" in the message.
- **Nothing says what such an agent may do.** One that passes `--allow-gated` by itself, or edits a
  sensor until the gate is green, undoes what the run guarantees. One that starts the run again
  after every Halt undoes ADR-0081: the cycle count lives in memory "so a person decides each time
  whether to spend it".

## Decision

### The role

- A **steer agent** is a coding agent that starts a headless run and acts at its Halts. It stands
  where the person stands. It is not part of the driver: yokai does not start it, know about it or
  trust it more than any other caller.
- The steer agent **fixes causes and relays decisions**. It never changes the bar and never
  originates an approval.
- Koi ships no connector for chat or tickets. The steer agent uses the tools its own harness
  gives it.

### Halt codes

- Every Halt carries a **code**: a short, stable, lowercase identifier. The reason sentence stays,
  as detail for a person. In the code, `StepResult::Halt` and `Outcome::Halt` carry a `HaltCode`
  enum next to the reason, and yokai's own checks match on it, not on the text.
- The codes:

  | Code | The run stopped because |
  | --- | --- |
  | `gated` | the next phase is gated and the launch had no `--allow-gated` |
  | `board-action` | the board's next action is not `/junji next` |
  | `gate-review-required` | the sensors are missing or their review does not match them |
  | `assessment-required` | a phase has no tier or no reason |
  | `budget` | the `--max-cost` or `--max-tokens` ceiling is reached |
  | `stall` | a phase made no progress in two runs |
  | `contract-miss` | the card, the commit, the gate or the tree missed and recovery did not take it |
  | `not-converged` | recovery is off and Build spent its Budget |
  | `recovery-exhausted` | recovery spent `recovery_cycles` on one phase |
  | `login-required` | the agent asked for a login |
  | `refusal` | the agent refused, after the one fallback |
  | `turn-failed` | an agent turn failed or timed out |
  | `aborted` | the turn was cancelled with `session/cancel` |

- A published code never changes meaning. New codes may appear. A caller that meets a code it does
  not know treats it as "ask a person".
- The exit status does not change: every Halt still exits `2`. The code travels in the result
  record, not in the status.

### The result record

- **`yokai --json`** implies `--headless` and prints one JSON object per line on stdout. Output is
  `{"type":"text","text":"…"}`, one object per chunk of the same sanitized text as today; a chunk
  may hold part of a line or several. The last line is the result:

  ```json
  {"type":"result","outcome":"halt","code":"recovery-exhausted","phase":"P3","reason":"recovery did not resolve P3 after 3 cycle(s); read …"}
  ```

  `outcome` is `complete`, `advanced` or `halt`. `code` and `reason` are present only on a halt;
  `phase` whenever one was in play.
- A run that could not start (preflight, missing preparation) prints no record and exits with a
  status other than `0` and `2`, as today. No record means no phase ran.
- Stderr is unchanged in both modes: the `⚠ halt —` line still closes a halted run.
- Without `--json`, stdout is what it is today. `yokai turn` ignores the flag.

### What the steer agent may do, by code

| Code | May | May not |
| --- | --- | --- |
| `gated` | Ask a person. Start again with `--allow-gated` after that person's yes for that phase | Approve it itself; reuse a yes for another phase |
| `recovery-exhausted`, `stall`, `contract-miss`, `not-converged` | Read `FEEDBACK.md` and `saves/`, fix the cause in code or plan, commit, start again once | Start again with nothing changed |
| `budget` | Report what was spent and ask | Raise or remove the user's ceiling |
| `login-required`, `refusal`, `turn-failed` | Tell a person. Start again once after `turn-failed` | Loop |
| `gate-review-required`, `assessment-required`, `board-action` | Tell a person what is missing | Write the review, the tier or the board action |
| `aborted` | Nothing. Someone stopped the run on purpose | Start again unasked |
| any other | Ask a person | Act |

Rules that hold for every code:

- **Never touch the bar.** No edit under `.koi/sensors/`, to the gate review, to a card's status,
  or to `recovery`, `recovery_cycles` and `build.max_iters`.
- **One fix per phase.** After the steer agent's one fix and relaunch, a second Halt on the same
  phase goes to a person. A steer agent that lost its memory of the run counts the fix as spent.
- **Leave a clean tree.** The steer agent commits its fix before starting the run again.
- **The end of the board is a person's.** The steer agent reports and never runs `/junji consolidate`.

### How the steer agent learns this

- **`/yokai steer`** is an operation of the helper skill. Its policy is
  `skills/yokai/references/steer.md`, bundled in the binary and printed by
  `yokai guidance steer` (ADR-0079's shape). It holds the loop (start in the background with
  `--json`, wait for the exit, read the result, act by the table, start again) and the rules above.
- A ceiling is optional. The policy passes `--max-cost` or `--max-tokens` only when the user gave
  a number, and does not ask for one. The default limits of ADR-0081 and the one-fix rule bound
  the run without it.

## Why

- A code is the smallest thing that makes the use safe. With it, the table above is a lookup. With
  a sentence, every steer agent invents its own reading of the text, and a reworded message changes
  what an agent does.
- The code is a word, not an exit status. Statuses are few and taken (`1`, `2`, `141`), and scripts
  already read `2` as "a Halt".
- The authority table lives in an ADR and one policy file because it is the part that protects the
  product. A guide that only showed the loop would teach the unsafe version.
- The one-fix rule keeps ADR-0081's promise one level up. Without it, the steer agent is the
  unbounded loop that ADR removed.
- A skill operation, not a new binary or a daemon: the steer agent is the user's agent, and the
  driver stays a supervisor that exits.

## Consequences

- Yokai cannot enforce the table. A steer agent is a caller with a shell. The rules bind through
  the policy text, the same way the junji method binds an agent. What yokai does enforce stays where it
  was: the gate, the contract on disk, the gated default.
- Every Halt site in `supervisor.rs` picks a code, and a test lists the codes so that adding one is
  a visible change. The cockpit keeps showing the reason.
- `troubleshooting` in the site can be keyed by code. The guide for unattended runs gains a third
  way to run, next to `/junji goal` and bare `--headless`.
- A run under a steer agent can spend more than one launch would: one extra launch per phase at
  most. A ceiling, when the user set one, counts each launch from zero.
- The glossary gains **Steer agent** and **Halt code**. The entry says how the steer agent differs
  from a *guide*: a guide steers the coder inside Build; the steer agent acts only at a Halt,
  between launches, and sends nothing to a running turn.
- A test checks that the steer policy names every code, so a new code cannot ship without a row.
