/** Copy-ready recipe registry for the recipes page. */

export interface RecipeFile {
  /** Path inside the kind's recipe root (src/data/sensor-recipes or src/data/sandbox-recipes). */
  path: string;
  /** Shiki language for the code block. */
  lang: string;
  /** Label shown above the block (the on-disk target filename). */
  label: string;
}

export const RECIPE_STACKS = ["rust", "node", "python", "go", "docs"] as const;
export type RecipeStack = (typeof RECIPE_STACKS)[number];

export interface RecipeStep {
  label: string;
  command: string;
}

export interface Recipe {
  /** Anchor slug. */
  id: string;
  kind: "sensor" | "sandbox";
  stack: RecipeStack;
  /** Sandbox only. */
  launcher?: "docker" | "apple";
  /** Sandbox only — the coding agent baked into the image. */
  agent?: "opencode" | "claude" | "cursor";
  title: string;
  summary: string;
  /** Where the recipe lands in project home, e.g. .koi/sensors/20-cargo-clippy.sh. */
  target: string;
  /** What a passing sensor proves, or what a sandbox pair provides. */
  outcome: string;
  /** Conditions that must already be true before this artifact is useful. */
  requirements: readonly string[];
  /** Commands to run after the files land in project home. */
  steps: readonly RecipeStep[];
  files: RecipeFile[];
}

const SANDBOX_STACKS = [
  {
    id: "rust" as const,
    label: "Rust",
    bases: {
      docker:
        "Starts from the Docker Sandboxes template and adds the rustup toolchain, clippy, rustfmt and cargo-llvm-cov.",
      apple:
        "Starts from rust:1-bookworm and adds the coverage tools. The final USER stays root, and the VM gets 8 GB and 4 CPUs.",
    },
  },
  {
    id: "node" as const,
    label: "Node",
    bases: {
      docker:
        "Starts from the Docker Sandboxes template and adds Node and npm. Dev dependencies are installed with npm ci at setup.",
      apple:
        "Starts from node:22-bookworm. The final USER stays root, and the VM gets 8 GB and 4 CPUs.",
    },
  },
];

const SANDBOX_AGENTS = [
  {
    id: "opencode" as const,
    note: "It installs opencode with npm (opencode-ai@latest).",
    requirement:
      "Authenticate opencode for the environment where the sandbox runs.",
  },
  {
    id: "claude" as const,
    note: "It installs the Claude Code CLI with npm.",
    requirement:
      "Authenticate Claude Code for the environment where the sandbox runs.",
  },
  {
    id: "cursor" as const,
    note:
      "It only checks for cursor-agent. Put the binary in the image yourself, because it has no reliable headless Linux install.",
    requirement:
      "Supply cursor-agent on PATH yourself; the provided Dockerfile intentionally fails until you do.",
  },
];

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
        title: `${stack.label} sandbox · ${launcher} · ${agent.id}`,
        summary: `${stack.bases[launcher]} ${agent.note}`,
        target: ".koi/yokai.yml + .koi/Dockerfile.sandbox",
        outcome:
          `A ${stack.label} Linux image that lives in your repository, set up for ${agent.id} on the ${launcher} sandbox backend.`,
        requirements: [
          launcher === "docker"
            ? "Docker Desktop with a responding daemon, plus the sbx CLI and login."
            : "macOS 26 on Apple silicon, with Apple Container installed and its system running.",
          "Network access to GitHub on the first launch, so Yokai can download its Linux build (or set YOKAI_LINUX_BINARY).",
          agent.requirement,
        ],
        steps: [
          {
            label: "build image",
            command: `${
              launcher === "docker" ? "docker" : "container"
            } build -f .koi/Dockerfile.sandbox -t koi-myproj-sandbox .`,
          },
          { label: "probe sandbox", command: "yokai doctor --probe" },
        ],
        files: [
          {
            path: `${stack.id}/${launcher}/yokai.yml`,
            lang: "yaml",
            label: "yokai.yml",
          },
          {
            path: `${stack.id}/${launcher}/${agent.id}/Dockerfile.sandbox`,
            lang: "dockerfile",
            label: "Dockerfile.sandbox",
          },
        ],
      }))
    )
  );
}

