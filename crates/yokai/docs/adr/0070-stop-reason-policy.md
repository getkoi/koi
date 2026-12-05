# 0070 — Yokai's stop-reason policy: continue partial turns, halt on login and refusal

Status: accepted. Builds on [ADR-0068](0068-acp-v1-correctness-graceful-cancel-and-close-policy.md)
(Tori reports the stop reason and a typed error kind and leaves the policy to yokai). Keeps the
tier walk of [ADR-0049](0049-model-tiers.md) and the token-savings lanes of
[ADR-0050](0050-token-savings.md) / [ADR-0051](0051-two-session-savings-and-context-display.md).

## Decision

yokai decides what each way a turn can end means for the run. Tori's `StopReason::is_error`
stays as ADR-0068 left it (only `cancelled` is an error); yokai marks the turns it treats as
failures itself. The policy lives in `crates/yokai/src/turn_policy.rs`.

| How the turn ended | What yokai does |
| --- | --- |
| `end_turn` | Unchanged: the turn is done, its output is used. |
| `max_tokens`, `max_turn_requests` | The agent stopped partway. yokai sends a short "continue where you stopped" prompt **in the same session**, through the same connector (so a token-savings lane keeps its session), at most **2** times (`MAX_CONTINUATIONS`). Usage merges: one session's cumulative values win, separate sessions add up. Still partial after the bound ⇒ the turn fails with the reason ("stopped at max_tokens after 2 continuations"), which is the normal failure path (stop/resume, recovery, or the iteration's repair budget). |
| `refusal` | Not a code failure. The tier walk tries the next candidate in the band once, in a fresh session, without recording a skip or cooldown. A second refusal, or no other candidate, halts the run with the reason. No sensors run and no repair is spent. |
| `cancelled` | yokai asked for it (an abort, ADR-0071). It follows the abort path: the run parks, the session is kept for `[r]`. The ledger records it as `cancelled`, never as an agent failure. |
| Login error (`AuthRequired`) | The run halts at once with the agent's login methods and how to log in with its own CLI. No retry, no walk — not even to another agent — and no cooldown. Checked before the "the session opened, so the turn died mid-way" branch. |
| Startup errors (agent not found, start failed, exited during startup, unsupported protocol, timeout) | A typed skip in the tier walk: timeouts are *unstable*, the others *unreachable*; the skip notice names the cause. doctor and preflight give each kind its own advice. |

A halt from this table is a typed `RunStop` error raised right after the turn is recorded; the
supervisor turns it into a halt (login, refusal) or the abort park (cancelled). Build turns
check it before sensors, so nothing runs after a login error, refusal or abort.

**Context exhaustion vs `max_tokens`.** A context-window error (`is_error`, "prompt is too
long") still belongs to session_reuse: a lane replaces its session once with a summary. A clean
`max_tokens` stop belongs to continuation. They compose: a continuation that fails with context
exhaustion goes through the lane's replacement like any other turn.

`sessions.jsonl` gains two optional fields, `stop_reason` (the agent's reason, or `cancelled`)
and `title` (the agent's session title, sanitized). Old lines without them still parse; new
lines omit them when unknown.

## Why

- Treating a partial stop as a finished turn hands the sensors half a change and burns a repair
  on work the agent would have finished if asked. Asking it to continue costs one short prompt.
- A refusal is about the request, not the code. Repairing or re-running sensors against it wastes
  the budget and hides the reason; one fresh attempt with another candidate covers a
  model-specific refusal, and a second refusal is a clear, actionable stop.
- A login problem is configuration. Walking to another agent would quietly change the model the
  operator chose and record cooldowns that hide the cause. Unattended runs need a clear stop.

## Considered options

- **Make Tori mark `max_tokens` / `refusal` as errors** — rejected: the meaning is policy, and
  Tori stays agent-neutral and policy-free (ADR-0068).
- **Unbounded continuation** — rejected: an agent that keeps hitting the limit would loop.
- **Walk to another agent on a login error** — rejected (see Why).
- **Skip and cool down a refusing candidate** — rejected: a refusal says nothing about the
  model's availability; a cooldown would affect later, unrelated phases.

## Consequences

- A partial stop can add up to two short turns to a phase.
- A halt on refusal or login is resumable: fix the cause, re-run yokai, and it picks up the phase.
- Preparation proposals use the same check: a login error, refusal or cancel is not retried.
