# Phase 02 — Recovery substrate (types · config · notes · audit)

Status: ✅ done (2026-06-28)

> A phase plan is a **contract**, not prose. Write it in step 3 of `next`, before touching code. Fill
> **Outcome** in step 6, on completion.

## Outcome

Stood up the **inert** recovery data layer — every type, config field, note writer, audit marker, and event
variant that P3 (repair) and P5 (triage) will wire, defined and unit-tested now, **driving no behavior**.
`step_once` classifies and halts exactly as before. Shipped:

- **`domain.rs`:** `RecoveryMode { Repair, Triage }` (`Copy`, serde kebab-case, `as_str()` like `Act::label`);
  `RecoveryMarker { mode, outcome }`; and `RunRecord.recovery: Option<RecoveryMarker>` with `#[serde(default,
  skip_serializing_if = "Option::is_none")]` — a non-recovery row serializes **byte-identically** to a
  pre-recovery ledger (proven by the round-trip test), and legacy rows parse to `None`.
- **`recovery.rs`** (new module; `mod recovery;` after `mod preflight;`): `Recoverability {
  Remediable(RecoveryMode), Terminal }`, `RecoveryNote { phase, mode, decision, why, pointer }`, and
  `append_note()` — the append-only, dependency-free `RECOVERY.md` writer (header once on create, one `##
  <phase> — <mode>` block per note; the prose *why*, while the ledger marker carries the timestamped audit).
- **`config.rs`:** the `recovery:` block — `RecoveryFileConfig` (file form, `deny_unknown_fields`) on
  `ProjectConfig`; a resolved `RecoveryConfig { repair, triage, model, max_grants }` on `RunConfig` with a
  hand `Default` (repair=`true`, triage=`false`, max_grants=`1`) and per-field `resolve()` over those
  defaults. `model` is an opaque `Option<String>` passthrough (`None ⇒ reuse the phase model`), mirroring
  `AnubisConfig::judge_model`.
- **`supervisor.rs`:** the `SupervisorEvent::Recovering { phase, mode }` variant + the minimal consumer arms
  in `main.rs`/`tui.rs` to keep both exhaustive matches compiling (the `tui.rs` `match &ev` already had a
  `_ => {}`). Never emitted in P2 — P3 emits it and gives it real attributed rendering.

**Key findings.** (1) junji is a **binary** crate (no `lib.rs`), so unused `pub` items dead-code-lint under
`-D warnings`. The inert layer needed documented `#[allow(dead_code)]` in exactly **four** spots: the
`recovery` module (module-level), the `RecoveryConfig` struct, the `RunConfig.recovery` **field**, and the
`Recovering` **variant**. The struct-level allow on `RecoveryConfig` does **not** cover the `RunConfig.recovery`
field that holds it — clippy flagged it separately and explicitly noted that derived `Clone`/`Debug` are
"intentionally ignored during dead code analysis," confirming derives can't be relied on to keep a field
live. `domain.rs` stayed allow-free because `RunRecord` (hence `RecoveryMode`/`RecoveryMarker`) round-trips
through the **live** ledger path. (2) Refined the P1 carry-forward shorthand: the recovery classification is a
**new** type `recovery::Recoverability { Remediable, Terminal }`, **not** a reshape of the contract `Verdict
{Advanced, Retry, Halt}` (untouched) — it is the *middle* "recover" branch; `Clean`/`Terminal` already map to
`Verdict::Advanced`/`Halt`.

**Gate green:** `cargo fmt --all -- --check` · `cargo clippy --all-targets --all-features -- -D warnings` ·
`cargo test --workspace` all exit 0 — **62 junji tests** (was 56: +4 config-parse, +1 `RECOVERY.md` write, +1
ledger-marker round-trip).

## Goal & scope

Stand up the **inert data layer** recovery needs — every type, config field, note writer, audit marker, and
event variant that P3 (repair) and P5 (triage) will *wire*, defined and unit-tested now but **driving no
behavior yet**. Nothing in the live `step_once` path calls into it; the supervisor still classifies and halts
exactly as today. This phase is the vocabulary; P3/P5 are the verbs.

**In scope:**

1. **Domain types** (`domain.rs`, where the serialized audit records already live):
   - `RecoveryMode { Repair, Triage }` — `Copy`, serde kebab-case (`"repair"`/`"triage"`), with `as_str()`
     mirroring `Act::label()`.
   - `RecoveryMarker { mode: RecoveryMode, outcome: String }` — the ledger sub-record.
   - `RunRecord.recovery: Option<RecoveryMarker>` with `#[serde(default, skip_serializing_if =
     "Option::is_none")]` so pre-recovery ledgers parse and **non-recovery rows serialize byte-identically**
     to today (no new key).