const SENSOR_BASE_REQUIREMENTS: Record<RecipeStack, string> = {
  rust:
    "A Rust project with Cargo and its locked dependencies already available.",
  node:
    "A Node project with its locked dependencies and package manager already available.",
  python:
    "A Python project with its environment and locked dependencies already available.",
  go: "A Go module with its dependencies already available.",
  docs:
    "A docs project with its declared toolchain and dependencies already available.",
};

function sensorRequirements(stack: RecipeStack, path: string): string[] {
  const requirements = [SENSOR_BASE_REQUIREMENTS[stack]];

  if (path.includes("cargo-fmt")) {
    requirements.push("The rustfmt component installed.");
  }
  if (path.includes("cargo-clippy")) {
    requirements.push("The clippy component installed.");
  }
  if (path.includes("cargo-llvm-cov")) {
    requirements.push("cargo-llvm-cov installed on PATH.");
  }
  if (path.includes("cargo-audit")) {
    requirements.push(
      "cargo-audit installed, Cargo.lock present, and its advisory database seeded.",
    );
  }
  if (path.includes("package-manager-present")) {
    requirements.push("At least one of pnpm, bun, or npm available on PATH.");
  }
  if (path.includes("eslint")) {
    requirements.push("ESLint available through the detected package manager.");
  }
  if (path.includes("typecheck")) {
    requirements.push(
      "TypeScript available through the detected package manager.",
    );
  }
  if (path.endsWith("javascript/build.sh")) {
    requirements.push("A package.json build script.");
  }
  if (path.endsWith("javascript/test.sh")) {
    requirements.push("A package.json test script.");
  }
  if (path.includes("vitest")) {
    requirements.push("Vitest available through the detected package manager.");
  }
  if (path.includes("vite-plus")) {
    requirements.push("The vp executable available on PATH.");
  }
  if (path.includes("playwright")) {
    requirements.push(
      "Playwright and its browser binaries installed before the gate runs.",
    );
  }
  if (path.includes("npm-audit")) {
    requirements.push(
      "npm with a lockfile and a locally seeded advisory cache.",
    );
  }
  if (path.includes("pnpm-audit")) {
    requirements.push("pnpm with an offline advisory cache.");
  }
  if (path.includes("ruff")) requirements.push("ruff installed on PATH.");
  if (path.includes("mypy")) {
    requirements.push("mypy installed and configured for the project.");
  }
  if (path.includes("pytest")) {
    requirements.push("pytest installed in the project environment.");
  }
  if (path.includes("pytest-cov")) {
    requirements.push("pytest-cov installed in the project environment.");
  }
  if (path.includes("markdown-link")) {
    requirements.push("mlc available on PATH.");
  }
  if (path.includes("astro-check")) {
    requirements.push(
      "An Astro project with the astro check command available.",
    );
  }

  return requirements;
}

function sensor(
  id: string,
  stack: RecipeStack,
  title: string,
  summary: string,
  target: string,
  path: string,
): Recipe {
  const filename = target.replace(".koi/sensors/", "");
  return {
    id,
    kind: "sensor",
    stack,
    title,
    summary,
    target,
    outcome: summary,
    requirements: sensorRequirements(stack, path),
    steps: [{ label: "smoke-run", command: `bash ${target}` }],
    files: [{ path, lang: "bash", label: filename }],
  };
}

