# <project> — plan

**The strategy doc — the north-star a human reads.** Written by `plan`, sharpened by `grill`, decomposed
into phases by `refine`. Holds the *why* and the *argument*; the binding execution facts are promoted into
`CONTEXT.md` (which wins for execution — this file wins for rationale).

> The filesystem is the durable memory. The context window is a disposable cache.

## Problem / request

<What are we being asked to do, and why does it matter? State the request in the user's terms, then the
underlying problem it solves. One or two paragraphs — enough that a newcomer understands the point.>

## Chosen approach

<The approach we settled on, in prose: how the work is shaped at a high level, the major moving parts and how
they fit, how the new thing plugs in. Not phase-by-phase — that's `refine`'s job — just the strategy.>

## Reasoning & alternatives

<Why this approach and not the obvious alternatives. The grilling outcome lives here: the assumptions that
were challenged, the tradeoffs weighed, the paths rejected and why. This is the record that stops a later
reader — or a future you — from relitigating settled ground.>

## Key decisions

The decisions that came out of grilling, each with its rationale. The terse, binding form of these is
mirrored into `CONTEXT.md › Locked decisions`; here they keep their argument.

- **<Area>:** <decision> — <why this, not the alternative; what it costs us>.
- **<Area>:** <decision> — <rationale>.

## Success criteria

<What "done and good" looks like at the project level — the outcome, not the per-phase gate (the concrete,
automatable gate lives in `CONTEXT.md › Verification bar`). What must be true for this to have worked?>

## Open questions

<Anything still unresolved that `grill` should chew on, or that a human must answer before `refine`. Empty
once the plan is solid.>
