#!/usr/bin/env -S deno run --allow-read --allow-write --allow-env

/**
 * Deno Deploy's Next.js finalizer requires `.next/standalone/package.json`.
 * Next may omit it under Turbopack + `"type": "module"`, or nest it under a
 * monorepo tracing root. Always copy the project package.json to that path
 * after `next build`. When `DENO_DEPLOY=true` and the app directory is the
 * repo root, also copy the standalone tree to `<repo>/.next/standalone`.
 */

import { copyFileSync, cpSync, existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_ROOT = fileURLToPath(new URL("../", import.meta.url)).replace(/\/$/, "");
const STANDALONE_DIR = join(SITE_ROOT, ".next/standalone");
const SOURCE = join(SITE_ROOT, "package.json");
const DEST = join(STANDALONE_DIR, "package.json");
const REPO_ROOT = join(SITE_ROOT, "..");

if (!existsSync(STANDALONE_DIR)) {
  throw new Error(
    "next build did not emit .next/standalone; set output: 'standalone' in next.config.ts",
  );
}

copyFileSync(SOURCE, DEST);

if (Deno.env.get("DENO_DEPLOY") === "true" && existsSync(join(REPO_ROOT, "Cargo.toml"))) {
  const repoStandalone = join(REPO_ROOT, ".next/standalone");
  mkdirSync(join(REPO_ROOT, ".next"), { recursive: true });
  cpSync(STANDALONE_DIR, repoStandalone, { recursive: true });
  copyFileSync(SOURCE, join(repoStandalone, "package.json"));
}
