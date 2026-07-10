#!/usr/bin/env bash
#
# install.sh — build and install the `mugen` and `yokai` CLIs globally.
#
# Uses `cargo install`, which compiles a release build and drops the binaries in
# cargo's bin dir (~/.cargo/bin, normally already on your PATH). Re-run any time
# to upgrade in place.
#
#   ./install.sh
#
# Prefer a system location like /usr/local/bin? See the note at the bottom.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# 1. Required to build: a Rust toolchain.
if ! command -v cargo >/dev/null 2>&1; then
  echo "✗ cargo not found — install Rust first: https://rustup.rs" >&2
  exit 1
fi

# 2. Build + install. --force makes re-runs upgrade rather than error out.
echo "▸ installing mugen from ${here} (release build) …"
cargo install --path "$here/crates/mugen" --force
echo "▸ installing yokai from ${here} (release build) …"
cargo install --path "$here/crates/yokai" --force

# 3. Is cargo's bin dir on PATH? If not, the CLIs won't be callable by name.
bindir="${CARGO_HOME:-$HOME/.cargo}/bin"
missing=()
command -v mugen >/dev/null 2>&1 || missing+=(mugen)
command -v yokai >/dev/null 2>&1 || missing+=(yokai)
if [ ${#missing[@]} -eq 0 ]; then
  echo "✓ installed: $(command -v mugen)"
  echo "✓ installed: $(command -v yokai)"
else
  cat >&2 <<EOF
⚠ binaries were installed to ${bindir}, but that directory isn't on your PATH
  (missing: ${missing[*]}). Add it (then restart your shell):

    echo 'export PATH="${bindir}:\$PATH"' >> ~/.zshrc
EOF
fi

# 4. Runtime dependencies — not needed to build, but needed to run a real phase.
# The Claude ACP adapter runs on Node (fetched via npx on first use); Cursor needs none.
command -v node >/dev/null 2>&1 || echo "⚠ node not found — needed at runtime for the Claude ACP adapter (Cursor needs none)"

cat <<'EOF'

Next — from your repo root (where .mugen/ lives):
  mugen init             # config wizard → .mugen/config.yml
  /junji begin           # scaffold working files (in Claude Code)
  mugen doctor --probe   # verify tools + login
  yokai                  # drive the project (gated phases allowed)
EOF

# ──────────────────────────────────────────────────────────────────────────────
# Prefer /usr/local/bin (or another system dir)? Skip cargo install and copy the
# release binaries yourself:
#
#   cargo build --release
#   sudo install -m 0755 target/release/mugen /usr/local/bin/mugen
#   sudo install -m 0755 target/release/yokai /usr/local/bin/yokai
#
# Remove later:  cargo uninstall mugen && cargo uninstall yokai
