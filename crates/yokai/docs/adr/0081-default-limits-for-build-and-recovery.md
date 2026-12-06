# 0081 — Build and recovery are bounded by default: 3 iterations, 3 cycles

Status: accepted. Amends [ADR-0044](0044-recovery-continue-and-saves.md), which made an omitted
`build.max_iters` unbounded and recovery cycles unlimited. Glossary in
[`CONTEXT.md`](../../CONTEXT.md) (*Budget*, *Recovery*).

## Context

With no `max_iters`, a Build kept alternating coder and judge turns for as long as a sensor stayed
red or the judge kept a blocking finding. Above it, recovery had no count either: each Diagnose
could grant another full-Budget Build, forever. A phase that could not converge spent agent turns
until a person stopped it, or until `--max-cost` / `--max-tokens` halted the run, and those
ceilings are off unless someone sets them.

## Decision

- An omitted or null `build.max_iters` is **3** (`config::DEFAULT_MAX_ITERS`).
- An omitted or null `recovery_cycles` is **3** (`config::DEFAULT_RECOVERY_CYCLES`): the Diagnose
  cycles recovery may spend on one phase in one launch. When they are spent and the phase is still
  not done, the run Halts with "recovery did not resolve <phase> after N cycle(s)".
- The word `unlimited` is the only way to remove either limit. Any other word is a settings error.
  `max_iters: 0` still means run no iterations; `recovery_cycles: 0` means no Diagnose cycle.
- `--max-iters <n>` overrides the file, including `unlimited`. The flag takes a number only.
  `recovery_cycles` has no flag.
- The wizard writes the Budget choice out: a number, or `unlimited` for ∞.

## Consequences

- With the defaults, one phase costs at most 3 Build iterations plus 3 cycles of one Diagnose and
  up to 3 more iterations each, per launch. The first Repair turn is not a cycle.
- The cycle count lives in memory. Launching again after the Halt gives the phase a new count, so a
  person decides each time whether to spend it.
- A project whose settings omit `max_iters` and relied on the unbounded loop now stops each Build
  after 3 iterations with `not-converged`. To keep the old behaviour, write `max_iters: unlimited`
  and `recovery_cycles: unlimited`.
- In the effort file, `max_iters: null` returns to the default instead of removing the limit.
- `--max-cost` / `--max-tokens` remain the brake for a whole run.
