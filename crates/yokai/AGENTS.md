# AGENTS.md — yokai, and what junji, yokai and koi each own

Invariants for work on yokai's preparation, settings, gate review and phase assessments, and on the
boundary between the junji skill, the yokai driver and the `koi` CLI. The repository-wide
orientation is the root [AGENTS.md](../../AGENTS.md).

## Ownership

- Follow framework ADR-0007/0008/0009/0010/0012 and driver ADR-0053/0054/0055/0056/0062. A reviewed phase mapping is tier and reason only. Every Build phase is one coder and one judge. `koi` installs and diagnoses (skills, binaries, PATH)
  and moves board cards; it never prepares a project or writes Yokai settings — project preparation stays
  `yokai setup` (ADR-0015). Never require Yokai settings from Junji verbs. The repository-file handoff must work without installed skill files.
- Durable settings are `.koi/yokai.yml`; `.koi/run/yokai.yml` stores effort differences and legacy Markdown-run assessments. Merge
  nested mappings field by field, replace lists, and preserve unedited YAML fields in wizard saves.
- Headless startup and sandbox re-entry never onboard or write defaults. Distinguish missing,
  malformed and unreadable files. Migration must retain recoverable originals and expose conflicts.
- Yokai proposes and reviews its executable gate before phase execution. A failing check is not a
  missing gate: keep it intact. Changed bars/scripts require review; never silently refresh fingerprints.
- Use the shared Yokai helper policies bundled in the executable. Sensors must identify real source
  commands and coverage. Report missing checks separately; review commands, smoke temporary copies
  in the selected environment, then approve saving. Existing sensors can be reviewed directly without
  agent generation; missing metadata does not imply missing scripts. Reviewed removals need reasons.
- Keep compact `gate_review` metadata in durable settings, not a separate receipt. Migrate only exact
  matching legacy receipts. Human-approved assessments use yokai.model-tier and yokai.reason on JSON cards or tier/reason under phases in legacy effort YAML,
  never plan Markdown. Complete skill-written mappings are authoritative: do not require assessment
  fingerprints, duplicate CLI approval or automatic stale-scope checks. Headless stops for missing or
  incomplete mappings. Reconsider choices through the helper or preparation menu when scope warrants it.
- TUI phase labels and rail decisions must apply the same resolved YAML overrides as execution;
  JSON cards supply the live tier directly when BOARD.json exists.
- Backlog progress edits preserve user content and optional legacy tags. New execution overrides
  belong on JSON board cards or in legacy effort configuration. Setup and plan import do not authorize human-gated actions.
- Keep method templates, public guides in `site/`, diagnostics and installers in agreement.

## Preparation wizard

- Bare `yokai`, `yokai setup`, and the cockpit Setup control share interactive preparation (ADR-0059).
  Every preparation visit ends at a timeline summary with explicit Start run (ADR-0061); already
  prepared bare launches still execute directly. Configuration first asks One model or Use tiers.
  Explicit setup waits for Start run or Save and exit and can save runtime settings before a method plan.
  Do not restore public `configure`, `sensors` or
  `assess` subcommands. Keep `doctor`, `migrate`, `guidance`, `turn` (one agent turn outside a run,
  ADR-0076: a write role, no project needed, no run file touched; `--wait-for`, ADR-0078; `--list`, ADR-0079) and helper skill operations.
  The helper's `setup` operation (ADR-0083) makes the wizard's choices in chat and writes the same files; it adds no command and no flag.
- Use one active preparation step with automatic generation/checks and contextual confirmation buttons.
  Approve and test authorizes smoke plus whole-gate saving only if every check passes; failures need review.
  Keep one read-only proposal retry, cancellable streamed jobs and advanced controls under Details.
  Reuse in-session smoke only for unchanged product/gate/environment inputs. Save approved checkpoints only.
  Queue cockpit preparation until the phase boundary.
- Share version-2 environment-bound gate metadata with the helper; never duplicate approved skill
  review. Environment changes require re-smoke, not regeneration. Rebuild invalidates smoke approval
  before changing an image. Keep temporary jobs out of method state and execution ledgers.

## Turn prompts

Every prompt yokai sends an agent is a file in [`prompts/`](prompts/), filled by
`src/build/prompts.rs`, `src/recovery/prompts.rs` and `src/preparation/prompts.rs` (ADR-0080). The
tests in those modules, and mocks in `src/acts.rs`, `src/supervisor.rs` and `src/build/mod.rs`,
match on phrases of the prompt text: change the wording and those phrases together.
`prompts/shared/` holds text several prompts include; `prompts/propose-*.md` open with the proposal
half of a policy file in `skills/yokai/references/` (everything before its `## Review and approval`
heading).
