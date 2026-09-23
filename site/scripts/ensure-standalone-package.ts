#!/usr/bin/env -S deno run --allow-read --allow-write

/**
 * Deno Deploy's Next.js finalizer requires `.next/standalone/package.json`.
 * Next may omit it under Turbopack + `"type": "module"`; copy the project
 * package.json when the standalone tree exists without that file.
 */

import { copyFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_ROOT = fileURLToPath(new URL("../", import.meta.url)).replace(/\/$/, "");
const STANDALONE_DIR = join(SITE_ROOT, ".next/standalone");
const SOURCE = join(SITE_ROOT, "package.json");
const DEST = join(STANDALONE_DIR, "package.json");

if (!existsSync(STANDALONE_DIR)) {
  throw new Error(
    "next build did not emit .next/standalone; set output: 'standalone' in next.config.ts",
  );
}

if (!existsSync(DEST)) {
  copyFileSync(SOURCE, DEST);
}
