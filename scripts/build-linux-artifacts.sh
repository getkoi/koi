#!/usr/bin/env bash
#
# build-linux-artifacts.sh — produce Linux ELFs for Docker Sandbox mode (ADR-0020).
#
# Writes:
#   ${MUGEN_DATA_DIR:-$HOME/.local/share/mugen}/bin/yokai-linux-<arch>
#   ${MUGEN_DATA_DIR:-$HOME/.local/share/mugen}/bin/mugen-linux-<arch>
#
# On Linux hosts, builds natively.
# On macOS (and other non-Linux), prefers `docker` if present; otherwise builds
# inside a throwaway `sbx` shell sandbox (no Docker Desktop CLI required).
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
  echo "✗ not a mugen workspace: $repo" >&2
  exit 1
fi

share="${MUGEN_DATA_DIR:-$HOME/.local/share/mugen}"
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
  cargo build -p yokai -p mugen --release --manifest-path "$repo/Cargo.toml"
  install_one yokai "$repo/target/release/yokai"
  install_one mugen "$repo/target/release/mugen"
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
      export CARGO_TARGET_DIR=/tmp/mugen-target
      cargo build -p yokai -p mugen --release
      cp /tmp/mugen-target/release/yokai "/out/yokai-linux-${ARCH}"
      cp /tmp/mugen-target/release/mugen "/out/mugen-linux-${ARCH}"
      chmod +x "/out/yokai-linux-${ARCH}" "/out/mugen-linux-${ARCH}"
    '
}

build_via_sbx() {
  local name="mugen-linux-build-$$"
  echo "▸ building linux artifacts via sbx (sandbox ${name}) …"

  cleanup() {
    sbx rm --force "$name" >/dev/null 2>&1 || true
  }
  trap cleanup EXIT

  # Direct-mount the mugen checkout; shell kit keeps the VM idle for exec.
  sbx create --name "$name" --quiet shell "$repo" >/dev/null

  sbx exec -u root "$name" -- bash -lc '
    set -euo pipefail
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq build-essential pkg-config curl ca-certificates >/dev/null
  '

  sbx exec "$name" -- bash -lc "
    set -euo pipefail
    if ! command -v cargo >/dev/null 2>&1; then
      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal
    fi
    # shellcheck source=/dev/null
    source \"\$HOME/.cargo/env\"
    export CARGO_TARGET_DIR=/tmp/mugen-target
    cd $(printf '%q' "$repo")
    cargo build -p yokai -p mugen --release
  "

  sbx cp "$name:/tmp/mugen-target/release/yokai" "$bin_dst/yokai-linux-${arch}"
  sbx cp "$name:/tmp/mugen-target/release/mugen" "$bin_dst/mugen-linux-${arch}"
  chmod +x "$bin_dst/yokai-linux-${arch}" "$bin_dst/mugen-linux-${arch}"
  trap - EXIT
  cleanup
}

if command -v docker >/dev/null 2>&1; then
  build_via_docker
elif command -v sbx >/dev/null 2>&1; then
  build_via_sbx
else
  cat >&2 <<EOF
✗ neither \`docker\` nor \`sbx\` found — needed to build Linux yokai/mugen on ${os}.
  Install Docker Sandboxes (\`sbx\`) and run \`sbx login\`, then re-run:
    ./scripts/build-linux-artifacts.sh
EOF
  exit 1
fi

echo "✓ linux artifacts in $bin_dst"
ls -la "$bin_dst"/yokai-linux-"$arch" "$bin_dst"/mugen-linux-"$arch"
