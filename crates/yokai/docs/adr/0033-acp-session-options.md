# ACP-discovered session options (not ThoughtLevel-only)

Config carries opaque ACP session-config overrides (`session_options` plus the
`effort` ThoughtLevel alias). The connector applies whatever selectors the agent
advertises at `session/new` — Mode, ThoughtLevel, ModelConfig, custom names like
reasoning/fast — and **skips missing selectors with a notice** instead of
pre-turn-halting. That fixes Cursor runs that inherit a Claude-shaped `effort:`
while exposing no ThoughtLevel. `koi init` lists the real options beside the
model menu. Supersedes the ThoughtLevel-only assumption in ADR-0007.
