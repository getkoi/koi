// @ts-check
import { defineConfig } from 'astro/config';

// The junji site — static marketing landing (`/`) plus the interactive anubis
// guide (`/anubis`). No integrations by design: hand-authored HTML/CSS/JS.
//
// Served at root. If this is ever deployed under a subpath (e.g. GitHub
// project Pages at /junji), set `base` here and reference assets via
// import.meta.env.BASE_URL.
export default defineConfig({
  compressHTML: true,
});
