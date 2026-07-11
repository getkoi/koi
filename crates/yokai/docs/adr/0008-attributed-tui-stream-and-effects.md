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
prose). The bar fills **live** only for agents that emit `usage_update` (claude does).

For agents that don't (cursor), the *window size* is still recoverable: it's in the model's ACP config
metadata — baked into the id (`…[context=200k]`) or its `description`/`_meta` — so the connector parses it and
emits a second side-band **`ProgressEvent::ContextWindow { size }`** at session open. The gauge shows that
window and, since "a window is declared but no live usage has streamed" is exactly "this agent reports no
occupancy", reads an honest, agent-named note (`cursor sends no live usage · 200k`) in place of a blank bar or
a fake 0 %. (Investigated per the request: ACP exposes **no other channel** for live occupancy — cursor
populates neither `usage_update` nor the `_meta` side channels — so the declared window size is the most we
can surface for it.)

Two more surfaces reuse that model metadata. **`junji init`** now opens a no-cost session (no prompt, so no
turn is spent) to **list the agent's real models** and let the user pick one — each shown with its parsed
context window — instead of typing an opaque id; it falls back to free-text entry when the agent isn't
installed/logged-in or exposes no model menu. And a **`[w]` window-switch** key cycles the cockpit body to a
**sessions** view: every run (the ledger rows + the in-flight one), what it ran, when, and a per-session
context-fill bar — the historical counterpart to the live header gauge. `[w]` joins `[x]`/`[q]`; the cockpit
stays read-only (0004 upheld — the view switch changes nothing, it only reframes). ([0009](0009-per-session-records-and-the-sessions-view.md)
later refines this view to show every *session* a phase spawned — Plan, each Build coder/judge iteration,
Seal — grouped under the phase, drawn from a per-turn session log.)

Finally, the whole palette is a swappable **`Theme`** — **dark** (the default) and **light** — each carrying
its own background, so the cockpit paints itself rather than inheriting the terminal's ground (the original
palette assumed a dark terminal and washed out on a light one). A **`[t]`** key cycles a `THEMES` registry;
the active palette is **interpolated toward the target each frame**, so a switch is a smooth cross-fade rather
than a snap, and a `[w]` view switch sweeps the new body in. Act-banner ink is picked per-pill by relative
luminance, so a label stays legible whatever colour the theme paints the pill; even the running-row breath is
theme-directional — it *lightens* on the dark ground (a glow) but *darkens* on the light one, where a
lightening pulse would wash the row out toward white. The rendering code reads only
the active theme (no module-level colour constants), so **adding a theme is one `const Theme` plus one registry
entry** — nothing else changes. `[t]` joins `[w]`/`[x]`/`[q]`; like the view switch it only reframes, so the
read-only contract (0004) holds.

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
- **A model picker beats an opaque id, and the window comes free with it.** The agent already advertises its
  models over ACP (the `Model` config option carries each model's id, label, and — for some — its context
  window). `init` was making the user type an id blind; listing the real menu lets them choose, and the *same*
  metadata yields the declared window the gauge needs for agents that stream no live usage. One parse, two
  payoffs (the picker and cursor's denominator), kept in the connector — the only agent-aware layer.
- **The `[w]` sessions view is a reframe, not a control.** Per-session context occupancy is history a watcher
  wants ("which run ran the window hot?"), but it shouldn't be crammed into the live cockpit. A view switch
  gives that history its own full-width frame while keeping the read-only contract (0004) — it changes nothing.
- **Themes are self-contained and accessible.** Inheriting the terminal's background is exactly why the
  cockpit looked broken on a light terminal — dark-tuned foregrounds on white. A theme that paints its own
  background, with foregrounds tuned for contrast against *it* (deeper gauge stops on the light ground, a
  per-pill luminance choice for banner ink), reads identically and stays legible on any terminal. Cycling with
  `[t]` rather than auto-detecting puts the choice in the user's hands — terminal light/dark detection is
  unreliable and unportable. And making the palette a single interpolated value means the switch is a smooth
  cross-fade, in the same "motion is purposeful — it marks a transition" spirit as the rest of the cockpit.
- **One active theme, read everywhere.** Routing every colour through the active `Theme` (instead of module
  constants) is what makes both the cross-fade and "add a theme in one line" fall out for free: the tween is
  just interpolating that one value, and a new theme is data, not code.

## Considered options

- **Parse the existing `Log` strings in the TUI** — rejected: brittle, couples UI grouping to log copy, and
  leaves the headless runner with no structure to render.
- **Maximal / ambient motion (animated gradients, breathing rails)** — rejected: distracting and CPU-heavier
  over a 40-minute run. The read-only cockpit's job is legibility, not spectacle.
- **Make the new events `ProgressEvent` variants** — rejected: `ProgressEvent` is the connector's normalized
  agent output ([0005](0005-workspace-split-extract-acp-connector.md)); acts and iterations are flow
  lifecycle, one level above the connector. Keeping them on `SupervisorEvent` preserves that boundary.
- **Inherit the terminal background / auto-detect light vs. dark** — rejected for *inheriting*
  the ground (that washed the dark palette out on a light terminal). Best-effort OSC detect for
  the *initial hour only* was later accepted in [0011](0011-tui-ember-iris-hours.md); painted
  `bg` + `[t]` remain. A self-contained theme with an explicit painted ground is still the rule.
- **Persist the chosen theme to `config.yml`** — deferred, not rejected: the theme is a per-session view
  preference, not project config (0007's `config.yml` is the *run's* settings — agent/model/flow). It can
  graduate to a stored UI preference later; for now the launch default is Ember (or OSC / `--theme`).

## Addendum — soft dissolves + mouse reframes

Transition motion dropped tinted `sweep_in` wipes in favour of soft `coalesce` dissolves on act/phase,
model-switch, and `[w]` view changes. Status flashes (verify / halt / context danger) still use
`fade_from`, but settle into the theme ground with a shorter sine ease so they register without a
solid colour pop. The running-row pulse and `[t]` palette cross-fade are unchanged.

The cockpit enables Crossterm **mouse capture for the whole TUI session** (disabled on restore). Clicks
only reframe — the same surface as existing keys: splash dismiss, header / `[t]` → theme, footer
`[w]` → view, quit popup `[y]`/`[n]`, wheel over the agent stream → scroll. No click runs, aborts, or
quits without the confirm popup (0004 upheld). Trade-off: always-on capture steals terminal text
selection while yokai is running; keyboard remains the primary path.
