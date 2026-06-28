# Phase 06 — Docs in lockstep

Status: ✅ done (2026-06-28)

> A phase plan is a **contract**, not prose. Write it in step 3 of `next`, before touching code. Fill
> **Outcome** in step 6, on completion.

## Outcome

Brought the human-facing prose into lockstep with shipped recovery, which a pre-flight grep confirmed was
documented in **zero** of the four targets. **Pure markdown — no Rust touched**, so the gate stayed green and
**byte-unchanged** (75 junji tests · anubis 24 · acp-connector 11; no fmt reflow this time). All five deltas
landed, each quoting the shipped surface (flag help, config defaults, halt strings) rather than paraphrasing:

- **`skills/junji/SKILL.md`** — the driver-owned-files note now lists `RECOVERY.md` (append-only) + `FEEDBACK.md`
  (the anubis artifact triage reads); a one-line **recovery pointer** sits beside the anubis pointer in the
  Autonomous-driver section, deferring detail to the reference. (`description: >-` frontmatter left untouched.)
- **`skills/junji/references/autonomous-driver.md`** (the mechanism home) — a new **"Optional: recovery"**
  section (both modes, the `recovery:` YAML, the conservative framing). The safety envelope was *corrected*,
  not just extended: the "broken contract" bullet now states the green-gate-no-commit case is repaired first
  (with the `recovery.repair: false` escape), and the budget guard became the real `--max-cost`/`--max-tokens`
  pre-turn halt — quoting `cost ceiling reached …`, `triage halted <phase>: <diagnosis>`, and `triage could
  not resolve <phase> after N grant(s) …`.
- **`driver/README.md`** — a `recovery:` clause in the **Config** bullet (+ the ceiling flags among the
  per-run choices), a **"Recovery (a last look before halt)"** section after "The anubis flow", and a `[x]`
  status line for ADR-0010.
- **`driver/docs/USAGE.md`** — `RECOVERY.md` added to the `.junji/` tree, the `init` `.gitignore` write
  documented, a **"Recovery"** subsection + a **"Cost ceiling"** subsection with `junji run --max-cost`
  examples, and three troubleshooting rows (the commit-miss row rewritten to credit repair; ceiling + triage
  rows added).

The only judgement call was scope: ADR-0010 itself is left for `consolidate` to finalize (CONTEXT ›
Deliverable spec model), and ADR-0009's pre-existing omission (`sessions.jsonl` absent from SKILL.md's list)
was deliberately *not* fixed here — out of this project's scope. Doc-accuracy was re-verified by grep after
the edits (coverage 8 / 25 / 23 / 24 across the four files; `max_grants: 1` present in all three prose homes).

## Goal & scope

Recovery (ADR-0010, shipped across P0–P5) is documented **nowhere** in the prose — a grep for
`recovery|triage|repair|max-cost|max-tokens|ceiling|RECOVERY.md` across all four doc targets returns nothing.
This phase brings the human-facing docs into lockstep with what shipped. **Docs only — no Rust touched.** The
gate must stay green (75 junji tests) precisely because nothing executable changes; this phase verifies that
the prose matches the shipped surface, quoting the real flag names, config keys, and halt strings.

The five as-built deltas (from WORKLOG carry-forward), mapped to their homes:

**In scope:**
- **Delta 1 — recovery exists (two modes).** *Repair* (default-on; a green-gate bookkeeping miss — a
  left-behind/uncommitted deliverable) and *triage* (opt-in; an anubis loop that ran out of budget). The
  `recovery:` config block (`repair: true` · `triage: false` · `model: <opaque, defaults to phase model>` ·
  `max_grants: 1`) and the `--max-cost <usd>` / `--max-tokens <n>` launch flags. Homes: `README.md` (Config
  block + a Recovery subsection + a status line), `USAGE.md` (a Recovery subsection + a `--max-cost` run
  example), `autonomous-driver.md` (a Recovery section).
- **Delta 2 — new halt reasons** (`autonomous-driver.md` safety envelope, quoting the shipped strings):
  pre-turn `cost ceiling reached …` / `token ceiling reached …`; triage's `triage halted <phase>: <diagnosis>`
  (a declined grant) and `triage could not resolve <phase> after N grant(s) — halting; the diagnosis is in
  RECOVERY.md`.
- **Delta 3 — working-folder list** gains `RECOVERY.md` (driver-owned, append-only, removed by `consolidate`)
  in `SKILL.md`'s driver-owned-files paragraph and the `USAGE.md` `.junji/` tree; note `FEEDBACK.md` as the
  anubis-flow artifact triage reads (anubis is its sole writer).
- **Delta 4 — default-behavior change.** Make explicit that "marked ✅ + green gate + no commit / uncommitted
  deliverable" is now a *repairable* case repair attempts before halting (not an instant halt), and that
  `recovery.repair: false` restores the old terminal halt. Homes: `autonomous-driver.md` (rewrite the
  "broken contract" bullet honestly), `README.md`/`USAGE.md` Recovery subsections.
- **Delta 5 — `.gitignore`.** `junji init` now appends a marker-guarded block to the repo-root `.gitignore`
  (P1). Home: `USAGE.md` `junji init` section (one line) + the README init mention if it fits cleanly.
- A one-line **recovery pointer** in `SKILL.md`'s Autonomous-driver section, parallel to the existing anubis
  pointer, deferring detail to `references/autonomous-driver.md`.

