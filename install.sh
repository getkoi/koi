#!/usr/bin/env bash
#
# install.sh — build and install the `mugen`, `yokai`, and `shinju` CLIs globally.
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
echo "▸ installing shinju from ${here} (release build) …"
cargo install --path "$here/crates/shinju" --force

bindir="${CARGO_HOME:-$HOME/.cargo}/bin"
cp "$here/crates/shinju/shell/shinju.sh" "$bindir/shinju.sh"

# 2b. Sandbox kits + Linux artifacts for sandbox mode (ADR-0020 / ADR-0024).
share="${MUGEN_DATA_DIR:-$HOME/.local/share/mugen}"
kits_src="$here/crates/yokai/sandbox/kits"
kits_dst="$share/kits"
bin_dst="$share/bin"
mkdir -p "$kits_dst" "$bin_dst"
echo "▸ installing sandbox kits → ${kits_dst} …"
for kit in yokai-claude yokai-cursor yokai-opencode yokai-toolchain-rust yokai-toolchain-node; do
  mkdir -p "$kits_dst/$kit"
  cp "$kits_src/$kit/spec.yaml" "$kits_dst/$kit/spec.yaml"
done
echo "✓ kits: $kits_dst/{yokai-claude,yokai-cursor,yokai-opencode,yokai-toolchain-rust,yokai-toolchain-node}"

# Linux ELF copies used by the host launcher (`sbx cp` / `container cp` into the VM).
# On macOS: docker, else sbx, else Apple container — no manual cross-linker.
echo "▸ ensuring Linux sandbox artifacts …"
if ! bash "$here/scripts/build-linux-artifacts.sh" "$here"; then
  cat >&2 <<EOF
⚠ could not build Linux yokai/mugen artifacts — sandbox mode needs them at
  ~/.local/share/mugen/bin/. Fix the error above, then re-run ./install.sh
  (or ./scripts/build-linux-artifacts.sh). Host \`yokai\` without sandbox still works.
EOF
fi

# 3. Is cargo's bin dir on PATH? If not, the CLIs won't be callable by name.
missing=()
command -v mugen >/dev/null 2>&1 || missing+=(mugen)
command -v yokai >/dev/null 2>&1 || missing+=(yokai)
command -v shinju >/dev/null 2>&1 || missing+=(shinju)
if [ ${#missing[@]} -eq 0 ]; then
  echo "✓ installed: $(command -v mugen)"
  echo "✓ installed: $(command -v yokai)"
  echo "✓ installed: $(command -v shinju) (alias: sj)"
  echo "✓ shell helpers: ${bindir}/shinju.sh"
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
command -v gh >/dev/null 2>&1 || echo "⚠ gh not found — needed at runtime for shinju clone mode"
command -v git >/dev/null 2>&1 || echo "⚠ git not found — needed at runtime for shinju / yokai"

cat <<EOF

Next — from your repo root (where .mugen/ lives):
  mugen init             # config wizard → .mugen/config.yml
  /junji begin           # scaffold working files (in Claude Code)
  mugen doctor --probe   # verify tools + login
  yokai                  # drive the project (gated phases allowed)

For shinju (cd into new worktrees), add to your shell rc:
  source ${bindir}/shinju.sh
EOF

# ──────────────────────────────────────────────────────────────────────────────
# Prefer /usr/local/bin (or another system dir)? Skip cargo install and copy the
# release binaries yourself:
#
#   cargo build --release
#   sudo install -m 0755 target/release/mugen /usr/local/bin/mugen
#   sudo install -m 0755 target/release/yokai /usr/local/bin/yokai
#   sudo install -m 0755 target/release/shinju /usr/local/bin/shinju
#   sudo install -m 0755 target/release/sj /usr/local/bin/sj
#
# Remove later:  cargo uninstall mugen && cargo uninstall yokai && cargo uninstall shinju
