#!/usr/bin/env bash
#
# package-skills.sh — build koi-skills.tar.gz and koi-skills.tar.gz.sha256, the skills archive
# every release publishes next to the binaries (dist extra artifacts, see dist-workspace.toml).
# `koi setup` and `koi update` download both, verify the sha256 and copy the skills, so installed
# skills always match the binary version.
#
#   bash scripts/package-skills.sh [OUTPUT]   # default: ./koi-skills.tar.gz (+ OUTPUT.sha256)
#
# The archive holds junji/, yokai/ and baku/ at its root, exactly as skills/ has them.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-koi-skills.tar.gz}"
case "$out" in
  /*) ;;
  *) out="$PWD/$out" ;;
esac

# No macOS extended attributes, so the archive only carries the skills.
export COPYFILE_DISABLE=1
tar -C "$here/skills" --exclude '.DS_Store' -czf "$out" junji yokai baku

if command -v sha256sum >/dev/null 2>&1; then
  hash="$(sha256sum "$out" | cut -d' ' -f1)"
else
  hash="$(shasum -a 256 "$out" | cut -d' ' -f1)"
fi
printf '%s  %s\n' "$hash" "$(basename "$out")" >"$out.sha256"
echo "$out"