export const RECIPES: Recipe[] = [
  sensor(
    "rust-cargo-fmt",
    "rust",
    "cargo fmt: check",
    "Fails when any file differs from rustfmt's output.",
    ".koi/sensors/10-cargo-fmt.sh",
    "rust/cargo-fmt.sh",
  ),
  sensor(
    "rust-cargo-clippy",
    "rust",
    "cargo clippy: deny warnings",
    "Runs Clippy on all targets and features, and fails on any warning.",
    ".koi/sensors/20-cargo-clippy.sh",
    "rust/cargo-clippy.sh",
  ),
  sensor(
    "rust-cargo-test",
    "rust",
    "cargo test: all features",
    "Runs unit and integration tests with every feature enabled.",
    ".koi/sensors/30-cargo-test.sh",
    "rust/cargo-test.sh",
  ),
  sensor(
    "rust-cargo-llvm-cov",
    "rust",
    "cargo llvm-cov: coverage floor",
    "Fails when line coverage is below the floor, using cargo-llvm-cov's own --fail-under-lines.",
    ".koi/sensors/40-cargo-llvm-cov-fail-under.sh",
    "rust/cargo-llvm-cov-fail-under.sh",
  ),
  sensor(
    "rust-cargo-audit",
    "rust",
    "cargo audit: local DB",
    "Checks Rust advisories against a local database. It never fetches and never changes the lockfile.",
    ".koi/sensors/51-cargo-audit-check.sh",
    "security/cargo-audit-check.sh",
  ),

  sensor(
    "node-package-manager-present",
    "node",
    "Package manager present",
    "Fails when none of pnpm, bun or npm is on PATH. It never installs anything.",
    ".koi/sensors/05-package-manager-present.sh",
    "javascript/package-manager-present.sh",
  ),
  sensor(
    "node-eslint",
    "node",
    "ESLint",
    "Runs ESLint through the package manager it detects (pnpm, bun or npm), without --fix.",
    ".koi/sensors/10-eslint.sh",
    "javascript/eslint.sh",
  ),
  sensor(
    "node-typecheck",
    "node",
    "TypeScript: noEmit",
    "Runs tsc --noEmit through the detected package manager.",
    ".koi/sensors/20-typecheck.sh",
    "javascript/typecheck.sh",
  ),
  sensor(
    "node-build",
    "node",
    "Build",
    "Runs the production build. It is separate from the tests, so a compile failure names 30-build.",
    ".koi/sensors/30-build.sh",
    "javascript/build.sh",
  ),
  sensor(
    "node-test",
    "node",
    "Unit tests",
    "Runs npm test with --runInBand. For pnpm or bun, swap the command with the same detection pattern.",
    ".koi/sensors/40-test.sh",
    "javascript/test.sh",
  ),
  sensor(
    "node-vitest",
    "node",
    "Vitest run",
    "Runs vitest run, never bare vitest, so watch mode cannot hang the run.",
    ".koi/sensors/40-vitest.sh",
    "vitest-vite/vitest-run.sh",
  ),
  sensor(
    "node-vitest-coverage",
    "node",
    "Vitest: coverage thresholds",
    "Fails below the floor set in coverage.thresholds, with no extra parser.",
    ".koi/sensors/45-vitest-coverage-threshold.sh",
    "vitest-vite/vitest-coverage-threshold.sh",
  ),
  sensor(
    "node-vp-check",
    "node",
    "Vite+ check",
    "Runs vp check for format, lint and types, without --fix.",
    ".koi/sensors/10-vp-check.sh",
    "vite-plus/vp-check.sh",
  ),
  sensor(
    "node-vp-test",
    "node",
    "Vite+ test",
    "Runs vp test in non-watch mode.",
    ".koi/sensors/40-vp-test.sh",
    "vite-plus/vp-test.sh",
  ),
  sensor(
    "node-vp-coverage",
    "node",
    "Vite+ test + coverage",
    "Runs vp test run --coverage. The thresholds live in vite.config.ts.",
    ".koi/sensors/45-vp-test-coverage.sh",
    "vite-plus/vp-test-coverage.sh",
  ),
  sensor(
    "node-vp-build",
    "node",
    "Vite+ build",
    "Runs vp build. It is separate from the tests, so a compile failure names 50-vp-build.",
    ".koi/sensors/50-vp-build.sh",
    "vite-plus/vp-build.sh",
  ),
  sensor(
    "node-playwright",
    "node",
    "Playwright: full suite",
    "Runs playwright test through the detected package manager. Install the browsers during setup.",
    ".koi/sensors/60-playwright.sh",
    "playwright/playwright-test.sh",
  ),
  sensor(
    "node-playwright-smoke",
    "node",
    "Playwright: smoke",
    "Runs the tests tagged @smoke. Keep end-to-end tests after unit tests in filename order.",
    ".koi/sensors/61-playwright-smoke.sh",
    "playwright/playwright-smoke.sh",
  ),
  sensor(
    "node-npm-audit",
    "node",
    "npm audit: offline",
    "Checks advisories from a local cache. Seed the cache with an online npm audit during setup.",
    ".koi/sensors/50-npm-audit-offline.sh",
    "security/npm-audit-offline.sh",
  ),
  sensor(
    "node-pnpm-audit",
    "node",
    "pnpm audit: offline",
    "Runs pnpm audit --offline. Seed the advisories when you build the image.",
    ".koi/sensors/52-pnpm-audit-offline.sh",
    "security/pnpm-audit-offline.sh",
  ),

  sensor(
    "python-ruff",
    "python",
    "ruff check",
    "Runs ruff check for lint only, without --fix.",
    ".koi/sensors/10-ruff-check.sh",
    "python/ruff-check.sh",
  ),
  sensor(
    "python-mypy",
    "python",
    "mypy",
    "Type-checks at the strictness the project configures. Install the tools during setup, not in the sensor.",
    ".koi/sensors/20-mypy.sh",
    "python/mypy.sh",
  ),
  sensor(
    "python-pytest",
    "python",
    "pytest",
    "Runs the tests with no coverage floor. It is separate from the coverage sensor, so a failure names 30-pytest.",
    ".koi/sensors/30-pytest.sh",
    "python/pytest.sh",
  ),
  sensor(
    "python-pytest-cov",
    "python",
    "pytest: coverage floor",
    "Fails below the coverage floor, using pytest's own --cov-fail-under. The default floor is 80, set by PYTEST_COV_FAIL_UNDER.",
    ".koi/sensors/40-pytest-cov-fail-under.sh",
    "python/pytest-cov-fail-under.sh",
  ),

  sensor(
    "go-fmt",
    "go",
    "gofmt",
    "Fails when gofmt would rewrite any file.",
    ".koi/sensors/10-go-fmt.sh",
    "go/go-fmt.sh",
  ),
  sensor(
    "go-vet",
    "go",
    "go vet",
    "Runs go vet across the module. Download the modules during setup, not in the sensor.",
    ".koi/sensors/20-go-vet.sh",
    "go/go-vet.sh",
  ),
  sensor(
    "go-test",
    "go",
    "go test",
    "Runs every package's tests with no coverage floor. It is separate from the coverage sensor.",
    ".koi/sensors/30-go-test.sh",
    "go/go-test.sh",
  ),
  sensor(
    "go-test-cover",
    "go",
    "go test: coverage floor",
    "Fails below the coverage floor, using go tool cover. The default floor is 80, set by GO_COVER_MIN.",
    ".koi/sensors/40-go-test-cover-fail-under.sh",
    "go/go-test-cover-fail-under.sh",
  ),

  sensor(
    "docs-markdown-links",
    "docs",
    "Markdown links: offline",
    "Checks local .md links with mlc --offline. Remote URLs are skipped.",
    ".koi/sensors/30-markdown-link-check.sh",
    "docs-static/markdown-link-check.sh",
  ),
  sensor(
    "docs-astro-check",
    "docs",
    "astro check",
    "Checks Astro content collections and frontmatter. It is not a production build.",
    ".koi/sensors/35-astro-check.sh",
    "docs-static/astro-check.sh",
  ),

  ...sandboxRecipes(),
];