2. **The `recovery` module** (`src/recovery.rs`, new; `mod recovery;` in `main.rs`):
   - `Recoverability { Remediable(RecoveryMode), Terminal }` — the recovery classification of a *would-be
     halt*. (NB: this is a **new, separate** type, **not** a reshape of the contract `Verdict`
     `{Advanced, Retry, Halt}`, which stays exactly as P0 built it. See "Approach".)
   - `RecoveryNote { phase, mode, decision, why, pointer: Option<String> }` — the structured result the
     recovery turn emits (ADR-0010: agent emits, supervisor persists).
   - `append_note(recovery_path, &RecoveryNote) -> Result<()>` — append-only writer for `RECOVERY.md`; writes
     a file header once if absent, then a prose block per note. Dependency-free (plain `std::fs`).
3. **The `recovery:` config block** (`config.rs`): `RecoveryFileConfig { repair, triage, model, max_grants }`
   (all `Option`, `deny_unknown_fields`) on `ProjectConfig`; a resolved `RecoveryConfig { repair: bool,
   triage: bool, model: Option<String>, max_grants: u32 }` on `RunConfig`, with `Default` =
   `{repair:true, triage:false, model:None, max_grants:1}` and `resolve()` filling each field from the file
   over that default. `recovery.model` is an opaque `Option<String>` (`None ⇒ reuse the phase model`),
   mirroring `AnubisConfig.judge_model`.
4. **The `SupervisorEvent::Recovering { phase, mode }` variant** (`supervisor.rs`) + the minimal consumer arms
   needed to keep the two exhaustive matches compiling (`main.rs::print_event`, `tui.rs::apply_event`). A
   plain headless line / `Entry::Driver` line — never emitted in P2; P3 emits it and gives it real attributed
   rendering.

**Explicitly out** (record as follow-ups; do **not** do here):
- **Any recovery behavior.** No `classify → recover` wiring, no repair, no triage, no agent turn, no
  re-verify, no guard enforcement. `step_once` is untouched except for adding the (unemitted) event variant.
  → **P3 (repair), P5 (triage).**
- **Producing a `Recoverability` from `ContractFacts`.** The classification *logic* (which halts are
  Remediable, in which mode) is P3's. P2 only defines the type.
- **`--max-cost` / `--max-tokens`.** → **P4.** No cost-ceiling plumbing here.
- **`recovery_path()` on `RunConfig` / calling `append_note` from the supervisor / emitting `Recovering` /
  writing a real `RecoveryMarker` into the ledger.** All P3/P5 — P2 leaves `recovery: None` at the one live
  `append_ledger` site and never calls the writer outside tests.
- **Real TUI rendering of `Recovering`** (attributed stream, colors). → **P3** ("surface it").
- **Touching `anubis_flow.rs`, `vcs.rs`, `sessions.rs`, `init.rs`.**

## Port from / change

- **`domain.rs`** (`RunRecord` ~58) — add `RecoveryMode`, `RecoveryMarker`, and the `recovery` field. Mirror
  the `Act` enum (Copy + `label()`) and the existing `#[serde(default)]` back-compat idiom on `RunRecord`.
- **`recovery.rs`** (new) — the module above. `use crate::domain::RecoveryMode;`. Module doc `//!` states it
  is the inert P2 substrate wired in P3/P5; module-level `#![allow(dead_code)]` (nothing live references it
  yet; a bin crate dead-code-lints unused `pub` items). Add `mod recovery;` to `main.rs` (alpha order, after
  `mod preflight;`/before `mod sessions;` → actually after `mod preflight;`).
- **`config.rs`** — `RecoveryFileConfig` (~after `AnubisFileConfig`), `RecoveryConfig` + `Default` (~after
  `AnubisConfig`), `ProjectConfig.recovery` field, `RunConfig.recovery` field, `resolve()` wiring (~207),
  update the `cfg()` test helper (~229). `#[allow(dead_code)]` on `RecoveryConfig` (its fields are read by the
  P3/P5 dispatch, not in P2).
- **`supervisor.rs`** — add the `Recovering` variant to `SupervisorEvent` (~38) with a variant-level
  `#[allow(dead_code)]` (constructed in P3/P5); `use crate::domain::...RecoveryMode`; add `recovery: None` to
  the `RunRecord` in `append_ledger` (~383); add `recovery: RecoveryConfig::default()` to the
  `cfg_with_working_folder`/`cfg_in_repo` test helpers.
- **`main.rs`** (`print_event` ~326) + **`tui.rs`** (`apply_event` second match ~642) — one arm each. The
  `tui.rs` `match &ev` at ~630 already has `_ => {}`, so no arm needed there. Update the `RunConfig`/`RunRecord`
  test helpers in `tui.rs` (~1800, ~1971) and the `RunRecord` test helper in `ledger.rs` (~47) with the new
  fields.

## Approach

