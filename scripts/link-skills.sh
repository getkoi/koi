#!/usr/bin/env bash
set -euo pipefail

# Symlinks every skill in this repo into ~/.claude/skills so the local Claude
# Code CLI can load them while you develop. Idempotent — re-run after adding a
# skill. Existing real directories with the same name are left untouched.

REPO="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$HOME/.claude/skills"

# Refuse to run if ~/.claude/skills is itself a symlink pointing into this repo
# (that would link skills into themselves).
if [ -L "$DEST" ]; then
  link_target="$(readlink "$DEST")"
  case "$link_target" in
    /*) resolved="$link_target" ;;
    *)  resolved="$(cd "$(dirname "$DEST")" && cd "$link_target" 2>/dev/null && pwd || echo "$link_target")" ;;
  esac
  case "$resolved" in
    "$REPO" | "$REPO"/*)
      echo "error: $DEST is a symlink into this repo ($resolved)." >&2
      echo "Remove it (rm \"$DEST\") and re-run; this script recreates it as a real dir." >&2
      exit 1
      ;;
  esac
fi

mkdir -p "$DEST"

find "$REPO/skills" -name SKILL.md -not -path '*/node_modules/*' -print0 |
  while IFS= read -r -d '' skill_md; do
    src="$(dirname "$skill_md")"
    name="$(basename "$src")"
    target="$DEST/$name"

    # Don't clobber a real directory the user may have created themselves.
    if [ -e "$target" ] && [ ! -L "$target" ]; then
      echo "skip $name: $target exists and is not a symlink (left untouched)" >&2
      continue
    fi

    ln -sfn "$src" "$target"
    echo "linked $name -> $src"
  done
