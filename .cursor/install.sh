#!/usr/bin/env bash
#
# Cloud Agent environment bootstrap for koi.
#
# Idempotent: safe to re-run. Prepares the Rust workspace (yokai / tori / junji-tools).
# The marketing/docs site lives in site/ (Bun); this script does not set it up.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# 1. Rust toolchain. The workspace pulls dependencies that require the 2024
#    edition (Rust >= 1.85), which some base images predate. rustup makes a
#    modern stable toolchain the default; both are no-ops once satisfied.
if command -v rustup >/dev/null 2>&1; then
  rustup default stable
  rustup component add clippy rustfmt
fi

# 2. Rust workspace: fetch + compile so the cargo cache is warm and any
#    breakage fails setup early rather than at first use.
cargo build

echo "✓ koi environment ready — cargo workspace built"
