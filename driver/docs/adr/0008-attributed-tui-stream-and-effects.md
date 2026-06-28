# 0008 — The TUI attributes its stream by act, via structured lifecycle events + tachyonfx

Status: accepted — builds on [0004](0004-autonomous-by-default.md) (the read-only cockpit) and
[0006](0006-anubis-self-correction-harness.md) (the 3-act flow); adds the glossary term **Act** to
[`CONTEXT.md`](../../CONTEXT.md).

## Decision

The TUI's agent pane stops being one flat, uncoloured line buffer and instead **attributes every line to its
context** — the current **phase → act → anubis iteration** — and to its **source** (the agent's prose vs.
anubis instrumentation vs. a tool call / file edit / driver log). To make that structure first-class rather
than reconstructed from log copy, `SupervisorEvent` gains **structured lifecycle variants** —
`ActStarted { act }` (with an `Act` enum: `Plan` / `Build` / `Seal`), `IterationStarted { n, max }`,
`SensorResult { name, passed }`, `JudgeReviewed { blocking, nits }` — that replace `anubis_flow`'s
`Log("anubis · plan P3")` / `Log("  anubis iteration 2/3")` strings. `anubis_flow` emits them; **both**
consumers — the TUI and the headless printer — render the structure. The TUI draws act/phase banners, a
source-keyed gutter rail, and per-kind colour; shows the live context in the pane's border title
(`agent · P3 · BUILD · iter 2/3`); and uses **tachyonfx** (`0.25`, on ratatui `0.30`) for **purposeful motion
only**: a new act or phase banner sweeps/fades in, a phase verify flashes green and a halt flashes red, the
running phase row pulses. Steady-state is calm. The cockpit stays **read-only** — no new
keys, no pacing (0004 upheld); the effects are cosmetic.

Below the header sits a **live context-window gauge** in its own bordered strip (titled with the model it
tracks, so it reads "this model's window" and has room to breathe): a colour-graded bar (green → amber → red
as it fills) of the running model's occupancy — `used` of `size` tokens — eased toward each new reading so it
glides rather than jumps, and reset + swept when the model switches. Its data is a new
**`ProgressEvent::Usage { used, size }`**, emitted by the connector on every ACP `usage_update` (the
notification literally titled "Context window and cost update"). The TUI treats it as **side-band**: it
drives the gauge and never enters the attributed line stream (so it can't fragment the agent's streamed
prose). The bar fills only for agents that actually emit `usage_update` (claude does); for those that don't
(cursor, here), it honestly reads "awaiting usage" rather than faking a number.

## Why

- **Structured events over string-parsing.** The act / iteration / sensor / judge structure already exists in
  the flow; emitting it as typed events keeps the TUI agent-agnostic and decoupled from log wording. Sniffing
  string prefixes in the UI would silently break the visual grouping the moment anyone reworded a log line.
  The new variants are supervisor/flow **lifecycle** events — siblings of `PhaseStarted`, **not**
  `ProgressEvent`s (which stay reserved for the connector's normalized agent updates).
- **The headless runner benefits too.** One structured vocabulary, two renderers: headless prints cleaner
  act/iteration markers for free instead of carrying duplicate format strings.
- **ratatui 0.30 + tachyonfx 0.25.** Adding the effects library carried the TUI onto ratatui 0.30 (tachyonfx
  0.22+ require it). The 0.29 → 0.30 bump was mechanical — none of the ratatui surface the TUI uses changed —
  so it rides in this change rather than blocking on a separate migration.
- **Motion is purposeful, not ambient.** A cockpit runs unattended for long stretches; continuous animation
  is fatiguing. Effects fire on transitions and state-changes — exactly the moments a watcher needs to notice
  ("a new act started", "it went green / red") — then settle. The context gauge follows the same rule: its
  only steady motion is the ease toward a new reading; it sweeps on a model switch and flashes once on
  entering the danger zone, not continuously.
- **Context fill is a metric a watcher acts on.** Whether the window sits at 30 % or 92 % changes whether a
  long autonomous run is healthy. ACP already streams it (`usage_update` carries `used` *and* the window
  `size`); the driver was capturing only `used` for the ledger and discarding `size`, so the cockpit showed
  nothing live. Surfacing it as `ProgressEvent::Usage` puts it on the **connector** axis — usage is the
  agent's own normalized telemetry, like message text or a tool call — which is the same agent-output /
  flow-lifecycle split this ADR draws for acts and iterations, just from the other side.

## Considered options

- **Parse the existing `Log` strings in the TUI** — rejected: brittle, couples UI grouping to log copy, and
  leaves the headless runner with no structure to render.
- **Maximal / ambient motion (animated gradients, breathing rails)** — rejected: distracting and CPU-heavier
  over a 40-minute run. The read-only cockpit's job is legibility, not spectacle.
- **Make the new events `ProgressEvent` variants** — rejected: `ProgressEvent` is the connector's normalized
  agent output ([0005](0005-workspace-split-extract-acp-connector.md)); acts and iterations are flow
  lifecycle, one level above the connector. Keeping them on `SupervisorEvent` preserves that boundary.
