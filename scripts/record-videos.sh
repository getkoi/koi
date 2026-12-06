#!/usr/bin/env bash
#
# record-videos.sh — re-record the site's usage videos (site/public/media/) from the VHS tapes in
# examples/videos/, against a fresh copy of examples/demo-orders-export/.
#
#   bash scripts/record-videos.sh            # every tape
#   bash scripts/record-videos.sh home-plan  # only the named tapes
#
# Needs vhs (with ttyd), ffmpeg and jq. Everything runs under a throwaway HOME inside a temporary
# work directory (KOI_VIDEO_WORK to choose it): koi and yokai are installed there from the release
# in .release-please-manifest.json (KOI_VIDEO_VERSION to override), and the demo repository is
# copied there and made its own Git repository. The real HOME, its agent config and this checkout's
# Git history are never touched.
#
# KOI_VIDEO_LOCAL=1 replaces the released koi with one built from this checkout (cargo build
# --release -p koi), to record what a release does not have yet. Skills and yokai still come from
# the release, so the checkout must be at the released version.
#
# Tapes declare what they need in header comments:
#   # home: fresh | koi | installed
#                                fresh = no koi yet (the tape installs it); koi = koi installed,
#                                `koi setup` not run; default installed
#   # poster: <seconds>          the frame, in the final video, used as the poster (negative: from the end)
#   # speed: <factor>            play back this many times faster (default 1)
#   # fit: <seconds>             instead of speed: play back as fast as needed to last this long
#   # agent: required            needs a working coding agent; skipped unless ANTHROPIC_API_KEY is set
#
# Each tape becomes <name>.webm (VP9), <name>.mp4 (H.264) and <name>.webp (poster), desaturated so
# the cockpit's light palette comes out in the site's greys. See examples/videos/README.md.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tapes="$here/examples/videos"
media="$here/site/public/media"

for tool in vhs ffmpeg jq git bun; do
  command -v "$tool" >/dev/null || { echo "record-videos: $tool is required" >&2; exit 1; }
done
# Posters are WebP; ffmpeg builds often lack libwebp, so use sharp like the site's other art tools.
[ -d "$here/site/node_modules/sharp" ] || (cd "$here/site" && bun add --no-save sharp@0.35.4)

version="${KOI_VIDEO_VERSION:-$(jq -r '."."' "$here/.release-please-manifest.json")}"
work="${KOI_VIDEO_WORK:-$(mktemp -d)}"
mkdir -p "$work" "$media"
work="$(cd "$work" && pwd -P)"
echo "record-videos: koi $version, working in $work"

# Throwaway identity: nothing below reads or writes the real HOME.
# Drop the real ~/.cargo/bin from PATH so a koi or yokai installed there can never answer.
real_path="$(printf '%s' "$PATH" | tr ':' '\n' | grep -vx "$HOME/.cargo/bin" | paste -sd: -)"
export KOI_NO_MODIFY_PATH=1 YOKAI_NO_MODIFY_PATH=1 YOKAI_THEME=hiru
export GIT_AUTHOR_NAME=demo GIT_AUTHOR_EMAIL=demo@example.invalid
export GIT_COMMITTER_NAME=demo GIT_COMMITTER_EMAIL=demo@example.invalid
use_home() {
  export HOME="$1" CARGO_HOME="$1/.cargo"
  export PATH="$CARGO_HOME/bin:$real_path"
  mkdir -p "$HOME"
}

installer="https://github.com/getkoi/koi/releases/download/v$version/koi-installer.sh"
local_koi=""
if [ -n "${KOI_VIDEO_LOCAL:-}" ]; then
  (cd "$here" && cargo build --release --locked -p koi)
  local_koi="$here/target/release/koi"
fi
# Install koi into the current HOME: the release's, then this checkout's over it when asked.
install_koi() {
  curl --proto '=https' --tlsv1.2 -LsSf "$installer" | sh -s -- --quiet
  [ -z "$local_koi" ] || cp "$local_koi" "$CARGO_HOME/bin/koi"
}
installed_home="$work/home"
if [ ! -x "$installed_home/.cargo/bin/yokai" ]; then
  use_home "$installed_home"
  install_koi
  koi setup --yes </dev/null
