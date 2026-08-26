#!/usr/bin/env bash
#
# build-linux-artifacts.sh — produce Linux ELFs for sandbox mode (ADR-0024 / ADR-0027).
#
# Writes:
#   ${KOI_DATA_DIR:-$HOME/.local/share/koi}/bin/yokai-linux-<arch>
#   ${KOI_DATA_DIR:-$HOME/.local/share/koi}/bin/koi-linux-<arch>
#
# On Linux hosts, builds natively.
# On macOS (and other non-Linux): a running Docker daemon wins. If the `docker`
# CLI is on PATH but the daemon is down, this script stops rather than creating
# an sbx VM (whose bundled mkfs.ext4 trips macOS Gatekeeper). With no Docker
# CLI, it tries `sbx`, then Apple `container` (ADR-0024).
#
# Usage:
#   ./scripts/build-linux-artifacts.sh [REPO_ROOT]
#
set -euo pipefail

repo="${1:-}"
if [ -z "$repo" ]; then
  repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fi
repo="$(cd "$repo" && pwd)"

if [ ! -f "$repo/Cargo.toml" ] || [ ! -d "$repo/crates/yokai" ]; then
  echo "✗ not a koi workspace: $repo" >&2
  exit 1
fi

share="${KOI_DATA_DIR:-$HOME/.local/share/koi}"
bin_dst="$share/bin"
mkdir -p "$bin_dst"

arch="$(uname -m)"
case "$arch" in
  arm64) arch=aarch64 ;;
esac

install_one() {
  local name="$1" src="$2"
  local dest="$bin_dst/${name}-linux-${arch}"
  cp "$src" "$dest"
  chmod +x "$dest"
  echo "✓ $dest"
}

os="$(uname -s)"
if [ "$os" = "Linux" ]; then
  echo "▸ building linux artifacts natively …"
  cargo build -p yokai -p koi --release --manifest-path "$repo/Cargo.toml"
  install_one yokai "$repo/target/release/yokai"
  install_one koi "$repo/target/release/koi"
  exit 0
fi

build_via_docker() {
  case "$arch" in
    aarch64) platform=linux/arm64 ;;
    x86_64) platform=linux/amd64 ;;
    *)
      echo "✗ unsupported arch for sandbox artifacts: $arch" >&2
      return 1
      ;;
  esac

  echo "▸ building linux artifacts via Docker (${platform}) …"
  # Use bash -c (not -lc): a login shell drops /usr/local/cargo/bin from PATH
  # in the official rust image, which yields `cargo: command not found`.
  docker run --rm \
    --platform "$platform" \
    -v "$repo:/src:ro" \
    -v "$bin_dst:/out" \
    -e "ARCH=${arch}" \
    -w /src \
    rust:1-bookworm \
    bash -c '
      set -euo pipefail
      export PATH="/usr/local/cargo/bin:${PATH}"
      export DEBIAN_FRONTEND=noninteractive
      apt-get update -qq
      apt-get install -y -qq build-essential pkg-config >/dev/null
      export CARGO_TARGET_DIR=/tmp/koi-target
      cargo build -p yokai -p koi --release
      cp /tmp/koi-target/release/yokai "/out/yokai-linux-${ARCH}"
      cp /tmp/koi-target/release/koi "/out/koi-linux-${ARCH}"
      chmod +x "/out/yokai-linux-${ARCH}" "/out/koi-linux-${ARCH}"
    '
}

build_via_sbx() {
  local name="koi-linux-build-$$"
  echo "▸ building linux artifacts via sbx (sandbox ${name}) …"
  if [ "$os" = "Darwin" ]; then
    echo "  macOS may ask to open mkfs.ext4 or mkfs.erofs (Docker Sandboxes disk formatters). Click Open."
  fi

  cleanup() {
    sbx rm --force "$name" >/dev/null 2>&1 || true
  }
  trap cleanup EXIT

  # Direct-mount the koi checkout; shell kit keeps the VM idle for exec.
  sbx create --name "$name" --quiet shell "$repo" >/dev/null || return 1

  sbx exec -u root "$name" -- bash -lc '
    set -euo pipefail
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq build-essential pkg-config curl ca-certificates >/dev/null
  ' || return 1

  sbx exec "$name" -- bash -lc "
    set -euo pipefail
    if ! command -v cargo >/dev/null 2>&1; then
      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal
    fi
    # shellcheck source=/dev/null
    source \"\$HOME/.cargo/env\"
    export CARGO_TARGET_DIR=/tmp/koi-target
    cd $(printf '%q' "$repo")
    cargo build -p yokai -p koi --release
  " || return 1

  sbx cp "$name:/tmp/koi-target/release/yokai" "$bin_dst/yokai-linux-${arch}" || return 1
  sbx cp "$name:/tmp/koi-target/release/koi" "$bin_dst/koi-linux-${arch}" || return 1
  chmod +x "$bin_dst/yokai-linux-${arch}" "$bin_dst/koi-linux-${arch}" || return 1
  trap - EXIT
  cleanup
  return 0
}

