# 0049 — Model tiers

Amended by [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md): Tier bands may inherit configured defaults; explicit empty bands fail. Per-phase effort overrides precede optional legacy heading tags. Junji no longer requires tier annotations.

Amended by [0050](0050-token-savings.md): token savings pins the selected candidate
per reusable conversation and maps Plan/Fix to coder, Diagnose to judge, and Repair to seal.

Status: accepted — amends [0007](0007-init-config-wizard-and-begin-reconnaissance.md),
[0038](0038-multi-agent-role-profiles.md), [0040](0040-worklog-act-status.md),
[0047](0047-per-phase-build-strategy.md). Method pairing: junji ADR-0009.

`.koi/run/config.yml` `tiers:` holds four ordered **candidate** lists (`low`,
`medium`, `high`, `ultra`). A candidate is `(agent, model, effort, speed)`.
Model, effort, and speed may be omitted (that agent's defaults). Speed is an
opaque per-candidate session option. These lists replace top-level
`agent` / `model` / `effort` as the inheritance root. `koi init` requires at
least one candidate on every band. A config with no `tiers:` block Halts —
re-run `koi init`. `tiers.retry_after_secs` omits to 3600.

`roles.<slot>.tier` may lift or drop one turn kind to a different band. Plan,
coder, judge, seal: omit ⇒ the phase tag. Repair, Fix, Diagnose (triage): omit
⇒ ultra. Swarm adds no slot: split walks plan's band; workers and merge walk
coder's.

Yokai walks the resolved list at the **start of every turn**. Session-open
failure for **unreachable**, **limited**, or **unstable** records a skip row on
`ledger.jsonl` and tries the next candidate for that same turn. Mid-turn death
stays interrupt / reattach. The next turn starts at the preferred again,
honoring cooldown skips. All candidates skipped → Halt. Missing effort/speed is
a notice (ADR-0033), not a skip. Red gate / not-converged is the work failing,
not a skip.

Skip rows are a second ledger kind. Phase rows stay one-per-phase. Cost totals
and the TUI run list ignore skip rows.

`yokai --agent` / `--model` / `--effort` pin this launch and skip the walk.
`koi init --yes` stamps that one candidate onto all four bands.
Interactive `koi init` restamps Low from the Agent step when that band is
untouched, then copies each previous list into the next untouched band
(Low→Medium→High→Ultra) on Agent change and on every step move. Operator
edits (membership, order, effort/speed, custom model) freeze that band.
Reconfigure with four non-empty `tiers:` lists starts every band frozen so
Agent does not flatten a real config.
Interactive `/junji next` does not switch Agent/Model.

## Why

A single run-level model cannot cheap-scaffold and long-horizon engineering in
one backlog. Role-level agent/model/effort (ADR-0038) mixed providers per turn
kind but not per phase difficulty, and had no fallback when a model was
rate-limited. Ordered candidates plus a refine-written band keep the method
dumb (a tag) and the driver responsible for the walk.
