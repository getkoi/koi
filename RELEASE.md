# Releasing koi

How to cut a tagged GitHub Release of the macOS `koi` + `yokai` binaries and
(optionally) bump the Homebrew tap. The automation lives in
[`.github/workflows/release.yml`](.github/workflows/release.yml).

**First release:** merge this machinery, run a `workflow_dispatch` dry build to
confirm packaging is green, *then* cut `v0.1.0`. Do not push the tag until the
dry run succeeds.

## What a release publishes

| Asset | Contents |
|-------|----------|
| `koi-vX.Y.Z-aarch64-apple-darwin.tar.gz` | `koi` + `yokai` (Apple Silicon) |
| `koi-vX.Y.Z-x86_64-apple-darwin.tar.gz` | `koi` + `yokai` (Intel) |
| `SHA256SUMS` | SHA-256 of both archives |

Homebrew consumers install via the tap:

```bash
brew tap getkoi/tap
brew install koi
```

## Pre-tag checklist

1. Bump every workspace crate `version` in `crates/*/Cargo.toml` to `X.Y.Z`
   (keep them in lockstep).
2. Move `[Unreleased]` notes in [`CHANGELOG.md`](CHANGELOG.md) under
   `## [X.Y.Z] - YYYY-MM-DD`, and leave a fresh empty `[Unreleased]` section.
3. Commit on `main` (or the release branch you merge).
4. Confirm [`LICENSE`](LICENSE) is present (required for Homebrew).

## Cut the release

```bash
git tag -a vX.Y.Z -m "Release vX.Y.Z"
git push origin vX.Y.Z
```

Pushing the annotated tag runs the Release workflow:

1. `cargo test --workspace`
2. Release-build `koi` + `yokai` for `aarch64-apple-darwin` and
   `x86_64-apple-darwin` (cross-compile from the arm64 runner)
3. Package archives + `SHA256SUMS`
4. Create the GitHub Release with notes from the matching CHANGELOG section
   (falls back to `[Unreleased]` if the version section is missing)
5. If `HOMEBREW_TAP_TOKEN` is set, rewrite
   [`getkoi/homebrew-tap`](https://github.com/getkoi/homebrew-tap)
   `Formula/koi.rb` and push

### Dry run (no release)

From the Actions UI, run **Release** via `workflow_dispatch` on a branch. That
builds and uploads workflow artifacts but does **not** create a GitHub Release
or touch the tap (only tag refs `refs/tags/v*` publish).

## Homebrew tap secret

Create a fine-grained PAT (or classic PAT) with **Contents: Read and write** on
`getkoi/homebrew-tap` only. Store it as the repository secret
`HOMEBREW_TAP_TOKEN` on `getkoi/koi`.

If the secret is missing, the GitHub Release still publishes; the tap-bump step
logs a skip message. Update the formula manually:

```bash
# After the release assets exist:
ARM_SHA=$(curl -fsSL \
  "https://github.com/getkoi/koi/releases/download/vX.Y.Z/SHA256SUMS" \
  | awk '/aarch64-apple-darwin/{print $1}')
INTEL_SHA=$(curl -fsSL \
  "https://github.com/getkoi/koi/releases/download/vX.Y.Z/SHA256SUMS" \
  | awk '/x86_64-apple-darwin/{print $1}')

git clone git@github.com:getkoi/homebrew-tap.git
cd homebrew-tap
python3 /path/to/koi/scripts/write-homebrew-formula.py Formula/koi.rb \
  --version X.Y.Z \
  --arm-sha "$ARM_SHA" \
  --intel-sha "$INTEL_SHA"
git commit -am "koi X.Y.Z"
git push
```

## Install paths (for docs)

| Path | Command |
|------|---------|
| **Preferred (macOS)** | `brew tap getkoi/tap && brew install koi` |
| From source | clone this repo, then `./install.sh` |
| Method skills | `npx skills add getkoi/koi` |

`tengu` / `amabie` standalone binaries are not shipped on the release; install
from source with `cargo install --path crates/tengu` when needed.
