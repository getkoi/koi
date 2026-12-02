#!/usr/bin/env bash
# Stage release assets for the current host. Publication is the workflow's final job.
set -euo pipefail
cd "$(dirname "$0")/.."
tag=${1:?usage: package-release.sh vVERSION OUTPUT_DIR}
out=${2:?supply an output directory}
version=${tag#v}
[[ "$tag" == "v$version" && "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Expected vMAJOR.MINOR.PATCH" >&2; exit 1; }
for manifest in plugin.json .codex-plugin/plugin.json .claude-plugin/plugin.json; do
  jq -e --arg version "$version" '.version == $version' "$manifest" >/dev/null
done
tr -d '\r' < skills/junji/SKILL.md | grep -Fx "  version: \"$version\"" >/dev/null
cargo metadata --manifest-path scripts/Cargo.toml --no-deps --locked --format-version 1 |
  jq -e --arg version "$version" '.packages[] | select(.name == "junji-tools" and .version == $version)' >/dev/null
export CARGO_TARGET_DIR="$PWD/scripts/target"
cargo build --locked --release --manifest-path scripts/Cargo.toml
host=$(rustc -vV | tr -d '\r' | sed -n 's/^host: //p')
exe=junji-tools
case "$host" in *windows*) exe=junji-tools.exe ;; esac
"$CARGO_TARGET_DIR/release/$exe" check-package
mkdir -p "$out"
tar -czf "$out/junji-tools-$tag-$host.tar.gz" -C "$CARGO_TARGET_DIR/release" "$exe"
if [[ "${PACKAGE_SKILL:-1}" == 1 ]]; then
  tar -czf "$out/junji-skill-$tag.tar.gz" -C skills junji
fi
