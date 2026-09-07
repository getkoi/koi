# Backlog

**Reference — position.** Next action, phase list, carry-forward. Compacted as phases complete.

**Next action:** `/junji plan`

See `.koi/run/CONTEXT.md` (facts / bar), `.koi/run/PLAN.md` (why), and `.koi/run/METHOD.md` (the
"do the next task" protocol).

Status tags (exactly one per heading): `[todo]` `[planning]` `[building]` `[sealing]` `[done]`.
Heading order: optional `[gated]`, then strategy `[plain]` or `[swarm]`, then tier
`[low]` `[medium]` `[high]` `[ultra]`, then status. `refine` and `iterate` always name strategy and
tier. Missing tier is `[medium]`. Optional `[gated]` prefix for a phase that must not auto-run
(destructive, irreversible, or needs a human decision).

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

Empty after `begin`. `refine` writes the ordered phase list here — heading shape is in the refine verb.
