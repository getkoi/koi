# Anubis rollout — by-hand phased plan

Implements [ADR-0005](adr/0005-workspace-split-extract-acp-connector.md) (workspace + `acp-connector`) and
[ADR-0006](adr/0006-anubis-self-correction-harness.md) (anubis). Glossary:
[`crates/anubis/CONTEXT.md`](../crates/anubis/CONTEXT.md).

**Driven by hand, not by `/junji`** — we're modifying junji itself, so the tool can't sit under its own
rebuild. Do one phase per session: implement → run the gate → commit → compact this file (mark ✅, collapse
the phase to a 1–2 line Outcome, push durable facts to Carry-forward).

## Standing rules

- **Branch:** `feat/anubis`; one conventional commit per phase (`feat(anubis): …`, `refactor(driver): …`).
- **Per-phase gate (all must pass):**
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo build --workspace`
  - `cargo test --workspace`
  - \+ the phase's **behavioral check** (below).
- **Default junji behavior stays green every phase** until P5 introduces the opt-in flag. P0–P4 must not
  change what a plain `junji` run does.
- **Dogfood target for anubis behavior:** `/Users/matheusps/wpc/test-junji` (the calculator — it already has
  `scripts/golden.sh`, a ready-made computational sensor / oracle).
- **The judge never decides "done."** If a phase tempts you to let it, stop — that's ADR-0006's invariant.

## Status

- [x] **P0** — Workspace skeleton (move junji into `crates/junji`)  ·  ✅
- [x] **P1** — Extract `acp-connector` (+ Turn rename)  ·  *implements ADR-0005*  ·  ✅
- [x] **P2** — `anubis`: the loop + computational sensors (no judge)  ·  ✅
- [x] **P3** — `anubis`: the judge + conservative-only convergence  ·  ✅
- [x] **P4** — `anubis`: guides (feedforward)  ·  ✅
- [x] **P5** — junji integration: opt-in 3-act flow (driver side)  ·  *implements ADR-0006*  ·  ✅
- [x] **P6** — Document the 3-act flow (junji skill + driver docs)  ·  ✅

## Carry-forward decisions

- **Workspace members are explicit**, not a `crates/*` glob — `crates/anubis` holds only `CONTEXT.md` until
  P2, and a glob would fail to load it. Add `crates/acp-connector` to `driver/Cargo.toml › members` in P1 and
  `crates/anubis` in P2.
- **`Cargo.lock` and `target/` live at the workspace root** (`driver/`), not per crate.
- **Run the gate with `--manifest-path driver/Cargo.toml`** (or from inside `driver/`); the per-phase commands
  already use `--workspace`.
- **P6 doc debt found in P0:** `install.sh` (~L41–42) still mentions `acpx` (removed in ADR-0003), and
  `README.md` / `docs/USAGE.md` use bare `cargo run --`, which now needs `cargo run -p junji --` (a virtual
  workspace has no default bin). Fix in P6.
- **`acp-connector` deps (P1):** tokio (full), anyhow, async-trait, agent-client-protocol; **dev-dep
  serde_json** (the `native_acp` tests parse ACP JSON). Anubis (P2) depends on `acp-connector` via
  `{ path = "../acp-connector" }`.
- **Connector-owned preflight (P1):** `acp_connector::preflight::adapter_tool(agent)` returns the PATH tool
  an agent's adapter needs (claude→node, cursor→cursor-agent); `auth_probe(agent, repo)` runs a live turn.
  junji's `doctor` renders these — the agent→adapter mapping is no longer duplicated in junji.
- **rustfmt** reorders `use acp_connector::…` relative to `crate::…` imports; let `cargo fmt` place imports,
  don't hand-order them.
- **Gate ported, not moved (P2):** junji keeps its `gate.rs` + `domain::GateOutcome` — the default
  contract-check still needs it, and P2's "no junji wiring" forbids the junji→anubis dep. anubis got a
  freshly-written `ComputationalSensor` (same mechanics, generalized from a script path to a `bash -c`
  command). The default flow keeps its own gate permanently; the two are never force-merged.
- **`FEEDBACK.md` (P2):** at `<repo>/FEEDBACK.md`; fresh header overwrites at run start (a new thread),
  append-only within the run; one `## Iteration N` section per non-converged iteration, each failing sensor
  rendered as `### ✗ <name> (exit C)` + a fenced output tail. Anubis-owned scratch (not committed) — gitignore
  it. P3 extends the format with a judge subsection.
- **anubis API (P2):** connector is **injected** (`&dyn AgentConnector`); the loop streams `LoopEvent`
  (IterationStarted / Progress / SensorResult) and the bin constructs `NativeAcpConnector`. `Sensor` is an enum
  (one `Computational` variant) so P3's judge is a second variant and `LoopRequest.sensors` stays stable. The
  coder prompt instructs "do NOT commit / do NOT edit FEEDBACK.md" to hold anubis's invariants under ApproveAll.
  Deps: acp-connector, tokio(full), anyhow, clap; **dev-deps** async-trait + tempfile (the fake-connector test);
  no serde (FEEDBACK.md is plain markdown).
- **Judge model (P3, resolves the prior open question):** the judge is a separate `LoopRequest.judge:
  Option<Judge>`, **not** a `Sensor` variant — its output is *findings*, not a pass/exit code, and its role is a
  *veto*, not a gate; the one-variant `Sensor` enum was collapsed to `Vec<ComputationalSensor>`. Convergence =
  authoritative computational sensors green AND no blocking finding. Advisory computational sensors stay purely
  informational (**decided:** they do not drive extra iterations — only blocking judge findings veto). Findings
  transport: the judge emits JSON in its text; anubis parses (`parse_findings`, lenient) and is the sole writer
  to `FEEDBACK.md`; an unparseable judge is surfaced but non-vetoing (the gate stays the authority). Added deps:
  serde + serde_json. The judge turn uses `ApproveReads`; the live dogfood confirmed that permits the judge to
  inspect the diff via a Terminal (`git diff`) call under the native ACP connector.
- **Guides (P4):** `Guide::File` is read-by-reference (path only, canonicalized at the bin so it resolves from
  the agent's cwd = repo) — contents are never inlined; `Guide::Inline` is literal text. `guide::render` builds
  the prompt section, prepended **ahead of the spec** by `build_coder_prompt` (feedforward before, `FEEDBACK.md`
  after). Guides are **coder-only** in v1 (the judge reviews against the spec); coupling a guide to a sensor, or
  feeding guides to the judge, are future options. CLI: `--guide` / `--guide-text`, both repeatable.
- **Live dogfood (after P4, before P5):** `anubis run --judge` against `test-junji` (a doc-comment spec, gate =
  `golden.sh`) converged in 1 iteration — validated end-to-end with a real agent: the coder edits but makes no
  commit (HEAD unchanged), `golden.sh` gates, the judge inspects the diff via a Terminal call under
  `ApproveReads` and emits parseable JSON (`[]`), the inline guide is honored, and `FEEDBACK.md` is anubis-only.
  P2–P4 proven live before junji integration. (`test-junji` was restored to clean afterward.)
- **3-act flow (P5):** `--anubis` (off by default) → `step_once` runs `anubis_flow::run` (Plan agent → Build
  anubis → Seal agent) instead of one turn; the default path is the unchanged `else`. Plan writes
  `phases/phase-NN-*.md` and stops; junji locates it by globbing `phases/` for the phase number (padding-robust
  via `phase_number`/`phase_plan_number`); Build's spec = that plan's contents (scoped "implement only — no
  worklog edit, no commit"); guides = CONTEXT.md + HOW-WE-WORK.md (File, by reference); sensor = `bash <abs
  gate.sh>` authoritative + judge advisory. On converge, junji deletes `<repo>/FEEDBACK.md` before Seal; on
  not-converge it halts and leaves it. The supervisor's contract check is unchanged and stays the arbiter.
- **Ledger limitation (P5):** an anubis phase records the **Seal** turn's TurnSummary (model/tokens/cost), NOT
  the aggregate across Plan + N Build iterations + judge — accurate aggregation needs `anubis::Verdict` to carry
  summed cost/tokens (deferred). The verdict (converged + iterations) is surfaced via a Log event.
- **Seal must commit the implementation (P5 live finding + fix):** the first live 3-act run left the deliverable
  (`greeting.txt`) **untracked** — the Seal agent read "do NOT change code" as "don't stage the code" and
  committed only the worklog/plan. The fix reworded the Seal prompt to commit EVERYTHING the phase produced
  (implementation + worklog, via `git add -A`); the re-run committed `greeting.txt` in the Seal commit, tree
  clean. **Contract gap closed (both flows):** the supervisor now also requires a **clean working tree** after a
  phase (`vcs::dirty_paths`, excluding the driver's own ledger) — so a commit that omits the deliverable halts
  with a clear message instead of passing. The full contract is now: phase ✅ + new commit + gate green + clean
  tree. (`commit_made` reads HEAD; the gate reads the tree; the clean-tree check ties them together.)

---

## P0 — Workspace skeleton

**Goal.** `driver/` becomes a Cargo workspace; today's crate moves to `crates/junji` **unchanged**. Behavior
identical; this is a pure move that establishes the structure before anything interesting.

**Steps.**
- Move `src/` → `crates/junji/src/`. Move the `[package]` + `[[bin]]` + `[dependencies]` from `driver/Cargo.toml`
  into a new `crates/junji/Cargo.toml`.
- Replace `driver/Cargo.toml` with a workspace manifest: `[workspace]`, `members = ["crates/*"]`, `resolver = "2"`.
- Keep workspace-level files at `driver/` root: `CONTEXT.md`, `README.md`, `install.sh`, `docs/`, `.gitignore`.
- Adjust `install.sh` if it references `src/` or builds by path (use `cargo install --path crates/junji`).

**Explicitly out.** No renames. No new crates. No behavior change. `crates/acp-connector` and `crates/anubis`
do **not** exist yet (only `crates/anubis/CONTEXT.md` does — leave it).

**Behavioral check.** `cargo run -p junji -- --help` works; the binary is still named `junji`; `junji doctor`
(or your usual smoke) behaves as before.

**Outcome.** ✅ `driver/` is a virtual workspace (`resolver = "2"`, `members = ["crates/junji"]`); crate moved
to `crates/junji/` via `git mv` (history preserved); `install.sh` installs `--path crates/junji`. Gate green
(fmt, clippy `-D warnings`, build, test — 16 passed / 3 live ignored); `junji --help` unchanged. No behavior
change.

---

## P1 — Extract `acp-connector` (+ Turn rename) · ADR-0005

**Goal.** Move the connector into its own lib crate and fix the leaked vocabulary, so anubis can depend on it.

**Steps.**
- New crate `crates/acp-connector` (lib). Move `connector/mod.rs` + `connector/native_acp.rs` into it; it
  owns `AgentConnector`, `ProgressEvent`, `PermissionMode`, `NativeAcpConnector`, and the request/summary types.
- Rename: `PhaseRequest` → `TurnRequest`, `PhaseRunSummary` → `TurnSummary`, `run_phase` → `run_turn`.
- `crates/junji` depends on `acp-connector`; update callers in `supervisor.rs` and `config.rs`.
- Move the connector-specific preflight checks (can we launch the claude/cursor adapter?) into `acp-connector`;
  leave the CLI wrapper of `doctor` in the junji bin.
- Edit `driver/CONTEXT.md › Connector`: "runs one **phase**" → "runs one **turn**" (land it here, atomically).

**Explicitly out.** anubis. Moving `gate.rs`/`GateOutcome` (that's P2). Any behavior change.

**Behavioral check.** A real turn still runs end-to-end (live smoke against claude or cursor, or the existing
connector tests); `driver/CONTEXT.md` reads "turn"; no `Phase*` names remain in `acp-connector`.

**Outcome.** ✅ `crates/acp-connector` holds the `AgentConnector` port + native ACP client; renamed
`PhaseRequest`/`PhaseRunSummary`/`run_phase` → `TurnRequest`/`TurnSummary`/`run_turn`. `junji` depends on it
via `acp_connector::*` and dropped `async-trait` + `agent-client-protocol` (now transitive). Connector-owned
preflight moved to `acp_connector::preflight::{adapter_tool, auth_probe}`; `doctor` renders it. `CONTEXT.md`
Connector entry now says "turn" + a new **Turn** term. Gate green (fmt/clippy/build/test — acp-connector 8 +
junji 8, 3 live ignored); leftover-ref grep clean; `junji --help` unchanged. Live `live_*` smoke left
`#[ignore]` (needs agent auth/network/$); verified via the non-live mapping tests + build.

---

## P2 — `anubis`: the loop + computational sensors (no judge)

**Goal.** A minimal `anubis` lib+bin that loops a coding agent against **computational** sensors until green or
budget, writing `FEEDBACK.md`. The first reusable vertical slice: "auto-fix until the gate passes."

**Steps.**
- New crate `crates/anubis` (lib + bin) depending on `acp-connector`.
- Move `gate.rs` + `GateOutcome` here, generalized: a `ComputationalSensor` (a command; exit 0 ⇒ pass) and a
  `SensorOutcome`. Define `Sensor`, `Budget`, `Verdict { converged, sensor states, iterations }`, and a
  `Guide` stub (filled in P4).
- The loop `anubis::run(spec, sensors, guides, budget)`:
  coder **turn** (`ApproveAll`) → run computational sensors → if any red, append findings to `FEEDBACK.md` →
  loop. Stop on all-green (`converged`) or budget (`not-converged`). Anubis is the **sole writer** of
  `FEEDBACK.md`; a fresh coder turn each iteration rehydrates from tree + `FEEDBACK.md` + spec.
- Decide and write down (→ Carry-forward) the `FEEDBACK.md` format — extended for the judge in P3.
- The `anubis` bin: `anubis run --repo <dir> --spec <file> --sensor 'bash gate.sh' --max-iters N`.

**Explicitly out.** The judge. Real guide injection (stub). Any junji wiring.

**Behavioral check (dogfood).** In `test-junji`: `anubis run --spec <trivial-change spec> --sensor 'bash
scripts/golden.sh' --max-iters 3` drives the agent and either converges or hits budget — observed by hand,
with `FEEDBACK.md` written between iterations. Anubis makes **no commit**.

**Outcome.** ✅ `crates/anubis` (lib + bin) depends on `acp-connector`. Lib API:
`run(LoopRequest, &dyn AgentConnector, UnboundedSender<LoopEvent>) -> Verdict` — coder turn (ApproveAll) →
sense → append failing checks to `FEEDBACK.md` → loop until every authoritative sensor is green (`converged`)
or `budget.max_iters` is spent (`not-converged`); commits nothing. Types: `Sensor` (enum, one `Computational`
variant = the P3 judge seam), `ComputationalSensor` (the gate, generalized to `bash -c <cmd>`; `SensorOutcome`
carries `authoritative` so convergence is a pure fn), `Budget`, `Verdict`, `Guide` (stub). Bin:
`anubis run --repo --spec <file> --sensor <cmd>… --max-iters --agent --model`. Gate green (fmt, clippy
`-D warnings`, build — anubis 11 + junji 8 + acp-connector 8/+3 live ignored). Live dogfood deferred (spends
an agent turn); loop logic proven by a fake-connector test (converge / budget-exhaust / correction-then-converge).

---

## P3 — `anubis`: the judge + conservative-only convergence

**Goal.** Add the inferential sensor and the rule that protects ADR-0006's invariant.

**Steps.**
- The judge = an `acp-connector` turn with `PermissionMode::ApproveReads` (read-only), prompted to review the
  current diff and emit **structured** findings (at least `blocking` vs `nit`, with file/line + rationale).
- Anubis persists the judge's findings into `FEEDBACK.md` (judge writes nothing itself).
- Convergence rule: `converged` ⇔ all **authoritative** computational sensors green **and** no unresolved
  **blocking** judge findings. The judge is **advisory** — blocking findings drive another correction
  iteration; if still unresolved at budget → `not-converged`. The judge can **never** flip a red gate to green.

**Explicitly out.** junji wiring. Guides. A standalone "judge-authoritative" mode (note it as a future config;
don't build it).

**Behavioral check (dogfood).** A diff that is gate-green but obviously flawed triggers a correction iteration
from the judge; a judge that stays unhappy at budget yields a `not-converged` verdict. A green gate + happy
judge yields `converged` in one pass.

**Outcome.** ✅ The judge (`crates/anubis/src/judge.rs`): a read-only (`ApproveReads`) review turn prompted to
emit JSON findings (`severity: blocking|nit`, file, line, message); anubis parses them (`parse_findings` —
lenient: a fenced block, else first-`[`-to-last-`]`) and is their sole persister to `FEEDBACK.md` (the judge
writes nothing). **Conservative-only convergence**: `converged ⇔ every authoritative computational sensor green
AND no blocking judge finding`; a blocking finding **vetoes** (drives another iteration / halts at budget) but
can never green a red gate, nits are informational, and an unparseable judge is surfaced but does not veto.
Modeled as a separate `LoopRequest.judge: Option<Judge>` (the one-variant `Sensor` enum was collapsed to
`Vec<ComputationalSensor>`). Added `Verdict.judge: Option<JudgeReport>`, `LoopEvent::JudgeReviewed`, bin
`--judge` / `--judge-model`; `CONTEXT.md` sharpened (advisory → veto-not-gate). Gate green (fmt, clippy
`-D warnings`, build — anubis 20 + junji 8 + acp-connector 8/+3 ignored). Live judge behavior deferred with the
P2 dogfood; logic proven by fake-connector tests (veto-then-clear / veto-exhausts-budget / nits-don't-block)
plus parse + convergence unit tests.

---

## P4 — `anubis`: guides (feedforward)

**Goal.** Inject caller-supplied guides into the coder prompt **before** each iteration.

**Steps.**
- `Guide::File(path)` (injected by reference — "read these first") and `Guide::Inline(text)` (short
  imperatives). Anubis prepends guides to the coder prompt ahead of the spec; `FEEDBACK.md` is appended after.
- CLI: `--guide <path>` (repeatable) and `--guide-text '<imperative>'`.

**Explicitly out.** junji wiring. Coupling a guide to a sensor (keep the two lists independent in v1).

**Behavioral check (dogfood).** A convention passed as a guide (e.g. an inline "all public fns need doc
comments") is honored on the **first** iteration, not only after a sensor complains.

**Outcome.** ✅ Guides wired into the coder prompt. `Guide::File(path)` is injected **by reference** (the coder
is told to read the path — contents are not inlined; the bin canonicalizes it so it resolves from the agent's
cwd = repo); `Guide::Inline(text)` is literal. `guide::render` builds a "## Guides — read and follow these
before you start" section that `build_coder_prompt` **prepends ahead of the spec** (feedforward before;
`FEEDBACK.md` still appended after). Guides go to the **coder only** — the judge reviews against the spec. Bin:
`--guide <path>` + `--guide-text '<imperative>'`, both repeatable. Gate green (fmt, clippy `-D warnings`, build
— anubis 23 + junji 8 + acp-connector 8/+3 ignored); a test asserts a guide lands before the spec text. The
live "honored on the first iteration" check is folded into the post-P4 dogfood.

---

## P5 — junji integration: opt-in 3-act flow (driver side) · ADR-0006

**Goal.** Under an opt-in flag, junji runs **Plan** (agent) → **Build** (anubis) → **Seal** (agent) → contract
check. The **default** flow is untouched.

**Steps.**
- Add `--anubis` (off by default) + an anubis config to `RunConfig`. `crates/junji` depends on `crates/anubis`.
- In `supervisor.rs`, when `--anubis` is set, replace the single agent turn in `step_once` with three acts:
  - **Plan** — an agent turn that writes `phases/phase-NN-*.md` and **stops before implementing** (the phase
    plan becomes anubis's spec; its `Explicitly out` list is the scope guard).
  - **Build** — `anubis::run(spec = phase plan, guides = [CONTEXT.md, HOW-WE-WORK.md, Carry-forward, repo
    conventions], sensors = [gate.sh authoritative, judge advisory], budget)`.
  - **Seal** — an agent turn that compacts the worklog (✅, Carry-forward, the phase's Outcome) and makes the
    one conventional commit.
- `not-converged` from Build → **halt** (don't run Seal). Record anubis iterations/outcome in the run ledger.

**Explicitly out.** Skill-markdown changes (P6). Changing the **default** (non-`--anubis`) behavior.

**Behavioral check.** On `test-junji`, an opt-in run takes a phase Plan → Build (anubis converges) → Seal with
the contract green. A plain run (no `--anubis`) behaves exactly as before this phase.

**Outcome.** ✅ The opt-in 3-act flow is wired into the supervisor. New `--anubis` / `--anubis-max-iters`
(default 3) → `RunConfig.anubis: Option<AnubisConfig>`; `crates/junji` now depends on `crates/anubis`. When
set, `step_once` delegates the "produce work" middle to `anubis_flow::run`: **Plan** (agent turn — HOW-WE-WORK
steps 1–3: write `phases/phase-NN-*.md`, then stop) → **Build** (`anubis::run`, spec = that phase plan, sensors
= [`gate.sh` authoritative], judge advisory, guides = [CONTEXT.md, HOW-WE-WORK.md]) → **Seal** (agent turn —
steps 6–7: compact the worklog + Outcome, make the one commit). `not-converged` → halt before Seal (FEEDBACK.md
left for the human); on convergence FEEDBACK.md is deleted before Seal so it is not committed. The phase plan is
located by globbing `phases/` for the phase number (padding-robust). junji's on-disk contract check (✅ + commit
+ gate green) is unchanged and remains the arbiter. **The default (non-`--anubis`) flow is byte-identical** —
the single-turn block moved verbatim into the `else`. Gate green (fmt, clippy `-D warnings`, build — anubis 23 +
junji 11 + acp-connector 8/+3 ignored); new unit tests cover phase-plan location. **Live 3-act check passed**
on a throwaway junji project (Plan → Build converged in 1 → Seal → contract green) after fixing a Seal-prompt
bug that left the deliverable uncommitted (see carry-forward).

---

## P6 — Document the 3-act flow (junji skill + driver docs)

**Goal.** Make the docs match the new opt-in behavior.

**Steps.**
- `skills/junji/SKILL.md` `next` verb: document the opt-in 3-act flow and that the agent's protocol stops
  after Plan when anubis is driving.
- `skills/junji/references/HOW-WE-WORK.template.md` and `phase-plan.template.md`: note the Plan/Build/Seal
  split and that the phase plan doubles as anubis's spec.
- `driver/README.md` + `driver/docs/USAGE.md`: the `--anubis` flag, sensors/guides config, the standalone
  `anubis` bin. Cross-link ADR-0005/0006 and `crates/anubis/CONTEXT.md`.
- Run `bash scripts/link-skills.sh`; confirm the junji skill still loads and fires.

**Explicitly out.** Code changes.

**Behavioral check.** A fresh reader can follow the docs to run both a default and an `--anubis` phase; skill
loads in Claude Code.

**Outcome.** ✅ Docs updated for the 3-act flow and the standalone tool. junji `SKILL.md` (Autonomous driver §)
+ `references/autonomous-driver.md` describe the opt-in Plan/Build/Seal split; `HOW-WE-WORK.template.md` notes
a driver may run steps 1–3 / 4–5 / 6–7 as three acts; `phase-plan.template.md` notes the plan doubles as
anubis's spec (Explicitly-out = scope guard). Driver `README.md` gains a "The optional anubis flow" section
(+ the standalone `anubis run` command) cross-linking ADR-0005/0006 + `crates/anubis/CONTEXT.md`; `USAGE.md`
gains an `--anubis` subsection. Doc debt cleared: `install.sh` no longer references the removed `acpx`; bare
`cargo run --` → `cargo run -p junji --` in README + USAGE (the workspace has no default bin). `link-skills.sh`
re-links the junji skill cleanly; gate unchanged from P5 (no Rust touched). (README/USAGE keep their accurate
past-tense "acpx was removed" history.)

---

## When all phases are ✅

This plan file is the build log, like a junji worklog. Once P6 is done, either delete it (the ADRs +
`crates/anubis/CONTEXT.md` + git history are the durable record) or keep it as a changelog — your call. There
is no `consolidate` step here because we never used the junji working folder.
