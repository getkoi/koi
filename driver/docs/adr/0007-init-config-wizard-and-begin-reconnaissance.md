# 0007 — `init` becomes a config wizard; `begin` gains reconnaissance; per-project config in `.junji/`

Status: accepted (revises the `init`/`begin` split from [0004](0004-autonomous-by-default.md);
adds the driver's per-project config surface; depends on [0006](0006-anubis-self-correction-harness.md)
for the `flow` concept)

## Decision

Redraw the line between `junji init` (CLI) and `/junji begin` (skill), and give the driver a per-project
config surface.

- **`init` becomes an interactive config wizard.** It writes the driver's per-project config —
  `.junji/config.yml` (`agent`, `model`, `effort`, `flow`, `permission`) and, only when `flow: anubis`,
  `.junji/anubis.yml` (`max_iters`, `judge`, `judge_model`, `guides`) — plus the existing `CONTEXT.md` stub
  pointing at `/junji begin`. It does **not** lay the markdown skeleton.
- **`begin` gains a reconnaissance pass.** After scaffolding (still sourced from the skill's `references/`),
  it reads the repo and fills the *observable* `CONTEXT.md` sections — orientation, file map, detected
  toolchain, detected deliverable-spec convention. The framework invariant is restated from "`begin` decides
  nothing" to **"`begin` gathers facts but makes no decisions"**: observable facts are not load-bearing
  decisions, which remain `plan`'s.
- **Config is driver-owned**, lives in the working folder beside `gate.sh`/`ledger.jsonl`, is read by
  `run`/`doctor`, never by the skill, and is swept away by `consolidate`. Precedence is
  **flag > `config.yml` > built-in default**.
- **`effort`** maps to the ACP `ThoughtLevel` session-config option — opaque and agent-supplied, handled
  exactly like `model` (no driver-side list; halt pre-turn if the agent doesn't offer the value).
- **`flow` (`single-turn` | `anubis`)** replaces the boolean `--anubis` with `--flow single-turn|anubis`.
  The wizard defaults `flow: anubis`; the binary's **no-config fallback stays `single-turn`**.
- **`--once`, `--headless`, `--allow-gated` stay launch flags, never config.** The wizard teaches them but
  persists none.
- The wizard is built with a **prompt crate (`inquire`)** plus a styled banner, not ratatui (reserved for
  the cockpit). It is non-interactive-safe: `--yes` / explicit flags, and **no TTY ⇒ write defaults**.

## Context

`init` (a thin `CONTEXT.md`-stub scaffolder, [0004]/the `init` CLI) and `begin` (the skeleton scaffolder)
both "just laid files," so they were near-redundant — `init` could stand in for `begin`. Separately, the
driver's `agent`/`model`/`flow`/`permission` choices were **CLI-only**: re-specified every run, never
captured per project, and there was no reasoning-effort knob at all despite ACP exposing `ThoughtLevel`
alongside `Model`.

## Why

- **Differentiate by value, not by moving templates.** `begin` earns its place with reconnaissance (facts a
  fresh `plan` window would otherwise re-derive); `init` earns its place by owning the config surface.
  Neither has to absorb the other, and both entry points still stand alone.
- **Keep `init` out of the markdown skeleton.** That preserves the ownership line (skill owns the markdown
  working docs; driver owns `config.yml` + `anubis.yml` + `ledger.jsonl` + `gate.sh`) and avoids baking a
  template snapshot into the binary that drifts from the skill's `references/`. It also keeps the existing
  dispatch signal intact — `CONTEXT.md` present without `WORKLOG.md` still means "run `begin`."
- **The reconnaissance reframe stays inside the framework's grain.** Facts ≠ decisions, so "stages don't
  collapse" survives: `plan` still owns the approach, the verification bar, the locked decisions, and scope.
- **`effort` mirrors the model design** ([0003](0003-remove-acpx-single-native-connector.md)): opaque,
  agent-supplied, no driver-side enumeration, halt pre-turn if unoffered.
- **Per-run flags are excluded from config because they are per-invocation/per-environment/per-authorization.**
  `--allow-gated` especially: it lives in committed `.junji/`, so a stored `allow_gated: true` would travel
  to every clone/teammate/CI run and **silently turn 🔒 decorative**, auto-running phases the plan author
  flagged irreversible — directly reversing [0004](0004-autonomous-by-default.md)'s invariant.

## Considered options

- **`init` lays the full skeleton (templates baked via `include_str!`)** — rejected: duplicates the skill's
  templates into the binary (drift), has the driver writing skill-owned markdown, and breaks the
  stub-without-worklog dispatch signal.
- **`begin` starts planning (merge `begin` into `plan`)** — rejected: collapses "stages don't collapse,"
  the property that lets a fresh window rebuild itself from disk.
- **Flip the binary's default `flow` to `anubis` too** — rejected: reverses [0006]'s "default flow
  unchanged." Instead the *wizard* defaults `anubis` (so new projects get it) while the *no-config* fallback
  stays `single-turn`.
- **`--once`/`--headless`/`--allow-gated` in config + the wizard** — rejected: per-run/per-environment, not
  per-project; committed `allow_gated` is a safety footgun. The wizard surfaces them as guidance only.
- **A hand-rolled ratatui wizard** — rejected: ratatui has no text-input/select widget, so a linear Q&A form
  is ~300–500 lines vs. ~50 with a prompt crate. ratatui stays for the live cockpit.
- **Expose anubis's full option surface in config** — rejected: `sensor` (always `gate.sh`, authoritative)
  and judge-authority (always advisory) are junji's contract from [0006], not user knobs. `anubis.yml`
  exposes only the safe tuning subset.

## Consequences

- **CLI:** `--anubis` → `--flow single-turn|anubis`; `--anubis-max-iters` stays (overrides `anubis.yml`).
  New `init` flags (`--yes`, `--agent`, `--model`, `--effort`, `--flow`, `--permission`). New `inquire`
  dependency for the driver.
- **Connector:** the single-category `model_config` helper generalizes so the same opaque pass-through path
  also sets `ThoughtLevel` from `effort` (report the running value like `model`; halt pre-turn if unoffered).
  `TurnRequest` gains `effort: Option<String>` beside `model`.
- **Config loading:** `RunConfig` gains a loader that merges flag > `config.yml` > default; `doctor` reads
  `agent` from config and reports config presence/validity as a new check.
- **`init` safety:** never overwrites skill-owned markdown. On a fresh/stub folder it runs the wizard and
  writes config; on a **live** project (`WORKLOG.md` present) it offers a **reconfigure** pass that rewrites
  *only* `config.yml`/`anubis.yml` (current values pre-filled), never the skeleton.
- **Skill:** `SKILL.md`'s `begin` verb is rewritten (scaffold + reconnaissance; invariant restated) and the
  Rules line "`begin` scaffolds (decides nothing)" updated. Dispatch, `HOW-WE-WORK.md`, and the templates are
  unchanged. `GUIDE.md`/`guide.html` get a refresh.
- **Docs:** `README.md`/`USAGE.md` document the wizard, the config files, `--flow`, and `effort`. The glossary
  (`CONTEXT.md`) gained **Effort**, **Flow**, and **Config file** during the grilling that produced this ADR.
- **`consolidate`** enumerates `config.yml`/`anubis.yml` among the files it removes.
