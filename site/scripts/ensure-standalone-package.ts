#!/usr/bin/env -S deno run --allow-read --allow-write --allow-env

/**
 * Deno Deploy's Next.js finalizer requires `.next/standalone/package.json`.
 * Next may omit that file under Turbopack + `"type": "module"`, and it never
 * copies `.next/static` or `public` into the standalone tree. Fill those in
 * after `next build`. When `DENO_DEPLOY=true` and the app directory is the
 * repo root, also copy the completed tree to `<repo>/.next/standalone`.
 */

import { copyFileSync, cpSync, existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_ROOT = fileURLToPath(new URL("../", import.meta.url)).replace(/\/$/, "");
const STANDALONE_DIR = join(SITE_ROOT, ".next/standalone");
const SOURCE = join(SITE_ROOT, "package.json");
const DEST = join(STANDALONE_DIR, "package.json");
const STATIC_SRC = join(SITE_ROOT, ".next/static");
const PUBLIC_SRC = join(SITE_ROOT, "public");
const REPO_ROOT = join(SITE_ROOT, "..");

if (!existsSync(STANDALONE_DIR)) {
  throw new Error(
    "next build did not emit .next/standalone; set output: 'standalone' in next.config.ts",
  );
}

if (!existsSync(STATIC_SRC)) {
  throw new Error("next build did not emit .next/static");
}

copyFileSync(SOURCE, DEST);
cpSync(STATIC_SRC, join(STANDALONE_DIR, ".next/static"), { recursive: true });
if (existsSync(PUBLIC_SRC)) {
  cpSync(PUBLIC_SRC, join(STANDALONE_DIR, "public"), { recursive: true });
}

if (Deno.env.get("DENO_DEPLOY") === "true" && existsSync(join(REPO_ROOT, "Cargo.toml"))) {
  const repoStandalone = join(REPO_ROOT, ".next/standalone");
  mkdirSync(join(REPO_ROOT, ".next"), { recursive: true });
  cpSync(STANDALONE_DIR, repoStandalone, { recursive: true });
  copyFileSync(SOURCE, join(repoStandalone, "package.json"));
}
