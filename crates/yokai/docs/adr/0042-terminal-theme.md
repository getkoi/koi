# 0042 — Terminal theme inherits the emulator palette

Status: accepted — amends [0023](0023-four-pastel-hours.md) (hours still never inherit)
and [0008](0008-attributed-tui-stream-and-effects.md) (registry grows by one entry;
**terminal** is the default). Site product hours are **yoru** / **hiru** on
`data-hour` ([0052](0052-two-pastel-hours.md)); `data-theme` is Astryx
`light`/`dark`.

## Decision

The cockpit registry has a fifth entry, **`terminal`**, and it is the default. It is not an
hour. Bare `yokai` (no `--theme` / `YOKAI_THEME`) starts here. Hours are selected via that
flag or the `[t]` cycle (first press from default enters **yoru**). There is no OSC light/dark
detect.

`terminal` paints `Color::Reset` for default fg/bg and named ANSI for the rest
(plan = light blue, build = yellow, seal = light green, turn = magenta, tool =
cyan, fail = red, mute/border = dark gray). No OSC 10/11/4 RGB snapshot. The
Kitsune drawing keeps its branded RGB tokens; the splash void is `Reset`.

RGB-only helpers fork on theme identity: act pills and chips use reverse video,
the context gauge uses discrete green / yellow / red stops, the wordmark is solid
magenta, deliverable add/del washes are `Reset`. Theme choice stays a per-session
view preference — never written to `config.yml`.

## Why

The two hours are koi's owned mix. They look like koi, and they look the same on
every emulator. That is a feature until the user wants the TUI to disappear into
the same 16-color slots `ls`, lazygit, and Helix already use. Making that inherit
the default (instead of an opt-in fifth slot behind OSC detect) matches how the
cockpit is actually launched. Copying queried RGB and re-emitting truecolor would
still be a branded palette, just sampled once at boot, and it fails in the same
tmux/SSH cases 0023 already treated as best-effort.

## Consequences

Hours stay self-contained RGB. `terminal` follows the emulator, including light
and dark palettes, without a yokai restart when the user changes the terminal
theme (named ANSI is an indirection). Contrast on odd 16-color setups is the
emulator's problem. Act banners lose the luminance-picked ink wash. The site does
not gain a fifth hour. OSC light/dark detect is gone.