**Explicitly out:**
- **Finalizing ADR-0010 itself** — that is `consolidate`'s job (reconcile Consequences, fold in Outcomes,
  mark implemented). P6 does not touch `driver/docs/adr/0010-*.md`.
- **Any Rust / code / test change.** Pure markdown. (If the gate goes red, something is wrong with the repo,
  not this phase — fix the root cause, never the gate.)
- **Retroactively fixing ADR-0009's omissions** — e.g. `sessions.jsonl` is absent from `SKILL.md`'s
  working-folder list; that predates this project and is out of scope. Only recovery's `RECOVERY.md` is added.
- **`GUIDE.md` / `guide.html`** — the illustrated guide covers the six skill *verbs*; recovery is a *driver*
  feature with no verb, so its home is `references/autonomous-driver.md`, not the verb guide.
- **A `config.yml` cost key or new TUI surface** — the ceiling is launch flags only (P4); the `Recovering`
  TUI event already shipped (P2). No new behavior to document beyond what landed.
- **Re-documenting anubis / model / effort / permission** — already in lockstep; leave untouched.

## Port from / change

- `skills/junji/SKILL.md` — the driver-owned-files paragraph (55–59); the Autonomous-driver section (278–293).
- `skills/junji/references/autonomous-driver.md` — the "Safety envelope (halt conditions)" list (49–58); add a
  Recovery section after the anubis section (64–82).
- `driver/README.md` — the **Config (`config.yml`)** bullet (161–166); add a Recovery subsection after "The
  anubis flow" (54–77); add a status checklist line (~214).
- `driver/docs/USAGE.md` — the `.junji/` project tree (171–181); the `junji init` section (183–205, add the
  `.gitignore` note); add a Recovery subsection (after the anubis flow, ~305–322); a `--max-cost` Running
  example; a Troubleshooting row or two (368–377).
- Read-only source of truth for the strings: `main.rs` (`--max-cost`/`--max-tokens` help, 137–147),
  `config.rs` (`RecoveryConfig` defaults, 68–84), `supervisor.rs` (`cost_ceiling_halt` 925–948; triage halts
  577/605/683), `recovery.rs`.

## Approach

- **Additive and in-voice.** Recovery is new prose slotted into each doc's existing structure (a subsection
  parallel to "The anubis flow"; a `recovery:` entry parallel to the `anubis.yml` mention). Match each file's
  register — README/USAGE are user-facing and example-driven; `autonomous-driver.md` is the mechanism
  reference.
- **Quote the shipped strings, don't paraphrase.** Halt messages and flag help are copied from the source so
  a reader who sees `cost ceiling reached …` in a log finds it verbatim in the docs.
- **One honest correction.** The only *non-additive* edit is `autonomous-driver.md`'s "Halt on broken
  contract" bullet: today it says marked-done-with-no-commit always halts. With repair on by default that is
  now attempted-then-halted. Rewrite it to say so, and name the `recovery.repair: false` escape hatch.
- **Conservative framing throughout** — mirror the locked decisions: recovery *extends budget, never grants
  "done"*; the gate + git remain the sole arbiter; triage never writes `FEEDBACK.md` and never touches code.

## Risks & mitigations

- **Docs drift from the code (the whole point of "lockstep").** → Every flag name, config key, default, and
  halt string in the new prose was read out of the source this phase (grep + Read), not recalled.
- **Over-documenting / bloat.** → Detail lives once, in `autonomous-driver.md`; `SKILL.md` gets a one-line
  pointer; README/USAGE get user-facing subsections that link onward. No duplication of the mechanism.
- **A markdown edit breaks the gate** (e.g. a doctest, or the skill frontmatter parser). → No fenced Rust is
  added; `SKILL.md` frontmatter `description:` (a `>-` block scalar) is untouched. The gate re-run confirms.
- **Editing the wrong copy of the skill.** → Confirmed `/Users/matheusps/.claude/skills/junji` symlinks to
  `skills/junji/` in this repo, so the repo file *is* the live skill.

## Tests & parity gate

Full `CONTEXT.md › Verification bar`: `cargo fmt --all -- --check` · `cargo clippy --all-targets
--all-features -- -D warnings` · `cargo test --workspace`. No code changes ⇒ this must stay green and
**unchanged** (75 junji tests, anubis 24, acp-connector 11) — a red gate means an unrelated regression, not
this phase. Doc-accuracy is checked by re-grepping the four targets for `recovery|triage|repair|max-cost|
max-tokens|ceiling|RECOVERY.md` and confirming each delta is present and each quoted string matches the
source.

## Acceptance checklist

- [x] Delta 1: both modes + the `recovery:` block + `--max-cost`/`--max-tokens` documented in README & USAGE.
- [x] Delta 2: the new halt strings appear (quoted) in `autonomous-driver.md`'s safety envelope.
- [x] Delta 3: `RECOVERY.md` in `SKILL.md`'s driver-owned files and the USAGE `.junji/` tree; `FEEDBACK.md`
      noted as the anubis artifact triage reads.
- [x] Delta 4: the marked-✅-no-commit default change stated honestly; `recovery.repair: false` escape noted.
- [x] Delta 5: the `init` `.gitignore` write documented in USAGE.
- [x] `SKILL.md` Autonomous-driver section has a one-line recovery pointer.
- [x] Full verification bar exits 0, unchanged (docs-only ⇒ no test delta — 75 junji tests).
- [x] Worklog compacted (this phase `✅`; `Next action` → `/junji consolidate`); committed per standing
      overrides.
