# 0064 — Download the release Linux yokai for sandboxes

Status: accepted. Amends [0024](0024-apple-container-sandbox-backend.md) and
[0027](0027-repo-owned-sandbox-image.md): the launcher still copies only Yokai into the
VM, but no longer builds it from a koi checkout.

## Decision

The sandbox launcher needs a Linux `yokai` ELF of the same version as the host
binary. Releases publish static musl builds
(`yokai-{aarch64,x86_64}-unknown-linux-musl.tar.xz` plus `.sha256`), so the launcher
resolves the ELF in this order:

1. `YOKAI_LINUX_BINARY` — an explicit path. It wins over everything else and is
   meant for dev builds and offline mirrors.
2. A cached download for this version: `<data>/bin/yokai-linux-<arch>-v<version>`.
3. A download of
   `https://github.com/getkoi/koi/releases/download/v<version>/yokai-<arch>-unknown-linux-musl.tar.xz`.
   The launcher fetches the matching `.sha256` too, refuses a mismatch, unpacks
   `yokai-<target>/yokai` and caches it under the versioned name.
4. A local build at `<data>/bin/yokai-linux-<arch>`, as written by
   `scripts/build-linux-artifacts.sh`. It is used only when the download fails,
   for example a dev build whose version has no release, or no network.

`<data>` is `$KOI_DATA_DIR`, else `~/.local/share/koi`. `<arch>` is the host
architecture, because sbx and Apple Container VMs run the host's: Apple silicon
uses `aarch64`, Intel uses `x86_64`. Other architectures have no release asset
and must use the override.

When nothing works, the error names the URL it tried and the three ways out:
build with `scripts/build-linux-artifacts.sh`, set `YOKAI_LINUX_BINARY`, or run
`yokai --host`. The launcher never runs the build script itself.

`yokai doctor` reports which source the next launch will use without touching the
network. Downloads go through a `Fetcher` trait (curl in production) so tests run
offline.

## Why

Building a Linux ELF needed Docker, sbx or Apple Container plus a Rust toolchain and
a koi checkout, often taking 10–20 minutes on first install. Homebrew and the shell
installer give users a binary with no checkout, so the old fallback could not run
for them at all. The release already contains the exact static ELF, and pinning to
the host's own version keeps host and VM behaviour identical.

The versioned cache name means an upgrade downloads the new ELF instead of reusing a
stale one. Preferring the release over the unversioned local build keeps old
`install.sh` artifacts from shadowing a newer release.

## Considered options

- **Keep building from a checkout on first launch** — rejected: needs a checkout and a
  container runtime, and is slow.
- **An HTTP and xz library in the binary** — rejected for now: curl and tar are on
  every supported host and keep the dependency tree small. Linux hosts need tar with
  xz support.
- **Bake yokai into the repo image** — rejected: the image is repo-owned (ADR-0027) and
  would drift from the host version.

## Consequences

- `install.sh` no longer builds sandbox artifacts unless asked with
  `--with-sandbox-artifacts`.
- Contributors running an unreleased version build the ELF once with
  `scripts/build-linux-artifacts.sh` or point `YOKAI_LINUX_BINARY` at one.
- First sandbox launch of a release needs network access to GitHub.
