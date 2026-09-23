#!/usr/bin/env -S deno run --allow-read --allow-write --allow-env

/**
 * Deno Deploy's Next.js finalizer requires `.next/standalone/package.json`
 * next to the standalone server. Next may omit that file under Turbopack +
 * `"type": "module"`, nest the server under a tracing-root folder, and never
 * copy `.next/static` or `public` into the tree. Normalize the artifact after
 * `next build`, then mirror it to `<repo>/.next/standalone` when this is the
 * koi Cargo workspace (app directory may be the repository root).
 */

import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_ROOT = fileURLToPath(new URL("../", import.meta.url)).replace(/\/$/, "");
const STANDALONE_DIR = join(SITE_ROOT, ".next/standalone");
const DEST = join(STANDALONE_DIR, "package.json");
const STATIC_SRC = join(SITE_ROOT, ".next/static");
const PUBLIC_SRC = join(SITE_ROOT, "public");
const REPO_ROOT = join(SITE_ROOT, "..");
const STANDALONE_PACKAGE = `${JSON.stringify({
  name: "koi-site",
  private: true,
  type: "module",
}, null, 2)}\n`;

function walkFiles(dir: string, files: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) walkFiles(path, files);
    else files.push(path);
  }
  return files;
}

if (!existsSync(STANDALONE_DIR)) {
  throw new Error(
    "next build did not emit .next/standalone; set output: 'standalone' in next.config.mjs",
  );
}

if (!existsSync(STATIC_SRC)) {
  throw new Error("next build did not emit .next/static");
}

const servers = walkFiles(STANDALONE_DIR).filter((path) =>
  (path.endsWith("/server.js") || path.endsWith("/server.cjs")) &&
  !path.includes("/node_modules/")
);
if (servers.length === 0) {
  throw new Error("next build emitted .next/standalone without server.js");
}

const nestedServerDir = dirname(servers[0]);
if (nestedServerDir !== STANDALONE_DIR && !existsSync(join(STANDALONE_DIR, "server.js"))) {
  for (const name of readdirSync(nestedServerDir)) {
    cpSync(join(nestedServerDir, name), join(STANDALONE_DIR, name), { recursive: true });
  }
}

for (const server of servers) {
  writeFileSync(join(dirname(server), "package.json"), STANDALONE_PACKAGE);
}
writeFileSync(DEST, STANDALONE_PACKAGE);
cpSync(STATIC_SRC, join(STANDALONE_DIR, ".next/static"), { recursive: true });
if (existsSync(PUBLIC_SRC)) {
  cpSync(PUBLIC_SRC, join(STANDALONE_DIR, "public"), { recursive: true });
}

console.log(`wrote ${DEST}; servers: ${servers.join(", ")}`);

function mirrorStandalone(dest: string) {
  rmSync(dest, { recursive: true, force: true });
  mkdirSync(dirname(dest), { recursive: true });
  cpSync(STANDALONE_DIR, dest, { recursive: true });
  writeFileSync(join(dest, "package.json"), STANDALONE_PACKAGE);
  console.log(`copied standalone to ${dest}`);
}

if (existsSync(join(REPO_ROOT, "Cargo.toml"))) {
  mirrorStandalone(join(REPO_ROOT, ".next/standalone"));
}
