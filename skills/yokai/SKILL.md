---
name: yokai
description: >-
  yokai setup helpers for koi project home — wire atomic verification sensors under
  `.koi/sensors/`, keep CONTEXT verification bar in lockstep, and keep
  `.koi/Dockerfile.sandbox` / the sandbox block in `.koi/yokai.yml` aligned with Apple vs Docker launcher
  constraints. Use when the user wants good sensors, sandbox image recipes, or asks
  to set up the yokai/koi verification bar. Not a junji method verb; does not run
  phases.
license: MIT
user-invocable: true
metadata:
  author: matheusps
  version: "0.3.0"
---

# Yokai — project-home helpers

Driver/project-home helper (not a junji verb). junji remains the method; this skill
authors durable **sensors** and keeps the **sandbox image recipe** compatible with
the yokai launcher.

## What a sensor is

- Path: `.koi/sensors/<name>.sh` (project home; survives `consolidate`).
- One concern per script; `exit 0` ⇒ pass.
- The **gate** is the aggregate: every `*.sh`, sorted by filename, fail-fast.
- Missing/empty folder ⇒ yokai halts before any turn.
- Interactive `yokai` prepares and reviews the gate through its configured agent. This helper
  can assist explicit sensor work; it is not required by Junji or by the Yokai executable.
- After changing the bar or scripts, rerun interactive `yokai` for review. Never write or forge
  `gate-review.yml` from this skill; Yokai records what the user reviewed.

Examples and sketches live in the site docs (cheatsheet / guide), not in this skill.

## When invoked (sensors)

1. **Survey the repo** for the real bar: package manager, test/lint/typecheck/fmt,
   coverage: whatever this stack actually uses. Do not invent a bespoke growing
   assertion script.
2. **Propose atomic scripts** (filename = concern). Prefer order via `NN-` prefixes when
   dependency checks must precede tests (e.g. `10-deps.sh` before `40-test.sh`). Sensors check dependencies; setup installs them.
3. **Write** under `.koi/sensors/` only after the user agrees (or when they asked you to
   wire it). Never overwrite existing `*.sh` without an explicit ask: edit in place or add
   siblings.
4. **Mirror** the scripts into `.koi/run/CONTEXT.md › Verification bar` when that file
   exists (keep lockstep).
5. **Smoke-run** each new script with `bash .koi/sensors/<name>.sh` from the repo root;
   report red/green by name. Do not weaken a red sensor to pass.

## Sandbox Dockerfile (`.koi/Dockerfile.sandbox`)

Language- and framework-agnostic. The repo owns the OCI image (ADR-0027/0028): bake the
**coding agent CLI** and whatever tools the gate needs into the image. Optional
`.koi/sandbox-setup.sh` is a once-per-sandbox escape hatch only: not the primary
install path.

### Match the launcher, not the base-image habit

Yokai copies Linux `yokai` into a fixed in-VM directory, then `chmod +x` via
`exec` as the image’s **default USER**. That user must be allowed to write that directory.

| Backend | Install dir for harness ELFs | Default USER the recipe should leave |
|---------|------------------------------|--------------------------------------|
| `apple` | `/usr/local/bin` | **root** (scaffold has no final `USER`) |
| `docker` | `/home/agent/.local/bin` | template **`agent`** (writable home) |

Rules:

- **Final USER must own (or can write) the harness install dir.** Switching to a
  non-root runtime user is fine for Docker’s `agent` layout; it breaks Apple when
  `/usr/local/bin` stays root-owned (`chmod: … Operation not permitted`).
- **`USER root` during `RUN` is fine** on either backend. The constraint is the
  **last** `USER` (the default for `container exec` / `sbx exec`).
- **Do not assume a framework base image’s default user is safe.** Dev images often
  drop privileges for interactive work; that conflicts with Apple’s `/usr/local/bin`
  install. Prefer leaving Apple images as root, or only switch user if you also make
  the harness install dir writable by that user (and keep `yokai` on PATH).
- **Bake the toolchain the sensors need** (compiler, runtime, package manager, linters)
  the same way you bake the agent: stack-specific `RUN` lines; the USER/install-dir
  rules above stay the same for Rust, Node, Go, Python, etc.
- **After rebuilding or changing the image tag**, recreate the named sandbox
  (`container rm` / `sbx rm`, then re-run `yokai`). An existing VM keeps the old
  filesystem and USER.

### Symptom → fix

| Symptom | Likely cause |
|---------|----------------|
| `chmod … Operation not permitted` on harness path | default USER cannot write the backend’s install dir (common on Apple + non-root final USER) |
| agent CLI not found in-VM | agent not baked into the image (or wrong `image:` tag) |
| sensors fail for missing toolchain | gate tools not in the image |
| stale agent / tools after rebuild | named sandbox not recreated |

Site walkthroughs: Apple sandbox / Docker sbx / USAGE → Sandboxes.

## Rules

- Atomic sensors only: never one monolithic multi-concern script.
  _Avoid_: `gate.sh`.
- Do not invent junji verbs, edit Yokai configuration unless the user asked for that
  separately, or claim the phase is done: only the gate does.
- Point at site docs for copyable sketches (language-specific sensor examples live there).
