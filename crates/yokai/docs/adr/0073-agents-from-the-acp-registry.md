# 0073 — Agents come from the ACP registry, installed explicitly by koi

Status: accepted. Replaces the hand-written per-agent launch recipes in Tori
(`agent_command`, the `npx -y` fallback, `preflight::adapter_tool`). Keeps
Tori's posture from [ADR-0066](0066-autonomous-permission-and-non-retention.md):
Tori has no network.

## Context

Tori held one recipe per agent: `cursor-agent acp`, `opencode acp`, and for
Claude Code and Codex the Node adapter from `PATH`, otherwise
`npx -y @agentclientprotocol/<adapter>` with no version. Each new agent meant a
code change. The unpinned `npx` downloaded whatever was newest, during a run,
with the developer's credentials in its environment.

The public ACP registry
(`https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json`) lists
each agent's release: binary archives per platform (often with a sha256), an
`npx` package, or a `uvx` package, plus the command and arguments that start
ACP. Zed installs agents from it.

## Decision

**Resolution.** For an agent name, the run-time resolver (koi-shared
`acp_agents`, used by yokai's `agent_launch`) tries, in order:

1. the developer's own ACP binary on `PATH` (`claude-agent-acp`, `codex-acp`,
   `cursor-agent acp`, `opencode acp`). It always wins;
2. an install made by `koi agents install`, read from its record;
3. otherwise a typed "not installed" error that names `koi agents install <name>`.
   Tori maps it to `AgentNotFound`, so the tier walk and doctor treat it like a
   missing adapter.

Names accepted: the aliases `claude`, `codex`, `cursor`, `opencode`,
`antigravity` (mapped to `claude-acp`, `codex-acp`, `cursor`, `opencode`,
`antigravity-acp`), and any raw registry id. The five aliases are **verified**;
any other id works but is labelled **unverified** in `list`, doctor and the
wizard. Google's agent is Antigravity. Gemini CLI is not added.

**The Tori boundary.** Tori gets a `ResolveAgent` from its caller and receives
an `AgentLaunch { program, args, env }` for each name. It checks the launch
(absolute program, bounded argv and env) and spawns it without a shell. Tori has
no recipes, no `PATH` lookup, no registry client and no download code.

**Explicit installs only.** `koi agents list | install | update | remove`. A run
never downloads, installs or upgrades an agent. `update` is explicit too: the
record keeps the installed version, and doctor (koi and yokai) says when the
cached registry has a newer one.

**Checksums fail closed.** Every downloaded archive is checked against a sha256:

- the registry's `sha256` when present;
- otherwise, for a GitHub release asset, the `digest` the GitHub release API
  publishes (as Zed does);
- otherwise the install is refused, with a clear message. The developer can
  still put the agent's own binary on `PATH`.

npm agents install with `npm install --prefix <staging> --ignore-scripts
--save-exact <name>@<exact version>`. koi records the lockfile's `sha512`
integrity and refuses if npm gives none. `uvx` agents are refused: there is no
checksum koi can verify for them.

**Installer.** HTTPS only (redirects too), through the existing curl wrapper
with size and time limits. Supported formats: zip, tar.gz/tgz, tar.bz2/tbz2 and
a raw binary. Installer formats (dmg, pkg, msi, exe, deb, rpm, AppImage) are
refused and no install script runs. Archive entries with `..`, absolute paths,
links or devices are refused. Each install is staged, then renamed into
`<agents dir>/<id>/v_<version>/`, and `installed.json` is written last, so an
interrupted install leaves no half-installed version. A version a running yokai
holds (a shared lease file) is never deleted by `update` or `remove`; it is
cleaned up on a later run of either.

**Locations.** The agents dir is `$KOI_AGENTS_DIR`, else
`$XDG_DATA_HOME/koi/agents`, else `~/.local/share/koi/agents`. The registry is
cached in koi's cache dir for 6 hours, validated before it is written, and used
offline when the network is down.

**Registry validation.** The document is size-capped. Ids, versions, URLs,
commands, args and env are checked. An entry that fails is skipped (or just that
platform target is dropped). Env names that steer a loader or interpreter
(`PATH`, `LD_*`, `DYLD_*`, `NODE_OPTIONS`, …) are refused. On a musl host a
glibc build is never chosen.

## Why

- New agents come from the registry, not from a Tori release.
- No unpinned code runs: binaries are checksummed, npm packages are pinned to an
  exact version with scripts off, and nothing installs mid-run.
- `PATH` wins, so a developer who manages an agent another way keeps control.
- Tori stays network-free, which keeps its security surface small.

## Consequences

- An agent with no trustworthy checksum (today Cursor, among others) cannot be
  installed by koi. Its own binary on `PATH` still works.
- Claude Code and Codex no longer fall back to `npx`. Without the adapter on
  `PATH`, run `koi agents install claude` (or `codex`).
- An archive that relies on symlinks is refused.
- The sandbox VM image does not use the registry: its Dockerfile installs the
  adapters with npm, and `command -v` checks them.
- Sensors in `crates/tori/tests/architecture.rs` guard the invariants: Tori has
  no install or registry code, no run-time path installs, and no `npx -y` runs an
  unpinned package anywhere in the workspace.
