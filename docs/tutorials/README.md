# Tutorials

Walkthroughs for setting up **mugen** / **yokai** and optional sandboxes. The
reference manual is still [USAGE](../USAGE.md); the method verbs live in the
[junji GUIDE](../../skills/junji/GUIDE.md).

These tutorials use **opencode** as the coding agent. For `claude` or `cursor`,
the same steps apply — pick the agent in `mugen init` and use that agent’s login
flow (see USAGE → Logging in).

## Start here

| Tutorial | When |
|----------|------|
| [Mental model](mental-model.md) | How project home, `run/`, images, and backends fit together |
| [Cheatsheet](cheatsheet.md) | Copy-paste commands only |

## Project setup (host-first)

Isolation is off in these three. Enable a sandbox afterward via the Apple or Docker tutorial.

| Tutorial | When |
|----------|------|
| [Greenfield Node](greenfield-node.md) | New Node repo from an empty git tree |
| [Greenfield Rust](greenfield-rust.md) | New Rust crate / workspace from an empty git tree |
| [Existing project](existing-project.md) | Adopt mugen on a repo that already has code and tests |

## Sandboxes

| Tutorial | When |
|----------|------|
| [Apple Container](apple-sandbox.md) | `backend: apple` on macOS + Apple silicon |
| [Docker Sandboxes (sbx)](docker-sbx.md) | `backend: docker` with Docker Desktop + `sbx` |
