#!/usr/bin/env bash
#
# Cloud Agent environment bootstrap for koi.
#
# Idempotent: safe to re-run. Prepares both apps in this repo —
#   1. the Rust workspace (koi / yokai / tori binaries)
#   2. the Astro + Deno marketing/docs site under site/
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# 1. Rust toolchain. The workspace pulls dependencies that require the 2024
#    edition (Rust >= 1.85), which some base images predate. rustup makes a
#    modern stable toolchain the default; both are no-ops once satisfied.
if command -v rustup >/dev/null 2>&1; then
  rustup default stable
  rustup component add clippy rustfmt
fi

# 2. Deno. Required to install, build, and serve the Astro site
#    (site/deno.json). Installed to a stable, PATH-independent location.
export DENO_INSTALL="$HOME/.deno"
export PATH="$DENO_INSTALL/bin:$PATH"
if ! command -v deno >/dev/null 2>&1; then
  curl -fsSL https://deno.land/install.sh | sh -s -- -y
fi

# 3. Rust workspace: fetch + compile so the cargo cache is warm and any
#    breakage fails setup early rather than at first use.
cargo build

# 4. Site dependencies (npm packages resolved into site/node_modules via Deno).
(cd site && deno install)

echo "✓ koi environment ready — cargo workspace built, Deno + site deps installed"
