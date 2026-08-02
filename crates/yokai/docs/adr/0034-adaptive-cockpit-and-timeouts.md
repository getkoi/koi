# Adaptive cockpit FPS and soft hang timeouts

While a phase streams agent output the cockpit stays at ~15 FPS; after ~1s of
silence it drops to ~5 FPS and shows `waiting on agent…` / `waiting on sensors…`
so a long cargo sensor or quiet Cursor turn does not look frozen and does not burn
~1.5 cores on redraw (ADR-0008). Side-band `usage_update` / declared-window
telemetry updates the context gauge without resetting that quiet timer — otherwise
periodic usage heartbeats would keep the cockpit at streaming FPS forever.
Post-splash UI has no continuous effects — only the Kitsune intro keeps
`needs_anim` true — so quiet waits redraw for status text alone. Stream and
deliverable paints clone only the visible window of cached lines, not the full log.

Agent turns and sensor scripts also get wall-clock budgets (defaults 30m / 15m,
overridable via `agent_timeout_secs` / `sensor_timeout_secs`). Expiry kills the
child and surfaces a clear halt/red-sensor outcome — closing the “no timeout”
gap noted in the native ACP connector.
