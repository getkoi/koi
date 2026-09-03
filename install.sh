#!/usr/bin/env bash
#
# install.sh — build and install the `koi`, `yokai`, and `shinju`/`sj` CLIs globally.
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
echo "▸ installing koi from ${here} (release build) …"
cargo install --path "$here/crates/koi" --force
echo "▸ installing yokai from ${here} (release build) …"
cargo install --path "$here/crates/yokai" --force
echo "▸ installing shinju from ${here} (release build) …"
cargo install --path "$here/crates/shinju" --force

bindir="${CARGO_HOME:-$HOME/.cargo}/bin"

# 2b. Linux artifacts for sandbox mode (ADR-0024 / ADR-0027).
# Host launcher copies these harness binaries into the VM; the repo owns the OCI image.
share="${KOI_DATA_DIR:-$HOME/.local/share/koi}"
bin_dst="$share/bin"
mkdir -p "$bin_dst"

# Linux ELF copies used by the host launcher (`sbx cp` / `container cp` into the VM).
# On macOS: docker, else sbx, else Apple container — no manual cross-linker.
echo "▸ ensuring Linux sandbox artifacts …"
if ! bash "$here/scripts/build-linux-artifacts.sh" "$here"; then
  cat >&2 <<EOF
⚠ could not build Linux yokai/koi artifacts — sandbox mode needs them at
  ~/.local/share/koi/bin/. Fix the error above, then re-run ./install.sh
  (or ./scripts/build-linux-artifacts.sh). Host \`yokai\` without sandbox still works.
EOF
fi

# 3. Is cargo's bin dir on PATH? If not, the CLIs won't be callable by name.
missing=()
command -v koi >/dev/null 2>&1 || missing+=(koi)
command -v yokai >/dev/null 2>&1 || missing+=(yokai)
command -v shinju >/dev/null 2>&1 || missing+=(shinju)
command -v sj >/dev/null 2>&1 || missing+=(sj)
if [ ${#missing[@]} -eq 0 ]; then
  echo "✓ installed: $(command -v koi)"
  echo "✓ installed: $(command -v yokai)"
  echo "✓ installed: $(command -v shinju)"
  echo "✓ installed: $(command -v sj)"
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
command -v git >/dev/null 2>&1 || echo "⚠ git not found — needed at runtime for yokai and shinju"
command -v gh >/dev/null 2>&1 || echo "⚠ gh not found — needed for \`sj add owner/repo\` (GitHub CLI)"

cat <<EOF

Next — from your repo root (where .koi/ lives):
  koi setup            # once per repo → .koi/ (sensors/, sandbox.yml)
  koi init             # per effort   → .koi/run/config.yml + tengu.yml
  /junji begin           # scaffold working files under .koi/run/ (in Claude Code)
  koi doctor --probe   # verify tools + login
  yokai                  # drive the project (gated phases allowed)
  sj                     # browse Git caches and worktrees (home: ~/shinju)
  eval "\$(sj hook)"     # add to ~/.zshrc so \`sj switch\` cds
EOF

# ──────────────────────────────────────────────────────────────────────────────
# Prefer /usr/local/bin (or another system dir)? Skip cargo install and copy the
# release binaries yourself:
#
#   cargo build --release
#   sudo install -m 0755 target/release/koi /usr/local/bin/koi
#   sudo install -m 0755 target/release/yokai /usr/local/bin/yokai
#   sudo install -m 0755 target/release/shinju /usr/local/bin/shinju
#   sudo install -m 0755 target/release/sj /usr/local/bin/sj
#
# Remove later:  cargo uninstall koi && cargo uninstall yokai && cargo uninstall shinju
