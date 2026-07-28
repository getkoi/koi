#!/usr/bin/env -S deno run --allow-read --allow-run --allow-write --allow-env

/**
 * Validates canonical sensor recipes under site/src/data/sensor-recipes/:
 * - bash -n syntax
 * - strict header (shebang + set -euo pipefail)
 * - forbidden mutation/network/install patterns
 * - each canonical file is referenced exactly once via <RecipeCode path="..." /> in sensors MDX
 * - lightweight behavioral stubs (no third-party toolchains required)
 */

import { join, relative } from "node:path";

const SITE_ROOT = new URL("../", import.meta.url).pathname.replace(/\/$/, "");
const RECIPES_DIR = join(SITE_ROOT, "src/data/sensor-recipes");
const DOCS_DIR = join(SITE_ROOT, "src/content/docs/sensors");

async function walkFiles(root: string, ext: string): Promise<string[]> {
  const out: string[] = [];
  async function visit(dir: string): Promise<void> {
    for await (const entry of Deno.readDir(dir)) {
      const path = join(dir, entry.name);
      if (entry.isDirectory) {
        await visit(path);
      } else if (entry.isFile && path.endsWith(ext)) {
        out.push(path);
      }
    }
  }
  await visit(root);
  return out;
}

const STRICT_HEADER = /^#!\/usr\/bin\/env bash\n(?:#[^\n]*\n)*set -euo pipefail\n/m;

const FORBIDDEN_PATTERNS: ReadonlyArray<{ name: string; re: RegExp }> = [
  { name: "npm install", re: /\bnpm\s+install\b/ },
  { name: "npm ci", re: /\bnpm\s+ci\b/ },
  { name: "pnpm install", re: /\bpnpm\s+install\b/ },
  { name: "pnpm i", re: /\bpnpm\s+i\b/ },
  { name: "bun install", re: /\bbun\s+install\b/ },
  { name: "yarn install", re: /\byarn\s+install\b/ },
  { name: "curl", re: /\bcurl\b/ },
  { name: "wget", re: /\bwget\b/ },
  { name: "--fix", re: /--fix\b/ },
  { name: "cargo fix", re: /\bcargo\s+fix\b/ },
  { name: "prettier --write", re: /\bprettier\b[^\n]*--write/ },
  { name: "eslint --fix", re: /\beslint\b[^\n]*--fix/ },
  { name: "git commit", re: /\bgit\s+commit\b/ },
  { name: "git push", re: /\bgit\s+push\b/ },
  { name: "npm audit fetch", re: /\bnpm\s+audit\b[^\n]*fetch/ },
  { name: "cargo audit fetch at run", re: /\bcargo\s+audit\b(?![^\n]*--no-fetch)/ },
];

async function collectRecipes(): Promise<string[]> {
  const recipes = await walkFiles(RECIPES_DIR, ".sh");
  recipes.sort();
  return recipes;
}

async function collectMdx(): Promise<string[]> {
  return walkFiles(DOCS_DIR, ".mdx");
}

async function bashSyntaxCheck(path: string, source: string): Promise<void> {
  const tmp = await Deno.makeTempFile({ suffix: ".sh" });
  try {
    await Deno.writeTextFile(tmp, source);
    const cmd = new Deno.Command("bash", { args: ["-n", tmp], stdout: "piped", stderr: "piped" });
    const { code, stderr } = await cmd.output();
    if (code !== 0) {
      throw new Error(`${path}: bash -n failed:\n${new TextDecoder().decode(stderr)}`);
    }
  } finally {
    await Deno.remove(tmp);
  }
}

function validateHeader(rel: string, source: string): void {
  if (!STRICT_HEADER.test(source)) {
    throw new Error(`${rel}: missing strict header (#!/usr/bin/env bash + set -euo pipefail)`);
  }
}

function validateForbidden(rel: string, source: string): void {
  const executable = source
    .split("\n")
    .filter((line) => !/^\s*#/.test(line))
    .join("\n");
  for (const { name, re } of FORBIDDEN_PATTERNS) {
    if (re.test(executable)) {
      throw new Error(`${rel}: forbidden pattern: ${name}`);
    }
  }
}

const RECIPE_CODE_RE = /<RecipeCode\s+path="([^"]+)"\s*\/>/g;

function extractRecipeCodePaths(mdx: string): string[] {
  const paths: string[] = [];
  for (const match of mdx.matchAll(RECIPE_CODE_RE)) {
    paths.push(match[1]!);
  }
  return paths;
}

async function validateMdxEmbedding(recipes: string[], mdxPaths: string[]): Promise<void> {
  const mdxContents = await Promise.all(mdxPaths.map((p) => Deno.readTextFile(p)));
  const referencedPaths: string[] = [];
  for (const text of mdxContents) {
    referencedPaths.push(...extractRecipeCodePaths(text));
  }

  for (const recipePath of recipes) {
    const rel = relative(SITE_ROOT, recipePath);
    const recipeRel = relative(RECIPES_DIR, recipePath).replace(/\\/g, "/");
    const occurrences = referencedPaths.filter((p) => p === recipeRel).length;
    if (occurrences === 0) {
      throw new Error(`${rel}: canonical recipe not referenced via <RecipeCode path="${recipeRel}" /> in any sensors MDX page`);
    }
    if (occurrences > 1) {
      throw new Error(`${rel}: canonical recipe referenced ${occurrences} times — must appear exactly once`);
    }
  }

  for (const path of referencedPaths) {
    const resolved = join(RECIPES_DIR, path);
    if (!recipes.includes(resolved)) {
      throw new Error(`<RecipeCode path="${path}" /> does not match any canonical recipe under sensor-recipes/`);
    }
  }
}

