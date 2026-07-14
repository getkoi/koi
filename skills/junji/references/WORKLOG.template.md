# <project> worklog

**Next action:** `<the entry verb a fresh/headless window runs next — advanced by each verb as the project
moves: /junji plan → /junji refine → /junji next … → /junji consolidate>`

See `.mugen/run/CONTEXT.md` (orientation/decisions/verification bar), `.mugen/run/PLAN.md` (the strategy), and
`.mugen/run/HOW-WE-WORK.md` (the "do the next task" protocol). **Living document — compacted as phases complete.**

Status: `⬜ pending` · `🟡 in progress` · `✅ done (compacted)`. A phase that must not auto-run (destructive,
irreversible, or needs a human decision) is flagged `🔒 gated`.

## Carry-forward decisions

_Non-obvious facts later phases depend on — populated as phases land. Keep this current; it is the memory a
fresh window inherits. Examples of what belongs here:_

- _Environment gotchas that cost real time (toolchain/PATH quirks, shell/CLI traps, where a tool writes its
  output)._
- _Architectural facts discovered mid-flight (asymmetries between the old and new paths, hidden coupling)._
- _Chosen versions / crates / library API quirks._
- _Standing overrides (also mirrored in CONTEXT)._

_(empty at begin)_

## Tasks

> Empty after `begin`. `refine` decomposes `.mugen/run/PLAN.md` into the real, ordered phase list here — one
> phase = one coherent, independently-verifiable unit of work, ordered so each depends only on earlier ones.
> The examples below show the shape `refine` produces.

### ⬜ P0 — <Build the verification oracle> _(if one doesn't exist yet)_
<What it does + the source files to read. Often the first phase: stand up the differential/golden harness
named in CONTEXT › Verification bar so every later phase can prove itself.>

### ⬜ P1 — <first real slice>
<Goal in one line. Source files to port/change. depends_on: P0.>

### ⬜ P2 — <next slice>
<Goal in one line. depends_on: P1.>

### 🔒 ⬜ PN — <terminal / irreversible step> (gated)
<e.g. flip the default, delete the old implementation, drop the dependency. GATED: runs only on explicit
human go-ahead. The autonomous driver must halt here.>

---

### Example of a compacted, completed phase (what `next` leaves behind)

### ✅ P0 — Build the verification oracle (2026-01-01)
Stood up `<oracle command>` running old vs new over `<corpus>` under T0/T1 tiers; proven to catch injected
drift (exits non-zero). Gate green. → `.mugen/run/phases/phase-00-oracle.md`.
