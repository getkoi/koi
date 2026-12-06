# 0044 — Recovery is on by default: repair plus a diagnose → fix → re-enter cycle, with saves

Status: accepted — amends [0010](0010-recovery-last-look-before-halt.md). The omitted Budget is
now 3, not unbounded, and recovery stops after 3 cycles per phase
([0081](0081-default-limits-for-build-and-recovery.md)). Glossary in
[`CONTEXT.md`](../../CONTEXT.md) (*Recovery*, *Save*, *Budget*).

`config.yml` `recovery:` is a boolean (default true). When on, yokai intercepts contract and
Build misses: one **repair** turn if the miss is green-gate bookkeeping, otherwise a **Diagnose**
turn (read-only), an optional **Fix** turn (run files only), then supervisor re-entry (repair
transcription or a full-Budget Build grant). Each episode is a **save** under `.koi/run/saves/`;
`RECOVERY.md` is the index. Cycles and saves are unlimited; `--max-cost` / `--max-tokens` (if set),
user abort, and `--guarded` still Halt. Diagnose cannot Halt — an unreadable decision grants Build.
`recovery: false` is fail-fast: no repair, no cycle.

The nested 0010 knobs (`repair`, `triage`, `max_grants`, `recovery.model`) are gone. Legacy mappings
still parse (all-off → false, anything else → true). Build **Budget** (`max_iters`) may be omitted
(unbounded); `0` still means zero iterations. The judge stays a boolean, not a second budget.

0010 rejected unbounded triage because an unattended loop can drain the account. That brake is the
optional cost ceiling, not a count cap. Recovery still never declares done — only the gate does.
