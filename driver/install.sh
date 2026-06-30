#!/usr/bin/env bash
#
# install.sh — build and install the `junji` CLI globally.
#
# Uses `cargo install`, which compiles a release build and drops the binary in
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
echo "▸ installing junji from ${here} (release build) …"
cargo install --path "$here/crates/junji" --force

# 3. Is cargo's bin dir on PATH? If not, `junji` won't be callable by name.
bindir="${CARGO_HOME:-$HOME/.cargo}/bin"
if command -v junji >/dev/null 2>&1; then
  echo "✓ installed: $(command -v junji)"
else
  cat >&2 <<EOF
⚠ junji was installed to ${bindir}, but that directory isn't on your PATH.
  Add it (then restart your shell):

    echo 'export PATH="${bindir}:\$PATH"' >> ~/.zshrc
EOF
fi

# 4. Runtime dependencies — not needed to build, but needed to run a real phase.
# The Claude ACP adapter runs on Node (fetched via npx on first use); Cursor needs none.
command -v node >/dev/null 2>&1 || echo "⚠ node not found — needed at runtime for the Claude ACP adapter (Cursor needs none)"

cat <<'EOF'

Next — from your repo root (where .junji/ lives):
  junji doctor --probe   # verify tools + login (defaults to ./.junji)
  junji setup            # (optional) install the researcher subagent → .claude/agents/
  junji run              # drive the project    (defaults to ./.junji)
EOF

# ──────────────────────────────────────────────────────────────────────────────
# Prefer /usr/local/bin (or another system dir)? Skip cargo install and copy the
# release binary yourself:
#
#   cargo build --release
#   sudo install -m 0755 target/release/junji /usr/local/bin/junji
#
# Remove a cargo-installed junji later:  cargo uninstall junji
