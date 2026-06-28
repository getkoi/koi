#!/usr/bin/env bash
# .junji/gate.sh — the verification bar, in runnable form (CONTEXT.md › Verification
# bar made executable). The driver and `next` run this after every phase: EVERY
# command must exit 0 for the phase to count as done; any non-zero exit ⇒ the phase
# halts red. This is the authoritative arbiter — never the agent's self-report.
#
# Keep it in lockstep with CONTEXT.md › Verification bar, and never weaken it just to
# pass — fix the root cause or halt.
set -euo pipefail

# The Cargo workspace lives in driver/, but this script sits in .junji/ at the repo
# root. cd into the workspace regardless of the caller's cwd.
cd "$(dirname "$0")/../driver"

# --- Language / repo gates ---
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings

# --- Correctness oracle (the crown jewel) ---
# This is a feature, not a port, so there is no differential/golden oracle: the test
# suite IS the oracle. Recovery is exercised deterministically via a FakeConnector
# (impl acp_connector::AgentConnector) + a pure classify(facts) -> Verdict function,
# so classification, the guards, repair/triage, the dirty-check fix, recovery config
# parsing, and RECOVERY.md persistence are all covered without spawning a real agent.
# P0 builds that seam; until then recovery tests fail closed and hold this gate red.
cargo test --workspace