fi
[ -z "$local_koi" ] || cp "$local_koi" "$installed_home/.cargo/bin/koi"

# A fresh copy of the demo repository, committed, at $work/<name>/orders-export.
stage() {
  local dest="$work/$1/orders-export"
  rm -rf "$work/$1"
  mkdir -p "$work/$1"
  cp -R "$here/examples/demo-orders-export" "$dest"
  git -C "$dest" init -q -b main
  git -C "$dest" add -A
  git -C "$dest" commit -qm "chore: start the weekly orders export"
  echo "$dest"
}

header() { sed -n "s/^# $2: *//p" "$1" | head -1; }

run_tape() {
  local tape="$1" out="$2"
  # Tapes may say {{VERSION}}; VHS has no variables, so render a copy.
  sed "s/{{VERSION}}/$version/g" "$tape" >"$work/current.tape"
  (cd "$here" && vhs -q "$work/current.tape" -o "$out")
}

encode() {
  local name="$1" raw="$2" speed="$3" poster="$4"
  local vf="hue=s=0,setpts=PTS/$speed,fps=24,format=yuv420p"
  ffmpeg -loglevel error -y -i "$raw" -an -vf "$vf" \
    -c:v libvpx-vp9 -b:v 0 -crf 42 -row-mt 1 -deadline good -cpu-used 2 \
    "$media/$name.webm"
  ffmpeg -loglevel error -y -i "$raw" -an -vf "$vf" \
    -c:v libx264 -preset veryslow -crf 30 -tune stillimage -profile:v high \
    -movflags +faststart "$media/$name.mp4"
  local seconds
  seconds="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$media/$name.mp4")"
  # A negative poster time counts back from the end; never past the last frame.
  poster="$(awk -v p="$poster" -v d="$seconds" 'BEGIN { t = p < 0 ? d + p : p; if (t > d - 0.5) t = d - 0.5; print (t < 0 ? 0 : t) }')"
  ffmpeg -loglevel error -y -ss "$poster" -i "$media/$name.mp4" -frames:v 1 "$work/$name.png"
  (cd "$here/site" && bun -e 'await require("sharp")(process.argv[1]).webp({ quality: 82 }).toFile(process.argv[2])' \
    "$work/$name.png" "$media/$name.webp")
  printf '%-18s %5.1fs  webm %5s KB  mp4 %5s KB  poster %4s KB\n' "$name" "$seconds" \
    "$(($(wc -c <"$media/$name.webm") / 1024))" "$(($(wc -c <"$media/$name.mp4") / 1024))" \
    "$(($(wc -c <"$media/$name.webp") / 1024))"
}

names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for tape in "$tapes"/*.tape; do
    base="$(basename "$tape" .tape)"
    [ "$base" = settings ] && continue
    names+=("$base")
  done
fi

for name in "${names[@]}"; do
  tape="$tapes/$name.tape"
  [ -f "$tape" ] || { echo "record-videos: no tape $tape" >&2; exit 1; }
  if [ "$(header "$tape" agent)" = required ] && [ -z "${ANTHROPIC_API_KEY:-}" ]; then
    echo "record-videos: skipping $name (needs a coding agent; set ANTHROPIC_API_KEY)"
    continue
  fi
  case "$(header "$tape" home)" in
    fresh | koi)
      use_home "$work/$name-home"
      rm -rf "${HOME:?}"/* "$HOME"/.[!.]* 2>/dev/null || true
      [ "$(header "$tape" home)" = fresh ] || install_koi
      ;;
    *) use_home "$installed_home" ;;
  esac
  KOI_VIDEO_REPO="$(stage "$name")"
  export KOI_VIDEO_REPO
  run_tape "$tape" "$work/$name.mp4"
  speed="$(header "$tape" speed | grep . || echo 1)"
  fit="$(header "$tape" fit)"
  if [ -n "$fit" ]; then
    raw="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$work/$name.mp4")"
    speed="$(awk -v d="$raw" -v f="$fit" 'BEGIN { s = d / f; print (s < 1 ? 1 : s) }')"
  fi
  encode "$name" "$work/$name.mp4" "$speed" "$(header "$tape" poster | grep . || echo 1)"
done
