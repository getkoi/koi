# 0007 — `koi init` is a config wizard; `begin` gains reconnaissance; per-project config in `.koi/run/`

Status: accepted — adds the driver's per-project config surface; depends on
[0006](0006-tengu-self-correction-harness.md) for the tengu tuning surface.
Amended by [0049](0049-model-tiers.md): `tiers:` candidate lists replace
top-level `agent` / `model` / `effort` as the inheritance root.

## Decision

Redraw the line between `koi init` (CLI) and `/junji begin` (skill), and give the driver a per-project
config surface.

- **`koi init` is an interactive config wizard.** It writes the driver's per-project config —
  `.koi/run/config.yml` (`agent`, `model`, `effort`, `permission`) and optional
  `.koi/run/tengu.yml` (`max_iters`, `judge`, `judge_model`, `guides`) — plus the existing
  `CONTEXT.md` stub pointing at `/junji begin`. It does **not** lay the markdown skeleton.
- **`begin` gains a reconnaissance pass.** After scaffolding (still sourced from the skill's `references/`),
  it reads the repo and fills the *observable* `CONTEXT.md` sections — orientation, file map, detected
  toolchain, detected deliverable-spec convention. The framework invariant is **"`begin` gathers facts but
  makes no decisions"**: observable facts are not load-bearing decisions, which remain `plan`'s.
- **Config is driver-owned**, lives in the working folder beside `ledger.jsonl`/`sessions.jsonl`, is read by
  yokai/`koi doctor`, never by the skill, and is swept away by `consolidate`. Precedence is
  **flag > `config.yml` > built-in default**.
- **`effort`** maps to the ACP `ThoughtLevel` session-config option — opaque and agent-supplied, handled
  exactly like `model` (no driver-side list; halt pre-turn if the agent doesn't offer the value).
- **`--once`, `--headless`, `--guarded` stay launch flags, never config.** The wizard teaches them but
  persists none.
- The wizard is a **ratatui step strip** ([0030](0030-init-ratatui-stepper.md)): non-interactive-safe via
  `--yes` / explicit flags, and **no TTY ⇒ write defaults**. The live run TUI remains yokai's cockpit.

## Context

Setup and `begin` both "just laid files," so they were near-redundant — init could stand in for `begin`.
Separately, the driver's `agent`/`model`/`permission` choices were **CLI-only**: re-specified every run,
never captured per project, and there was no reasoning-effort knob at all despite ACP exposing `ThoughtLevel`
alongside `Model`.

## Why

- **Differentiate by value, not by moving templates.** `begin` earns its place with reconnaissance (facts a
  fresh `plan` window would otherwise re-derive); `koi init` earns its place by owning the config surface.
  Neither has to absorb the other, and both entry points still stand alone.
- **Keep init out of the markdown skeleton.** That preserves the ownership line (skill owns the markdown
  working docs; driver owns `config.yml` + `tengu.yml` + `ledger.jsonl`) and avoids baking a template
  snapshot into the binary that drifts from the skill's `references/`. It also keeps the existing dispatch
  signal intact — `CONTEXT.md` present without `BACKLOG.md` still means "run `begin`."
- **The reconnaissance reframe stays inside the framework's grain.** Facts ≠ decisions, so "stages don't
  collapse" survives: `plan` still owns the approach, the verification bar, the locked decisions, and scope.
- **`effort` mirrors the model design** ([0003](0003-native-acp-connector-only.md)): opaque,
  agent-supplied, no driver-side enumeration, halt pre-turn if unoffered.
- **Per-run flags are excluded from config because they are per-invocation/per-environment/per-authorization.**
  A stored `allow_gated: true` in committed config would travel to every clone/teammate/CI run and
  **silently turn `[gated]` decorative**, auto-running phases the plan author flagged irreversible — directly
  reversing [0004](0004-autonomous-by-default.md)'s invariant.

## Considered options

- **`init` lays the full skeleton (templates baked via `include_str!`)** — rejected: duplicates the skill's
  templates into the binary (drift), has the driver writing skill-owned markdown, and breaks the
  stub-without-backlog dispatch signal.
- **`begin` starts planning (merge `begin` into `plan`)** — rejected: collapses "stages don't collapse,"
  the property that lets a fresh window rebuild itself from disk.
- **`--once`/`--headless`/`--guarded` in config + the wizard** — rejected: per-run/per-environment, not
  per-project; committed gated override is a safety footgun. The wizard surfaces them as guidance only.
- **Expose tengu's full option surface in config** — rejected: sensor authority (always computational,
  authoritative) and judge authority (always advisory) are yokai's contract from [0006], not user knobs.
  `tengu.yml` exposes only the safe tuning subset.

## Consequences

- **CLI:** `koi init` flags (`--yes`, `--agent`, `--model`, `--effort`, `--permission`). Interactive
  chrome is a ratatui step strip ([0030](0030-init-ratatui-stepper.md)).
- **Connector:** the single-category `model_config` helper generalizes so the same opaque pass-through path
  also sets `ThoughtLevel` from `effort` (report the running value like `model`; halt pre-turn if unoffered).
  `TurnRequest` gains `effort: Option<String>` beside `model`.
- **Config loading:** `RunConfig` gains a loader that merges flag > `config.yml` > default; `koi doctor`
  reads `agent` from config and reports config presence/validity as a new check.
- **`koi init` safety:** never overwrites skill-owned markdown. On a fresh/stub folder it runs the wizard and
  writes config; on a **live** project (`BACKLOG.md` present) it offers a **reconfigure** pass that rewrites
  *only* `config.yml`/`tengu.yml` (current values pre-filled), never the skeleton.
- **Skill:** `SKILL.md`'s `begin` verb is rewritten (scaffold + reconnaissance; invariant restated) and the
  Rules line "`begin` scaffolds (decides nothing)" updated. Dispatch, `METHOD.md`, and the templates are
  unchanged.
- **`consolidate`** enumerates `config.yml`/`tengu.yml` among the files it removes.
