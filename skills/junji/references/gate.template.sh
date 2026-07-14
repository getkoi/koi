#!/usr/bin/env bash
# .mugen/gate.sh — the verification bar, in runnable form (.mugen/run/CONTEXT.md › Verification
# bar made executable). The driver and `next` run this after every phase: EVERY
# command must exit 0 for the phase to count as done; any non-zero exit ⇒ the phase
# halts red. This is the authoritative arbiter — never the agent's self-report.
#
# `plan` writes this from the bar it defines, replacing the <placeholders> below.
# Keep it in lockstep with .mugen/run/CONTEXT.md › Verification bar, and never weaken it just to
# pass — fix the root cause or halt.
set -euo pipefail

# --- Language gates ---
<formatter --check>
<linter -D warnings>
<unit tests>

# --- Correctness oracle (the crown jewel): new output == source of truth ---
# Prefer a differential/golden check; until it exists, the first phase builds it
# (this line stays red, failing the gate closed, until then).
<differential-or-golden command that diffs new vs the source of truth>

# --- Repo gates ---
<lint>
<test>
<typecheck>
