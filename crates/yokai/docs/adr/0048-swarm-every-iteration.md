# 0048 — Swarm fan-out is per Build iteration

Status: superseded by [0062](0062-remove-swarms.md). Previously accepted — amends [0045](0045-swarm-inside-build.md),
[0037](0037-phase-rail.md), and [0047](0047-per-phase-build-strategy.md).
Glossary: **Swarm**, **Iteration**.

`[swarm]` names the phase's work shape, not iteration 1. Each Build iteration
fans out implement (and judge when authoritative sensors are green). Implement
later-splits around remaining work in `FEEDBACK.md`; judge later-splits still
review the current diff by aspect. Pickup stays loop-entry resume only; later
in-process iterations always split_fresh. One-item skip still degrades to a
single coder/judge on that iteration.
