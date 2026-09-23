# 0007 — Next.js + Deno host

Status: accepted — supersedes [0004](0004-next-bun-host.md)

The koi marketing and docs site is a **Next.js App Router** app under `site/`,
run with **Deno**.

## Decision

- Host: Next.js 16 App Router, React 19, prerendered routes. Unchanged from
  0004.
- Toolchain: Deno installs packages and runs tasks (`deno install`,
  `deno task dev`, `deno task build`, `deno task start`, `deno task test`).
  `site/deno.json` sets a hoisted `node_modules` (`nodeModulesDir: "manual"`,
  `nodeModulesLinker: "hoisted"`) and the Node-compat flags Next needs
  (`detect-cjs`, `node-globals`, `unsafe-proto`, `sloppy-imports`). The
  isolated linker breaks Next's external imports. `deno task` runs `next`
  and `astryx` through that layer.
- Tests use `Deno.test` with read and env permissions. The recipe validator
  runs under `deno run` with explicit read, run, write, and env permissions.
- Content stays in `site/src/content/{docs,blog}` and is compiled with
  `next-mdx-remote`. Native docs `<details>` stay native (ADR-0002).
- Dotto remains an in-repo Astryx theme (ADR-0003). Icon-rail + rounded stage
  stay; do not replace them with Astryx AppShell / TopNav.
- Canonical public origin stays `https://koi.deno.dev`. Deno Deploy is
  configured from source, not the dashboard leftover Astro/Bun presets.
  `next.config.mjs` sets `output: "standalone"` and `outputFileTracingRoot` to
  the site directory. On Deno Deploy it also skips Next's in-process type-check
  (`typescript.ignoreBuildErrors`) because that step can crash under Deno.
  `deno task build` rebuilds the Astryx theme then writes a minimal ESM
  `.next/standalone/package.json` and copies `.next/static` and `public`
  into that tree after `next build`, and mirrors the tree to the repo root
  so a root app directory still sees it. Deno Deploy skips the theme CLI
  (`deploy.build` is `build:next`) because generated `dotto.css`/`dotto.js`
  are committed and `@astryxdesign/cli` is a devDependency that production
  installs omit. `.next` is not in the top-level `exclude` list (fmt/lint
  still skip it) so Deno's Next finalizer can see
  `.next/standalone/package.json`. `site/deno.json` `deploy` uses the
  official Next.js preset (`framework: "nextjs"` plus npm install with
  `--include=dev`) so the builder's Next finalizer owns runtime.
  (`framework: "nextjs"` plus Deno install/build only) so the builder's Next
  finalizer owns runtime. Do not set a custom `runtime.entrypoint`; source
  `deploy` replaces the dashboard entirely, and a custom server fights the
  preset. A repo-root `deno.json` repeats the same preset with `cd site` if
  the app directory is the repository root. Local `deno task start` still uses
  `next start` against `.next`, and `deno task check` still typechecks.
  This decision does not add a deploy task.

## Why

0004 kept Next.js because Astro islands could not share Astryx `Theme`
context. Bun was only the installer and script runner. Deno already drove
this site before that change, and Deno's Next.js support now covers install,
tasks, and the Node compatibility Next requires.

## Considered options

- **Keep Bun** — rejected: packages, tasks, and tests belong on Deno again.
- **Restore Astro + Deno Deploy** — rejected: the Theme-context reason in
  0004 still stands.