build_via_container() {
  local name="koi-linux-build-$$"
  local cache="$share/linux-build"
  local cargo_home="$cache/cargo"
  local target_dir="$cache/target"
  mkdir -p "$cargo_home" "$target_dir"

  echo "▸ building linux artifacts via Apple container (${name}) …"
  echo "  (first run downloads crates + compiles — often 10–20+ min; later runs reuse $cache)"

  container system status >/dev/null 2>&1 || container system start || return 1

  cleanup() {
    container rm -f "$name" >/dev/null 2>&1 || true
  }
  trap cleanup EXIT

  # Persist CARGO_HOME + target on the host so we don't re-download/recompile every install.
  container run -d --name "$name" \
    -v "$repo:/src" \
    -v "$bin_dst:/out" \
    -v "$cargo_home:/cargo-home" \
    -v "$target_dir:/target" \
    -e CARGO_HOME=/cargo-home \
    -e CARGO_TARGET_DIR=/target \
    rust:1-bookworm \
    sleep infinity || return 1

  container exec "$name" bash -c '
    set -euo pipefail
    export PATH="/usr/local/cargo/bin:${PATH}"
    export DEBIAN_FRONTEND=noninteractive
    export CARGO_HOME="${CARGO_HOME:-/cargo-home}"
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/target}"
    apt-get update -qq
    apt-get install -y -qq build-essential pkg-config >/dev/null
    cd /src
    echo "▸ cargo build -p yokai -p koi --release …"
    cargo build -p yokai -p koi --release
    cp "$CARGO_TARGET_DIR/release/yokai" "/out/yokai-linux-'"${arch}"'"
    cp "$CARGO_TARGET_DIR/release/koi" "/out/koi-linux-'"${arch}"'"
    chmod +x "/out/yokai-linux-'"${arch}"'" "/out/koi-linux-'"${arch}"'"
  ' || return 1

  trap - EXIT
  cleanup
  return 0
}

docker_cli_present() {
  command -v docker >/dev/null 2>&1
}

docker_ready() {
  docker_cli_present && docker info >/dev/null 2>&1
}

# Prefer an explicit backend when set (docker | sbx | container).
# Otherwise: running Docker if the CLI is installed; sbx then Apple container
# only when Docker is not installed. Each builder must return non-zero on
# failure (do not rely on `set -e` inside `if build_via_*` — bash suppresses it).
try_build() {
  local backend="$1"
  case "$backend" in
    docker)
      docker_ready || return 1
      build_via_docker
      ;;
    sbx)
      command -v sbx >/dev/null 2>&1 || return 1
      build_via_sbx
      ;;
    container)
      command -v container >/dev/null 2>&1 || return 1
      build_via_container
      ;;
    *)
      return 1
      ;;
  esac
}

force_backend_hint() {
  cat >&2 <<EOF
  To build via sbx or Apple container instead:
    KOI_LINUX_BUILD_BACKEND=sbx ./scripts/build-linux-artifacts.sh
    KOI_LINUX_BUILD_BACKEND=container ./scripts/build-linux-artifacts.sh
EOF
}

built=0
if [ -n "${KOI_LINUX_BUILD_BACKEND:-}" ]; then
  if try_build "$KOI_LINUX_BUILD_BACKEND"; then
    built=1
  else
    echo "✗ KOI_LINUX_BUILD_BACKEND=${KOI_LINUX_BUILD_BACKEND} failed" >&2
    exit 1
  fi
elif docker_cli_present; then
  # Docker is installed: never silent-fallback to sbx (Gatekeeper on bundled
  # mkfs.ext4) or container. Honor KOI_LINUX_BUILD_BACKEND to override.
  if ! docker_ready; then
    cat >&2 <<EOF
✗ docker is installed but the daemon is not running.
  Start Docker Desktop (or the daemon), then re-run:
    ./scripts/build-linux-artifacts.sh
EOF
    force_backend_hint
    exit 1
  fi
  if try_build docker; then
    built=1
  else
    cat >&2 <<EOF
✗ Docker build of Linux yokai/koi failed.
  Fix the error above, then re-run ./scripts/build-linux-artifacts.sh
EOF
    force_backend_hint
    exit 1
  fi
else
  for backend in sbx container; do
    if try_build "$backend"; then
      built=1
      break
    fi
    echo "⚠ ${backend} build unavailable/failed — trying next …" >&2
  done
fi

if [ "$built" -eq 0 ]; then
  cat >&2 <<EOF
✗ could not build Linux yokai/koi on ${os}.
  Need a working Docker daemon, \`sbx\`, or Apple \`container\`. Re-run:
    ./scripts/build-linux-artifacts.sh
  Or force one backend: KOI_LINUX_BUILD_BACKEND=container ./scripts/build-linux-artifacts.sh
EOF
  exit 1
fi

echo "✓ linux artifacts in $bin_dst"
ls -la "$bin_dst"/yokai-linux-"$arch" "$bin_dst"/koi-linux-"$arch"
