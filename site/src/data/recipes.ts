/** Copy-ready recipe registry for the /recipes surface. */

export interface RecipeFile {
  /** Path inside the kind's recipe root (src/data/sensor-recipes or src/data/sandbox-recipes). */
  path: string;
  /** Shiki language for the code block. */
  lang: string;
  /** Label shown above the block (the on-disk target filename). */
  label: string;
}

export interface Recipe {
  /** Anchor slug. */
  id: string;
  kind: "sensor" | "sandbox";
  stack: "rust" | "node";
  /** Sandbox only. */
  launcher?: "docker" | "apple";
  /** Sandbox only — the coding agent baked into the image. */
  agent?: "opencode" | "claude" | "cursor";
  title: string;
  summary: string;
  /** Where the recipe lands in project home, e.g. .koi/sensors/20-cargo-clippy.sh. */
  target: string;
  files: RecipeFile[];
}

const SANDBOX_STACKS = [
  {
    id: "rust",
    label: "Rust",
    bases: {
      docker: "Docker Sandboxes template base + rustup toolchain, clippy/fmt, cargo-llvm-cov.",
      apple: "rust:1-bookworm base + coverage tools. Final USER stays root; 8g / 4 cpus VM sizing.",
    },
  },
  {
    id: "node",
    label: "Node",
    bases: {
      docker: "Docker Sandboxes template base + Node/npm. DevDependencies via npm ci at setup.",
      apple: "node:22-bookworm base. Final USER stays root; 8g / 4 cpus VM sizing.",
    },
  },
] as const;

const SANDBOX_AGENTS = [
  { id: "opencode", note: "opencode baked via npm (opencode-ai@latest)." },
  { id: "claude", note: "claude-code CLI baked via npm on the node/npx ACP adapter." },
  {
    id: "cursor",
    note: "cursor-agent placeholder probe — bake it yourself; no reliable headless Linux install.",
  },
] as const;

/** Full stack × launcher × agent matrix; cards differ only in the agent RUN block. */
function sandboxRecipes(): Recipe[] {
  return SANDBOX_STACKS.flatMap((stack) =>
    (["docker", "apple"] as const).flatMap((launcher) =>
      SANDBOX_AGENTS.map((agent) => ({
        id: `sandbox-${stack.id}-${launcher}-${agent.id}`,
        kind: "sandbox" as const,
        stack: stack.id,
        launcher,
        agent: agent.id,
        title: `${stack.label} sandbox — ${launcher} · ${agent.id}`,
        summary: `${stack.bases[launcher]} ${agent.note}`,
        target: ".koi/sandbox.yml + .koi/Dockerfile.sandbox",
        files: [
          { path: `${stack.id}/${launcher}/sandbox.yml`, lang: "yaml", label: "sandbox.yml" },
          {
            path: `${stack.id}/${launcher}/${agent.id}/Dockerfile.sandbox`,
            lang: "dockerfile",
            label: "Dockerfile.sandbox",
          },
        ],
      })),
    ),
  );
}

export const RECIPES: Recipe[] = [
  // --- rust sensors ---
  {
    id: "rust-cargo-fmt",
    kind: "sensor",
    stack: "rust",
    title: "cargo fmt — check",
    summary: "Format gate. Fails when any file drifts from rustfmt output.",
    target: ".koi/sensors/10-cargo-fmt.sh",
    files: [{ path: "rust/cargo-fmt.sh", lang: "bash", label: "10-cargo-fmt.sh" }],
  },
  {
    id: "rust-cargo-clippy",
    kind: "sensor",
    stack: "rust",
    title: "cargo clippy — deny warnings",
    summary: "Lint gate across all targets and features; any warning is red.",
    target: ".koi/sensors/20-cargo-clippy.sh",
    files: [{ path: "rust/cargo-clippy.sh", lang: "bash", label: "20-cargo-clippy.sh" }],
  },
  {
    id: "rust-cargo-test",
    kind: "sensor",
    stack: "rust",
    title: "cargo test — all features",
    summary: "Unit and integration tests with every feature enabled.",
    target: ".koi/sensors/30-cargo-test.sh",
    files: [{ path: "rust/cargo-test.sh", lang: "bash", label: "30-cargo-test.sh" }],
  },
  {
    id: "rust-cargo-llvm-cov",
    kind: "sensor",
    stack: "rust",
    title: "cargo llvm-cov — coverage floor",
    summary: "Native --fail-under-lines gate; exits 1 below the floor, no parser scripts.",
    target: ".koi/sensors/40-cargo-llvm-cov-fail-under.sh",
    files: [
      {
        path: "rust/cargo-llvm-cov-fail-under.sh",
        lang: "bash",
        label: "40-cargo-llvm-cov-fail-under.sh",
      },
    ],
  },

  // --- node sensors ---
  {
    id: "node-package-manager-present",
    kind: "sensor",
    stack: "node",
    title: "Package manager present",
    summary: "Asserts pnpm / bun / npm is on PATH. Never installs inside the gate.",
    target: ".koi/sensors/05-package-manager-present.sh",
    files: [
      {
        path: "javascript/package-manager-present.sh",
        lang: "bash",
        label: "05-package-manager-present.sh",
      },
    ],
  },
  {
    id: "node-eslint",
    kind: "sensor",
    stack: "node",
    title: "ESLint",
    summary: "Lint via the detected package manager (pnpm / bun / npm). No --fix.",
    target: ".koi/sensors/10-eslint.sh",
    files: [{ path: "javascript/eslint.sh", lang: "bash", label: "10-eslint.sh" }],
  },
  {
    id: "node-typecheck",
    kind: "sensor",
    stack: "node",
    title: "TypeScript — noEmit",
    summary: "Type gate: tsc --noEmit through the detected package manager.",
    target: ".koi/sensors/20-typecheck.sh",
    files: [{ path: "javascript/typecheck.sh", lang: "bash", label: "20-typecheck.sh" }],
  },
  {
    id: "node-build",
    kind: "sensor",
    stack: "node",
    title: "Build",
    summary: "Production build. Split from test so a compile failure names 30-build.",
    target: ".koi/sensors/30-build.sh",
    files: [{ path: "javascript/build.sh", lang: "bash", label: "30-build.sh" }],
  },
  {
    id: "node-test",
    kind: "sensor",
    stack: "node",
    title: "Unit tests",
    summary: "npm test, serial. Swap npm for pnpm/bun with the same detection pattern.",
    target: ".koi/sensors/40-test.sh",
    files: [{ path: "javascript/test.sh", lang: "bash", label: "40-test.sh" }],
  },
  {
    id: "node-vitest",
    kind: "sensor",
    stack: "node",
    title: "Vitest run",
    summary: "vitest run (never bare vitest) so watch mode cannot hang the driver.",
    target: ".koi/sensors/40-vitest.sh",
    files: [{ path: "vitest-vite/vitest-run.sh", lang: "bash", label: "40-vitest.sh" }],
  },
  {
    id: "node-vitest-coverage",
    kind: "sensor",
    stack: "node",
    title: "Vitest — coverage thresholds",
    summary: "Native coverage.thresholds fail the run below the floor; no post-hoc parser.",
    target: ".koi/sensors/45-vitest-coverage-threshold.sh",
    files: [
      {
        path: "vitest-vite/vitest-coverage-threshold.sh",
        lang: "bash",
        label: "45-vitest-coverage-threshold.sh",
      },
    ],
  },

  // --- sandboxes (generated full matrix) ---
  ...sandboxRecipes(),
];
