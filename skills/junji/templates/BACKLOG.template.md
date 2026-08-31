# <project> backlog

**Reference — position.** Next action, phase list, carry-forward. Compacted as phases complete.

**Next action:** `<the entry verb a fresh/headless window runs next — advanced by each verb as the project
moves: /junji plan → /junji refine → /junji next … → /junji consolidate; /junji iterate is never this
pointer — it needs a human request, then sets next>`

See `.koi/run/CONTEXT.md` (facts / bar), `.koi/run/PLAN.md` (why), and `.koi/run/METHOD.md` (the
"do the next task" protocol).

Status tags (exactly one per heading): `[todo]` `[planning]` `[building]` `[sealing]` `[done]`.
Exactly one strategy tag after optional `[gated]` and before status: `[plain]` or `[swarm]` (`refine`
and `iterate` always name it). Optional `[gated]` prefix for a phase that must not auto-run (destructive,
irreversible, or needs a human decision).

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

> Empty after `begin`. `refine` decomposes `.koi/run/PLAN.md` into the real, ordered phase list here — one
> phase = one coherent, independently-verifiable unit of work, ordered so each depends only on earlier ones.
> After every phase is `[done]`, `iterate` may append more headings (and write the matching `phases/` contracts).
> The examples below show the shape `refine` produces.

### [plain] [todo] P0 - <first real slice>
<Goal in one line. Source files to port/change. What it does + the source files to read.>

### [plain] [todo] P1 - <next slice>
<Goal in one line. depends_on: P0.>

### [swarm] [todo] P2 - <many independently mergeable items>
<Goal in one line. depends_on: P1. Same mechanical step across N files/handlers — yokai may fan out.>

### [gated] [plain] [todo] PN - <terminal / irreversible step>
<e.g. flip the default, delete the old implementation, drop the dependency. GATED: runs only on explicit
human go-ahead. The autonomous driver must halt here.>

---

### Example of a compacted, completed phase (what `next` leaves behind)

### [plain] [done] P0 - Port the CLI entrypoint (2026-01-01)
Mirrored `<source>` into `<dest>`; language + repo sensors green. Gate green. → `.koi/run/phases/phase-00-entrypoint.md`.
