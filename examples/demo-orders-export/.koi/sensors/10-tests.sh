#!/usr/bin/env bash
# .koi/sensors/10-tests.sh — the unit tests (exit 0 ⇒ pass).
# Keep in lockstep with .koi/run/CONTEXT.md › Verification bar. Never weaken to pass.
set -euo pipefail

npm test --silent
