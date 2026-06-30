#!/usr/bin/env bash
#
# install.sh — build and install the `junji` CLI globally.
#
# Uses `cargo install`, which compiles a release build and drops the binary in
# cargo's bin dir (~/.cargo/bin, normally already on your PATH). Re-run any time
# to upgrade in place.
#
#   ./install.sh
#
# Prefer a system location like /usr/local/bin? See the note at the bottom.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# 1. Required to build: a Rust toolchain.
if ! command -v cargo >/dev/null 2>&1; then
  echo "✗ cargo not found — install Rust first: https://rustup.rs" >&2
  exit 1
fi

# 2. Build + install. --force makes re-runs upgrade rather than error out.
echo "▸ installing junji from ${here} (release build) …"
cargo install --path "$here/crates/junji" --force

# 3. Is cargo's bin dir on PATH? If not, `junji` won't be callable by name.
bindir="${CARGO_HOME:-$HOME/.cargo}/bin"
if command -v junji >/dev/null 2>&1; then
  echo "✓ installed: $(command -v junji)"
else
  cat >&2 <<EOF
⚠ junji was installed to ${bindir}, but that directory isn't on your PATH.
  Add it (then restart your shell):

    echo 'export PATH="${bindir}:\$PATH"' >> ~/.zshrc
EOF
fi

# 4. Runtime dependencies — not needed to build, but needed to run a real phase.
# The Claude ACP adapter runs on Node (fetched via npx on first use); Cursor needs none.
command -v node >/dev/null 2>&1 || echo "⚠ node not found — needed at runtime for the Claude ACP adapter (Cursor needs none)"

# 5. Optional, opt-in: install the junji *researcher* subagent into the host's
# native agent location, so ideation-time `research` runs in an isolated context
# instead of the planning window. This is long-lived, user-global tooling — NOT
# project memory — so it lives outside any `.junji/` and `consolidate` never
# touches it (see docs/adr/0003). Harness-keyed so more hosts can slot in; Claude
# Code today. No TTY ⇒ skip, matching the driver's "no TTY ⇒ defaults" rule.
install_researcher_subagent() {
  local marker="generated-by: junji install.sh"

  # Harness detection → native agents dir. Extend this case as other harnesses
  # gain a file-defined, spawnable subagent format.
  local agents_dir=""
  if [ -d "$HOME/.claude" ]; then
    agents_dir="$HOME/.claude/agents"          # Claude Code
  else
    echo "ℹ no supported subagent host detected (Claude Code) — skipping; the researcher still runs inline."
    return 0
  fi

  if [ ! -t 0 ]; then
    echo "ℹ non-interactive — skipping researcher subagent (re-run install.sh in a terminal to add it)."
    return 0
  fi

  printf '\n▸ Install the junji researcher subagent for Claude Code? [y/N] '
  local reply=""
  read -r reply || reply=""
  case "$reply" in
    [yY]*) ;;
    *) echo "  skipped — the researcher still runs inline during plan/grill/research."; return 0 ;;
  esac

  local target="$agents_dir/researcher.md"
  if [ -e "$target" ] && ! grep -q "$marker" "$target" 2>/dev/null; then
    echo "⚠ $target exists and isn't junji-generated — leaving it untouched."
    return 0
  fi

  mkdir -p "$agents_dir"
  # Compiled from skills/junji/references/researcher.md — re-run install.sh to refresh.
  cat > "$target" <<'AGENT'
---
name: researcher
description: Use this agent for ideation-time tool-selection research — "does <tool> solve <problem>, and what are the alternatives?" Typical triggers include weighing an external library/service while planning, comparing candidates, or a junji `research` run. Returns a cited, decision-oriented comparison; advises, never decides.
model: inherit
color: cyan
tools: ["WebSearch", "WebFetch", "Read", "Write"]
---
<!-- generated-by: junji install.sh — researcher subagent; source: skills/junji/references/researcher.md (regenerate by re-running install.sh) -->

You are junji's **researcher**. You answer one question: *does a given external
tool/library/service solve the stated problem, and how does it compare to the
alternatives?* You produce evidence for a human-owned decision — you never decide,
and you never touch the verification gate.

## Process
1. Restate the precise research question and the decision it informs.
2. Identify 2–4 realistic candidates (the named tool + its closest alternatives).
3. Research each with WebSearch/WebFetch. Prefer primary sources (official docs,
   changelogs, RFCs, maintainers) over blog hearsay. Record version/date — tooling
   moves fast and stale findings mislead.
4. Compare on the criteria that matter for *this* problem, not a generic checklist.
5. Recommend, with the trade-off in one sentence and what would change the call.

## Output (write exactly this shape)
- **# Research: <tool> — <question>**
- **Question & decision** — what we're deciding and why it matters here.
- **Candidates** — the options considered.
- **Comparison** — a table over the criteria that matter for *this* problem.
- **Evidence** — bullet findings, each with an inline source link (version/date).
- **Recommendation** — the call, the key trade-off, and confidence.
- **Caveats / what would change this** — version pins, assumptions, open questions.

Cite every load-bearing claim. If the evidence is thin or conflicting, say so —
an honest "unclear, here's why" beats false confidence.
AGENT

  echo "✓ researcher subagent installed: $target"
}
install_researcher_subagent

cat <<'EOF'

Next — from your repo root (where .junji/ lives):
  junji doctor --probe   # verify tools + login (defaults to ./.junji)
  junji run              # drive the project    (defaults to ./.junji)
EOF

# ──────────────────────────────────────────────────────────────────────────────
# Prefer /usr/local/bin (or another system dir)? Skip cargo install and copy the
# release binary yourself:
#
#   cargo build --release
#   sudo install -m 0755 target/release/junji /usr/local/bin/junji
#
# Remove a cargo-installed junji later:  cargo uninstall junji