- **Two `Verdict`-like types, kept distinct.** The contract `Verdict {Advanced, Retry, Halt(String)}` (P0)
  decides the *contract* and is consumed by `step_once` — untouched. `recovery::Recoverability {Remediable,
  Terminal}` is the *recovery* domain's view of a would-be halt. ADR-0010 classifies into Clean→Advanced /
  Remediable→recover / Terminal→Halt; Clean and Terminal already map to `Verdict::Advanced`/`Verdict::Halt`,
  so the only genuinely new shape is the Remediable middle, which `Recoverability` carries (with its mode).
  P3 maps `(facts, Verdict::Halt)` → `Recoverability`. (This refines the P1 carry-forward shorthand "reshape
  Verdict into {Remediable, Terminal}" — it is an *addition*, not a reshape.)
- **`RecoveryMarker` lives in `domain.rs`, not `recovery.rs`** — it is a sub-record of `RunRecord` (like the
  way `SessionRecord`/`RunRecord` sit together), so the ledger round-trips it through the **live** path
  (`ledger::append`/`read`), keeping `RecoveryMode` genuinely used and `domain.rs` allow-free.
- **Dead code is expected and handled deliberately.** junji is a **binary** crate (`[[bin]]`, no `lib.rs`),
  so unused `pub` items are dead-code-linted and `-D warnings` fails them. The inert items get a documented
  `#[allow(dead_code)]` (module-level in `recovery.rs`; item-level on `RecoveryConfig` and the `Recovering`
  variant). These are harmless if a derive happens to rescue an item (clippy doesn't flag a needless
  `allow(dead_code)`), and P3/P5 drop them as items go live. This is the first `allow(dead_code)` in the
  crate — justified precisely because "inert data layer" is the phase's definition.
- **`RECOVERY.md` is timestamp-free prose** — the ledger row (`ended_at_unix` + the `recovery` marker) is the
  timestamped audit; `RECOVERY.md` is the human "what & why". This avoids pulling a date dependency. Header
  written once; each note a `## <phase> — <mode>` block with **Decision** / **Why** / optional **Pointer**.

## Risks & mitigations

- **`-D warnings` fails on the inert layer's dead code** → documented `#[allow(dead_code)]` on exactly the
  unwired items; everything else (the `recovery` ledger field, `RecoveryMode`) stays live via the ledger
  round-trip. Verified by running the full gate, not by reasoning.
- **Adding `Recovering` breaks an exhaustive match elsewhere** → grepped all `SupervisorEvent` consumers
  (`main.rs:326`, `tui.rs:642` exhaustive; `tui.rs:630` has `_ => {}`); add the two arms.
- **A new `RunRecord` field breaks ledger back-compat / existing tests** → `#[serde(default,
  skip_serializing_if="Option::is_none")]`; the existing round-trip test still passes (it reads fields, not
  raw JSON), and a new case asserts a legacy line (no `recovery` key) parses to `None`.
- **`deny_unknown_fields` + nested optional** → `recovery:` is a known field on `ProjectConfig`;
  `RecoveryFileConfig` keeps `deny_unknown_fields` so a typo'd sub-key errors, matching the existing strictness.
- **Forgetting a `RunConfig`/`RunRecord` construction site** → enumerated: `RunRecord` ×3 (ledger test,
  `append_ledger`, tui test), `RunConfig` ×5 (resolve + 4 test helpers).

## Tests & parity gate

Full bar (`cargo fmt --all -- --check` · `cargo clippy --all-targets --all-features -- -D warnings` · `cargo
test --workspace`) exits 0. New tests (the three P2-verifiable items):
- **config-parse** (`config.rs`): a full `recovery:` block resolves to the given values; an absent block →
  defaults (repair=true, triage=false, max_grants=1, model=None); a partial block → unspecified fields take
  defaults; a typo'd sub-key → parse error (`deny_unknown_fields`).
- **`RECOVERY.md` write** (`recovery.rs`): `append_note` on an absent path writes the header once and one
  block carrying phase/mode/decision/why/pointer; a second append yields two blocks and a single header.
- **ledger-marker round-trip** (`ledger.rs`): a `RunRecord` with `recovery: Some(RecoveryMarker{Repair,…})`
  appends and reads back equal; a row with `recovery: None` and a legacy line without the key both parse.

## Acceptance checklist

- [x] `RecoveryMode` + `RecoveryMarker` + `RunRecord.recovery` added; non-recovery rows serialize unchanged.
- [x] `recovery` module added (`Recoverability`, `RecoveryNote`, `append_note`); inert, documented, `mod` wired.
- [x] `recovery:` config block parses and resolves with the right defaults; opaque `model` passthrough.
- [x] `SupervisorEvent::Recovering` variant added; both exhaustive matches compile; not emitted anywhere.
- [x] config-parse + `RECOVERY.md` write + ledger-marker round-trip tests added and passing.
- [x] Full verification bar exits 0 (fmt + clippy `-D warnings` + `cargo test --workspace`).
- [x] Worklog compacted (this phase `✅`; carry-forward updated); committed per standing overrides.
