// @ts-check
import { defineConfig } from 'astro/config';
import { fileURLToPath } from 'node:url';

const repoRoot = fileURLToPath(new URL('..', import.meta.url));

// The junji site — static marketing landing (`/`), interactive anubis guide
// (`/anubis`), and docs reading room (`/docs`) that renders repo markdown.
//
// Served at root. If this is ever deployed under a subpath (e.g. GitHub
// project Pages at /junji), set `base` here and reference assets via
// import.meta.env.BASE_URL.
export default defineConfig({
  compressHTML: true,
  vite: {
    server: {
      // Docs load markdown from outside site/ (docs/, skills/, crates/).
      fs: { allow: [repoRoot] },
    },
  },
});
