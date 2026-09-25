# Yokai owns onboarding and a reviewed executable gate

Status: accepted; supersedes ADR-0015 and ADR-0032. Amends ADR-0004, ADR-0027, ADR-0030, ADR-0047 and ADR-0049.

Preparation and receipt details below are amended by [0054](0054-skill-backed-preparation.md).
The separate Koi CLI made standalone Junji users configure a runtime they did not need. Yokai now
owns `configure`, `doctor` and `migrate`, with interactive missing-setup guidance on bare startup.
Its supervisor still consumes a prepared Junji project. No raw-goal intake or skill lookup is added.

The [framework contract](../../../../docs/adr/0007-independent-junji-and-yokai-setup.md) defines durable
and effort configuration, migration and the reviewed gate. Onboarding uses a read-only connector turn
for a JSON script proposal, shows exact contents for review, validates syntax and records a durable
receipt. Readiness includes checking that receipt; execution rechecks it before accepting gate results.
Readiness executes in the selected host or sandbox environment; an internal readiness-only launch
returns to the host before the start offer. Failing valid checks remain intact. The wizard edits only changed controls in the original YAML value,
so reconfiguration preserves timeouts, guides, tier cooldowns and sandbox fields it does not display.

Ordinary backlog headings stay ordinary. Per-phase runtime overrides live under `phases.PN` in effort
settings and take precedence over legacy strategy/tier tags. Recovery uses the same resolved phase tier.
Bare startup halts at human gates; explicit `--allow-gated` permits them for one invocation, subject to
standing directives. Noninteractive startup and sandbox re-entry are fail-fast and never onboard.

Keeping a compatibility binary or auto-migrating unattended would obscure ownership and make merely
running Yokai change setup. Both alternatives are rejected. Source licensing and private distribution
are unchanged by this implementation.

Interactive preparation now uses the single TUI surface in [ADR-0056](0056-tui-preparation-wizard.md).
