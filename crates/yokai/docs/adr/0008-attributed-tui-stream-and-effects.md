# 0008 — The TUI attributes its stream by act, via structured lifecycle events

Status: accepted — builds on [0004](0004-autonomous-by-default.md) (the read-only cockpit) and
[0006](0006-tengu-self-correction-harness.md) (Plan → Build → Seal); adds the glossary term **Act** to
[`CONTEXT.md`](../../CONTEXT.md). Amended: cockpit motion is **splash-only** (Kitsune intro);
post-splash UI snaps (no dissolves, pulse, theme cross-fade, or gauge ease). See also
[0034](0034-adaptive-cockpit-and-timeouts.md). Amended by [0046](0046-swarm-cockpit-roster.md): during
fan-out the agent pane splits into a swarm roster plus one focused stream; Progress is tagged with
work-item id. Amended: `YOKAI_REDUCED_MOTION=1` (also `true` or `yes`) skips the splash hold and
both coalesces so the cockpit is immediate.

## Decision

The TUI's agent pane **attributes every line to its context** — the current **phase → act → tengu
iteration** — and to its **source** (the agent's prose vs. tengu instrumentation vs. a tool call /
file edit / driver log). To make that structure first-class rather than reconstructed from log copy,
`SupervisorEvent` gains **structured lifecycle variants** — `ActStarted { act }` (with an `Act` enum:
`Plan` / `Build` / `Seal`), `IterationStarted { n, max }`, `SensorResult { name, passed }`,
`JudgeReviewed { blocking, nits }`. The tengu flow emits them; **both** consumers — the TUI and the
headless printer — render the structure. The TUI draws act/phase banners, a source-keyed gutter rail,
and per-kind colour; shows the live context in the pane's border title (`agent · P3 · BUILD · iter
2/3`). Steady-state is calm and snappy. The cockpit stays **read-only** — no new keys, no pacing
(0004 upheld).

**Motion:** **tachyonfx** is used only for The Kitsune title-card coalesce (and the short handoff
coalesce when the splash lifts). Phase/act banners, `[w]` view switches, verify/halt, and the
running-row highlight are instant. `[t]` snaps the theme; the context gauge snaps to each new
usage reading. When `YOKAI_REDUCED_MOTION` is `1`, `true`, or `yes`, that splash and both
coalesces are skipped: the cockpit is the first frame, and animation does not delay input or
hide that state.

Below the header sits a **live context-window gauge** in its own bordered strip (titled with the model it
tracks): a colour-graded bar (green → amber → red as it fills) of the running model's occupancy —
`used` of `size` tokens — updated immediately on each reading. Its data is
**`ProgressEvent::Usage { used, size }`**, emitted by the connector on every ACP `usage_update`. The TUI
treats it as **side-band**: it drives the gauge and never enters the attributed line stream.

For agents that don't emit live usage (cursor), the *window size* is still recoverable from model ACP
config metadata; the connector emits **`ProgressEvent::ContextWindow { size }`** at session open.

Two more surfaces reuse that model metadata. **`koi init`** lists the agent's real models with parsed
context windows. And a **`[w]` window-switch** key cycles the cockpit body to sessions / deliverable
views. `[w]` joins `[x]`/`[q]`; the cockpit stays read-only (0004).

The whole palette is a swappable **`Theme`** (**terminal** default, then yoru / yoi / asa / hiru
per [0042](0042-terminal-theme.md)). Hours each carry their own background.
**`[t]`** cycles the registry and snaps immediately. Act-banner ink is picked per-pill by relative
luminance. Adding a theme is one `const Theme` plus one registry entry.

## Why

- **Structured events over string-parsing.** Typed lifecycle events keep the TUI agent-agnostic.
- **The headless runner benefits too.** One structured vocabulary, two renderers.
- **Splash-only motion.** Continuous or mid-run transitions looked clunky under adaptive quiet FPS
  (~5 Hz) and kept the draw loop busy. Attribution and status colour already mark phase/act/halt;
  the Kitsune intro is enough brand flourish.
- **Context fill is a metric a watcher acts on.** Surfacing `ProgressEvent::Usage` puts occupancy on
  the connector axis.
- **The `[w]` sessions view is a reframe, not a control.**

## Consequences

- `crates/yokai` depends on tachyonfx for the splash only; cockpit `needs_anim` is splash/coalesce only.
- Reduced motion leaves `needs_anim` false at startup: no intro coalesce, no splash deadline, no handoff coalesce.
- Adaptive FPS (0034) no longer fights a running-row pulse or theme tween.
- Theme and gauge tests assert snap behaviour, not eases.
