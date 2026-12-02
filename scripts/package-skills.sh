#!/usr/bin/env bash
#
# package-skills.sh — build koi-skills.tar.gz, the skills archive every release publishes
# next to the binaries (dist extra-artifact, see dist-workspace.toml). `koi setup` and
# `koi update` copy skills from it, so installed skills always match the binary version.
#
#   bash scripts/package-skills.sh [OUTPUT]   # default: ./koi-skills.tar.gz
#
# The archive holds junji/ and yokai/ at its root, exactly as skills/ has them.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-koi-skills.tar.gz}"
case "$out" in
  /*) ;;
  *) out="$PWD/$out" ;;
esac

# Stable ordering and no macOS extended attributes, so the archive only carries the skills.
export COPYFILE_DISABLE=1
tar -C "$here/skills" --exclude '.DS_Store' -czf "$out" junji yokai
echo "$out"
