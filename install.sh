#!/usr/bin/env bash
#
# install.sh — install `yokai` from this source checkout (for contributors).
#
# Most people should install a release instead:
#
#   brew install getkoi/tap/koi                     # macOS (installs `yokai`)
#   curl --proto '=https' --tlsv1.2 -LsSf \
#     https://github.com/getkoi/koi/releases/latest/download/yokai-installer.sh | sh
#   npx skills add getkoi/koi --skill junji         # the method skill
#
# This script runs `cargo install`, which compiles a release build into cargo's
# bin dir (~/.cargo/bin). Re-run any time to upgrade in place.
#
#   ./install.sh                            # build + install yokai
#   ./install.sh --with-sandbox-artifacts   # also build the Linux sandbox ELF
#   ./install.sh --dry-run                  # print what would run
#
# Sandbox mode downloads the Linux yokai matching a released version on first
# launch (ADR-0064). An unreleased dev build has no such asset: build it with
# --with-sandbox-artifacts (or scripts/build-linux-artifacts.sh), or point
# YOKAI_LINUX_BINARY at a Linux yokai ELF.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

with_sandbox=0
dry_run=0
for arg in "$@"; do
  case "$arg" in
    --with-sandbox-artifacts) with_sandbox=1 ;;
    --dry-run) dry_run=1 ;;
    -h | --help)
      sed -n '3,21p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "✗ unknown option: $arg (try --help)" >&2
      exit 2
      ;;
  esac
done

run() {
  if [ "$dry_run" -eq 1 ]; then
    printf '+ %s\n' "$*"
  else
    "$@"
  fi
}

# 1. Required to build: a Rust toolchain.
if ! command -v cargo >/dev/null 2>&1; then
  cat >&2 <<EOT
✗ cargo not found. Install Rust (https://rustup.rs), or install a release:
    brew install getkoi/tap/koi
    curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/latest/download/yokai-installer.sh | sh
EOT
  exit 1
fi

# 2. Build + install. --force makes re-runs upgrade rather than error out.
echo "▸ installing yokai from ${here} (release build) …"
run cargo install --path "$here/crates/yokai" --force

bindir="${CARGO_HOME:-$HOME/.cargo}/bin"

# 3. Optional: Linux ELF for sandbox mode from this checkout (ADR-0064).
if [ "$with_sandbox" -eq 1 ]; then
  echo "▸ building the Linux sandbox yokai …"
  if ! run bash "$here/scripts/build-linux-artifacts.sh" "$here"; then
    cat >&2 <<EOT
⚠ could not build the Linux yokai. Fix the error above and re-run
  ./install.sh --with-sandbox-artifacts. Host \`yokai\` without the sandbox still works.
EOT
  fi
fi

# 4. Is cargo's bin dir on PATH? If not, yokai won't be callable by name.
if [ "$dry_run" -eq 0 ]; then
  if command -v yokai >/dev/null 2>&1; then
    echo "✓ installed: $(command -v yokai)"
  else
    cat >&2 <<EOT
⚠ yokai was installed to ${bindir}, but that directory isn't on your PATH.
  Add it (then restart your shell):

    echo 'export PATH="${bindir}:\$PATH"' >> ~/.zshrc
EOT
  fi
fi

# 5. Runtime dependencies — not needed to build, but needed to run a real phase.
command -v node >/dev/null 2>&1 || echo "⚠ node not found — needed at runtime for the Claude and Codex ACP adapters and Junji's board script (Cursor needs none)"
command -v git >/dev/null 2>&1 || echo "⚠ git not found — needed at runtime for yokai"

cat <<EOT

Next:
  npx skills add getkoi/koi --skill junji   # the method skill for your coding agent
  npx skills add getkoi/koi --skill yokai   # optional Yokai helper skill
  yokai doctor                              # check tools, skills and project files
EOT