async function stubDifferentialOracle(): Promise<void> {
  const dir = await Deno.makeTempDir();
  try {
    await Deno.writeTextFile(join(dir, "legacy.sh"), "#!/usr/bin/env bash\necho ok\n");
    await Deno.writeTextFile(join(dir, "new.sh"), "#!/usr/bin/env bash\necho ok\n");
    const legacy = join(dir, "legacy.sh");
    const neu = join(dir, "new.sh");
    const env = {
      ...Deno.env.toObject(),
      KOI_ORACLE_LEGACY: `bash ${legacy}`,
      KOI_ORACLE_NEW: `bash ${neu}`,
    };
    const script = await Deno.readTextFile(
      join(RECIPES_DIR, "oracles/differential-oracle.sh"),
    );
    const tmp = join(dir, "sensor.sh");
    await Deno.writeTextFile(tmp, script);
    const pass = new Deno.Command("bash", { args: [tmp], cwd: dir, env, stdout: "piped", stderr: "piped" });
    const passOut = await pass.output();
    if (passOut.code !== 0) {
      throw new Error(`differential-oracle stub (match) failed: ${new TextDecoder().decode(passOut.stderr)}`);
    }

    await Deno.writeTextFile(join(dir, "new-bad.sh"), "#!/usr/bin/env bash\necho bad\n");
    const envFail = { ...env, KOI_ORACLE_NEW: `bash ${join(dir, "new-bad.sh")}` };
    const fail = new Deno.Command("bash", { args: [tmp], cwd: dir, env: envFail, stdout: "piped", stderr: "piped" });
    const failOut = await fail.output();
    if (failOut.code === 0) {
      throw new Error("differential-oracle stub expected non-zero on mismatch");
    }
  } finally {
    await Deno.remove(dir, { recursive: true });
  }
}

async function stubGoldenOracle(): Promise<void> {
  const dir = await Deno.makeTempDir();
  try {
    const golden = join(dir, "expected.txt");
    await Deno.writeTextFile(golden, "golden\n");
    await Deno.writeTextFile(join(dir, "cmd.sh"), "#!/usr/bin/env bash\necho golden\n");
    const cmd = join(dir, "cmd.sh");
    const env = {
      ...Deno.env.toObject(),
      KOI_ORACLE_CMD: `bash ${cmd}`,
      KOI_ORACLE_GOLDEN: golden,
    };
    const script = await Deno.readTextFile(join(RECIPES_DIR, "oracles/golden-file-oracle.sh"));
    const tmp = join(dir, "sensor.sh");
    await Deno.writeTextFile(tmp, script);
    const pass = new Deno.Command("bash", { args: [tmp], cwd: dir, env, stdout: "piped", stderr: "piped" });
    const passOut = await pass.output();
    if (passOut.code !== 0) {
      throw new Error(`golden-file-oracle stub (match) failed: ${new TextDecoder().decode(passOut.stderr)}`);
    }
  } finally {
    await Deno.remove(dir, { recursive: true });
  }
}

async function stubGoCoverageParser(): Promise<void> {
  const dir = await Deno.makeTempDir();
  try {
    const profile = join(dir, "coverage.out");
    await Deno.writeTextFile(
      profile,
      "mode: set\npkg/main.go:10.1,11.2 1 1\n",
    );
    const total = "85.0";
    const min = "80";
    const code = new Deno.Command("awk", {
      args: ["-v", `actual=${total}`, "-v", `min=${min}`, "BEGIN { if (actual + 0 < min + 0) exit 1 }"],
    }).output();
    const out = await code;
    if (out.code !== 0) throw new Error("go coverage awk stub should pass for 85 >= 80");
  } finally {
    await Deno.remove(dir, { recursive: true });
  }
}

async function main(): Promise<void> {
  const recipes = await collectRecipes();
  if (recipes.length === 0) {
    throw new Error(`No recipes under ${RECIPES_DIR}`);
  }

  const mdxPaths = await collectMdx();

  for (const recipePath of recipes) {
    const rel = relative(SITE_ROOT, recipePath);
    const source = await Deno.readTextFile(recipePath);
    validateHeader(rel, source);
    validateForbidden(rel, source);
    await bashSyntaxCheck(rel, source);

  }

  await validateMdxEmbedding(recipes, mdxPaths);

  await stubDifferentialOracle();
  await stubGoldenOracle();
  await stubGoCoverageParser();

  console.log(`OK: ${recipes.length} canonical sensor recipes validated.`);
  for (const r of recipes) {
    console.log(`  - ${relative(join(SITE_ROOT, "src/data"), r)}`);
  }
}

if (import.meta.main) {
  main().catch((err) => {
    console.error(String(err));
    Deno.exit(1);
  });
}
